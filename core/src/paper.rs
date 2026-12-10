//! Draws a note's pages: paper, pictures, words, question frames and ink.
use crate::app::{App, Field, Hit, Screen, HINT, RUB_SIZES, SIZES};
use crate::draw::{rect, Camera, Face, Layer, Pattern, Rect, Shape as Mark};
use crate::model::{page_rect, Body, Item, Nib, Point, State, Template, PAGE_GAP, PAGE_H, PAGE_W};
use crate::shapes;
use crate::theme::*;
use crate::tools::{Gap, Live};

const BAR: f32 = 5.0;
const NOTCH: f32 = 13.0;
pub(crate) const RULE: f32 = 36.0;

pub(crate) fn state_color(s: State) -> Rgba {
    match s {
        State::Unread => IDLE,
        State::Reading => COBALT,
        State::Right => OK,
        State::Wrong => BAD,
    }
}

/// A smooth ribbon through the pen's points.
pub(crate) fn ribbon(l: &mut Layer, pts: &[Point], nib: Nib, dy: f32, c: Rgba) {
    let Some(first) = pts.first() else { return };
    let mut last = (first.x, first.y + dy, first.r);
    let mut put = |a: (f32, f32, f32), b: (f32, f32, f32)| {
        if nib == Nib::Pencil {
            l.grain([a.0, a.1], [b.0, b.1], a.2, b.2, c);
        } else {
            l.capsule([a.0, a.1], [b.0, b.1], a.2, b.2, c);
        }
    };
    if pts.len() == 1 {
        return put(last, (last.0 + 0.01, last.1, last.2));
    }
    for i in 1..pts.len() {
        let (a, b) = (pts[i - 1], pts[i]);
        // Curve from midpoint to midpoint, bending at each sample.
        let end = match pts.get(i + 1) {
            Some(n) => ((b.x + n.x) / 2.0, (b.y + n.y) / 2.0 + dy, (b.r + n.r) / 2.0),
            None => (b.x, b.y + dy, b.r),
        };
        let from = last;
        let n = (((a.x - b.x).hypot(a.y - b.y) / 2.2).ceil() as usize).clamp(1, 12);
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let q = |s: f32, m: f32, e: f32| (1.0 - t) * (1.0 - t) * s + 2.0 * t * (1.0 - t) * m + t * t * e;
            let to = (q(from.0, b.x, end.0), q(from.1, b.y + dy, end.1), q(from.2, b.r, end.2));
            put(last, to);
            last = to;
        }
    }
}

/// Faint marks for a paper style.
pub(crate) fn rule(l: &mut Layer, r: Rect, t: Template, k: f32, paper: Rgba) {
    let ink = if dark(paper) { rgb(0xffffff) } else { rgb(0x35506a) };
    match t {
        Template::Blank => {}
        Template::Dots => l.pattern(r, Pattern::Dots, RULE * 0.75 * k, 1.1 * k.max(0.7), mix(paper, ink, 0.3)),
        Template::Lines => l.pattern(r, Pattern::Lines, RULE * k, 0.6 * k.max(0.8), mix(paper, ink, 0.2)),
        Template::Grid => l.pattern(r, Pattern::Grid, RULE * k, 0.6 * k.max(0.8), mix(paper, ink, 0.15)),
    }
}

