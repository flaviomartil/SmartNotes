//! Draws the app to PNG files without a window.
//! `cargo run --release -- OUT_DIR [SCENE...]`, or `-- OUT_DIR film` for a
//! frame-by-frame run of it being used.
use smartnotes::app::*;
use smartnotes::gpu::{Gpu, FORMAT};
use smartnotes::hand;
use smartnotes::model::Template;
use smartnotes::settings::{Set, Theme, Topic};
use smartnotes::shapes::Shape;
use smartnotes::store::View;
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

/// The app being used, filmed at 30 frames a second.
struct Film<'a> {
    studio: Studio,
    app: App,
    out: &'a Path,
    t: f64,
    shots: usize,
}

impl Film<'_> {
    fn wait(&mut self, seconds: f64) {
        let end = self.t + seconds;
        while self.shots as f64 / 30.0 < end {
            let t = self.shots as f64 / 30.0;
            self.studio.shoot(&mut self.app, t, &self.out.join(format!("{:04}.png", self.shots)));
            self.shots += 1;
        }
        self.t = end;
    }
    fn tap(&mut self, h: Hit, then: f64) {
        self.app.tap(h);
        self.wait(then);
    }
    /// One pen stroke at about this many pixels a second.
    fn stroke(&mut self, points: &[[f32; 2]], speed: f32) {
        let mut p = Pointer { id: 1, kind: Kind::Pen, phase: Phase::Down, x: points[0][0], y: points[0][1], pressure: 0.5, time: self.t };
        self.app.pointer(&p);
        for s in points.windows(2) {
            let d = (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]);
            let n = (d / 8.0).ceil().max(1.0);
            for i in 1..=n as usize {
                self.wait((d / n / speed) as f64);
                let k = i as f32 / n;
                (p.x, p.y, p.time, p.phase) = (s[0][0] + (s[1][0] - s[0][0]) * k, s[0][1] + (s[1][1] - s[0][1]) * k, self.t, Phase::Move);
                self.app.pointer(&p);
            }
        }
        p.phase = Phase::Up;
        self.app.pointer(&p);
    }
    fn write(&mut self, s: &str, x: f32, y: f32, size: f32) {
        for (_, strokes) in hand::write(s, x, y, size, 7) {
            for s in strokes {
                let points: Vec<[f32; 2]> = s.iter().map(|p| [p.x, p.y]).collect();
                self.stroke(&points, 900.0);
            }
        }
    }
    fn say(&mut self, s: &str) {
        for c in s.chars() {
            self.app.key(c);
            self.wait(0.05);
        }
    }
}

fn film(out: &Path) {
    let (mut f, round) = (
        Film { studio: Studio::open(1200, 750), app: App::new(1200.0, 750.0, 1.0), out, t: 0.0, shots: 0 },
        |x: f32, y: f32, r: f32| -> Vec<[f32; 2]> {
            (0..=24).map(|i| i as f32 / 24.0 * 6.3 - 1.6).map(|a| [x + a.cos() * (r + (a * 3.0).sin() * 4.0), y + a.sin() * r]).collect()
        },
    );
    f.wait(1.0);
    f.tap(Hit::Look(View::Blocks), 1.6);
    f.tap(Hit::Look(View::Grid), 0.7);
    f.tap(Hit::New, 0.8);
    f.write("water cycle", 150.0, 180.0, 62.0);
    f.app.tap(Hit::Tool(Tool::Marker));
    f.stroke(&[[140.0, 168.0], [545.0, 168.0]], 1100.0);
    f.wait(0.9);
    f.tap(Hit::Tool(Tool::Pen), 0.2);
    f.tap(Hit::Menu(Menu::Pen), 0.7);
    f.tap(Hit::Color(8), 0.4);
    f.app.tool = Tool::Shape;
    f.stroke(&round(900.0, 230.0, 74.0), 800.0);
    f.wait(0.2);
    f.app.tap(Hit::Color(4));
    f.app.tool = Tool::Shape;
    f.stroke(&[[180.0, 520.0], [470.0, 514.0], [476.0, 632.0], [184.0, 640.0], [181.0, 524.0]], 1300.0);
    f.app.tap(Hit::Shape(Shape::Arrow));
    f.app.tool = Tool::Shape;
    f.stroke(&[[330.0, 500.0], [560.0, 330.0], [800.0, 270.0]], 900.0);
    f.wait(0.2);
    f.app.tool = Tool::Pen;
    f.write("sea", 270.0, 600.0, 50.0);
    f.write("sun", 1010.0, 250.0, 50.0);
    f.wait(0.9);
    f.app.tool = Tool::Lasso;
    f.stroke(&round(900.0, 230.0, 100.0), 1500.0);
    f.wait(0.7);
    f.stroke(&[[900.0, 230.0], [890.0, 300.0]], 300.0);
    f.wait(0.4);
    f.app.menu_at = [800.0, 150.0];
    f.tap(Hit::Menu(Menu::Recolor), 0.7);
    f.tap(Hit::Color(7), 0.7);
    f.app.tool = Tool::Words;
    f.stroke(&[[150.0, 290.0], [150.0, 290.0]], 900.0);
    f.wait(0.3);
    f.say("The sun warms the sea. Water rises.");
    f.wait(0.5);
    f.tap(Hit::Tool(Tool::Pen), 0.3);
    f.tap(Hit::Menu(Menu::Style), 0.7);
    f.tap(Hit::Tint(4), 0.4);
    f.tap(Hit::Template(Template::Grid), 0.8);
    f.tap(Hit::Home, 1.0);
    f.tap(Hit::Card(0), 0.9);
    f.tap(Hit::Question(0), 1.2);
    f.tap(Hit::Question(1), 1.2);
    f.tap(Hit::Question(1), 0.8);
    f.tap(Hit::Home, 1.2);
}

