//! The home screen: every note is a block, taller the better you know it.
use crate::app::{App, Area, Hit, HEAD, RAIL};
use crate::draw::{rect, Camera, Face};
use crate::model::State;
use crate::paper::{draw_icon, state_color, PLUS};
use crate::theme::*;

const PANEL: f32 = 372.0;

impl App {
    pub(crate) fn draw_home(&mut self) {
        let (w, h) = (self.w, self.h);
        for l in [&mut self.scene.under, &mut self.scene.live, &mut self.scene.live_marker, &mut self.scene.over, &mut self.scene.ink, &mut self.scene.marker] {
            l.clear(1.0, false);
        }
        self.scene.ink_rev += 1;
        self.scene.camera = Camera { x: 0.0, y: 0.0, zoom: 1.0 };
        let wide = w > 820.0;
        let px = if wide { w - PANEL } else { w };
        self.draw_blocks(px);
        if wide {
            self.draw_panel(px);
        }

        let l = &mut self.scene.ui;
        let t = &mut self.scene.text;
        l.fill(rect(0.0, 0.0, RAIL, h), PAPER);
        l.fill(rect(0.0, 0.0, RAIL, HEAD), INK);
        l.text_mid(t, Face::SemiBold, 30.0, RAIL / 2.0, 43.0, LIME, "S");
        draw_icon(l, PLUS, RAIL / 2.0, HEAD + 34.0, 1.15, INK);
        l.fill(rect(0.0, HEAD + 67.0, RAIL, 1.0), LINE);
        l.fill(rect(RAIL - 2.0, 0.0, 2.0, h), INK);
        self.hit(rect(0.0, HEAD, RAIL, 68.0), Hit::New);
    }

    fn draw_blocks(&mut self, right: f32) {
        let cols = 3usize;
        let rows = self.notes.len().div_ceil(cols).max(2);
        let area = rect(RAIL, HEAD, right - RAIL, self.h - HEAD);
        const PITCH: f32 = 1.3;
        let span = (cols + rows) as f32 * PITCH;
        // Half-width of one block, so the whole grid and the tallest block fit.
        let u = (area.w * 0.9 / span).min((area.h - 60.0) / (span * 0.55 + 1.9)).min(96.0);
        let v = u * 0.54;
        let tall = u * 1.5;
        let ox = area.x + area.w / 2.0 - (cols as f32 - rows as f32) * PITCH * u / 2.0;
        let oy = area.y + (area.h - span * v + tall) / 2.0;
        let at = |i: f32, j: f32, z: f32| [ox + (i - j) * u, oy + (i + j) * v - z];

        let l = &mut self.scene.ui;
        let mut order: Vec<usize> = (0..cols * rows).collect();
        order.sort_by_key(|n| n % cols + n / cols);
        let pad = (PITCH - 1.0) / 2.0;
        for &n in &order {
            let (i, j) = ((n % cols) as f32 * PITCH + pad, (n / cols) as f32 * PITCH + pad);
            l.face(at(i, j, 0.0), [u, v], [-u, v], 1.0, PAPER, LINE);
        }
        let mut tags = Vec::new();
        for &n in order.iter().filter(|&&n| n < self.notes.len()) {
            let note = &self.notes[n];
            let k = ((self.now - self.entered - 0.04 * (n % cols + n / cols) as f64) / 0.6).clamp(0.0, 1.0) as f32;
            let z = (tall * (0.14 + 0.86 * note.mastery)) * (1.0 - (1.0 - k).powi(4));
            let (i, j) = ((n % cols) as f32 * PITCH + pad, (n / cols) as f32 * PITCH + pad);
            let c = note.color;
            let (top, left, front) = (at(i, j, z), at(i, j + 1.0, z), at(i + 1.0, j + 1.0, z));
            l.face(left, [u, v], [0.0, z], 0.0, mix(c, INK, 0.2), INK);
            l.face(front, [u, -v], [0.0, z], 0.0, mix(c, INK, 0.42), INK);
            l.face(top, [u, v], [-u, v], 0.0, c, INK);
            let hex = [top, at(i + 1.0, j, z), at(i + 1.0, j, 0.0), at(i + 1.0, j + 1.0, 0.0), at(i, j + 1.0, 0.0), left];
            for k in 0..6 {
                l.path(&[hex[k], hex[(k + 1) % 6]], 2.0, INK);
            }
            l.path(&[left, front, hex[1]], 2.0, INK);
            l.path(&[front, hex[3]], 2.0, INK);
            self.hits.push((Area::Hex(hex), Hit::Block(n)));
            tags.push((n, at(i + 0.5, j + 0.5, z)));
        }
        for (n, p) in tags {
            let picked = n == self.selected;
            let t = &mut self.scene.text;
            let name = &self.notes[n].name;
            let w = t.width(Face::SemiBold, 15.0, name) + 24.0;
            let b = rect(p[0] - w / 2.0, p[1] - 15.0, w, 30.0);
            l.frame(b, 2.0, if picked { INK } else { PAPER }, INK);
            l.text_mid(t, Face::SemiBold, 15.0, p[0], p[1] + 5.0, if picked { PAPER } else { INK }, name);
        }
    }

