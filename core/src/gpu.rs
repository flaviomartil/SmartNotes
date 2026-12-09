//! Puts a `Scene` on a texture. Two draw styles (normal, highlighter), no
//! textures but the glyph atlas, and finished ink stays on the GPU.
use crate::draw::{Scene, Shape, ATLAS};
use wgpu::*;

pub const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

struct Buf {
    buf: Buffer,
    cap: usize,
    len: u32,
}

impl Buf {
    fn new(dev: &Device, cap: usize) -> Self {
        let buf = dev.create_buffer(&BufferDescriptor {
            label: None,
            size: (cap * size_of::<Shape>()) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Buf { buf, cap, len: 0 }
    }
    fn send(&mut self, dev: &Device, q: &Queue, shapes: &[Shape]) {
        if shapes.len() > self.cap {
            *self = Buf::new(dev, shapes.len().next_power_of_two());
        }
        self.len = shapes.len() as u32;
        if !shapes.is_empty() {
            q.write_buffer(&self.buf, 0, bytemuck::cast_slice(shapes));
        }
    }
}

pub struct Gpu {
    pub dev: Device,
    pub queue: Queue,
    normal: RenderPipeline,
    marker: RenderPipeline,
    views: [(Buffer, BindGroup); 2],
    atlas: Texture,
    atlas_group: BindGroup,
    ink: Buf,
    ink_marker: Buf,
    ink_rev: Option<u64>,
    frame: Buf,
    scratch: Vec<Shape>,
}

impl Gpu {
    /// Opens the GPU that can draw to `surface` (or any GPU, for a snapshot).
    pub async fn open(inst: &Instance, surface: Option<&Surface<'_>>) -> Result<(Adapter, Device, Queue), String> {
        let adapter = inst
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::LowPower,
                compatible_surface: surface,
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        let (dev, queue) = adapter
            .request_device(&DeviceDescriptor {
                required_limits: Limits::downlevel_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        Ok((adapter, dev, queue))
    }

    pub fn new(dev: Device, queue: Queue, format: TextureFormat) -> Self {
        let shader = dev.create_shader_module(include_wgsl!("shader.wgsl"));
        let view_layout = dev.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX_FRAGMENT,
                ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let atlas_layout = dev.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = dev.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&view_layout), Some(&atlas_layout)],
            ..Default::default()
        });
        let pipeline = |entry: &str, blend: BlendState| {
            dev.create_render_pipeline(&RenderPipelineDescriptor {
                label: None,
                layout: Some(&layout),
                vertex: VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(VertexBufferLayout {
                        array_stride: size_of::<Shape>() as u64,
                        step_mode: VertexStepMode::Instance,
                        attributes: &vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Unorm8x4, 3 => Unorm8x4, 4 => Uint32],
                    })],
                },
                primitive: PrimitiveState { topology: PrimitiveTopology::TriangleStrip, ..Default::default() },
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(ColorTargetState { format, blend: Some(blend), write_mask: ColorWrites::ALL })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let darker = BlendComponent { src_factor: BlendFactor::One, dst_factor: BlendFactor::One, operation: BlendOperation::Min };
        let normal = pipeline("fs", BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let marker = pipeline("fs_marker", BlendState { color: darker, alpha: darker });
        let views = [0, 1].map(|_| {
            let b = dev.create_buffer(&BufferDescriptor {
                label: None,
                size: 32,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let g = dev.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &view_layout,
                entries: &[BindGroupEntry { binding: 0, resource: b.as_entire_binding() }],
            });
            (b, g)
        });
        let atlas = dev.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d { width: ATLAS, height: ATLAS, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::R8Unorm,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let sampler = dev.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let atlas_group = dev.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &atlas_layout,
            entries: &[
                BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&atlas.create_view(&Default::default())) },
                BindGroupEntry { binding: 1, resource: BindingResource::Sampler(&sampler) },
            ],
        });
        let (ink, ink_marker, frame) = (Buf::new(&dev, 4096), Buf::new(&dev, 256), Buf::new(&dev, 2048));
        Gpu { dev, queue, normal, marker, views, atlas, atlas_group, ink, ink_marker, ink_rev: None, frame, scratch: Vec::new() }
    }

    /// A new surface means a new glyph atlas and ink upload.
    pub fn forget(&mut self, scene: &mut Scene) {
        self.ink_rev = None;
        scene.text.changed = true;
    }

    pub fn draw(&mut self, target: &TextureView, width: u32, height: u32, scene: &mut Scene) {
        if std::mem::take(&mut scene.text.changed) {
            self.queue.write_texture(
                self.atlas.as_image_copy(),
                &scene.text.pixels,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(ATLAS), rows_per_image: None },
                self.atlas.size(),
            );
        }
        if self.ink_rev != Some(scene.ink_rev) {
            self.ink.send(&self.dev, &self.queue, &scene.ink.shapes);
            self.ink_marker.send(&self.dev, &self.queue, &scene.marker.shapes);
            self.ink_rev = Some(scene.ink_rev);
        }
        let d = scene.density;
        let c = scene.camera;
        let (w, h) = (width as f32, height as f32);
        let page = [(c.x * d).round(), (c.y * d).round(), w, h, c.zoom * d, 0.0, 0.0, 0.0];
        let chrome = [0.0, 0.0, w, h, d, 0.0, 0.0, 0.0];
        self.queue.write_buffer(&self.views[0].0, 0, bytemuck::cast_slice(&page));
        self.queue.write_buffer(&self.views[1].0, 0, bytemuck::cast_slice(&chrome));

        self.scratch.clear();
        let mut part = |l: &Vec<Shape>| {
            let start = self.scratch.len() as u32;
            self.scratch.extend_from_slice(l);
            start..self.scratch.len() as u32
        };
        let under = part(&scene.under.shapes);
        let live_marker = part(&scene.live_marker.shapes);
        let live = part(&scene.live.shapes);
        let over = part(&scene.over.shapes);
        let ui = part(&scene.ui.shapes);
        self.frame.send(&self.dev, &self.queue, &self.scratch);

        let mut enc = self.dev.create_command_encoder(&Default::default());
        {
            let mut p = enc.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations { load: LoadOp::Clear(Color::WHITE), store: StoreOp::Store },
                })],
                ..Default::default()
            });
            p.set_bind_group(1, &self.atlas_group, &[]);
            p.set_bind_group(0, &self.views[0].1, &[]);
            let mut go = |pipe: &RenderPipeline, buf: &Buffer, range: std::ops::Range<u32>| {
                if !range.is_empty() {
                    p.set_pipeline(pipe);
                    p.set_vertex_buffer(0, buf.slice(..));
                    p.draw(0..4, range);
                }
            };
            go(&self.normal, &self.frame.buf, under);
            go(&self.marker, &self.ink_marker.buf, 0..self.ink_marker.len);
            go(&self.marker, &self.frame.buf, live_marker);
            go(&self.normal, &self.ink.buf, 0..self.ink.len);
            go(&self.normal, &self.frame.buf, live);
            go(&self.normal, &self.frame.buf, over);
            if !ui.is_empty() {
                p.set_bind_group(0, &self.views[1].1, &[]);
                p.set_pipeline(&self.normal);
                p.set_vertex_buffer(0, self.frame.buf.slice(..));
                p.draw(0..4, ui);
            }
        }
        self.queue.submit([enc.finish()]);
    }
}

