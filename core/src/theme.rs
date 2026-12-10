pub type Rgba = [u8; 4];

pub const fn rgb(h: u32) -> Rgba {
    [(h >> 16) as u8, (h >> 8) as u8, h as u8, 255]
}

pub const PAPER: Rgba = rgb(0xffffff);
/// Behind everything that isn't paper.
pub const BASE: Rgba = rgb(0xf4f5f7);
pub const DESK: Rgba = rgb(0xe8eaed);
pub const INK: Rgba = rgb(0x0a0e0c);
pub const LINE: Rgba = rgb(0xe2e5e9);
pub const SOFT: Rgba = rgb(0x6a7179);
pub const LIME: Rgba = rgb(0xc6f135);
pub const COBALT: Rgba = rgb(0x2f6fff);
/// Behind whatever is chosen.
pub const TINT: Rgba = rgb(0xdfe8fd);
pub const VIOLET: Rgba = rgb(0xa45bff);
pub const MINT: Rgba = rgb(0x17d69e);
pub const AMBER: Rgba = rgb(0xffc81f);
pub const PINK: Rgba = rgb(0xff5fa2);
pub const OK: Rgba = rgb(0x0b8f63);
pub const BAD: Rgba = rgb(0xc2261c);
pub const PLUM: Rgba = rgb(0x8b3fa8);
pub const IDLE: Rgba = rgb(0xadb4bb);
pub const NIGHT: Rgba = rgb(0x15191b);

/// Pen colours, six to a row.
pub const PALETTE: [Rgba; 18] = [
    INK, rgb(0x6b756f), rgb(0xb9c2bc), rgb(0x1b2a6b), COBALT, rgb(0x3fb2ff),
    rgb(0xe5342b), rgb(0xff8a1f), AMBER, rgb(0x7cc21a), rgb(0x0f9d6b), rgb(0x12a9b5),
    PLUM, VIOLET, PINK, rgb(0x7a4a2b), rgb(0xc79a6b), rgb(0xffffff),
];
pub const MARKERS: [Rgba; 6] = [rgb(0xfff08a), rgb(0xd9f58f), rgb(0xaef0d8), rgb(0xb9deff), rgb(0xffc9e0), rgb(0xffdcae)];
pub const BLOCKS: [Rgba; 6] = [LIME, MINT, AMBER, COBALT, VIOLET, PINK];
/// Paper colours. The last one is dark.
pub const TINTS: [Rgba; 5] = [PAPER, rgb(0xfffaec), rgb(0xf0faf4), rgb(0xf0f5ff), NIGHT];

pub fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let m = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8;
    [m(0), m(1), m(2), m(3)]
}

pub fn alpha(c: Rgba, a: f32) -> Rgba {
    [c[0], c[1], c[2], (c[3] as f32 * a) as u8]
}

pub fn dark(c: Rgba) -> bool {
    (c[0] as u32 * 3 + c[1] as u32 * 6 + c[2] as u32) < 1000
}

/// Ink as seen on this paper: black ink turns white on dark paper.
pub fn seen(c: Rgba, paper: Rgba) -> Rgba {
    if dark(paper) && dark(c) { rgb(0xf3f6f4) } else { c }
}
