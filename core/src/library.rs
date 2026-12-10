//! The library: folders on the left, notes on the right.
use crate::app::*;
use crate::draw::{rect, Camera, Face, Rect};
use crate::icons::*;
use crate::store::{self, View};
use crate::theme::*;

const BAR: f32 = 64.0;

impl App {
    fn side_w(&self) -> f32 {
        if self.w < 900.0 { RAIL } else { 232.0 }
    }

    pub(crate) fn draw_library(&mut self) {
        let d = self.scene.density;
        let s = &mut self.scene;
        for l in [&mut s.live, &mut s.live_marker, &mut s.over, &mut s.ink, &mut s.marker] {
            l.clear(d, false);
        }
        s.under.clear(d, true);
        s.mid.clear(d, true);
        s.ink_rev += 1;
        s.night = false;
        s.camera = Camera { x: 0.0, y: 0.0, zoom: 1.0 };
        s.under.fill(rect(0.0, 0.0, self.w, self.h), PAPER);
        let shown = self.shown();
        let left = self.side_w();
        let area = rect(left, HEAD, self.w - left, self.h - HEAD);
        if shown.is_empty() {
            self.draw_empty(area);
        } else {
            match self.shelf.view {
                View::Grid => self.draw_grid(&shown, area),
                View::List => self.draw_list(&shown, area),
                View::Blocks => self.draw_blocks(&shown, area),
            }
        }
        self.draw_side(left);
        self.draw_top(left);
        if self.section != Section::Trash && self.picked.is_none() {
            let b = rect(self.w - 104.0, self.h - 104.0, 68.0, 68.0);
            let l = &mut self.scene.ui;
            l.frame(rect(b.x + 8.0, b.y + 8.0, b.w, b.h), 2.0, LIME, INK);
            l.fill(b, INK);
            icon(l, PLUS, b.x + 34.0, b.y + 34.0, 1.3, LIME);
            self.hit(b.grow(8.0), Hit::New);
        }
    }

    fn draw_empty(&mut self, area: Rect) {
        self.tall = 0.0;
        let (head, sub) = match self.section {
            _ if !self.search.trim().is_empty() => ("Nothing found", "Search looks at names and typed text."),
            Section::Trash => ("Trash is empty", ""),
            Section::Starred => ("No favorites yet", "Hold a note to add it."),
            _ => ("No notes here", "Tap + to start one."),
        };
        let (cx, cy) = (area.x + area.w / 2.0, area.y + area.h * 0.42);
        let l = &mut self.scene.mid;
        l.text_mid(&mut self.scene.text, Face::SemiBold, 30.0, cx, cy, INK, head);
        l.text_mid(&mut self.scene.text, Face::Regular, 18.0, cx, cy + 34.0, SOFT, sub);
    }

    fn draw_side(&mut self, w: f32) {
        let h = self.h;
        let wide = w > RAIL;
        let live = |f: &dyn Fn(&crate::model::Note) -> bool| self.notes.iter().filter(|n| f(n)).count();
        let mut rows = vec![
            (NOTE, None, "All notes".to_string(), live(&|n| n.trashed.is_none()), Section::All),
            (STAR, None, "Favorites".to_string(), live(&|n| n.trashed.is_none() && n.starred), Section::Starred),
        ];
        for f in &self.shelf.folders {
            rows.push((FOLDER, Some(f.color), f.name.clone(), live(&|n| n.trashed.is_none() && n.folder == Some(f.id)), Section::Folder(f.id)));
        }
        let gone = (TRASH, None, "Trash".to_string(), live(&|n| n.trashed.is_some()), Section::Trash);
        let l = &mut self.scene.ui;
        l.fill(rect(0.0, 0.0, w, h), PAPER);
        l.fill(rect(0.0, 0.0, w, HEAD), INK);
        l.text_mid(&mut self.scene.text, Face::SemiBold, 30.0, RAIL / 2.0, 43.0, LIME, "S");
        if wide {
            l.text(&mut self.scene.text, Face::SemiBold, 21.0, RAIL - 8.0, 40.0, PAPER, "SmartNotes");
        }
        self.hit(rect(0.0, 0.0, w, h), Hit::Chrome);
        const H: f32 = 54.0;
        let count = rows.len();
        let spots = rows.into_iter().enumerate().map(|(i, r)| (HEAD + i as f32 * H, r)).chain([(h - H, gone)]);
        for (y, (glyph, color, name, n, section)) in spots.collect::<Vec<_>>() {
            if y + H > h - H && section != Section::Trash {
                continue;
            }
            let c = rect(0.0, y, w, H);
            let on = self.section == section;
            let l = &mut self.scene.ui;
            if on {
                l.fill(c, LIME);
            }
            if section == Section::Trash {
                l.fill(rect(0.0, y, w, 1.0), LINE);
            } else {
                l.fill(rect(0.0, y + H - 1.0, w, 1.0), if on { INK } else { LINE });
            }
            match color {
                Some(color) => l.frame(rect(25.0, y + 16.0, 22.0, 22.0), 2.0, color, INK),
                None => icon(l, glyph, 36.0, y + H / 2.0, 1.0, INK),
            }
            if wide {
                let t = &mut self.scene.text;
                let face = if on { Face::SemiBold } else { Face::Regular };
                let name = t.fit(face, 18.0, &name, w - 120.0);
                l.text(t, face, 18.0, RAIL - 8.0, y + 33.0, INK, &name);
                let n = n.to_string();
                let nw = t.width(Face::Regular, 15.0, &n);
                l.text(t, Face::Regular, 15.0, w - 22.0 - nw, y + 32.0, SOFT, &n);
            }
            self.hit(c, Hit::Section(section));
        }
        let y = HEAD + count as f32 * H;
        if y + H <= h - H {
            let l = &mut self.scene.ui;
            icon(l, PLUS, 36.0, y + H / 2.0, 0.85, SOFT);
            if wide {
                l.text(&mut self.scene.text, Face::Regular, 18.0, RAIL - 8.0, y + 33.0, SOFT, "New folder");
            }
            self.hit(rect(0.0, y, w, H), Hit::NewFolder);
        }
        self.scene.ui.fill(rect(w - 2.0, 0.0, 2.0, h), INK);
    }