impl App {
    pub(crate) fn draw_note(&mut self) {
        let Screen::Note(id) = self.screen else { return };
        let cam = self.camera;
        let scale = cam.zoom * self.scene.density;
        let s = &mut self.scene;
        s.camera = cam;
        for l in [&mut s.under, &mut s.mid, &mut s.live, &mut s.live_marker, &mut s.over] {
            l.clear(scale, false);
        }
        let note = &self.notes[id];
        let paper = TINTS[note.tint as usize % TINTS.len()];
        s.night = dark(paper);
        let desk = if s.night { rgb(0x08090a) } else { DESK };
        let [x0, y0] = cam.to_world(0.0, 0.0);
        let view = rect(x0, y0, self.w / cam.zoom, self.h / cam.zoom);
        s.under.fill(view, desk);
        let edge = mix(paper, if s.night { rgb(0xffffff) } else { INK }, 0.3);
        for (i, p) in note.pages.iter().enumerate() {
            let r = page_rect(i);
            if !r.overlaps(&view) {
                continue;
            }
            s.under.frame(r, 1.0, if p.back.is_some() { PAPER } else { paper }, edge);
            match p.back {
                Some(back) => s.pictures.push((back, r, [0.0, 0.0, 1.0, 1.0])),
                None => rule(&mut s.under, r, note.template, 1.0, paper),
            }
        }
        let gap = self.gap();
        let s = &mut self.scene;
        let note = &self.notes[id];
        let add = rect(0.0, note.bottom() + PAGE_GAP, PAGE_W, 72.0);
        if !self.reading {
            let c = if s.night { rgb(0xb9c2bc) } else { SOFT };
            let pill = rect(PAGE_W / 2.0 - 96.0, add.y + 8.0, 192.0, 56.0);
            s.under.round(pill, 28.0, 0.0, mix(desk, c, 0.12), desk);
            s.under.text_mid(&mut s.text, Face::Regular, 20.0, PAGE_W / 2.0, add.y + 43.0, c, "Add page");
        }
        let add = cam.to_screen(add);
        if !self.reading && add.y < self.h {
            self.hit(add, Hit::AddPage);
        }

        let chrome = self.chrome.now(self.now);
        for q in self.notes[id].alive().collect::<Vec<_>>() {
            self.draw_question(id, q, &gap, chrome, paper);
        }
        self.draw_placed(id, &gap, paper);
        if self.ink_stale || self.hint.is_some() || self.focus_fade.moving(self.now) {
            self.draw_ink(id, &gap, paper);
        }
        self.draw_live(paper);
        if self.hint.is_some() {
            self.draw_hint(id, &gap);
        }
        self.draw_chrome(id, chrome);
    }

    fn fade(&self, q: Option<usize>) -> f32 {
        if q.is_some() && q == self.faded { 0.0 } else { self.focus_fade.now(self.now) * 0.86 }
    }

    /// Pictures and text boxes.
    fn draw_placed(&mut self, id: usize, gap: &Gap, paper: Rgba) {
        let editing = match &self.typing {
            Some(t) => match t.field {
                Field::Words(k, _) => Some(k),
                _ => None,
            },
            None => None,
        };
        for (k, i) in self.notes[id].items.iter().enumerate().filter(|(_, i)| i.alive) {
            let [mx, my] = i.middle();
            let mut b = i.bounds;
            b.y += gap.shift(i.question, mx, my);
            match &i.body {
                Body::Picture(p) => self.scene.pictures.push((*p, b, [0.0, 0.0, 1.0, 1.0])),
                Body::Words { text, size, color, bold } => {
                    let face = if *bold { Face::SemiBold } else { Face::Regular };
                    let c = mix(seen(*color, paper), paper, self.fade(i.question));
                    let l = &mut self.scene.mid;
                    if editing == Some(k) {
                        l.frame(b.grow(10.0), 1.5, alpha(COBALT, 0.05), COBALT);
                    }
                    let mut end = (b.x, b.y);
                    for (n, line) in self.scene.text.wrap(face, *size, text, b.w).iter().enumerate() {
                        let y = b.y + n as f32 * size * 1.35;
                        end = (l.text(&mut self.scene.text, face, *size, b.x, y + size, c, line), y);
                    }
                    if editing == Some(k) {
                        l.fill(rect(end.0 + 1.0, end.1 + size * 0.15, 2.0, size * 1.05), COBALT);
                    }
                }
                Body::Ink { .. } => {}
            }
        }
    }

    fn draw_ink(&mut self, id: usize, gap: &Gap, paper: Rgba) {
        let s = &mut self.scene;
        let scale = s.camera.zoom * s.density;
        let (mut ink, mut marker) = (std::mem::take(&mut s.ink), std::mem::take(&mut s.marker));
        ink.clear(scale, false);
        marker.clear(scale, false);
        for s in self.notes[id].live_items() {
            let Body::Ink { points, nib, color } = &s.body else { continue };
            let [x, y] = s.middle();
            let dy = gap.shift(s.question, x, y);
            let fade = self.fade(s.question);
            if *nib == Nib::Marker {
                ribbon(&mut marker, points, *nib, dy, mix(*color, paper, fade));
            } else {
                let hinted = gap.q == s.question && s.reading.is_some_and(|r| r.wrong) && self.hint.is_some();
                let c = if hinted { PLUM } else { seen(*color, paper) };
                ribbon(&mut ink, points, *nib, dy, mix(c, paper, fade));
            }
        }
        self.scene.ink = ink;
        self.scene.marker = marker;
        self.scene.ink_rev += 1;
        self.ink_stale = false;
    }

