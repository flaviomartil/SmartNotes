pub type Rgba = [u8; 4];

pub const fn rgb(h: u32) -> Rgba {
    [(h >> 16) as u8, (h >> 8) as u8, h as u8, 255]
}

pub const PAPER: Rgba = rgb(0xffffff);
pub const INK: Rgba = rgb(0x0a0e0c);
pub const LINE: Rgba = rgb(0xd9e0db);
pub const DOT: Rgba = rgb(0xd3dad5);
pub const SOFT: Rgba = rgb(0x5f6c64);
pub const LIME: Rgba = rgb(0xc6f135);
pub const COBALT: Rgba = rgb(0x2f6fff);
pub const VIOLET: Rgba = rgb(0xa45bff);
pub const MINT: Rgba = rgb(0x17d69e);
pub const AMBER: Rgba = rgb(0xffc81f);
pub const OK: Rgba = rgb(0x0b8f63);
pub const BAD: Rgba = rgb(0xc2261c);
pub const PLUM: Rgba = rgb(0x8b3fa8);
pub const IDLE: Rgba = rgb(0xaab4ad);
pub const MARKER: Rgba = rgb(0xfff08a);

/// Ink colours. Green and red are left out: those belong to checking.
pub const INKS: [Rgba; 3] = [INK, COBALT, VIOLET];
pub const NIBS: [f32; 3] = [1.0, 1.5, 2.3];
pub const BLOCKS: [Rgba; 5] = [LIME, MINT, AMBER, COBALT, VIOLET];

pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let m = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8;
    [m(0), m(1), m(2), m(3)]
}

pub fn alpha(c: Rgba, a: f32) -> Rgba {
    [c[0], c[1], c[2], (c[3] as f32 * a) as u8]
}