    fn draw_top(&mut self, left: f32) {
        let w = self.w;
        let title = match (&self.picked, self.section) {
            (Some(p), _) => format!("{} selected", p.len()),
            (_, Section::All) => "All notes".into(),
            (_, Section::Starred) => "Favorites".into(),
            (_, Section::Trash) => "Trash".into(),
            (_, Section::Folder(f)) => self.shelf.folders.iter().find(|o| o.id == f).map_or(String::new(), |f| f.name.clone()),
        };
        let typing = matches!(&self.typing, Some(t) if t.field == Field::Search);
        let picking = self.picked.is_some();
        let l = &mut self.scene.ui;
        l.fill(rect(left, 0.0, w - left, BAR), if picking { LIME } else { PAPER });
        l.fill(rect(left, BAR - 2.0, w - left, 2.0), INK);
        l.text(&mut self.scene.text, Face::SemiBold, 25.0, left + 28.0, 41.0, INK, &title);
        let mut spots = Vec::new();
        let mut x = w;
        if picking {
            for (glyph, hit) in [(CLOSE, Hit::DoneSelecting), (TRASH, Hit::TrashPicked), (FOLDER, Hit::MovePicked), (STAR, Hit::StarPicked)] {
                x -= 60.0;
                icon(l, glyph, x + 30.0, 31.0, 1.05, INK);
                spots.push((rect(x, 0.0, 60.0, BAR), hit));
            }
        } else if self.section == Section::Trash {
            let b = rect(w - 168.0, 12.0, 144.0, 40.0);
            l.frame(b, 1.0, PAPER, INK);
            l.text_mid(&mut self.scene.text, Face::Regular, 17.0, b.x + 72.0, b.y + 26.0, INK, "Empty Trash");
            spots.push((b, Hit::EmptyTrash));
        } else {
            for (glyph, view) in [(CUBE, View::Blocks), (LIST, View::List), (GRID, View::Grid)] {
                x -= 56.0;
                if self.shelf.view == view {
                    l.fill(rect(x, 0.0, 56.0, BAR - 2.0), LIME);
                }
                icon(l, glyph, x + 28.0, 31.0, 1.0, INK);
                spots.push((rect(x, 0.0, 56.0, BAR), Hit::Look(view)));
            }
            l.fill(rect(x, 0.0, 1.0, BAR - 2.0), LINE);
            x -= 56.0;
            icon(l, SORT, x + 28.0, 31.0, 1.0, INK);
            spots.push((rect(x, 0.0, 56.0, BAR), Hit::Menu(Menu::Sort)));
            let fw = (x - left - 240.0).clamp(120.0, 300.0);
            let b = rect(x - fw - 8.0, 12.0, fw, 40.0);
            l.frame(b, if typing { 2.0 } else { 1.0 }, PAPER, if typing { INK } else { IDLE });
            icon(l, SEARCH, b.x + 22.0, b.y + 20.0, 0.85, SOFT);
            let t = &mut self.scene.text;
            let empty = self.search.is_empty();
            let (s, c) = if empty && !typing { ("Search", SOFT) } else { (self.search.as_str(), INK) };
            let s = t.fit(Face::Regular, 18.0, s, fw - 84.0);
            let end = l.text(t, Face::Regular, 18.0, b.x + 42.0, b.y + 26.0, c, &s);
            if typing {
                l.fill(rect(end + 1.0, b.y + 10.0, 2.0, 20.0), COBALT);
            }
            spots.push((b, Hit::Search));
            if !empty {
                icon(l, CLOSE, b.right() - 20.0, b.y + 20.0, 0.6, SOFT);
                spots.push((rect(b.right() - 44.0, b.y, 44.0, b.h), Hit::Dismiss));
            }
        }
        self.hit(rect(left, 0.0, w - left, BAR), Hit::Chrome);
        for (r, h) in spots {
            self.hit(r, h);
        }
    }

