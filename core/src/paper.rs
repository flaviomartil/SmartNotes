//! Draws a note: paper, question frames, ink, and the tools around it.
use crate::app::{App, Gap, Hit, Live, Screen, Tool, HEAD, HINT, RAIL};
use crate::draw::{rect, Camera, Face, Layer, Rect};
use crate::model::{Ink, Point, State};
use crate::theme::*;

const BAR: f32 = 5.0;
const NOTCH: f32 = 13.0;

pub(crate) fn state_color(s: State) -> Rgba {
    match s {
        State::Unread => IDLE,
        State::Reading => COBALT,
        State::Right => OK,
        State::Wrong => BAD,
    }
}

/// A smooth ribbon through the pen's points.
pub(crate) fn ribbon(l: &mut Layer, pts: &[Point], dy: f32, c: Rgba) {
    let p = |i: usize| pts[i];
    let mut last = (pts[0].x, pts[0].y + dy, pts[0].r);
    if pts.len() == 1 {
        l.capsule([last.0, last.1], [last.0 + 0.01, last.1], last.2, last.2, c);
        return;
    }
    for i in 1..pts.len() {
        let (a, b) = (p(i - 1), p(i));
        // Curve from midpoint to midpoint, bending at each sample.
        let end = if i + 1 < pts.len() { let n = p(i + 1); ((b.x + n.x) / 2.0, (b.y + n.y) / 2.0 + dy, (b.r + n.r) / 2.0) } else { (b.x, b.y + dy, b.r) };
        let from = last;
        let n = (((a.x - b.x).hypot(a.y - b.y) / 2.2).ceil() as usize).clamp(1, 12);
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let q = |s: f32, m: f32, e: f32| (1.0 - t) * (1.0 - t) * s + 2.0 * t * (1.0 - t) * m + t * t * e;
            let to = (q(from.0, b.x, end.0), q(from.1, b.y + dy, end.1), q(from.2, b.r, end.2));
            l.capsule([last.0, last.1], [to.0, to.1], last.2, to.2, c);
            last = to;
        }
    }
}

impl App {
    pub(crate) fn draw_note(&mut self) {
        let Screen::Note(id) = self.screen else { return };
        let (cam, d) = (self.camera, self.scene.density);
        let scale = cam.zoom * d;
        self.scene.camera = cam;
        for l in [&mut self.scene.under, &mut self.scene.live, &mut self.scene.live_marker, &mut self.scene.over] {
            l.clear(scale, false);
        }
        let gap = self.gap();
        let [x0, y0] = cam.to_world(0.0, 0.0);
        let dots = (1.1 / cam.zoom.max(0.8)).min(1.1);
        self.scene.under.dots(rect(x0, y0, self.w / cam.zoom, self.h / cam.zoom), 24.0, dots, DOT);

        let chrome = self.chrome.now(self.now);
        for q in self.notes[id].alive().collect::<Vec<_>>() {
            self.draw_question(id, q, &gap, chrome);
        }
        if self.ink_stale || self.hint_open.moving(self.now) || self.hint.is_some() || self.focus_fade.moving(self.now) {
            self.draw_ink(id, &gap);
        }
        self.draw_live();
        if self.hint.is_some() {
            self.draw_hint(id, &gap);
        }
        if chrome > 0.001 {
            self.draw_rail(id, chrome);
            self.draw_head(id, chrome);
        }
        if self.flyout && chrome > 0.99 {
            self.draw_flyout();
        }
    }

    fn fade(&self, q: Option<usize>) -> f32 {
        if q.is_some() && q == self.faded { 0.0 } else { self.focus_fade.now(self.now) * 0.86 }
    }