    fn draw_live(&mut self, paper: Rgba) {
        let z = self.camera.zoom;
        let kit = self.shelf.kit;
        let s = &mut self.scene;
        match self.live.as_ref().map(|l| &l.1) {
            Some(Live::Draw { points, nib: Nib::Marker, color, .. }) => ribbon(&mut s.live_marker, points, Nib::Marker, 0.0, *color),
            Some(Live::Draw { points, nib, color, .. }) => ribbon(&mut s.live, points, *nib, 0.0, seen(*color, paper)),
            Some(Live::Shape { from, to }) => {
                for p in shapes::stretch(kit.shape, *from, *to, SIZES[kit.sizes[kit.nib as usize % 4] as usize]) {
                    ribbon(&mut s.live, &p, Nib::Ball, 0.0, seen(kit.color, paper));
                }
            }
            Some(Live::Frame { from, to }) => s.live.frame(App::framed(*from, *to), 2.0, alpha(LIME, 0.35), seen(INK, paper)),
            Some(Live::Erase { at, .. }) => {
                let r = RUB_SIZES[kit.rub_size as usize] / z.max(0.5) * if kit.rub { 1.0 } else { 0.6 };
                s.over.round(rect(at[0] - r, at[1] - r, 2.0 * r, 2.0 * r), r, 1.5 / z, alpha(PAPER, 0.5), SOFT);
            }
            Some(Live::Loop(path)) if kit.lasso_box => {
                let (a, b) = (path[0], path[path.len() - 1]);
                let r = rect(a[0].min(b[0]), a[1].min(b[1]), (a[0] - b[0]).abs(), (a[1] - b[1]).abs());
                s.over.frame(r, 1.5 / z, alpha(COBALT, 0.07), COBALT);
            }
            Some(Live::Loop(path)) => {
                s.over.path(path, 1.8 / z, COBALT);
                s.over.path(&[path[path.len() - 1], path[0]], 0.8 / z, alpha(COBALT, 0.5));
            }
            _ => {}
        }
    }

    fn draw_question(&mut self, id: usize, q: usize, gap: &Gap, chrome: f32, paper: Rgba) {
        let n = &self.notes[id];
        let mut f = n.questions[q].frame;
        f.y += gap.shift(Some(q), f.x, f.y);
        let hinted = gap.q == Some(q);
        if hinted {
            f.h += gap.by;
        }
        let lines = n.lines(q);
        let number = n.number(q).to_string();
        let fade = self.fade(Some(q));
        let black = seen(INK, paper);
        let tone = |c: Rgba| mix(c, paper, fade);
        let moved = |i: usize| match self.hint {
            Some((hq, hl)) if hinted && hq == q && i > hl => gap.by,
            _ => f.y - n.questions[q].frame.y,
        };
        let t = self.solved.get(&q).map(|s| self.now - s);
        let ease = |from: f64, len: f64| {
            let k = t.map_or(0.0, |t| ((t - from) / len).clamp(0.0, 1.0)) as f32;
            1.0 - (1.0 - k).powi(3)
        };
        let (close, pop) = (ease(0.1, 0.6), ease(0.6, 0.4));

        let l = &mut self.scene.mid;
        let (x, y, r, b) = (f.x, f.y, f.right(), f.bottom());
        let side = 2.0;
        if pop > 0.0 {
            // A block behind the frame, peeking out below and to the right.
            let o = 12.0 * pop;
            for s in [rect(r, y + o, o, f.h), rect(x + o, b, f.w, o)] {
                l.fill(s, tone(LIME));
            }
            l.path(&[[r, y + o], [r + o, y + o], [r + o, b + o], [x + o, b + o], [x + o, b]], side, tone(black));
        }
        l.fill(rect(x, y, f.w, side), tone(black));
        l.fill(rect(x, b - side, f.w, side), tone(black));
        l.fill(rect(r - side, y, side, f.h), tone(black));

        // The left edge is the result: one stretch per line of work.
        let mut at = y;
        let mut targets = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let top = if i == 0 { y } else { (lines[i - 1].bottom + line.top) / 2.0 + moved(i) };
            let end = lines.get(i + 1).map_or(line.bottom + 16.0, |m| (line.bottom + m.top) / 2.0) + moved(i);
            let end = end.min(b);
            if top > at {
                l.fill(rect(x, at, side, top - at), tone(black));
            }
            let c = tone(state_color(line.state));
            if line.state == State::Wrong {
                let (n, w) = (x - NOTCH, 4.0);
                l.fill(rect(n, top, NOTCH + 2.0, end - top), paper);
                l.fill(rect(n, top, w, end - top), c);
                l.fill(rect(n, top, NOTCH + 2.0, w), c);
                l.fill(rect(n, end - w, NOTCH + 2.0, w), c);
                targets.push((rect(x - 34.0, top, 62.0, end - top), i));
            } else {
                // The sliver past the end hides the seam with the next line.
                l.fill(rect(x, top, BAR, (end - top + 0.6).min(b - top)), c);
            }
            at = end;
        }
        if b > at {
            l.fill(rect(x, at, side, b - at), tone(black));
        }

