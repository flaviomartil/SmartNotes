//! Everything around the page: tools, header, menus, dialogs.
use crate::app::*;
use crate::draw::{rect, Face, Layer, Rect, EDGE};
use crate::icons::*;
use crate::model::{page_at, Body, Nib, Point, State, Template};
use crate::paper::{ribbon, rule, state_color};
use crate::shapes::Shape;
use crate::store::{self, View};
use crate::theme::*;
use crate::tools::Live;

const CELL: f32 = 52.0;
/// How much of the bar the pen colours take up.
const DOTS: f32 = 4.0 * 38.0;

struct Row {
    icon: Icon,
    label: String,
    hit: Hit,
    on: bool,
    color: Option<Rgba>,
}

fn row(icon: Icon, label: &str, hit: Hit) -> Row {
    Row { icon, label: label.into(), hit, on: false, color: None }
}

/// A wavy line showing how a nib writes.
fn sample(l: &mut Layer, nib: Nib, size: f32, r: Rect, c: Rgba) {
    let n = 28;
    let points: Vec<Point> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let press = (t * std::f32::consts::PI).sin();
            let across = (t * 9.0).cos().abs();
            let k = match nib {
                Nib::Fountain => 0.4 + 1.1 * press,
                Nib::Brush => 0.4 + 1.5 * across,
                _ => 1.0,
            };
            Point { x: r.x + t * r.w, y: r.y + r.h / 2.0 - (t * 9.0).sin() * r.h * 0.3, r: size * k }
        })
        .collect();
    ribbon(l, &points, nib, 0.0, c);
}

impl App {
    pub(crate) fn draw_chrome(&mut self, id: usize, chrome: f32) {
        let on = chrome > 0.5;
        if chrome > 0.001 {
            if self.panel {
                self.draw_pages(id, chrome);
            }
            self.draw_head(id, chrome);
            self.draw_stepper(id, chrome);
        }
        if !on && self.recording.is_some() {
            self.scene.ui.round(rect(self.w - 34.0, 20.0, 14.0, 14.0), 7.0, 0.0, BAD, BAD);
        }
        if !matches!(self.live, Some((_, Live::Loop(_)))) {
            self.draw_selection();
        }
    }

    /// Narrow windows put the tools on a row of their own.
    fn two_rows(&self) -> bool {
        self.w < 1000.0
    }

    /// How much of the top the bar covers.
    pub(crate) fn head(&self) -> f32 {
        if self.two_rows() && !self.reading { HEAD + 56.0 } else { HEAD }
    }

    /// Whether there's room for pen colours in the bar.
    fn colors(&self) -> bool {
        self.w >= 1180.0
    }

    /// Where the bar's `i`th tool goes. Undo and redo are the last two, after
    /// the colours if there are any.
    fn spot(&self, i: usize) -> Rect {
        let (cell, gap) = if self.colors() { (46.0, 24.0 + DOTS) } else { (((self.w - 28.0) / 9.0).min(CELL), 12.0) };
        let wide = 9.0 * cell + gap;
        let mut x = (self.w - wide) / 2.0;
        if !self.two_rows() {
            // Leave room for the questions.
            x = x.min(self.w - 348.0 - wide);
        }
        let x = x + i as f32 * cell + if i > 6 { gap } else { 0.0 };
        rect(x, if self.two_rows() { HEAD } else { 6.0 }, cell, CELL)
    }

    /// Draws the tools `y` from where they belong.
    fn draw_tools(&mut self, id: usize, y: f32, spots: &mut Vec<(Rect, Hit)>) {
        let kit = self.shelf.kit;
        let note = &self.notes[id];
        let (can_undo, can_redo) = (!note.done.is_empty(), !note.undone.is_empty());
        let tools = [
            (Tool::Pen, PEN, Some(kit.color)),
            (Tool::Marker, HIGHLIGHT, Some(kit.marker)),
            (Tool::Eraser, ERASE, None),
            (Tool::Lasso, LASSO, None),
            (Tool::Shape, SHAPES, None),
            (Tool::Words, WORDS, None),
            (Tool::Question, FRAME, None),
        ];
        for (i, (tool, glyph, color)) in tools.into_iter().enumerate() {
            let s = self.spot(i);
            let c = rect(s.x, s.y + y, s.w, s.h);
            let (cx, cy) = (c.x + c.w / 2.0, c.y + c.h / 2.0);
            let l = &mut self.scene.ui;
            if self.tool == tool {
                l.chosen(rect(cx - 21.0, cy - 21.0, 42.0, 42.0), 12.0);
            }
            icon(l, glyph, cx, cy - if color.is_some() { 3.0 } else { 0.0 }, 1.05, INK);
            if let Some(color) = color {
                l.round(rect(cx - 11.0, cy + 11.0, 22.0, 6.0), 3.0, 1.0, color, INK);
            }
            spots.push((c, Hit::Tool(tool)));
        }
        for (i, glyph, on, hit) in [(7, UNDO, can_undo, Hit::Undo), (8, REDO, can_redo, Hit::Redo)] {
            let c = self.spot(i);
            icon(&mut self.scene.ui, glyph, c.x + c.w / 2.0, c.y + y + c.h / 2.0, 1.05, if on { INK } else { IDLE });
            spots.push((c, hit));
        }
        if !self.colors() {
            return;
        }
        // A few colours to write with.
        let marker = self.tool == Tool::Marker;
        let now = if marker { kit.marker } else { kit.color };
        let all: &[Rgba] = if marker { &MARKERS } else { &PALETTE };
        let mut quick = if marker { [0, 1, 2, 3] } else { [0, 4, 6, 10] };
        if let Some(k) = all.iter().position(|&c| c == now).filter(|k| !quick.contains(k)) {
            quick[3] = k;
        }
        let x = self.spot(6).right() + 12.0;
        for (i, k) in quick.into_iter().enumerate() {
            let c = rect(x + i as f32 * 38.0, y + 8.0, 38.0, 48.0);
            self.swatch(c, all[k], all[k] == now);
            spots.push((c, if marker { Hit::Marker(k as u8) } else { Hit::Color(k as u8) }));
        }
    }