    fn draw_ink(&mut self, id: usize, gap: &Gap) {
        let s = &self.scene;
        let scale = s.camera.zoom * s.density;
        let (mut ink, mut marker) = (std::mem::take(&mut self.scene.ink), std::mem::take(&mut self.scene.marker));
        ink.clear(scale, false);
        marker.clear(scale, false);
        for s in self.notes[id].strokes.iter().filter(|s| s.alive) {
            let [x, y] = s.middle();
            let dy = gap.shift(s.question, x, y);
            let fade = self.fade(s.question);
            match s.ink {
                Ink::Marker => ribbon(&mut marker, &s.points, dy, mix(MARKER, PAPER, fade)),
                Ink::Pen(c) => {
                    let hinted = gap.q == s.question && s.reading.is_some_and(|r| r.wrong) && self.hint.is_some();
                    let c = if hinted { PLUM } else { INKS[c as usize] };
                    ribbon(&mut ink, &s.points, dy, mix(c, PAPER, fade));
                }
            }
        }
        self.scene.ink = ink;
        self.scene.marker = marker;
        self.scene.ink_rev += 1;
        self.ink_stale = false;
    }

    fn draw_live(&mut self) {
        let s = &mut self.scene;
        match &self.live {
            Some((_, Live::Draw { points, ink: Ink::Marker, .. })) => ribbon(&mut s.live_marker, points, 0.0, MARKER),
            Some((_, Live::Draw { points, ink: Ink::Pen(c), .. })) => ribbon(&mut s.live, points, 0.0, INKS[*c as usize]),
            Some((_, Live::Frame { from, to })) => {
                let r = App::framed(*from, *to);
                s.live.frame(r, 2.0, alpha(LIME, 0.35), INK);
            }
            _ => {}
        }
    }