        // Solved: the box closes in green.
        if close > 0.0 {
            let w = 4.0;
            let mut left = close * 2.0 * (f.w + f.h);
            let mut leg = |len: f32, go: &mut dyn FnMut(f32)| {
                let d = left.min(len);
                if d > 0.0 {
                    go(d);
                }
                left -= d;
            };
            let g = tone(OK);
            leg(f.h, &mut |d| l.fill(rect(x, y, BAR, d), g));
            leg(f.w, &mut |d| l.fill(rect(x, b - w, d, w), g));
            leg(f.h, &mut |d| l.fill(rect(r - w, b - d, w, d), g));
            leg(f.w, &mut |d| l.fill(rect(r - d, y, d, w), g));
        }

        let tab = rect(x, y, 54.0, 40.0);
        l.fill(tab, tone(mix(black, OK, close)));
        l.text_mid(&mut self.scene.text, Face::SemiBold, 20.0, x + 27.0, y + 27.0, if close > 0.5 { PAPER } else { paper }, &number);

        if chrome > 0.5 && !self.reading {
            let c: Camera = self.camera;
            self.hit(c.to_screen(tab), Hit::Question(q));
            for (r, i) in targets {
                self.hit(c.to_screen(r), Hit::Line(q, i));
            }
        }
    }

    fn draw_hint(&mut self, id: usize, gap: &Gap) {
        let Some((q, _)) = self.hint else { return };
        let question = &self.notes[id].questions[q];
        let Some(script) = &question.script else { return };
        let (f, hint) = (question.frame, &script.hint);
        let k = ((gap.by / HINT - 0.45) / 0.55).clamp(0.0, 1.0);
        if k <= 0.0 {
            return;
        }
        let (x, y) = (f.x + 84.0, gap.cut);
        let t = &mut self.scene.text;
        let l = &mut self.scene.over;
        let w = f.right() - x - 24.0;
        l.fill(rect(x, y + 4.0, w, 1.0), alpha(LINE, k));
        l.fill(rect(x, y + gap.by - 8.0, w, 1.0), alpha(LINE, k));
        let end = l.text(t, Face::Regular, 22.0, x, y + 53.0, alpha(PLUM, k), hint);
        let ix = end + 28.0;
        let e = l.text(t, Face::Regular, 18.0, ix, y + 53.0, alpha(SOFT, k), "Ignore");
        l.fill(rect(ix, y + 57.0, e - ix, 1.0), alpha(SOFT, k));
        let r = rect(ix - 16.0, y + 24.0, e - ix + 32.0, 48.0);
        let r = self.camera.to_screen(r);
        self.hit(r, Hit::Ignore);
    }

    // ---- small copies of pages ----

    /// A page's ink, shrunk to `w` wide. Kept until the note changes.
    fn mini_ink(&mut self, i: usize, page: usize, w: f32) -> &[Mark] {
        let n = &self.notes[i];
        let key = (n.id, page);
        let stamp = (n.rev, w as u32);
        if self.minis.get(&key).is_none_or(|m| (m.0, m.1) != stamp) {
            let k = w / PAGE_W;
            let top = page_rect(page).y;
            let paper = TINTS[n.tint as usize % TINTS.len()];
            let mut l = Layer::default();
            l.clear(1.0, false);
            let pt = |x: f32, y: f32| [x * k, (y - top) * k];
            for q in n.alive().map(|q| n.questions[q].frame) {
                let c = pt(q.x, q.y);
                let d = pt(q.right(), q.bottom());
                l.path(&[c, [d[0], c[1]], d, [c[0], d[1]], c], 1.0, seen(INK, paper));
                l.path(&[c, [c[0], d[1]]], 2.0, OK);
            }
            let mut items: Vec<&Item> = n.live_items().filter(|s| s.bounds.bottom() > top && s.bounds.y < top + PAGE_H).collect();
            // Highlighter goes underneath.
            items.sort_by_key(|s| !matches!(s.body, Body::Ink { nib: Nib::Marker, .. }));
            for s in items {
                match &s.body {
                    Body::Ink { points, nib, color } => {
                        let least = if *nib == Nib::Marker { 0.5 } else { 0.55 };
                        let c = match nib {
                            Nib::Marker => mix(*color, paper, if dark(paper) { 0.6 } else { 0.0 }),
                            _ => seen(*color, paper),
                        };
                        let mut last = pt(points[0].x, points[0].y);
                        for (j, p) in points.iter().enumerate() {
                            let q = pt(p.x, p.y);
                            if j + 1 == points.len() || (q[0] - last[0]).hypot(q[1] - last[1]) > 1.2 {
                                let r = (p.r * k).max(least);
                                l.capsule(last, q, r, r, c);
                                last = q;
                            }
                        }
                    }
                    Body::Words { text, size, color, bold } => {
                        let face = if *bold { Face::SemiBold } else { Face::Regular };
                        for (j, line) in self.scene.text.wrap(face, *size, text, s.bounds.w).iter().enumerate() {
                            let wide = self.scene.text.width(face, *size, line);
                            let y = s.bounds.y + (j as f32 * 1.35 + 0.68) * size;
                            if wide > 0.0 {
                                l.capsule(pt(s.bounds.x, y), pt(s.bounds.x + wide, y), size * k * 0.2, size * k * 0.2, mix(seen(*color, paper), paper, 0.35));
                            }
                        }
                    }
                    Body::Picture(_) => {}
                }
            }
            self.minis.insert(key, (stamp.0, stamp.1, l.shapes));
        }
        &self.minis[&key].2
    }

    /// Draws page `page` of note `i` in `r`, which shows its top part.
    pub(crate) fn mini(&mut self, i: usize, page: usize, r: Rect, ui: bool) {
        let n = &self.notes[i];
        let paper = TINTS[n.tint as usize % TINTS.len()];
        let k = r.w / PAGE_W;
        let Some(p) = n.pages.get(page).cloned() else { return };
        let pictures: Vec<(u64, Rect)> = n
            .live_items()
            .filter_map(|s| match s.body {
                Body::Picture(id) => Some((id, s.bounds)),
                _ => None,
            })
            .chain(p.back.map(|b| (b, page_rect(page))))
            .collect();
        let template = n.template;
        let s = &mut self.scene;
        let l = if ui { &mut s.ui } else { &mut s.under };
        l.fill(r, if p.back.is_some() { PAPER } else { paper });
        // Too small to read as a pattern.
        if p.back.is_none() && r.w > 100.0 {
            rule(l, r, template, k, paper);
        }
        for (id, b) in pictures.into_iter().rev() {
            let b = rect(r.x + b.x * k, r.y + (b.y - page_rect(page).y) * k, b.w * k, b.h * k);
            if !b.overlaps(&r) {
                continue;
            }
            let c = rect(b.x.max(r.x), b.y.max(r.y), 0.0, 0.0);
            let c = rect(c.x, c.y, b.right().min(r.right()) - c.x, b.bottom().min(r.bottom()) - c.y);
            let uv = [(c.x - b.x) / b.w, (c.y - b.y) / b.h, (c.right() - b.x) / b.w, (c.bottom() - b.y) / b.h];
            if ui {
                s.ui_pictures.push((l.shapes.len(), (id, c, uv)));
            } else {
                s.pictures.push((id, c, uv));
            }
        }
        let ink: Vec<Mark> = self
            .mini_ink(i, page, r.w)
            .iter()
            .filter(|m| m.a[1].max(m.a[3]) < r.h - 1.0 && m.a[1].min(m.a[3]) > 0.0 && m.a[0].max(m.a[2]) < r.w && m.a[0].min(m.a[2]) > 0.0)
            .copied()
            .collect();
        let l = if ui { &mut self.scene.ui } else { &mut self.scene.mid };
        l.stamp(&ink, r.x, r.y);
    }
}