    fn draw_head(&mut self, id: usize, chrome: f32) {
        let high = self.head();
        let y = -(high + 2.0) * (1.0 - chrome);
        let w = self.w;
        let one_row = !self.two_rows() && !self.reading;
        let (tools, tools_end) = (self.spot(0).x, self.spot(8).right());
        let l = &mut self.scene.ui;
        l.fill(rect(0.0, y, w, high), BASE);
        l.fill(rect(0.0, y + high - EDGE, w, EDGE), INK);
        icon(l, BACK, 34.0, y + HEAD / 2.0, 1.05, INK);
        let mut spots = vec![(rect(8.0, 6.0, CELL, CELL), Hit::Home)];
        if !self.reading {
            self.draw_tools(id, y, &mut spots);
        }
        let note = &self.notes[id];
        let name = note.name.clone();
        let qs: Vec<_> = note.alive().map(|q| (q, note.state(q), note.questions[q].script.is_some())).collect();
        let (reading, panel, menu) = (self.reading, self.panel, self.menu);

        // From the right: more, read, pages, insert.
        let l = &mut self.scene.ui;
        let mut x = w - 6.0;
        let mut buttons = vec![(MORE, Hit::Menu(Menu::More), menu == Some(Menu::More)), (if reading { PEN } else { BOOK }, Hit::ReadMode, false)];
        if !reading {
            buttons.push((PAGES, Hit::Panel, panel));
            buttons.push((PLUS, Hit::Menu(Menu::Insert), menu == Some(Menu::Insert)));
        }
        for (glyph, hit, on) in buttons {
            x -= 50.0;
            let b = rect(x, y + 8.0, 48.0, 48.0);
            if on {
                l.chosen(b.grow(-3.0), 12.0);
            }
            icon(l, glyph, b.x + 24.0, b.y + 24.0, 1.05, INK);
            spots.push((b, hit));
        }

        // The questions, as far as there's room.
        let left = if one_row { tools_end } else { 220.0 };
        let room = ((x - 16.0 - left) / 42.0).max(0.0) as usize;
        let first = qs.len().saturating_sub(room);
        let t = &mut self.scene.text;
        let mut end = x;
        for (k, (q, state, read)) in qs.iter().enumerate().skip(first) {
            let b = rect(x - 8.0 - (qs.len() - k) as f32 * 42.0, y + 15.0, 34.0, 34.0);
            let here = self.focus == Some(*q);
            let c = if *read && *state != State::Unread { state_color(*state) } else { IDLE };
            l.round(b, 9.0, EDGE, if here { LIME } else { PAPER }, INK);
            l.round(rect(b.x + 6.0, b.bottom() - 9.0, 22.0, 4.0), 2.0, 0.0, c, c);
            l.text_mid(t, Face::SemiBold, 15.0, b.x + 17.0, b.y + 20.0, INK, &(k + 1).to_string());
            spots.push((b.grow(4.0), Hit::Question(*q)));
            end = end.min(b.x);
        }

        let room = if one_row { tools } else { end } - 64.0 - 20.0;
        let name = t.fit(Face::SemiBold, 19.0, &name, room);
        let end = l.text(t, Face::SemiBold, 19.0, 64.0, y + 39.0, INK, &name);
        spots.push((rect(58.0, y + 8.0, end - 52.0, 48.0), Hit::Rename(id)));
        if chrome > 0.5 {
            self.hit(rect(0.0, 0.0, w, high), Hit::Chrome);
            for (r, h) in spots {
                self.hit(r, h);
            }
        }
        if let Some((_, since)) = self.recording {
            let b = rect(w / 2.0 - 76.0, y + high + 12.0, 152.0, 48.0);
            let l = &mut self.scene.ui;
            l.raised(b, 14.0, PAPER);
            l.round(rect(b.x + 20.0, b.y + 18.0, 12.0, 12.0), 6.0, 0.0, BAD, BAD);
            l.text(&mut self.scene.text, Face::Regular, 18.0, b.x + 44.0, b.y + 30.0, INK, &store::length((self.now - since) as u32));
            icon(l, STOP, b.right() - 28.0, b.y + 24.0, 0.8, INK);
            self.hit(b, Hit::StopRecording);
        }
    }