    fn draw_panel(&mut self, x: f32) {
        let h = self.h;
        let note = &self.notes[self.selected];
        let l = &mut self.scene.ui;
        let t = &mut self.scene.text;
        l.fill(rect(x, 0.0, PANEL, h), PAPER);
        l.fill(rect(x, 0.0, 2.0, h), INK);
        let (left, right) = (x + 34.0, x + PANEL - 34.0);
        l.text(t, Face::SemiBold, 40.0, left, 104.0, INK, &note.name);
        let qs: Vec<_> = note.alive().map(|q| (note.state(q), note.lines(q).is_empty())).collect();
        let look = qs.iter().filter(|q| q.0 == State::Wrong).count();
        let open = qs.iter().filter(|q| q.0 != State::Right).count();
        let sub = match (qs.len(), look, open) {
            (0, ..) => "No questions yet".into(),
            (_, 0, 0) => "All solved".into(),
            (_, 0, n) => format!("{n} to finish"),
            (_, 1, _) => "1 line to look at".into(),
            (_, n, _) => format!("{n} lines to look at"),
        };
        l.text(t, Face::Regular, 18.0, left, 138.0, SOFT, &sub);
        let mut y = 172.0;
        for (i, (state, blank)) in qs.iter().enumerate() {
            if y + 56.0 > h - 130.0 {
                break;
            }
            l.fill(rect(left, y, right - left, 1.0), LINE);
            l.frame(rect(left, y + 18.0, 20.0, 20.0), 2.0, if *state == State::Unread { PAPER } else { state_color(*state) }, if *state == State::Unread { IDLE } else { state_color(*state) });
            l.text(t, Face::Regular, 18.0, left + 36.0, y + 34.0, INK, &format!("Question {}", i + 1));
            let word = match state {
                State::Right => "Solved",
                State::Wrong => "Look again",
                _ if *blank => "Not started",
                _ => "In progress",
            };
            let ww = t.width(Face::Regular, 16.0, word);
            l.text(t, Face::Regular, 16.0, right - ww, y + 34.0, SOFT, word);
            y += 56.0;
        }
        l.fill(rect(left, y, right - left, 1.0), LINE);
        let b = rect(left, h - 34.0 - 64.0 - 8.0, right - left - 8.0, 64.0);
        l.fill(rect(b.x + 8.0, b.y + 8.0, b.w, b.h), LIME);
        l.fill(b, INK);
        l.text_mid(t, Face::SemiBold, 20.0, b.x + b.w / 2.0, b.y + 39.0, PAPER, "Open");
        self.hit(b.grow(6.0), Hit::Open);
    }
}