    /// The tick a note wears while several are being picked.
    fn draw_tick(&mut self, i: usize, x: f32, y: f32) {
        let Some(p) = &self.picked else { return };
        let on = p.contains(&i);
        let r = rect(x, y, 32.0, 32.0);
        let l = &mut self.scene.mid;
        l.frame(r, 2.0, if on { LIME } else { PAPER }, INK);
        if on {
            icon(l, CHECK, x + 16.0, y + 16.0, 0.85, INK);
        }
    }

    fn caption(&self, i: usize) -> String {
        let n = &self.notes[i];
        let mut s = store::when(n.edited);
        if n.pages.len() > 1 {
            s += &format!("  ·  {} pages", n.pages.len());
        }
        s
    }

    fn draw_grid(&mut self, shown: &[usize], area: Rect) {
        const GAP: f32 = 28.0;
        let pad = 32.0;
        let cols = (((area.w - 2.0 * pad + GAP) / (212.0 + GAP)) as usize).max(1);
        let w = ((area.w - 2.0 * pad + GAP) / cols as f32 - GAP).floor();
        let thumb = (w * 1.04).floor();
        let h = thumb + 64.0;
        let rows = shown.len().div_ceil(cols);
        self.tall = area.y + pad + rows as f32 * (h + GAP) + 80.0;
        for (k, &i) in shown.iter().enumerate() {
            let c = rect(area.x + pad + (k % cols) as f32 * (w + GAP), area.y + pad + (k / cols) as f32 * (h + GAP) - self.scroll_y, w, h);
            if c.y > self.h || c.bottom() < 0.0 {
                continue;
            }
            let picked = self.picked.as_ref().is_some_and(|p| p.contains(&i));
            let l = &mut self.scene.under;
            l.fill(rect(c.x + 6.0, c.y + 6.0, c.w, c.h), if picked { LIME } else { LINE });
            l.frame(c, 2.0, PAPER, INK);
            self.mini(i, 0, rect(c.x + 2.0, c.y + 2.0, w - 4.0, thumb - 2.0), false);
            let caption = self.caption(i);
            let n = &self.notes[i];
            let l = &mut self.scene.mid;
            let t = &mut self.scene.text;
            l.frame(c, 2.0, [0; 4], INK);
            l.fill(rect(c.x, c.y + thumb, w, 2.0), INK);
            l.frame(rect(c.x, c.y, 44.0, 14.0), 2.0, n.color, INK);
            if n.starred {
                let b = rect(c.right() - 38.0, c.y, 38.0, 38.0);
                l.frame(b, 2.0, LIME, INK);
                icon(l, STAR, b.x + 19.0, b.y + 19.0, 0.8, INK);
            }
            let name = t.fit(Face::SemiBold, 17.0, &n.name, w - 64.0);
            l.text(t, Face::SemiBold, 17.0, c.x + 16.0, c.y + thumb + 29.0, INK, &name);
            l.text(t, Face::Regular, 14.0, c.x + 16.0, c.y + thumb + 50.0, SOFT, &caption);
            if self.picked.is_none() {
                icon(l, MORE, c.right() - 24.0, c.y + thumb + 32.0, 0.8, INK);
            }
            self.draw_tick(i, c.x + 12.0, c.y + 24.0);
            self.hit(c, Hit::Card(i));
            if self.picked.is_none() {
                self.hit(rect(c.right() - 52.0, c.y + thumb, 52.0, 64.0), Hit::Menu(Menu::Note(i)));
            }
        }
    }