    /// Steps through the questions while one fills the screen.
    fn draw_stepper(&mut self, id: usize, chrome: f32) {
        let Some(q) = self.focus else { return };
        let note = &self.notes[id];
        let all: Vec<usize> = note.alive().collect();
        let Some(k) = all.iter().position(|&o| o == q) else { return };
        let c = state_color(note.state(q));
        let b = rect((self.w - 296.0) / 2.0, self.h - 76.0 * chrome, 296.0, 56.0);
        let l = &mut self.scene.ui;
        l.raised(b, 16.0, PAPER);
        l.round(rect(b.x + 76.0, b.y + 22.0, 12.0, 12.0), 3.0, 0.0, c, c);
        l.text_mid(&mut self.scene.text, Face::SemiBold, 18.0, b.x + 126.0, b.y + 35.0, INK, &format!("{} of {}", k + 1, all.len()));
        let step = |d: usize| all.get(k.wrapping_add(d)).copied();
        let (prev, next) = (step(usize::MAX), step(1));
        l.fill(rect(b.x + 236.0, b.y + 16.0, 1.0, 24.0), LINE);
        self.hit(b, Hit::Chrome);
        for (x, glyph, to) in [(4.0, PREV, prev), (172.0, NEXT, next), (240.0, CLOSE, Some(q))] {
            let c = rect(b.x + x, b.y + 2.0, 52.0, 52.0);
            icon(&mut self.scene.ui, glyph, c.x + 26.0, c.y + 26.0, 0.85, if to.is_some() { INK } else { IDLE });
            if let Some(to) = to {
                self.hit(c, Hit::Question(to));
            }
        }
    }

    fn draw_pages(&mut self, id: usize, chrome: f32) {
        let x = self.w - PANEL * chrome;
        let top = self.head();
        let (w, h) = (168.0, 168.0 * 1500.0 / 1128.0);
        let step = h + 52.0;
        let here = page_at(self.camera.to_world(0.0, top + (self.h - top) * 0.4)[1]);
        let count = self.notes[id].pages.len();
        self.panel_tall = top + 24.0 + count as f32 * step + 80.0;
        let all = rect(x, top, PANEL, self.h - top);
        let l = &mut self.scene.ui;
        l.fill(all, BASE);
        l.fill(rect(x, top, EDGE, all.h), INK);
        self.hit(all, Hit::Chrome);
        for p in 0..count {
            let r = rect(x + 26.0, top + 24.0 + p as f32 * step - self.panel_y, w, h);
            if r.y > self.h || r.bottom() + 40.0 < top {
                continue;
            }
            let on = p == here;
            if on {
                self.scene.ui.block(r, 8.0);
            }
            self.mini(id, p, r, true);
            let l = &mut self.scene.ui;
            l.crop(r, 8.0, BASE, INK, on);
            let face = if on { Face::SemiBold } else { Face::Regular };
            l.text_mid(&mut self.scene.text, face, 15.0, r.x + w / 2.0, r.bottom() + 28.0, if on { INK } else { SOFT }, &(p + 1).to_string());
            icon(l, MORE, r.right() - 14.0, r.bottom() + 23.0, 0.75, SOFT);
            self.hit(r.grow(4.0), Hit::GoPage(p));
            self.hit(rect(r.right() - 40.0, r.bottom() + 2.0, 52.0, 40.0), Hit::Menu(Menu::Page(p)));
        }
        let b = rect(x + 26.0, top + 24.0 + count as f32 * step - self.panel_y, w, 48.0);
        let l = &mut self.scene.ui;
        l.round(b, 14.0, EDGE, PAPER, INK);
        l.text_mid(&mut self.scene.text, Face::SemiBold, 16.0, b.x + w / 2.0, b.y + 30.0, INK, "Add page");
        self.hit(b, Hit::AddPage);
    }

