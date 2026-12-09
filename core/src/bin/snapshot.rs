//! Draws the app to PNG files without a window.
//! `cargo run --release -- OUT_DIR [SCENE...]`, or `-- OUT_DIR film` for a
//! frame-by-frame run of the demo.
use smartnotes::app::*;
use smartnotes::gpu::{Gpu, FORMAT};
use std::{fs::File, path::Path};
use wgpu::*;

struct Studio {
    gpu: Gpu,
    target: Texture,
    w: u32,
    h: u32,
}

impl Studio {
    fn open(w: u32, h: u32) -> Self {
        let inst = Instance::default();
        let (_, dev, queue) = pollster::block_on(Gpu::open(&inst, None)).expect("a GPU");
        let target = dev.create_texture(&TextureDescriptor {
            label: None,
            size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Studio { gpu: Gpu::new(dev, queue, FORMAT), target, w, h }
    }

    fn shoot(&mut self, app: &mut App, now: f64, path: &Path) {
        let (w, h) = (self.w, self.h);
        let scene = app.frame(now);
        self.gpu.draw(&self.target.create_view(&Default::default()), w, h, scene);
        let row = (w * 4).div_ceil(256) * 256;
        let buf = self.gpu.dev.create_buffer(&BufferDescriptor {
            label: None,
            size: (row * h) as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.gpu.dev.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            self.target.as_image_copy(),
            TexelCopyBufferInfo { buffer: &buf, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } },
            self.target.size(),
        );
        self.gpu.queue.submit([enc.finish()]);
        buf.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        self.gpu.dev.poll(PollType::wait_indefinitely()).unwrap();
        let data = buf.slice(..).get_mapped_range().unwrap();
        let pixels: Vec<u8> = data.chunks(row as usize).flat_map(|r| &r[..(w * 4) as usize]).copied().collect();
        let mut png = png::Encoder::new(File::create(path).unwrap(), w, h);
        png.set_color(png::ColorType::Rgba);
        png.write_header().unwrap().write_image_data(&pixels).unwrap();
        println!("{}", path.display());
    }
}

/// Runs the clock forward the way a real screen would.
fn run(app: &mut App, from: f64, to: f64) {
    let mut t = from;
    while t < to {
        app.frame(t);
        t += 1.0 / 60.0;
    }
}

fn film(out: &str) {
    let mut studio = Studio::open(1200, 750);
    let mut app = App::new(1200.0, 750.0, 1.0);
    for n in 0..30 * 15 {
        let t = n as f64 / 30.0;
        match n {
            48 => app.tap(Hit::Open),
            75 => app.tap(Hit::Replay),
            _ => {}
        }
        app.frame(t + 1.0 / 60.0);
        studio.shoot(&mut app, t + 1.0 / 30.0, &Path::new(out).join(format!("{n:04}.png")));
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "target/snapshots".into());
    let only: Vec<String> = args.collect();
    std::fs::create_dir_all(&out).unwrap();
    let (w, h, d) = (1200.0, 750.0, 2.0);
    let mut studio = Studio::open((w * d) as u32, (h * d) as u32);
    if only.iter().any(|o| o == "film") {
        return film(&out);
    }
    type Scene = (&'static str, f64, fn(&mut App));
    let scenes: [Scene; 7] = [
        ("home", 2.0, |_| {}),
        ("note", 2.0, |a| a.open(3)),
        ("hint", 3.0, |a| {
            a.open(3);
            a.tap(Hit::Line(1, 1));
        }),
        ("writing", 5.2, |a| {
            a.open(3);
            a.replay();
        }),
        ("solved", 13.0, |a| {
            a.open(3);
            a.replay();
        }),
        ("one", 3.0, |a| {
            a.open(3);
            a.look_at(Some(1));
        }),
        ("pens", 2.0, |a| {
            a.open(3);
            a.tap(Hit::Tool(Tool::Pen));
        }),
    ];
    for (name, at, set) in scenes {
        if !only.is_empty() && !only.iter().any(|o| o == name) {
            continue;
        }
        let mut app = App::new(w, h, d);
        app.frame(0.0);
        set(&mut app);
        run(&mut app, 0.0, at);
        studio.shoot(&mut app, at, &Path::new(&out).join(format!("{name}.png")));
    }
}