    fn draw_list(&mut self, shown: &[usize], area: Rect) {
        const H: f32 = 72.0;
        self.tall = area.y + shown.len() as f32 * H + 120.0;
        for (k, &i) in shown.iter().enumerate() {
            let c = rect(area.x, area.y + k as f32 * H - self.scroll_y, area.w, H);
            if c.y > self.h || c.bottom() < 0.0 {
                continue;
            }
            let r = rect(c.x + 28.0, c.y + 10.0, 50.0, 52.0);
            self.mini(i, 0, r, false);
            let caption = self.caption(i);
            let n = &self.notes[i];
            let folder = self.shelf.folders.iter().find(|f| Some(f.id) == n.folder).map_or("", |f| &f.name);
            let picked = self.picked.as_ref().is_some_and(|p| p.contains(&i));
            if picked {
                self.scene.under.fill(c, mix(LIME, PAPER, 0.6));
            }
            let l = &mut self.scene.mid;
            let t = &mut self.scene.text;
            l.fill(rect(c.x, c.bottom() - 1.0, c.w, 1.0), LINE);
            l.frame(r, 2.0, [0; 4], INK);
            l.fill(rect(r.x - 8.0, r.y, 6.0, r.h), n.color);
            let name = t.fit(Face::SemiBold, 19.0, &n.name, c.w * 0.4);
            let end = l.text(t, Face::SemiBold, 19.0, c.x + 104.0, c.y + 43.0, INK, &name);
            if n.starred {
                icon(l, STAR, end + 22.0, c.y + 36.0, 0.75, INK);
            }
            l.text(t, Face::Regular, 17.0, c.x + c.w * 0.55, c.y + 43.0, SOFT, folder);
            l.text(t, Face::Regular, 17.0, c.x + c.w * 0.72, c.y + 43.0, SOFT, &caption);
            if self.picked.is_none() {
                icon(l, MORE, c.right() - 36.0, c.y + 36.0, 0.9, INK);
            }
            self.draw_tick(i, c.right() - 56.0, c.y + 20.0);
            self.hit(c, Hit::Card(i));
            if self.picked.is_none() {
                self.hit(rect(c.right() - 72.0, c.y, 72.0, H), Hit::Menu(Menu::Note(i)));
            }
        }
    }

    /// Every note is a block, taller the more you've written.
    fn draw_blocks(&mut self, shown: &[usize], area: Rect) {
        let count = shown.len();
        let cols = ((count as f32).sqrt().ceil() as usize).clamp(3, 6);
        let rows = count.div_ceil(cols).max(2);
        const PITCH: f32 = 1.3;
        let span = (cols + rows) as f32 * PITCH;
        let u = (area.w * 0.9 / span).min(((area.h - 60.0) / (span * 0.55 + 1.9)).max(52.0)).min(96.0);
        let v = u * 0.54;
        let top = u * 1.5;
        self.tall = area.y + span * v + top + 120.0;
        let ox = area.x + area.w / 2.0 - (cols as f32 - rows as f32) * PITCH * u / 2.0;
        let oy = area.y + ((area.h - span * v + top) / 2.0).max(top + 40.0) - self.scroll_y;
        let at = |i: f32, j: f32, z: f32| [ox + (i - j) * u, oy + (i + j) * v - z];
        let much = |i: usize| -> f32 { self.notes[i].live_items().map(|s| s.points().len() as f32 + 60.0).sum::<f32>() };
        let most = shown.iter().map(|&i| much(i)).fold(1.0, f32::max);
        let high: Vec<f32> = shown.iter().map(|&i| top * (0.14 + 0.86 * much(i) / most)).collect();

        let l = &mut self.scene.mid;
        let mut order: Vec<usize> = (0..cols * rows).collect();
        order.sort_by_key(|n| n % cols + n / cols);
        let pad = (PITCH - 1.0) / 2.0;
        let spot = |n: usize| ((n % cols) as f32 * PITCH + pad, (n / cols) as f32 * PITCH + pad);
        for &n in &order {
            let (i, j) = spot(n);
            l.face(at(i, j, 0.0), [u, v], [-u, v], 1.0, PAPER, LINE);
        }
        let (mut tags, mut faces) = (Vec::new(), Vec::new());
        for &n in order.iter().filter(|&&n| n < count) {
            let z = high[n];
            let (i, j) = spot(n);
            let c = self.notes[shown[n]].color;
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
            faces.push((hex, shown[n]));
            tags.push((shown[n], at(i + 0.5, j + 0.5, z)));
        }
        for (hex, n) in faces {
            self.hit_hex(hex, Hit::Card(n));
        }
        for (n, p) in tags {
            let picked = self.picked.as_ref().is_some_and(|k| k.contains(&n));
            let t = &mut self.scene.text;
            let name = t.fit(Face::SemiBold, 15.0, &self.notes[n].name, u * 2.0);
            let w = t.width(Face::SemiBold, 15.0, &name) + 24.0;
            let b = rect(p[0] - w / 2.0, p[1] - 15.0, w, 30.0);
            let l = &mut self.scene.mid;
            l.frame(b, 2.0, if picked { INK } else { PAPER }, INK);
            l.text_mid(t, Face::SemiBold, 15.0, p[0], p[1] + 5.0, if picked { PAPER } else { INK }, &name);
            self.hit(b.grow(6.0), Hit::Card(n));
        }
    }
}
