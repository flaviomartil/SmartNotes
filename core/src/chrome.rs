//! Everything around the page: tools, header, menus, dialogs.
use crate::app::*;
use crate::draw::{rect, Face, Layer, Rect};
use crate::icons::*;
use crate::model::{page_at, Body, Nib, Point, State, Template};
use crate::paper::{ribbon, rule, state_color};
use crate::shapes::Shape;
use crate::store;
use crate::theme::*;
use crate::tools::Live;

const CELL: f32 = 52.0;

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
            if !self.reading {
                self.draw_rail(id, chrome);
            }
            if self.panel {
                self.draw_pages(id, chrome);
            }
            self.draw_head(id, chrome);
        }
        if !on && self.recording.is_some() {
            self.scene.ui.round(rect(self.w - 34.0, 20.0, 14.0, 14.0), 7.0, 0.0, BAD, BAD);
        }
        if !matches!(self.live, Some((_, Live::Loop(_)))) {
            self.draw_selection();
        }
    }

    fn cell(&self) -> f32 {
        ((self.h - HEAD) / 9.0).min(68.0)
    }

    fn draw_rail(&mut self, id: usize, chrome: f32) {
        let x = -(RAIL + 2.0) * (1.0 - chrome);
        let h = self.h;
        let cell = self.cell();
        let note = &self.notes[id];
        let (can_undo, can_redo) = (!note.done.is_empty(), !note.undone.is_empty());
        let kit = self.shelf.kit;
        let l = &mut self.scene.ui;
        l.fill(rect(x, 0.0, RAIL, h), PAPER);
        let mut spots = Vec::new();
        let tools = [Tool::Pen, Tool::Marker, Tool::Eraser, Tool::Lasso, Tool::Shape, Tool::Words, Tool::Question];
        for (i, t) in tools.into_iter().enumerate() {
            let c = rect(x, HEAD + i as f32 * cell, RAIL, cell);
            let active = self.tool == t;
            if active {
                l.fill(c, LIME);
            }
            l.fill(rect(x, c.bottom() - 1.0, RAIL, 1.0), if active { INK } else { LINE });
            let (glyph, color) = match t {
                Tool::Pen => (PEN, Some(kit.color)),
                Tool::Marker => (HIGHLIGHT, Some(kit.marker)),
                Tool::Eraser => (ERASE, None),
                Tool::Lasso => (LASSO, None),
                Tool::Shape => (SHAPES, None),
                Tool::Words => (WORDS, None),
                Tool::Question => (FRAME, None),
            };
            icon(l, glyph, x + RAIL / 2.0, c.y + cell / 2.0 - if color.is_some() { 3.0 } else { 0.0 }, 1.1, INK);
            if let Some(color) = color {
                l.frame(rect(x + 22.0, c.bottom() - 13.0, 28.0, 7.0), 1.0, color, INK);
            }
            spots.push((rect(0.0, c.y, RAIL, cell), Hit::Tool(t)));
        }
        for (i, (glyph, on, hit)) in [(UNDO, can_undo, Hit::Undo), (REDO, can_redo, Hit::Redo)].into_iter().enumerate() {
            let c = rect(x, h - (2 - i) as f32 * cell, RAIL, cell);
            l.fill(rect(x, c.y, RAIL, 1.0), LINE);
            icon(l, glyph, x + RAIL / 2.0, c.y + cell / 2.0, 1.1, if on { INK } else { IDLE });
            spots.push((rect(0.0, c.y, RAIL, cell), hit));
        }
        l.fill(rect(x + RAIL - 2.0, 0.0, 2.0, h), INK);
        if chrome > 0.5 {
            self.hit(rect(0.0, 0.0, RAIL, h), Hit::Chrome);
            for (r, t) in spots {
                self.hit(r, t);
            }
        }
    }

    fn draw_head(&mut self, id: usize, chrome: f32) {
        let y = -(HEAD + 2.0) * (1.0 - chrome);
        let w = self.w;
        let note = &self.notes[id];
        let (name, demo, clips) = (note.name.clone(), note.demo && note.questions.len() == 3, note.clips.len());
        let qs: Vec<_> = note.alive().map(|q| (q, note.state(q), note.questions[q].script.is_some())).collect();
        // The square for whatever you are working on gets the heavy border.
        let current = self.focus.or_else(|| note.items.iter().rev().find(|s| s.alive && s.question.is_some()).and_then(|s| s.question));
        let (reading, panel, menu) = (self.reading, self.panel, self.menu);
        let recording = self.recording.map(|(_, s)| store::length((self.now - s) as u32));
        let l = &mut self.scene.ui;
        let t = &mut self.scene.text;
        l.fill(rect(0.0, y, w, HEAD), PAPER);
        l.fill(rect(0.0, y + HEAD - 2.0, w, 2.0), INK);
        l.fill(rect(0.0, y, RAIL, HEAD), INK);
        l.text_mid(t, Face::SemiBold, 30.0, RAIL / 2.0, y + 43.0, LIME, "S");
        let mut spots = vec![(rect(0.0, 0.0, RAIL, HEAD), Hit::Home)];

        // From the right: more, read, pages, insert.
        let mut x = w;
        let mut buttons = vec![(MORE, Hit::Menu(Menu::More), menu == Some(Menu::More)), (if reading { PEN } else { BOOK }, Hit::ReadMode, reading)];
        if !reading {
            buttons.push((PAGES, Hit::Panel, panel));
            buttons.push((PLUS, Hit::Menu(Menu::Insert), menu == Some(Menu::Insert)));
        }
        for (glyph, hit, on) in buttons {
            x -= CELL + 4.0;
            let b = rect(x, y, CELL + 4.0, HEAD - 2.0);
            if on {
                l.fill(b, LIME);
            }
            icon(l, glyph, b.x + b.w / 2.0, b.y + b.h / 2.0, 1.1, INK);
            spots.push((b, hit));
        }
        l.fill(rect(x, y, 1.0, HEAD - 2.0), LINE);
        if let Some(time) = recording {
            x -= 118.0;
            let b = rect(x, y + 12.0, 106.0, 40.0);
            l.frame(b, 2.0, PAPER, BAD);
            l.fill(rect(b.x + 14.0, b.y + 13.0, 14.0, 14.0), BAD);
            l.text(t, Face::SemiBold, 18.0, b.x + 40.0, b.y + 26.0, INK, &time);
            spots.push((b, Hit::StopRecording));
        } else if clips > 0 {
            x -= 76.0;
            let b = rect(x, y + 12.0, 64.0, 40.0);
            l.frame(b, 1.0, if menu == Some(Menu::Clips) { LIME } else { PAPER }, IDLE);
            icon(l, MIC, b.x + 20.0, b.y + 20.0, 0.85, INK);
            l.text(t, Face::SemiBold, 17.0, b.x + 38.0, b.y + 26.0, INK, &clips.to_string());
            spots.push((b, Hit::Menu(Menu::Clips)));
        }

        let name = t.fit(Face::SemiBold, 24.0, &name, (x - RAIL) * 0.4);
        let mut end = l.text(t, Face::SemiBold, 24.0, RAIL + 26.0, y + 40.0, INK, &name);
        spots.push((rect(RAIL + 10.0, y, end - RAIL, HEAD - 2.0), Hit::Rename(id)));
        if demo && x - end > 160.0 {
            let b = rect(end + 20.0, y + 12.0, 132.0, 40.0);
            l.frame(b, 1.0, PAPER, INK);
            icon(l, PLAY, b.x + 22.0, b.y + 20.0, 0.8, INK);
            l.text(t, Face::Regular, 17.0, b.x + 40.0, b.y + 26.0, INK, "Play demo");
            spots.push((b, Hit::Replay));
            end = b.right();
        }
        let room = ((x - 16.0 - end) / 52.0).max(0.0) as usize;
        let first = qs.len().saturating_sub(room);
        for (k, (q, state, read)) in qs.iter().enumerate().skip(first) {
            let b = rect(x - 16.0 - (qs.len() - k) as f32 * 52.0 + 8.0, y + 12.0, 44.0, 40.0);
            let here = current == Some(*q);
            let focused = self.focus == Some(*q);
            l.frame(b, if here { 2.0 } else { 1.0 }, if focused { LIME } else { PAPER }, if here { INK } else { IDLE });
            if *read && *state != State::Unread {
                l.fill(rect(b.x, b.bottom() - 5.0, b.w, 5.0), state_color(*state));
            }
            l.text_mid(t, Face::SemiBold, 17.0, b.x + 22.0, b.y + 25.0, INK, &(k + 1).to_string());
            spots.push((b.grow(4.0), Hit::Question(*q)));
        }
        if chrome > 0.5 {
            self.hit(rect(0.0, 0.0, w, HEAD), Hit::Chrome);
            for (r, h) in spots {
                self.hit(r, h);
            }
        }
    }

    fn draw_pages(&mut self, id: usize, chrome: f32) {
        let x = self.w - PANEL * chrome;
        let (w, h) = (172.0, 172.0 * 1500.0 / 1128.0);
        let step = h + 52.0;
        let here = page_at(self.camera.to_world(0.0, HEAD + (self.h - HEAD) * 0.4)[1]);
        let count = self.notes[id].pages.len();
        self.panel_tall = HEAD + 24.0 + count as f32 * step + 80.0;
        self.scene.ui.fill(rect(x, HEAD, PANEL, self.h - HEAD), PAPER);
        self.hit(rect(x, HEAD, PANEL, self.h - HEAD), Hit::Chrome);
        for p in 0..count {
            let r = rect(x + 24.0, HEAD + 24.0 + p as f32 * step - self.panel_y, w, h);
            if r.y > self.h || r.bottom() + 40.0 < HEAD {
                continue;
            }
            self.mini(id, p, r, true);
            let on = p == here;
            let l = &mut self.scene.ui;
            l.frame(r.grow(2.0), if on { 3.0 } else { 1.0 }, [0; 4], if on { INK } else { IDLE });
            let tag = rect(r.x - 2.0, r.bottom() + 8.0, 34.0, 26.0);
            l.fill(tag, if on { LIME } else { PAPER });
            l.text_mid(&mut self.scene.text, Face::SemiBold, 16.0, tag.x + 17.0, tag.y + 19.0, INK, &(p + 1).to_string());
            icon(l, MORE, r.right() - 12.0, tag.y + 13.0, 0.8, INK);
            self.hit(r.grow(4.0), Hit::GoPage(p));
            self.hit(rect(r.right() - 40.0, r.bottom() + 2.0, 52.0, 40.0), Hit::Menu(Menu::Page(p)));
        }
        let b = rect(x + 24.0, HEAD + 24.0 + count as f32 * step - self.panel_y, w, 52.0);
        let l = &mut self.scene.ui;
        l.frame(b, 2.0, PAPER, INK);
        l.text_mid(&mut self.scene.text, Face::SemiBold, 17.0, b.x + w / 2.0, b.y + 32.0, INK, "Add page");
        l.fill(rect(x, HEAD, 2.0, self.h), INK);
        self.hit(b, Hit::AddPage);
    }

    fn draw_selection(&mut self) {
        let (Some(s), Some(n)) = (&self.selection, self.note()) else { return };
        let plain = s.ids.iter().all(|&i| matches!(n.items[i].body, Body::Picture(_)));
        let b = self.camera.to_screen(s.bounds.grow(10.0));
        let l = &mut self.scene.ui;
        l.frame(b, 1.5, alpha(COBALT, 0.05), COBALT);
        l.frame(rect(b.right() - 9.0, b.bottom() - 9.0, 18.0, 18.0), 2.0, LIME, INK);
        if self.live.is_some() {
            return;
        }
        let mut tools = vec![(CUT, Hit::Cut), (COPY, Hit::Copy), (TWIN, Hit::Twin), (TRASH, Hit::Delete)];
        if !plain {
            tools.insert(0, (DROP, Hit::Menu(Menu::Recolor)));
        }
        let w = tools.len() as f32 * CELL;
        let mut y = b.y - CELL - 16.0;
        if y < HEAD + 8.0 {
            y = (b.bottom() + 20.0).min(self.h - CELL - 16.0);
        }
        let bar = rect((b.x + b.w / 2.0 - w / 2.0).clamp(RAIL + 12.0, (self.w - w - 12.0).max(RAIL + 12.0)), y, w, CELL);
        l.fill(bar, INK);
        for (i, (glyph, hit)) in tools.iter().enumerate() {
            let c = rect(bar.x + i as f32 * CELL, bar.y, CELL, CELL);
            icon(l, glyph, c.x + CELL / 2.0, c.y + CELL / 2.0, 1.0, if *hit == Hit::Menu(Menu::Recolor) { LIME } else { PAPER });
        }
        for (i, (_, hit)) in tools.into_iter().enumerate() {
            self.hit(rect(bar.x + i as f32 * CELL, bar.y, CELL, CELL), hit);
        }
    }

    // ---- menus ----

    /// The box a menu sits in, kept on screen.
    fn popup(&mut self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let r = rect(x.clamp(8.0, (self.w - w - 20.0).max(8.0)).round(), y.clamp(8.0, (self.h - h - 20.0).max(8.0)).round(), w, h);
        let l = &mut self.scene.ui;
        l.frame(rect(r.x + 8.0, r.y + 8.0, r.w, r.h), 2.0, LIME, INK);
        l.frame(r, 2.0, PAPER, INK);
        self.hit(r.grow(8.0), Hit::Chrome);
        r
    }

    fn rows(&mut self, rows: Vec<Row>, x: f32, y: f32) {
        const H: f32 = 52.0;
        let wide = rows.iter().map(|r| self.scene.text.width(Face::Regular, 18.0, &r.label)).fold(120.0, f32::max);
        let b = self.popup(x, y, wide + 96.0, rows.len() as f32 * H + 4.0);
        for (i, r) in rows.into_iter().enumerate() {
            let c = rect(b.x + 2.0, b.y + 2.0 + i as f32 * H, b.w - 4.0, H);
            let l = &mut self.scene.ui;
            if i > 0 {
                l.fill(rect(c.x, c.y, c.w, 1.0), LINE);
            }
            match r.color {
                Some(color) => l.frame(rect(c.x + 18.0, c.y + 16.0, 20.0, 20.0), 2.0, color, INK),
                None => icon(l, r.icon, c.x + 28.0, c.y + H / 2.0, 0.95, INK),
            }
            l.text(&mut self.scene.text, Face::Regular, 18.0, c.x + 54.0, c.y + 32.0, INK, &r.label);
            if r.on {
                icon(l, CHECK, c.right() - 20.0, c.y + H / 2.0, 0.8, INK);
            }
            self.hit(c, r.hit);
        }
    }

    /// A row of choices; the picked one is lime.
    fn choices(&mut self, r: Rect, names: &[(&str, Hit, bool)]) {
        let w = r.w / names.len() as f32;
        for (i, (name, hit, on)) in names.iter().enumerate() {
            let c = rect(r.x + i as f32 * w, r.y, w, r.h);
            let l = &mut self.scene.ui;
            l.fill(c, if *on { LIME } else { PAPER });
            l.text_mid(&mut self.scene.text, if *on { Face::SemiBold } else { Face::Regular }, 16.0, c.x + w / 2.0, c.y + r.h / 2.0 + 6.0, INK, name);
            if i > 0 {
                l.fill(rect(c.x, c.y, 1.0, c.h), INK);
            }
            self.hit(c, *hit);
        }
        self.scene.ui.frame(r, 1.0, [0; 4], INK);
    }

    /// Dots of growing size.
    fn dots(&mut self, r: Rect, sizes: &[f32], on: usize, color: Rgba, hit: impl Fn(u8) -> Hit) {
        let w = r.w / sizes.len() as f32;
        for (i, s) in sizes.iter().enumerate() {
            let c = rect(r.x + i as f32 * w, r.y, w, r.h);
            let (cx, cy) = (c.x + w / 2.0, c.y + r.h / 2.0);
            let l = &mut self.scene.ui;
            if i == on {
                l.frame(rect(cx - 22.0, cy - 22.0, 44.0, 44.0), 2.0, PAPER, INK);
            }
            l.round(rect(cx - s, cy - s, 2.0 * s, 2.0 * s), *s, 1.0, color, if color == rgb(0xffffff) { INK } else { color });
            self.hit(c, hit(i as u8));
        }
    }

    fn palette(&mut self, x: f32, y: f32, on: Rgba) {
        for (i, c) in PALETTE.into_iter().enumerate() {
            let r = rect(x + (i % 6) as f32 * 46.0, y + (i / 6) as f32 * 46.0, 46.0, 46.0);
            let l = &mut self.scene.ui;
            if c == on {
                l.frame(r.grow(-2.0), 2.0, PAPER, INK);
            }
            l.frame(r.grow(-8.0), 1.0, c, if c == rgb(0xffffff) { IDLE } else { c });
            self.hit(r, Hit::Color(i as u8));
        }
    }

    fn divider(&mut self, b: Rect, y: f32) {
        self.scene.ui.fill(rect(b.x + 2.0, y, b.w - 4.0, 1.0), LINE);
    }

    pub(crate) fn draw_menu(&mut self) {
        let Some(menu) = self.menu else { return };
        if self.screen == Screen::Library {
            // A tap anywhere else only closes the menu.
            self.hit(rect(0.0, 0.0, self.w, self.h), Hit::Dismiss);
        }
        let kit = self.shelf.kit;
        let cell = self.cell();
        let beside = |i: usize| (RAIL + 12.0, HEAD + i as f32 * cell + 6.0);
        let [mx, my] = self.menu_at;
        let wide = 276.0 + 32.0;
        match menu {
            Menu::Pen => {
                let (x, y) = beside(0);
                let b = self.popup(x, y, wide, 378.0);
                let nibs = [(Nib::Ball, "Ball"), (Nib::Fountain, "Fountain"), (Nib::Brush, "Brush"), (Nib::Pencil, "Pencil")];
                let w = (b.w - 4.0) / 4.0;
                for (i, (nib, name)) in nibs.into_iter().enumerate() {
                    let c = rect(b.x + 2.0 + i as f32 * w, b.y + 2.0, w, 92.0);
                    let l = &mut self.scene.ui;
                    if kit.nib == nib {
                        l.fill(c, LIME);
                    }
                    sample(l, nib, 1.9, rect(c.x + 14.0, c.y + 10.0, w - 28.0, 50.0), INK);
                    l.text_mid(&mut self.scene.text, Face::Regular, 14.0, c.x + w / 2.0, c.y + 80.0, INK, name);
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
                let (x, y) = beside(1);
                let b = self.popup(x, y, wide, 198.0);
                for (i, c) in MARKERS.into_iter().enumerate() {
                    let r = rect(b.x + 16.0 + i as f32 * 46.0, b.y + 12.0, 46.0, 46.0);
                    let l = &mut self.scene.ui;
                    if kit.marker == c {
                        l.frame(r.grow(-1.0), 2.0, PAPER, INK);
                    }
                    l.fill(r.grow(-7.0), c);
                    self.hit(r, Hit::Marker(i as u8));
                }
                self.divider(b, b.y + 68.0);
                self.dots(rect(b.x + 16.0, b.y + 70.0, b.w - 32.0, 68.0), &[6.0, 10.0, 15.0], kit.marker_size as usize, kit.marker, Hit::MarkerSize);
                self.divider(b, b.y + 140.0);
                self.choices(rect(b.x + 16.0, b.y + 150.0, b.w - 32.0, 38.0), &[("Freehand", Hit::Straight(false), !kit.straight), ("Straight", Hit::Straight(true), kit.straight)]);
            }
            Menu::Eraser => {
                let (x, y) = beside(2);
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
                let (x, y) = beside(3);
                let b = self.popup(x, y, wide, 76.0);
                self.choices(rect(b.x + 16.0, b.y + 16.0, b.w - 32.0, 44.0), &[("Freehand", Hit::LassoBox(false), !kit.lasso_box), ("Box", Hit::LassoBox(true), kit.lasso_box)]);
            }
            Menu::Shape => {
                let (x, y) = beside(4);
                let b = self.popup(x, y, wide, 182.0);
                let all = [(Shape::Any, SCRIBBLE, "Any"), (Shape::Line, LINE_, "Line"), (Shape::Arrow, ARROW, "Arrow"), (Shape::Box, BOX, "Box"), (Shape::Ellipse, ROUND, "Circle"), (Shape::Triangle, TRIANGLE, "Triangle")];
                let w = (b.w - 4.0) / 3.0;
                for (i, (s, glyph, name)) in all.into_iter().enumerate() {
                    let c = rect(b.x + 2.0 + (i % 3) as f32 * w, b.y + 2.0 + (i / 3) as f32 * 89.0, w, 89.0);
                    let l = &mut self.scene.ui;
                    if kit.shape == s {
                        l.fill(c, LIME);
                    }
                    icon(l, glyph, c.x + w / 2.0, c.y + 34.0, 1.3, INK);
                    l.text_mid(&mut self.scene.text, Face::Regular, 15.0, c.x + w / 2.0, c.y + 76.0, INK, name);
                    self.hit(c, Hit::Shape(s));
                }
            }
            Menu::Words => {
                let (x, y) = beside(5);
                let b = self.popup(x, y, wide, 278.0);
                let w = (b.w - 32.0) / 5.0;
                for (i, s) in [18.0, 22.0, 28.0, 36.0].into_iter().enumerate() {
                    let c = rect(b.x + 16.0 + i as f32 * w, b.y + 14.0, w, 56.0);
                    let l = &mut self.scene.ui;
                    if kit.words as usize == i {
                        l.frame(c.grow(-2.0), 2.0, PAPER, INK);
                    }
                    l.text_mid(&mut self.scene.text, Face::Regular, s, c.x + w / 2.0, c.y + 28.0 + s * 0.35, INK, "A");
                    self.hit(c, Hit::Words(i as u8));
                }
                let c = rect(b.x + 16.0 + 4.0 * w, b.y + 14.0, w, 56.0);
                let l = &mut self.scene.ui;
                if kit.bold {
                    l.fill(c.grow(-2.0), LIME);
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
                let b = self.popup(self.w - wide - 24.0, HEAD + 8.0, wide, 214.0);
                let Screen::Note(i) = self.screen else { return };
                let (template, tint) = (self.notes[i].template, self.notes[i].tint);
                let w = (b.w - 32.0) / 4.0;
                let names = [(Template::Blank, "Blank"), (Template::Dots, "Dots"), (Template::Lines, "Lines"), (Template::Grid, "Grid")];
                for (k, (t, name)) in names.into_iter().enumerate() {
                    let c = rect(b.x + 16.0 + k as f32 * w, b.y + 14.0, w, 108.0);
                    let l = &mut self.scene.ui;
                    let r = rect(c.x + 5.0, c.y + 4.0, w - 10.0, 74.0);
                    let paper = TINTS[tint as usize % TINTS.len()];
                    l.frame(r, 1.0, paper, INK);
                    rule(l, r.grow(-3.0), t, 0.4, paper);
                    l.frame(r, if t == template { 3.0 } else { 1.0 }, [0; 4], if t == template { INK } else { IDLE });
                    l.text_mid(&mut self.scene.text, if t == template { Face::SemiBold } else { Face::Regular }, 15.0, c.x + w / 2.0, c.y + 100.0, INK, name);
                    self.hit(c, Hit::Template(t));
                }
                self.divider(b, b.y + 134.0);
                let w = (b.w - 32.0) / TINTS.len() as f32;
                for (k, c) in TINTS.into_iter().enumerate() {
                    let r = rect(b.x + 16.0 + k as f32 * w, b.y + 146.0, w, 56.0);
                    let l = &mut self.scene.ui;
                    if k == tint as usize {
                        l.frame(r.grow(-2.0), 2.0, PAPER, INK);
                    }
                    l.frame(r.grow(-8.0), 1.0, c, IDLE);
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
                self.rows(v, self.w - 400.0, HEAD + 8.0);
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
                v.push(row(TRASH, "Move to Trash", Hit::Trash(i)));
                self.rows(v, self.w, HEAD + 8.0);
            }
            Menu::Clips => {
                let Screen::Note(i) = self.screen else { return };
                let clips = self.notes[i].clips.clone();
                let b = self.popup(mx - 140.0, HEAD + 8.0, 280.0, clips.len() as f32 * 52.0 + 4.0);
                for (k, c) in clips.iter().enumerate() {
                    let r = rect(b.x + 2.0, b.y + 2.0 + k as f32 * 52.0, b.w - 4.0, 52.0);
                    let on = self.playing == Some(k);
                    let l = &mut self.scene.ui;
                    if on {
                        l.fill(r, LIME);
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
                    v.push(Row { color: Some(f.color), on: here == Some(Some(f.id)), ..row(FOLDER, &f.name, Hit::MoveTo(Some(f.id))) });
                }
                self.rows(v, mx - 60.0, my);
            }
            Menu::Folder(i) => self.rows(vec![row(RENAME, "Rename", Hit::RenameFolder(i)), row(TRASH, "Remove folder", Hit::DropFolder(i))], mx, my + 8.0),
            Menu::Sort => {
                let name = self.shelf.by_name;
                let v = vec![Row { on: !name, ..row(SORT, "Newest first", Hit::SortBy(false)) }, Row { on: name, ..row(WORDS, "By name", Hit::SortBy(true)) }];
                self.rows(v, mx - 180.0, HEAD + 8.0);
            }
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
        let w = 440f32.min(self.w - 40.0);
        let b = self.popup((self.w - w) / 2.0, self.h * 0.14, w, 196.0);
        let t = &mut self.scene.text;
        let l = &mut self.scene.ui;
        l.text(t, Face::SemiBold, 20.0, b.x + 24.0, b.y + 42.0, INK, title);
        let field = rect(b.x + 24.0, b.y + 62.0, b.w - 48.0, 54.0);
        l.frame(field, 2.0, PAPER, INK);
        // The end being typed stays in view.
        let mut shown = text.as_str();
        while t.width(Face::Regular, 22.0, shown) > field.w - 36.0 {
            let mut c = shown.chars();
            c.next();
            shown = c.as_str();
        }
        let end = l.text(t, Face::Regular, 22.0, field.x + 16.0, field.y + 35.0, INK, shown);
        l.fill(rect(end + 1.0, field.y + 14.0, 2.0, 26.0), COBALT);
        let save = rect(b.right() - 24.0 - 112.0, b.bottom() - 62.0, 112.0, 44.0);
        let no = rect(save.x - 116.0, save.y, 104.0, 44.0);
        l.fill(save, INK);
        l.text_mid(t, Face::SemiBold, 18.0, save.x + save.w / 2.0, save.y + 28.0, PAPER, "Save");
        l.text_mid(t, Face::Regular, 18.0, no.x + no.w / 2.0, no.y + 28.0, INK, "Cancel");
        self.hit(save, Hit::Save);
        self.hit(no, Hit::Dismiss);
    }

    pub(crate) fn draw_toast(&mut self) {
        let Some((s, _)) = &self.toast else { return };
        let t = &mut self.scene.text;
        let w = t.width(Face::Regular, 18.0, s) + 48.0;
        let r = rect((self.w - w) / 2.0, self.h - 92.0, w, 52.0);
        self.scene.ui.fill(r, INK);
        self.scene.ui.text_mid(t, Face::Regular, 18.0, self.w / 2.0, r.y + 32.0, PAPER, s);
    }
}
