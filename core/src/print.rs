//! Printed pages made without a GPU: the sample worksheet, and pages for tests.
use crate::draw::Rect;
use crate::model::PAGE_W;
use crate::store::Bitmap;
use std::sync::OnceLock;

/// Pixels in a page picture. A PDF page comes in this size too.
pub const PAGE_PX: (u32, u32) = (1504, 2000);
const K: f32 = PAGE_PX.0 as f32 / PAGE_W;

/// A line of print, in page units. `y` is where the letters sit.
pub struct Print<'a> {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub bold: bool,
    pub text: &'a str,
}

pub fn print(x: f32, y: f32, size: f32, text: &str) -> Print<'_> {
    Print { x, y, size, bold: false, text }
}

pub fn bold(x: f32, y: f32, size: f32, text: &str) -> Print<'_> {
    Print { x, y, size, bold: true, text }
}

fn fonts() -> &'static [fontdue::Font; 2] {
    static FONTS: OnceLock<[fontdue::Font; 2]> = OnceLock::new();
    FONTS.get_or_init(|| {
        let load = |b: &[u8]| fontdue::Font::from_bytes(b, fontdue::FontSettings::default()).expect("bundled font");
        [load(include_bytes!("../../assets/fonts/Geist-Regular.ttf")), load(include_bytes!("../../assets/fonts/Geist-SemiBold.ttf"))]
    })
}

/// A white page with print on it, and solid boxes such as lines to write on.
pub fn page(lines: &[Print], boxes: &[Rect]) -> Bitmap {
    let (w, h) = PAGE_PX;
    let mut grey = vec![255u8; (w * h) as usize];
    let mut dark = |x: i32, y: i32, a: f32| {
        if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
            let p = &mut grey[(y as u32 * w + x as u32) as usize];
            *p = (*p as f32 * (1.0 - a)).round() as u8;
        }
    };
    for b in boxes {
        for y in (b.y * K).round() as i32..((b.y + b.h) * K).round() as i32 {
            for x in (b.x * K).round() as i32..((b.x + b.w) * K).round() as i32 {
                dark(x, y, 0.85);
            }
        }
    }
    for l in lines {
        let font = &fonts()[l.bold as usize];
        let px = l.size * K;
        let (mut x, base) = (l.x * K, l.y * K);
        let mut last = None;
        for c in l.text.chars() {
            if let Some(k) = last.and_then(|a| font.horizontal_kern(a, c, px)) {
                x += k;
            }
            let (m, cover) = font.rasterize(c, px);
            let (left, top) = (x.round() as i32 + m.xmin, base.round() as i32 - m.ymin - m.height as i32);
            for (i, a) in cover.iter().enumerate().filter(|(_, a)| **a > 0) {
                dark(left + (i % m.width) as i32, top + (i / m.width) as i32, *a as f32 / 255.0 * 0.9);
            }
            x += m.advance_width;
            last = Some(c);
        }
    }
    Bitmap { w, h, rgba: grey.iter().flat_map(|&g| [g, g, g, 255]).collect() }
}