    fn draw_selection(&mut self) {
        let (Some(s), Some(n)) = (&self.selection, self.note()) else { return };
        let plain = s.ids.iter().all(|&i| matches!(n.items[i].body, Body::Picture(_)));
        let b = self.camera.to_screen(s.bounds.grow(10.0));
        let top = self.head();
        let l = &mut self.scene.ui;
        l.round(b, 4.0, 1.5, alpha(COBALT, 0.05), COBALT);
        l.round(rect(b.right() - 9.0, b.bottom() - 9.0, 18.0, 18.0), 9.0, 2.5, PAPER, COBALT);
        if self.live.is_some() || self.menu == Some(Menu::Recolor) {
            return;
        }
        let mut tools = vec![(CUT, Hit::Cut), (COPY, Hit::Copy), (TWIN, Hit::Twin), (TRASH, Hit::Delete)];
        if !plain {
            tools.insert(0, (DROP, Hit::Menu(Menu::Recolor)));
        }
        let w = tools.len() as f32 * CELL + 12.0;
        let mut y = b.y - CELL - 18.0;
        if y < top + 8.0 {
            y = (b.bottom() + 20.0).min(self.h - CELL - 16.0);
        }
        let bar = rect((b.x + b.w / 2.0 - w / 2.0).clamp(12.0, (self.w - w - 12.0).max(12.0)), y, w, CELL);
        l.raised(bar, 14.0, PAPER);
        for (i, (glyph, hit)) in tools.into_iter().enumerate() {
            let c = rect(bar.x + 6.0 + i as f32 * CELL, bar.y, CELL, CELL);
            icon(&mut self.scene.ui, glyph, c.x + CELL / 2.0, c.y + CELL / 2.0, 0.9, INK);
            self.hit(c, hit);
        }
    }

    // ---- menus ----

    /// The box a menu sits in, kept on screen.
    fn popup(&mut self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let y = y.clamp(8.0, (self.h - h - 16.0).max(8.0)).round() - 12.0 * (1.0 - self.pop.now(self.now));
        let r = rect(x.clamp(8.0, (self.w - w - 12.0).max(8.0)).round(), y, w, h);
        let l = &mut self.scene.ui;
        l.raised(r, 16.0, PAPER);
        self.hit(r.grow(8.0), Hit::Chrome);
        r
    }

    fn rows(&mut self, rows: Vec<Row>, x: f32, y: f32) {
        const H: f32 = 50.0;
        let wide = rows.iter().map(|r| self.scene.text.width(Face::Regular, 17.0, &r.label)).fold(120.0, f32::max);
        let b = self.popup(x, y, wide + 116.0, rows.len() as f32 * H + 16.0);
        for (i, r) in rows.into_iter().enumerate() {
            let c = rect(b.x + 6.0, b.y + 8.0 + i as f32 * H, b.w - 12.0, H);
            let l = &mut self.scene.ui;
            if r.on {
                l.round(rect(c.x + 2.0, c.y + 2.0, c.w - 4.0, H - 4.0), 10.0, 0.0, LIME, LIME);
            }
            icon(l, r.icon, c.x + 28.0, c.y + H / 2.0, 0.9, r.color.unwrap_or(INK));
            l.text(&mut self.scene.text, Face::Regular, 17.0, c.x + 56.0, c.y + 31.0, INK, &r.label);
            if r.on {
                icon(l, CHECK, c.right() - 24.0, c.y + H / 2.0, 0.75, INK);
            }
            self.hit(c, r.hit);
        }
    }

    /// A track with one choice picked.
    fn choices(&mut self, r: Rect, names: &[(&str, Hit, bool)]) {
        let w = r.w / names.len() as f32;
        self.scene.ui.round(r, 12.0, EDGE, PAPER, INK);
        for (i, (name, hit, on)) in names.iter().enumerate() {
            let c = rect(r.x + i as f32 * w, r.y, w, r.h);
            let l = &mut self.scene.ui;
            if *on {
                l.chosen(c, 12.0);
            }
            let (face, ink) = if *on { (Face::SemiBold, INK) } else { (Face::Regular, SOFT) };
            l.text_mid(&mut self.scene.text, face, 15.0, c.x + w / 2.0, c.y + r.h / 2.0 + 5.0, ink, name);
            self.hit(c, *hit);
        }
    }

    /// Dots of growing size.
    fn dots(&mut self, r: Rect, sizes: &[f32], on: usize, color: Rgba, hit: impl Fn(u8) -> Hit) {
        let w = r.w / sizes.len() as f32;
        for (i, s) in sizes.iter().enumerate() {
            let c = rect(r.x + i as f32 * w, r.y, w, r.h);
            let (cx, cy) = (c.x + w / 2.0, c.y + r.h / 2.0);
            let l = &mut self.scene.ui;
            if i == on {
                // Some of these colours would vanish on lime.
                l.round(rect(cx - 22.0, cy - 22.0, 44.0, 44.0), 12.0, EDGE, BASE, INK);
            }
            l.round(rect(cx - s, cy - s, 2.0 * s, 2.0 * s), *s, 1.0, color, if color == PAPER { IDLE } else { color });
            self.hit(c, hit(i as u8));
        }
    }