    fn draw_question(&mut self, id: usize, q: usize, gap: &Gap, chrome: f32) {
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
        let tone = |c: Rgba| mix(c, PAPER, fade);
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

        let l = &mut self.scene.under;
        if pop > 0.0 {
            let o = 12.0 * pop;
            l.frame(rect(f.x + o, f.y + o, f.w, f.h), 2.0, tone(LIME), tone(INK));
        }
        l.fill(f, PAPER);
        let (x, y, r, b) = (f.x, f.y, f.right(), f.bottom());
        let side = 2.0;
        l.fill(rect(x, y, f.w, side), tone(INK));
        l.fill(rect(x, b - side, f.w, side), tone(INK));
        l.fill(rect(r - side, y, side, f.h), tone(INK));

        // The left edge is the result: one stretch per line of work.
        let mut at = y;
        let mut targets = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let top = if i == 0 { y } else { (lines[i - 1].bottom + line.top) / 2.0 + moved(i) };
            let end = lines.get(i + 1).map_or(line.bottom + 16.0, |m| (line.bottom + m.top) / 2.0) + moved(i);
            let end = end.min(b);
            if top > at {
                l.fill(rect(x, at, side, top - at), tone(INK));
            }
            let c = tone(state_color(line.state));
            if line.state == State::Wrong {
                let (n, w) = (x - NOTCH, 4.0);
                l.fill(rect(n, top, NOTCH + 2.0, end - top), PAPER);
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
            l.fill(rect(x, at, side, b - at), tone(INK));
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
        l.fill(tab, tone(mix(INK, OK, close)));
        l.text_mid(&mut self.scene.text, Face::SemiBold, 20.0, x + 27.0, y + 27.0, PAPER, &number);

        if chrome > 0.5 {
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
        let (f, hint) = (question.frame, script.hint);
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

    fn draw_rail(&mut self, id: usize, chrome: f32) {
        let x = -(RAIL + 2.0) * (1.0 - chrome);
        let on = chrome > 0.5;
        let h = self.h;
        let note = &self.notes[id];
        let (can_undo, can_redo) = (!note.done.is_empty(), !note.undone.is_empty());
        let l = &mut self.scene.ui;
        l.fill(rect(x, 0.0, RAIL, h), PAPER);
        l.fill(rect(x, 0.0, RAIL, HEAD), INK);
        l.text_mid(&mut self.scene.text, Face::SemiBold, 30.0, x + RAIL / 2.0, 43.0, LIME, "S");
        let cell = ((h - HEAD) / 6.0).min(68.0);
        let mut spots = vec![(rect(0.0, 0.0, RAIL, HEAD), Hit::Home)];
        for (i, t) in [Tool::Pen, Tool::Marker, Tool::Eraser, Tool::Question].into_iter().enumerate() {
            let c = rect(x, HEAD + i as f32 * cell, RAIL, cell);
            let active = self.tool == t;
            if active {
                l.fill(c, LIME);
            }
            l.fill(rect(x, c.bottom() - 1.0, RAIL, 1.0), if active { INK } else { LINE });
            let icon = match t {
                Tool::Pen => PEN,
                Tool::Marker => HIGHLIGHT,
                Tool::Eraser => ERASE,
                Tool::Question => FRAME,
            };
            draw_icon(l, icon, x + RAIL / 2.0, c.y + cell / 2.0, 1.15, INK);
            if t == Tool::Pen {
                l.fill(rect(x + 24.0, c.bottom() - 11.0, 24.0, 4.0), INKS[self.colour as usize]);
            }
            spots.push((rect(0.0, c.y, RAIL, cell), Hit::Tool(t)));
        }
        for (i, (icon, on, hit)) in [(UNDO, can_undo, Hit::Undo), (REDO, can_redo, Hit::Redo)].into_iter().enumerate() {
            let c = rect(x, h - (2 - i) as f32 * cell, RAIL, cell);
            l.fill(rect(x, c.y, RAIL, 1.0), LINE);
            draw_icon(l, icon, x + RAIL / 2.0, c.y + cell / 2.0, 1.15, if on { INK } else { IDLE });
            spots.push((rect(0.0, c.y, RAIL, cell), hit));
        }
        l.fill(rect(x + RAIL - 2.0, 0.0, 2.0, h), INK);
        if on {
            self.hit(rect(0.0, 0.0, RAIL, h), Hit::Chrome);
            for (r, t) in spots {
                self.hit(r, t);
            }
        }
    }

    fn draw_head(&mut self, id: usize, chrome: f32) {
        let y = -(HEAD + 2.0) * (1.0 - chrome);
        let x0 = -(RAIL + 2.0) * (1.0 - chrome) + RAIL;
        let on = chrome > 0.5;
        let w = self.w;
        let note = &self.notes[id];
        let (name, demo) = (note.name.clone(), note.questions.len() == 3 && note.demo);
        let qs: Vec<_> = note.alive().map(|q| (q, note.state(q), note.questions[q].script.is_some())).collect();
        // The square for whatever you are working on gets the heavy border.
        let current = self.focus.or_else(|| note.strokes.iter().rev().find(|s| s.alive && s.question.is_some()).and_then(|s| s.question));
        let l = &mut self.scene.ui;
        let t = &mut self.scene.text;
        l.fill(rect(x0, y, w - x0, HEAD), PAPER);
        l.fill(rect(x0, y + HEAD - 2.0, w - x0, 2.0), INK);
        let end = l.text(t, Face::SemiBold, 24.0, x0 + 28.0, y + 40.0, INK, &name);
        let mut spots = Vec::new();
        if demo {
            let b = rect(end + 20.0, y + 12.0, 132.0, 40.0);
            l.frame(b, 1.0, PAPER, INK);
            draw_icon(l, PLAY, b.x + 22.0, b.y + 20.0, 0.8, INK);
            l.text(t, Face::Regular, 17.0, b.x + 40.0, b.y + 26.0, INK, "Play demo");
            spots.push((b, Hit::Replay));
        }
        let room = (((w - end - 220.0) / 52.0).max(1.0)) as usize;
        let first = qs.len().saturating_sub(room);
        for (k, (q, state, read)) in qs.iter().enumerate().skip(first) {
            let b = rect(w - 24.0 - (qs.len() - k) as f32 * 52.0 + 8.0, y + 12.0, 44.0, 40.0);
            let here = current == Some(*q);
            let focused = self.focus == Some(*q);
            l.frame(b, if here { 2.0 } else { 1.0 }, if focused { LIME } else { PAPER }, if here { INK } else { IDLE });
            if *read && *state != State::Unread {
                l.fill(rect(b.x, b.bottom() - 5.0, b.w, 5.0), state_color(*state));
            }
            l.text_mid(t, Face::SemiBold, 17.0, b.x + 22.0, b.y + 25.0, INK, &(k + 1).to_string());
            spots.push((b.grow(4.0), Hit::Question(*q)));
        }
        if on {
            self.hit(rect(0.0, 0.0, w, HEAD), Hit::Chrome);
            self.hit(rect(0.0, 0.0, RAIL, HEAD), Hit::Home);
            for (r, h) in spots {
                self.hit(r, h);
            }
        }
    }

    fn draw_flyout(&mut self) {
        const C: f32 = 60.0;
        let o: Rect = rect(RAIL + 10.0, HEAD + 10.0, C * 3.0 + 4.0, C * 2.0 + 4.0);
        let l = &mut self.scene.ui;
        l.frame(rect(o.x + 8.0, o.y + 8.0, o.w, o.h), 2.0, LIME, INK);
        l.frame(o, 2.0, PAPER, INK);
        let mut spots = vec![(o.grow(6.0), Hit::Chrome)];
        for i in 0..3u8 {
            let x = o.x + 2.0 + i as f32 * C;
            let a = rect(x, o.y + 2.0, C, C);
            let b = rect(x, o.y + 2.0 + C, C, C);
            if i == self.colour {
                l.frame(a.grow(-8.0), 2.0, PAPER, INK);
            }
            l.fill(a.grow(-14.0), INKS[i as usize]);
            if i == self.nib {
                l.frame(b.grow(-8.0), 2.0, PAPER, INK);
            }
            let y = b.y + C / 2.0;
            l.line(x + 20.0, y, x + C - 20.0, y, NIBS[i as usize] * 2.6, INKS[self.colour as usize]);
            spots.push((a, Hit::Colour(i)));
            spots.push((b, Hit::Nib(i)));
        }
        l.fill(rect(o.x + 2.0, o.y + 2.0 + C, C * 3.0, 1.0), LINE);
        for (r, h) in spots {
            self.hit(r, h);
        }
    }
}

// Icons are polylines on a 24-unit square.
pub(crate) type Icon = &'static [&'static [[f32; 2]]];
pub(crate) const PEN: Icon = &[&[[4., 20.], [5., 15.], [16., 4.], [20., 8.], [9., 19.], [4., 20.]], &[[13., 7.], [17., 11.]]];
pub(crate) const HIGHLIGHT: Icon = &[&[[4., 21.], [20., 21.]], &[[8., 16.], [9., 12.], [16., 4.], [21., 8.], [14., 16.], [8., 16.]]];
pub(crate) const ERASE: Icon = &[&[[9., 20.], [20., 20.]], &[[9., 20.], [4., 14.], [13., 5.], [20., 12.], [12., 20.]], &[[8.5, 9.5], [15.5, 16.5]]];
pub(crate) const FRAME: Icon = &[&[[4., 5.], [20., 5.], [20., 19.], [4., 19.], [4., 5.]], &[[4., 11.], [10., 11.], [10., 5.]]];
pub(crate) const UNDO: Icon = &[&[[9., 5.], [4., 10.], [9., 15.]], &[[4., 10.], [14., 10.], [17., 10.9], [19., 13.5], [19., 16.5], [17., 19.1], [14., 20.], [11., 20.]]];
pub(crate) const REDO: Icon = &[&[[15., 5.], [20., 10.], [15., 15.]], &[[20., 10.], [10., 10.], [7., 10.9], [5., 13.5], [5., 16.5], [7., 19.1], [10., 20.], [13., 20.]]];
pub(crate) const PLUS: Icon = &[&[[12., 4.], [12., 20.]], &[[4., 12.], [20., 12.]]];
pub(crate) const PLAY: Icon = &[&[[7., 4.], [19., 12.], [7., 20.], [7., 4.]]];

pub(crate) fn draw_icon(l: &mut Layer, icon: Icon, cx: f32, cy: f32, k: f32, c: Rgba) {
    for s in icon {
        let p: Vec<_> = s.iter().map(|p| [cx + (p[0] - 12.0) * k, cy + (p[1] - 12.0) * k]).collect();
        l.path(&p, 1.8, c);
    }
}