/// Draws with the pen through these points, in screen units.
fn pen(a: &mut App, points: &[[f32; 2]], lift: bool) {
    let mut t = 1.0;
    let mut send = |phase, p: [f32; 2], pressure| {
        t += 0.004;
        a.pointer(&Pointer { id: 1, kind: Kind::Pen, phase, x: p[0], y: p[1], pressure, time: t });
    };
    send(Phase::Down, points[0], 0.3);
    let n = points.len() * 12;
    for i in 0..n {
        let k = i as f32 / n as f32 * (points.len() - 1) as f32;
        let (j, f) = (k as usize, k.fract());
        let (p, q) = (points[j], points[(j + 1).min(points.len() - 1)]);
        let press = 0.2 + 0.7 * (i as f32 / n as f32 * std::f32::consts::PI).sin();
        send(Phase::Move, [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f], press);
    }
    if lift {
        send(Phase::Up, points[points.len() - 1], 0.2);
    }
}

fn wave(x: f32, y: f32) -> Vec<[f32; 2]> {
    (0..40).map(|i| [x + i as f32 * 9.0, y + (i as f32 * 0.5).sin() * 26.0]).collect()
}

fn lasso(a: &mut App) {
    a.open(5);
    a.frame(0.5);
    a.tool = Tool::Lasso;
    pen(a, &[[560.0, 330.0], [960.0, 330.0], [960.0, 760.0], [560.0, 760.0], [560.0, 340.0]], true);
}

