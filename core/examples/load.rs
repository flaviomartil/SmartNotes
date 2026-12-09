//! How long the app spends per frame on a very full page.
use smartnotes::app::*;
use std::time::Instant;

fn main() {
    let mut app = App::new(1200.0, 750.0, 2.0);
    app.new_note();
    let mut t = 1.0;
    let (mut draw, mut lift) = (Vec::new(), Vec::new());
    for s in 0..2000 {
        let (x, y) = (90.0 + (s % 50) as f32 * 21.0, 90.0 + (s / 50 % 40) as f32 * 15.0);
        for i in 0..40 {
            let phase = match i { 0 => Phase::Down, 39 => Phase::Up, _ => Phase::Move };
            let a = i as f32 * 0.3;
            app.pointer(&Pointer { id: 1, kind: Kind::Pen, phase, x: x + a.cos() * 8.0 + a, y: y + a.sin() * 6.0, pressure: 0.5, time: t });
            t += 0.004;
            let c = Instant::now();
            app.frame(t);
            let d = c.elapsed().as_secs_f64() * 1e3;
            if s > 1900 {
                if i == 39 { lift.push(d) } else { draw.push(d) }
            }
        }
    }
    for (name, mut v) in [("pen moving", draw), ("pen lifted", lift)] {
        v.sort_by(f64::total_cmp);
        println!("{name}: median {:.3} ms, worst {:.3} ms", v[v.len() / 2], v[v.len() - 1]);
    }
    println!("{} shapes of ink", app.scene.ink.shapes.len());
}