/// A window's worth of pixels.
pub struct Screen {
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    gpu: Gpu,
}

impl Screen {
    pub fn new(inst: &Instance, surface: Surface<'static>, width: u32, height: u32) -> Result<Self, String> {
        let (adapter, dev, queue) = pollster::block_on(Gpu::open(inst, Some(&surface)))?;
        let caps = surface.get_capabilities(&adapter);
        let mut config = surface.get_default_config(&adapter, width.max(1), height.max(1)).ok_or("this screen can't be drawn to")?;
        // Colours are picked by eye in sRGB, so blend them there too.
        config.format = caps.formats.iter().copied().find(|f| *f == f.remove_srgb_suffix()).unwrap_or(config.format);
        // Newest frame wins: the pen's ink should not queue behind old frames.
        config.present_mode = if caps.present_modes.contains(&PresentMode::Mailbox) { PresentMode::Mailbox } else { PresentMode::Fifo };
        config.desired_maximum_frame_latency = 1;
        surface.configure(&dev, &config);
        Ok(Screen { gpu: Gpu::new(dev, queue, config.format), surface, config })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        (self.config.width, self.config.height) = (width.max(1), height.max(1));
        self.surface.configure(&self.gpu.dev, &self.config);
    }

    pub fn draw(&mut self, scene: &mut Scene) {
        use CurrentSurfaceTexture as T;
        for _ in 0..2 {
            match self.surface.get_current_texture() {
                T::Success(frame) | T::Suboptimal(frame) => {
                    let view = frame.texture.create_view(&Default::default());
                    self.gpu.draw(&view, self.config.width, self.config.height, scene);
                    self.gpu.queue.present(frame);
                    return;
                }
                T::Outdated | T::Lost => self.surface.configure(&self.gpu.dev, &self.config),
                _ => return,
            }
        }
    }
}