const ALL: Can = Can { pictures: true, pdfs: true, audio: true, export: true, camera: true, dark: true, awake: true, backup: true, owner: true };

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "target/snapshots".into());
    let only: Vec<String> = args.collect();
    std::fs::create_dir_all(&out).unwrap();
    // SIZE=400x800 for other screens.
    let size = std::env::var("SIZE").ok().and_then(|s| s.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))));
    let ((w, h), d) = (size.unwrap_or((1280.0f32, 800.0f32)), 2.0);
    if only.iter().any(|o| o == "film") {
        return film(Path::new(&out));
    }
    type Scene = (&'static str, f64, fn(&mut App));
    let scenes: &[Scene] = &[
        ("library", 2.0, |_| {}),
        ("list", 2.0, |a| a.tap(Hit::Look(View::List))),
        ("blocks", 2.0, |a| a.tap(Hit::Look(View::Blocks))),
        ("picking", 2.0, |a| {
            a.tap(Hit::Select(1));
            a.tap(Hit::Card(3));
        }),
        ("notemenu", 2.0, |a| {
            a.pointer(&Pointer { id: 1, kind: Kind::Pen, phase: Phase::Down, x: 600.0, y: 330.0, pressure: 0.5, time: 0.1 });
        }),
        ("search", 2.0, |a| {
            a.tap(Hit::Search);
            "quiz".chars().for_each(|c| a.key(c));
        }),
        ("trash", 2.0, |a| {
            a.tap(Hit::Trash(2));
            a.tap(Hit::Section(Section::Trash));
        }),
        ("folder", 2.0, |a| {
            a.tap(Hit::NewFolder);
            "Biology".chars().for_each(|c| a.key(c));
        }),
        ("equations", 2.0, |a| a.open(0)),
        ("derivatives", 2.0, |a| a.open(1)),
        ("circle", 2.0, |a| a.open(2)),
        ("night", 2.0, |a| a.open(3)),
        ("week", 2.0, |a| a.open(4)),
        ("cell", 2.0, |a| a.open(5)),
        ("pens", 2.0, |a| {
            a.open(1);
            a.tap(Hit::Menu(Menu::Pen));
        }),
        ("markers", 2.0, |a| {
            a.open(1);
            a.tap(Hit::Menu(Menu::Marker));
        }),
        ("eraser", 2.0, |a| {
            a.open(1);
            a.tap(Hit::Menu(Menu::Eraser));
        }),
        ("shapes", 2.0, |a| {
            a.open(1);
            a.tap(Hit::Menu(Menu::Shape));
        }),
        ("words", 2.0, |a| {
            a.open(1);
            a.tap(Hit::Menu(Menu::Words));
        }),
        ("insert", 2.0, |a| {
            a.can = ALL;
            a.open(1);
            a.tap(Hit::Menu(Menu::Insert));
        }),
        ("more", 2.0, |a| {
            a.can = ALL;
            a.open(1);
            a.tap(Hit::Menu(Menu::More));
        }),
        ("style", 2.0, |a| {
            a.open(1);
            a.tap(Hit::Menu(Menu::Style));
        }),
        ("pages", 2.0, |a| {
            a.open(1);
            a.tap(Hit::Panel);
        }),
        ("lasso", 2.5, lasso),
        ("recolor", 2.5, |a| {
            lasso(a);
            a.menu_at = [760.0, 300.0];
            a.tap(Hit::Menu(Menu::Recolor));
        }),
        ("typing", 2.5, |a| {
            a.new_note();
            a.frame(0.5);
            a.tool = Tool::Words;
            pen(a, &[[300.0, 300.0]], true);
            "Photosynthesis\nLight, water and air in. Sugar and oxygen out.".chars().for_each(|c| a.key(c));
        }),
        ("rename", 2.0, |a| {
            a.open(1);
            a.tap(Hit::Rename(1));
        }),
        ("writing", 1.5, |a| {
            a.open(1);
            a.frame(0.5);
            pen(a, &wave(160.0, 600.0), false);
        }),
        ("nibs", 3.0, |a| {
            a.new_note();
            a.frame(0.5);
            use smartnotes::model::Nib;
            for (i, n) in [Nib::Ball, Nib::Fountain, Nib::Brush, Nib::Pencil].into_iter().enumerate() {
                a.tap(Hit::Nib(n));
                for s in 0..5 {
                    a.tap(Hit::Size(s));
                    a.tap(Hit::Color((i * 5 + s as usize) as u8 % 17));
                    let w: Vec<_> = wave(0.0, 0.0).iter().map(|p| [140.0 + s as f32 * 200.0 + p[0] * 0.45, 140.0 + i as f32 * 110.0 + p[1]]).collect();
                    pen(a, &w, true);
                }
            }
            a.tap(Hit::Tool(Tool::Marker));
            for m in 0..6 {
                a.tap(Hit::Marker(m));
                pen(a, &[[140.0 + m as f32 * 180.0, 600.0], [290.0 + m as f32 * 180.0, 600.0]], true);
            }
            a.tap(Hit::Tool(Tool::Shape));
            use smartnotes::shapes::Shape;
            for (i, s) in [Shape::Line, Shape::Arrow, Shape::Box, Shape::Ellipse, Shape::Triangle].into_iter().enumerate() {
                a.tap(Hit::Shape(s));
                pen(a, &[[150.0 + i as f32 * 200.0, 660.0], [290.0 + i as f32 * 200.0, 750.0]], true);
            }
        }),
        ("reading", 2.0, |a| {
            a.open(2);
            a.tap(Hit::ReadMode);
        }),
        ("hint", 3.0, |a| {
            a.open(0);
            a.tap(Hit::Line(1, 1));
        }),
        ("solved", 13.0, |a| {
            a.open(0);
            a.replay();
        }),
        ("one", 3.0, |a| {
            a.open(0);
            a.look_at(Some(1));
        }),
        ("ai", 2.0, |a| {
            a.can = ALL;
            a.tap(Hit::Settings(Topic::Ai));
        }),
        ("look", 2.0, |a| {
            a.can = ALL;
            a.tap(Hit::Settings(Topic::Look));
        }),
        ("dark", 2.0, |a| {
            a.can = ALL;
            a.tap(Hit::Settings(Topic::Look));
            a.tap(Hit::Set(Set::Theme(Theme::Dark)));
        }),
        ("pen", 2.0, |a| {
            a.can = ALL;
            a.tap(Hit::Settings(Topic::Writing));
        }),
        ("paper", 2.0, |a| a.tap(Hit::Settings(Topic::Notes))),
        ("lock", 2.0, |a| a.tap(Hit::Settings(Topic::Lock))),
        ("pin", 2.0, |a| {
            a.tap(Hit::Settings(Topic::Lock));
            a.tap(Hit::ChangePin);
            a.key('4');
            a.key('2');
        }),
        ("backup", 2.0, |a| {
            a.can = ALL;
            a.tap(Hit::Settings(Topic::Backup));
        }),
        ("about", 2.0, |a| a.tap(Hit::Settings(Topic::About))),
        ("helper", 2.0, |a| {
            a.open(0);
            a.tap(Hit::Menu(Menu::Ai));
        }),
        ("worksheet", 2.0, |a| a.open(6)),
        ("sheet2", 2.0, |a| {
            a.open(6);
            a.tap(Hit::GoPage(1));
        }),
        ("sheet-helper", 2.0, |a| {
            a.open(6);
            a.tap(Hit::Menu(Menu::Ai));
        }),
        ("new", 2.0, |a| {
            a.can = ALL;
            a.tap(Hit::New);
        }),
    ];
    for (name, at, set) in scenes {
        if !only.is_empty() && !only.iter().any(|o| o == name) {
            continue;
        }
        let mut studio = Studio::open((w * d) as u32, (h * d) as u32);
        let mut app = App::new(w, h, d);
        app.frame(0.0);
        set(&mut app);
        run(&mut app, 0.0, *at);
        studio.shoot(&mut app, *at, &Path::new(&out).join(format!("{name}.png")));
    }
}