    /// One round swatch, ringed if it's the one in use.
    fn swatch(&mut self, r: Rect, c: Rgba, on: bool) {
        let (cx, cy) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        let round = |k: f32| rect(cx - k, cy - k, 2.0 * k, 2.0 * k);
        let l = &mut self.scene.ui;
        if on {
            l.round(round(17.5), 17.5, 2.0, PAPER, INK);
        }
        let k = if on { 12.5 } else { 14.0 };
        l.round(round(k), k, 1.0, c, mix(c, INK, 0.3));
    }

    fn palette(&mut self, x: f32, y: f32, on: Rgba) {
        for (i, c) in PALETTE.into_iter().enumerate() {
            let r = rect(x + (i % 6) as f32 * 46.0, y + (i / 6) as f32 * 46.0, 46.0, 46.0);
            self.swatch(r, c, c == on);
            self.hit(r, Hit::Color(i as u8));
        }
    }

    fn divider(&mut self, b: Rect, y: f32) {
        self.scene.ui.fill(rect(b.x + 20.0, y, b.w - 40.0, 1.0), LINE);
    }

    pub(crate) fn draw_menu(&mut self) {
        let Some(menu) = self.menu else { return };
        if self.screen == Screen::Library {
            // A tap anywhere else only closes the menu.
            self.hit(rect(0.0, 0.0, self.w, self.h), Hit::Dismiss);
        }
        let kit = self.shelf.kit;
        let under = self.head() + 8.0;
        let below = |i: usize| (self.spot(i).x - 128.0, under);
        let [mx, my] = self.menu_at;
        let wide = 276.0 + 32.0;
        match menu {
            Menu::Pen => {
                let (x, y) = below(0);
                let b = self.popup(x, y, wide, 378.0);
                let nibs = [(Nib::Ball, "Ball"), (Nib::Fountain, "Fountain"), (Nib::Brush, "Brush"), (Nib::Pencil, "Pencil")];
                let w = (b.w - 16.0) / 4.0;
                for (i, (nib, name)) in nibs.into_iter().enumerate() {
                    let c = rect(b.x + 8.0 + i as f32 * w, b.y + 4.0, w, 92.0);
                    let l = &mut self.scene.ui;
                    if kit.nib == nib {
                        l.chosen(rect(c.x + 4.0, c.y + 4.0, w - 8.0, 82.0), 12.0);
                    }
                    sample(l, nib, 1.9, rect(c.x + 14.0, c.y + 10.0, w - 28.0, 50.0), INK);
                    l.text_mid(&mut self.scene.text, Face::Regular, 14.0, c.x + w / 2.0, c.y + 76.0, INK, name);
                    self.hit(c, Hit::Nib(nib));
                }
                self.divider(b, b.y + 94.0);
                self.dots(rect(b.x + 16.0, b.y + 100.0, b.w - 32.0, 64.0), &SIZES.map(|s| s * 2.4 + 0.6), kit.sizes[kit.nib as usize % 4] as usize, kit.color, Hit::Size);
                self.divider(b, b.y + 168.0);
                self.palette(b.x + 16.0, b.y + 180.0, kit.color);
                self.divider(b, b.y + 326.0);
                let l = &mut self.scene.ui;
                sample(l, kit.nib, SIZES[kit.sizes[kit.nib as usize % 4] as usize] * 1.4, rect(b.x + 24.0, b.y + 330.0, b.w - 48.0, 42.0), kit.color);
            }
            Menu::Marker => {
                let (x, y) = below(1);
                let b = self.popup(x, y, wide, 198.0);
                for (i, c) in MARKERS.into_iter().enumerate() {
                    let r = rect(b.x + 16.0 + i as f32 * 46.0, b.y + 12.0, 46.0, 46.0);
                    self.swatch(r, c, kit.marker == c);
                    self.hit(r, Hit::Marker(i as u8));
                }
                self.divider(b, b.y + 68.0);
                self.dots(rect(b.x + 16.0, b.y + 70.0, b.w - 32.0, 68.0), &[6.0, 10.0, 15.0], kit.marker_size as usize, kit.marker, Hit::MarkerSize);
                self.divider(b, b.y + 140.0);
                self.choices(rect(b.x + 16.0, b.y + 150.0, b.w - 32.0, 38.0), &[("Freehand", Hit::Straight(false), !kit.straight), ("Straight", Hit::Straight(true), kit.straight)]);
            }
            Menu::Eraser => {
                let (x, y) = below(2);
                let b = self.popup(x, y, wide, 196.0);
                self.choices(rect(b.x + 16.0, b.y + 16.0, b.w - 32.0, 44.0), &[("Whole stroke", Hit::Rub(false), !kit.rub), ("Part of it", Hit::Rub(true), kit.rub)]);
                self.dots(rect(b.x + 16.0, b.y + 68.0, b.w - 32.0, 72.0), &[5.0, 10.0, 17.0], kit.rub_size as usize, IDLE, Hit::RubSize);
                self.divider(b, b.y + 144.0);
                let l = &mut self.scene.ui;
                icon(l, TRASH, b.x + 30.0, b.y + 170.0, 0.9, INK);
                l.text(&mut self.scene.text, Face::Regular, 18.0, b.x + 56.0, b.y + 176.0, INK, "Clear this page");
                self.hit(rect(b.x, b.y + 145.0, b.w, 50.0), Hit::ClearPage);
            }
            Menu::Lasso => {
                let (x, y) = below(3);
                let b = self.popup(x, y, wide, 76.0);
                self.choices(rect(b.x + 16.0, b.y + 16.0, b.w - 32.0, 44.0), &[("Freehand", Hit::LassoBox(false), !kit.lasso_box), ("Box", Hit::LassoBox(true), kit.lasso_box)]);
            }
            Menu::Shape => {
                let (x, y) = below(4);
                let b = self.popup(x, y, wide, 182.0);
                let all = [(Shape::Any, SCRIBBLE, "Any"), (Shape::Line, LINE_, "Line"), (Shape::Arrow, ARROW, "Arrow"), (Shape::Box, BOX, "Box"), (Shape::Ellipse, ROUND, "Circle"), (Shape::Triangle, TRIANGLE, "Triangle")];
                let w = (b.w - 16.0) / 3.0;
                for (i, (s, glyph, name)) in all.into_iter().enumerate() {
                    let c = rect(b.x + 8.0 + (i % 3) as f32 * w, b.y + 2.0 + (i / 3) as f32 * 89.0, w, 89.0);
                    let l = &mut self.scene.ui;
                    if kit.shape == s {
                        l.chosen(c.grow(-5.0), 12.0);
                    }
                    icon(l, glyph, c.x + w / 2.0, c.y + 35.0, 1.3, INK);
                    l.text_mid(&mut self.scene.text, Face::Regular, 15.0, c.x + w / 2.0, c.y + 73.0, INK, name);
                    self.hit(c, Hit::Shape(s));
                }
            }
            Menu::Words => {
                let (x, y) = below(5);
                let b = self.popup(x, y, wide, 278.0);
                let w = (b.w - 32.0) / 5.0;
                for (i, s) in [18.0, 22.0, 28.0, 36.0].into_iter().enumerate() {
                    let c = rect(b.x + 16.0 + i as f32 * w, b.y + 14.0, w, 56.0);
                    let l = &mut self.scene.ui;
                    if kit.words as usize == i {
                        l.chosen(c.grow(-3.0), 12.0);
                    }
                    l.text_mid(&mut self.scene.text, Face::Regular, s, c.x + w / 2.0, c.y + 28.0 + s * 0.35, INK, "A");
                    self.hit(c, Hit::Words(i as u8));
                }
                let c = rect(b.x + 16.0 + 4.0 * w, b.y + 14.0, w, 56.0);
                let l = &mut self.scene.ui;
                if kit.bold {
                    l.chosen(c.grow(-3.0), 12.0);
                }
                l.text_mid(&mut self.scene.text, Face::SemiBold, 24.0, c.x + w / 2.0, c.y + 36.0, INK, "B");
                self.hit(c, Hit::Bold);
                self.divider(b, b.y + 82.0);
                self.palette(b.x + 16.0, b.y + 92.0, kit.color);
                self.scene.ui.text_mid(&mut self.scene.text, Face::Regular, 15.0, b.x + b.w / 2.0, b.y + 258.0, SOFT, "Tap the page to type");
            }
            Menu::Recolor => {
                let b = self.popup(mx - wide / 2.0, my + 20.0, wide, 162.0);
                self.palette(b.x + 16.0, b.y + 12.0, [0; 4]);
            }
            Menu::Style => {
                let b = self.popup(self.w, under, wide, 214.0);
                let Screen::Note(i) = self.screen else { return };
                let (template, tint) = (self.notes[i].template, self.notes[i].tint);
                let w = (b.w - 32.0) / 4.0;
                let names = [(Template::Blank, "Blank"), (Template::Dots, "Dots"), (Template::Lines, "Lines"), (Template::Grid, "Grid")];
                for (k, (t, name)) in names.into_iter().enumerate() {
                    let c = rect(b.x + 16.0 + k as f32 * w, b.y + 14.0, w, 108.0);
                    let l = &mut self.scene.ui;
                    if t == template {
                        l.chosen(c, 12.0);
                    }
                    let r = rect(c.x + 8.0, c.y + 8.0, w - 16.0, 70.0);
                    let paper = TINTS[tint as usize % TINTS.len()];
                    l.fill(r, paper);
                    rule(l, r.grow(-3.0), t, 0.4, paper);
                    l.crop(r, 8.0, if t == template { LIME } else { PAPER }, INK, false);
                    l.text_mid(&mut self.scene.text, if t == template { Face::SemiBold } else { Face::Regular }, 15.0, c.x + w / 2.0, c.y + 100.0, INK, name);
                    self.hit(c, Hit::Template(t));
                }
                self.divider(b, b.y + 134.0);
                let w = (b.w - 32.0) / TINTS.len() as f32;
                for (k, c) in TINTS.into_iter().enumerate() {
                    let r = rect(b.x + 16.0 + k as f32 * w, b.y + 146.0, w, 56.0);
                    self.swatch(r, c, k == tint as usize);
                    self.hit(r, Hit::Tint(k as u8));
                }
            }
            Menu::Insert => {
                let mut v = Vec::new();
                if self.can.pictures {
                    v.push(row(PICTURE, "Picture", Hit::Picture));
                }
                if self.can.pdfs {
                    v.push(row(NOTE, "PDF", Hit::Pdf));
                }
                v.push(row(WORDS, "Text box", Hit::Tool(Tool::Words)));
                if self.can.audio && self.recording.is_none() {
                    v.push(row(MIC, "Record sound", Hit::Record));
                }
                v.push(row(PAGES, "Page", Hit::AddPage));
                self.rows(v, self.w, under);
            }
            Menu::More => {
                let Screen::Note(i) = self.screen else { return };
                let n = &self.notes[i];
                let mut v = vec![
                    row(PAPER_, "Paper", Hit::Menu(Menu::Style)),
                    row(RENAME, "Rename", Hit::Rename(i)),
                    row(STAR, if n.starred { "Remove favorite" } else { "Favorite" }, Hit::Star(i)),
                    row(FOLDER, "Move to folder", Hit::MoveNote(i)),
                ];
                if self.can.export {
                    v.push(row(EXPORT, "Save as PDF", Hit::Export));
                }
                v.push(Row { on: kit.finger, ..row(HAND, "Draw with finger", Hit::Finger) });
                if !n.clips.is_empty() {
                    v.insert(0, row(MIC, &format!("Recordings ({})", n.clips.len()), Hit::Menu(Menu::Clips)));
                }
                if n.demo && n.questions.len() == 3 {
                    v.push(row(PLAY, "Play demo", Hit::Replay));
                }
                v.push(row(TRASH, "Move to Trash", Hit::Trash(i)));
                self.rows(v, self.w, under);
            }
            Menu::Clips => {
                let Screen::Note(i) = self.screen else { return };
                let clips = self.notes[i].clips.clone();
                let b = self.popup(self.w, under, 300.0, clips.len() as f32 * 52.0 + 16.0);
                for (k, c) in clips.iter().enumerate() {
                    let r = rect(b.x + 6.0, b.y + 8.0 + k as f32 * 52.0, b.w - 12.0, 52.0);
                    let on = self.playing == Some(k);
                    let l = &mut self.scene.ui;
                    if on {
                        l.chosen(r.grow(-2.0), 12.0);
                    }
                    icon(l, if on { STOP } else { PLAY }, r.x + 28.0, r.y + 26.0, 0.85, INK);
                    let t = &mut self.scene.text;
                    l.text(t, Face::Regular, 18.0, r.x + 54.0, r.y + 32.0, INK, &format!("Recording {}", k + 1));
                    l.text(t, Face::Regular, 16.0, r.x + 172.0, r.y + 32.0, SOFT, &store::length(c.seconds));
                    icon(l, TRASH, r.right() - 28.0, r.y + 26.0, 0.85, INK);
                    self.hit(r, Hit::Clip(k));
                    self.hit(rect(r.right() - 56.0, r.y, 56.0, 52.0), Hit::DropClip(k));
                }
            }
            Menu::Paste => {
                let mut v = vec![row(LASSO, "Select all", Hit::SelectAll)];
                if !self.clipboard.is_empty() {
                    v.insert(0, row(PASTE, "Paste", Hit::Paste));
                }
                self.rows(v, mx + 8.0, my + 8.0);
            }
            Menu::Note(i) => {
                let n = &self.notes[i];
                let v = if n.trashed.is_some() {
                    vec![row(UNDO, "Restore", Hit::Restore(i)), row(TRASH, "Delete forever", Hit::Destroy(i))]
                } else {
                    vec![
                        row(RENAME, "Rename", Hit::Rename(i)),
                        row(STAR, if n.starred { "Remove favorite" } else { "Favorite" }, Hit::Star(i)),
                        row(FOLDER, "Move to folder", Hit::MoveNote(i)),
                        row(COPY, "Duplicate", Hit::CopyNote(i)),
                        row(CHECK, "Select", Hit::Select(i)),
                        row(TRASH, "Delete", Hit::Trash(i)),
                    ]
                };
                self.rows(v, mx - 20.0, my + 14.0);
            }
            Menu::Move => {
                let here = match (self.screen, self.picked.as_deref()) {
                    (Screen::Note(i), _) | (_, Some(&[i])) => Some(self.notes[i].folder),
                    _ => None,
                };
                let mut v = vec![Row { on: here == Some(None), ..row(NOTE, "No folder", Hit::MoveTo(None)) }];
                for f in &self.shelf.folders {
                    v.push(Row { color: Some(mix(f.color, INK, 0.12)), on: here == Some(Some(f.id)), ..row(FOLDER, &f.name, Hit::MoveTo(Some(f.id))) });
                }
                self.rows(v, mx - 60.0, my);
            }
            Menu::Folder(i) => self.rows(vec![row(RENAME, "Rename", Hit::RenameFolder(i)), row(TRASH, "Remove folder", Hit::DropFolder(i))], mx, my + 8.0),
            Menu::Sort => {
                let (name, view) = (self.shelf.by_name, self.shelf.view);
                let mut v = vec![
                    Row { on: !name, ..row(SORT, "Newest first", Hit::SortBy(false)) },
                    Row { on: name, ..row(WORDS, "By name", Hit::SortBy(true)) },
                    Row { on: view == View::Grid, ..row(GRID, "Grid", Hit::Look(View::Grid)) },
                    Row { on: view == View::List, ..row(LIST, "List", Hit::Look(View::List)) },
                    Row { on: view == View::Blocks, ..row(CUBE, "Blocks", Hit::Look(View::Blocks)) },
                ];
                if self.switches() {
                    v.truncate(2);
                }
                self.rows(v, self.w, HEAD);
            }
            Menu::Bin => self.rows(vec![row(TRASH, "Empty Trash", Hit::EmptyTrash)], self.w, HEAD),
            Menu::Page(p) => {
                let Screen::Note(i) = self.screen else { return };
                let count = self.notes[i].pages.len();
                let mut v = vec![row(PLUS, "Add page before", Hit::PageBefore(p)), row(COPY, "Duplicate", Hit::PageCopy(p))];
                if p > 0 {
                    v.push(row(UP, "Move up", Hit::PageUp(p)));
                }
                if p + 1 < count {
                    v.push(row(DOWN, "Move down", Hit::PageDown(p)));
                }
                v.push(row(TRASH, "Delete page", Hit::PageGone(p)));
                self.rows(v, mx - 220.0, my);
            }
        }
    }

    pub(crate) fn draw_dialog(&mut self) {
        let Some(t) = &self.typing else { return };
        let title = match t.field {
            Field::NoteName(_) => "Rename note",
            Field::FolderName(_) => "Rename folder",
            Field::NewFolder => "New folder",
            Field::Search | Field::Words(..) => return,
        };
        let text = t.text.clone();
        self.scene.ui.fill(rect(0.0, 0.0, self.w, self.h), alpha(INK, 0.35));
        self.hit(rect(0.0, 0.0, self.w, self.h), Hit::Dismiss);
        let w = 420f32.min(self.w - 40.0);
        let b = self.popup((self.w - w) / 2.0, self.h * 0.14, w, 190.0);
        let t = &mut self.scene.text;
        let l = &mut self.scene.ui;
        l.text(t, Face::SemiBold, 19.0, b.x + 28.0, b.y + 44.0, INK, title);
        let field = rect(b.x + 28.0, b.y + 64.0, b.w - 56.0, 48.0);
        l.fill(rect(field.x, field.bottom() - 2.0, field.w, 2.0), COBALT);
        // The end being typed stays in view.
        let mut shown = text.as_str();
        while t.width(Face::Regular, 19.0, shown) > field.w - 12.0 {
            let mut c = shown.chars();
            c.next();
            shown = c.as_str();
        }
        let end = l.text(t, Face::Regular, 19.0, field.x + 2.0, field.y + 30.0, INK, shown);
        l.fill(rect(end + 1.0, field.y + 12.0, 2.0, 24.0), COBALT);
        let (y, half) = (b.bottom() - 66.0, b.w / 2.0);
        for (x, name, hit) in [(b.x, "Cancel", Hit::Dismiss), (b.x + half, "Save", Hit::Save)] {
            let c = rect(x + 12.0, y + 6.0, half - 24.0, 46.0);
            if hit == Hit::Save {
                self.scene.ui.chosen(c, 12.0);
            }
            self.scene.ui.text_mid(&mut self.scene.text, Face::SemiBold, 17.0, c.x + c.w / 2.0, c.y + 29.0, INK, name);
            self.hit(c, hit);
        }
    }

    pub(crate) fn draw_toast(&mut self) {
        let Some((s, _)) = &self.toast else { return };
        let t = &mut self.scene.text;
        let w = t.width(Face::Regular, 16.0, s) + 48.0;
        // Above anything else floating down there.
        let up = if self.focus.is_some() || self.picked.is_some() { 72.0 } else { 0.0 };
        let r = rect((self.w - w) / 2.0, self.h - 92.0 - up, w, 48.0);
        self.scene.ui.round(r, 14.0, 0.0, INK, INK);
        self.scene.ui.text_mid(t, Face::Regular, 16.0, self.w / 2.0, r.y + 30.0, PAPER, s);
    }
}
