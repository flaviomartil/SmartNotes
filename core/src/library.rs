//! The library: a drawer of folders on the left, notes on the right.
use crate::app::*;
use crate::draw::{rect, Camera, Face, Rect, EDGE};
use crate::icons::*;
use crate::store::{self, View};
use crate::theme::*;

/// The drawer, open and closed.
const OPEN: f32 = 272.0;
const SHUT: f32 = 72.0;
/// Where the notes start, under the big title.
const TOP: f32 = 168.0;

impl App {
    fn shut(&self) -> f32 {
        if self.w < 600.0 { 0.0 } else { SHUT }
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
        s.under.fill(rect(0.0, 0.0, self.w, self.h), BASE);
        let shown = self.shown();
        let over = self.drawer_over();
        let wide = self.shut() + (OPEN - self.shut()) * self.drawn.now(self.now);
        let left = if over { self.shut() } else { wide };
        let area = rect(left, TOP, self.w - left, self.h - TOP);
        if shown.is_empty() {
            self.draw_empty(area);
        } else {
            match self.shelf.view {
                View::Grid => self.draw_grid(&shown, area),
                View::List => self.draw_list(&shown, area),
                View::Blocks => self.draw_blocks(&shown, area),
            }
        }
        self.draw_top(left, shown.len());
        if self.picked.is_some() {
            self.draw_actions(left);
        } else if self.section != Section::Trash {
            let b = rect(self.w - 100.0, self.h - 100.0, 64.0, 64.0);
            let l = &mut self.scene.ui;
            l.block(b, 18.0);
            l.round(b, 18.0, 0.0, INK, INK);
            icon(l, PLUS, b.x + 32.0, b.y + 32.0, 1.2, LIME);
            self.hit(b, Hit::New);
        }
        if over {
            let k = self.drawn.now(self.now);
            if k > 0.0 {
                let all = rect(0.0, 0.0, self.w, self.h);
                self.scene.ui.fill(all, alpha(INK, 0.35 * k));
                self.hit(all, Hit::Drawer);
            }
        }
        if wide > 1.0 {
            self.draw_side(wide);
        }
    }

    /// Whether there's room for the view switch in the bar.
    pub(crate) fn switches(&self) -> bool {
        self.w >= 700.0 && self.section != Section::Trash
    }

    fn draw_empty(&mut self, area: Rect) {
        self.tall = 0.0;
        let (head, sub) = match self.section {
            _ if !self.search.trim().is_empty() => ("Nothing found", "Search looks at names and typed text."),
            Section::Trash => ("Trash is empty", ""),
            Section::Starred => ("No favorites yet", "Hold a note to add it."),
            _ => ("No notes", "Tap + to start one."),
        };
        let (cx, cy) = (area.x + area.w / 2.0, area.y + area.h * 0.36);
        let l = &mut self.scene.mid;
        l.text_mid(&mut self.scene.text, Face::Regular, 21.0, cx, cy, SOFT, head);
        l.text_mid(&mut self.scene.text, Face::Regular, 16.0, cx, cy + 30.0, IDLE, sub);
    }

    fn draw_side(&mut self, w: f32) {
        const H: f32 = 52.0;
        let h = self.h;
        let live = |f: &dyn Fn(&crate::model::Note) -> bool| self.notes.iter().filter(|n| f(n)).count();
        let mut rows = vec![
            (NOTE, INK, "All notes".to_string(), live(&|n| n.trashed.is_none()), Section::All),
            (STAR, INK, "Favorites".to_string(), live(&|n| n.trashed.is_none() && n.starred), Section::Starred),
            (TRASH, INK, "Trash".to_string(), live(&|n| n.trashed.is_some()), Section::Trash),
        ];
        for f in &self.shelf.folders {
            rows.push((FOLDER, mix(f.color, INK, 0.12), f.name.clone(), live(&|n| n.trashed.is_none() && n.folder == Some(f.id)), Section::Folder(f.id)));
        }
        let over = self.drawer_over() && w > SHUT;
        let names = w > OPEN * 0.8;
        let l = &mut self.scene.ui;
        if over {
            l.shadow(rect(0.0, 0.0, w, h), 0.0, 24.0, alpha(INK, 0.2));
        }
        l.fill(rect(0.0, 0.0, w, h), BASE);
        l.fill(rect(w - EDGE, 0.0, EDGE, h), INK);
        icon(l, LIST, 36.0, HEAD / 2.0, 1.0, INK);
        self.hit(rect(0.0, 0.0, w, h), Hit::Chrome);
        self.hit(rect(12.0, 8.0, 48.0, 48.0), Hit::Drawer);
        let mut y = HEAD + 8.0;
        for (i, (glyph, color, name, n, section)) in rows.into_iter().enumerate() {
            // Folders come after a line.
            if i == 3 {
                self.scene.ui.fill(rect(24.0, y + 8.0, w - 48.0, 1.0), LINE);
                y += 17.0;
            }
            if y + H > h {
                return;
            }
            let c = rect(10.0, y + 2.0, w - 20.0, H - 4.0);
            let on = self.section == section;
            let l = &mut self.scene.ui;
            if on {
                l.chosen(c, 14.0);
            }
            icon(l, glyph, 36.0, y + H / 2.0, 0.95, color);
            if names {
                let t = &mut self.scene.text;
                let face = if on { Face::SemiBold } else { Face::Regular };
                let name = t.fit(face, 17.0, &name, w - 130.0);
                l.text(t, face, 17.0, 68.0, y + 32.0, INK, &name);
                let n = n.to_string();
                let nw = t.width(Face::Regular, 15.0, &n);
                l.text(t, face, 15.0, w - 30.0 - nw, y + 31.0, if on { INK } else { SOFT }, &n);
            }
            self.hit(c, Hit::Section(section));
            y += H;
        }
        if y + H <= h {
            let l = &mut self.scene.ui;
            icon(l, PLUS, 36.0, y + H / 2.0, 0.8, SOFT);
            if names {
                l.text(&mut self.scene.text, Face::Regular, 17.0, 68.0, y + 32.0, SOFT, "New folder");
            }
            self.hit(rect(10.0, y + 2.0, w - 20.0, H - 4.0), Hit::NewFolder);
        }
    }

    /// The bar at the top, and the big title that scrolls away under it.
    fn draw_top(&mut self, left: f32, count: usize) {
        let w = self.w;
        let typing = matches!(&self.typing, Some(t) if t.field == Field::Search);
        let searching = typing || !self.search.is_empty();
        let (title, sub) = match (&self.picked, self.section) {
            (Some(p), _) => (format!("{} selected", p.len()), None),
            _ if searching => ("Search".into(), Some(count)),
            (_, Section::All) => ("All notes".into(), Some(count)),
            (_, Section::Starred) => ("Favorites".into(), Some(count)),
            (_, Section::Trash) => ("Trash".into(), Some(count)),
            (_, Section::Folder(f)) => (self.shelf.folders.iter().find(|o| o.id == f).map_or(String::new(), |f| f.name.clone()), Some(count)),
        };
        let switches = self.switches();
        let t = &mut self.scene.text;
        let cx = (left + w) / 2.0;
        let gone = (self.scroll_y / 60.0).clamp(0.0, 1.0);
        let l = &mut self.scene.mid;
        l.text_mid(t, Face::SemiBold, 38.0, cx, 112.0 - self.scroll_y, INK, &title);
        if let Some(n) = sub {
            let s = if n == 1 { "1 note".into() } else { format!("{n} notes") };
            l.text_mid(t, Face::Regular, 15.0, cx, 138.0 - self.scroll_y, SOFT, &s);
        }

        let l = &mut self.scene.ui;
        l.fill(rect(left, 0.0, w - left, HEAD), alpha(BASE, gone));
        let mut spots = Vec::new();
        let mut x = left + if left < SHUT { 60.0 } else { 12.0 };
        if left < SHUT {
            icon(l, LIST, 36.0, HEAD / 2.0, 1.0, INK);
            spots.push((rect(12.0, 8.0, 48.0, 48.0), Hit::Drawer));
        }
        if self.picked.is_some() {
            icon(l, CLOSE, x + 24.0, HEAD / 2.0, 0.85, INK);
            spots.push((rect(x, 8.0, 48.0, 48.0), Hit::DoneSelecting));
            x += 56.0;
        } else if searching {
            let b = rect(x, 8.0, w - x - 16.0, 48.0);
            l.round(b, 14.0, EDGE, PAPER, INK);
            icon(l, SEARCH, b.x + 26.0, b.y + 24.0, 0.85, SOFT);
            let (s, c) = if self.search.is_empty() { ("Search notes", IDLE) } else { (self.search.as_str(), INK) };
            let s = t.fit(Face::Regular, 18.0, s, b.w - 110.0);
            let end = l.text(t, Face::Regular, 18.0, b.x + 50.0, b.y + 30.0, c, &s);
            if typing {
                let at = if self.search.is_empty() { b.x + 48.0 } else { end + 1.0 };
                l.fill(rect(at, b.y + 13.0, 2.0, 22.0), COBALT);
            }
            icon(l, CLOSE, b.right() - 26.0, b.y + 24.0, 0.65, SOFT);
            spots.push((b, Hit::Search));
            spots.push((rect(b.right() - 48.0, b.y, 48.0, 48.0), Hit::Dismiss));
        } else {
            let mut at = w - 8.0;
            let mut buttons = vec![(MORE, Hit::Menu(Menu::Sort)), (SEARCH, Hit::Search)];
            if self.section == Section::Trash {
                buttons = vec![(MORE, Hit::Menu(Menu::Bin))];
            }
            for (glyph, hit) in buttons {
                at -= 52.0;
                icon(l, glyph, at + 24.0, HEAD / 2.0, 0.95, INK);
                spots.push((rect(at, 8.0, 48.0, 48.0), hit));
            }
            if switches {
                let all = [(GRID, View::Grid), (LIST, View::List), (CUBE, View::Blocks)];
                let b = rect(at - 156.0, 11.0, 144.0, 42.0);
                l.round(b, 14.0, EDGE, PAPER, INK);
                for (i, (glyph, view)) in all.into_iter().enumerate() {
                    let c = rect(b.x + i as f32 * 48.0, b.y, 48.0, b.h);
                    if self.shelf.view == view {
                        l.chosen(c, 14.0);
                    }
                    icon(l, glyph, c.x + 24.0, c.y + 21.0, 0.8, INK);
                    spots.push((c, Hit::Look(view)));
                }
            }
        }
        if !searching {
            l.text(t, Face::SemiBold, 20.0, x + 12.0, HEAD / 2.0 + 7.0, alpha(INK, gone), &title);
        }
        self.hit(rect(left, 0.0, w - left, HEAD), Hit::Chrome);
        for (r, h) in spots {
            self.hit(r, h);
        }
    }

    /// What can be done with the picked notes.
    fn draw_actions(&mut self, left: f32) {
        let bar = rect(left + (self.w - left - 360.0) / 2.0, self.h - 92.0, 360.0, 72.0);
        self.scene.ui.raised(bar, 18.0, PAPER);
        self.hit(bar, Hit::Chrome);
        let all = [(STAR, "Favorite", Hit::StarPicked), (FOLDER, "Move", Hit::MovePicked), (TRASH, "Delete", Hit::TrashPicked)];
        for (i, (glyph, name, hit)) in all.into_iter().enumerate() {
            let c = rect(bar.x + i as f32 * 120.0, bar.y, 120.0, 72.0);
            let l = &mut self.scene.ui;
            icon(l, glyph, c.x + 60.0, c.y + 28.0, 0.95, INK);
            l.text_mid(&mut self.scene.text, Face::Regular, 14.0, c.x + 60.0, c.y + 59.0, INK, name);
            self.hit(c.grow(-4.0), hit);
        }
    }

    /// The tick a note wears while several are being picked.
    fn draw_tick(&mut self, i: usize, x: f32, y: f32) {
        let Some(p) = &self.picked else { return };
        let on = p.contains(&i);
        let l = &mut self.scene.mid;
        l.round(rect(x, y, 28.0, 28.0), 8.0, EDGE, if on { LIME } else { PAPER }, if on { INK } else { SOFT });
        if on {
            icon(l, CHECK, x + 14.0, y + 14.0, 0.65, INK);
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
        let pad = 28.0;
        let cols = (((area.w - 2.0 * pad + GAP) / (176.0 + GAP)) as usize).max(2);
        let w = ((area.w - 2.0 * pad + GAP) / cols as f32 - GAP).floor();
        let thumb = (w * 1.2).floor();
        let h = thumb + 60.0;
        let rows = shown.len().div_ceil(cols);
        self.tall = area.y + rows as f32 * (h + GAP) + 100.0;
        for (k, &i) in shown.iter().enumerate() {
            let c = rect(area.x + pad + (k % cols) as f32 * (w + GAP), area.y + (k / cols) as f32 * (h + GAP) - self.scroll_y, w, h);
            if c.y > self.h || c.bottom() < 0.0 {
                continue;
            }
            let picked = self.picked.as_ref().is_some_and(|p| p.contains(&i));
            let popped = picked || matches!(self.pressed, Some((_, Hit::Card(k), ..)) if k == i);
            let up = if popped { 3.0 } else { 0.0 };
            let r = rect(c.x - up, c.y - up, w, thumb);
            let l = &mut self.scene.under;
            l.round(rect(r.x + 18.0, r.y - 9.0, 34.0, 24.0), 6.0, EDGE, self.notes[i].color, INK);
            if popped {
                l.block(r, 10.0);
            }
            self.mini(i, 0, r, false);
            let caption = self.caption(i);
            let n = &self.notes[i];
            let l = &mut self.scene.mid;
            let t = &mut self.scene.text;
            l.crop(r, 10.0, BASE, INK, popped);
            let name = t.fit(Face::SemiBold, 16.0, &n.name, w - 30.0);
            let end = l.text(t, Face::SemiBold, 16.0, c.x + 2.0, c.y + thumb + 27.0, INK, &name);
            if n.starred {
                icon(l, STAR, end + 14.0, c.y + thumb + 20.0, 0.55, INK);
            }
            l.text(t, Face::Regular, 14.0, c.x + 2.0, c.y + thumb + 48.0, SOFT, &caption);
            self.draw_tick(i, r.x + 12.0, r.y + 12.0);
            self.hit(c, Hit::Card(i));
        }
    }

    fn draw_list(&mut self, shown: &[usize], area: Rect) {
        const H: f32 = 84.0;
        self.tall = area.y + shown.len() as f32 * H + 120.0;
        // One white sheet behind all of them.
        let sheet = rect(area.x + 20.0, area.y - self.scroll_y, area.w - 40.0, shown.len() as f32 * H + 16.0);
        self.scene.under.round(sheet, 14.0, EDGE, PAPER, INK);
        for (k, &i) in shown.iter().enumerate() {
            let c = rect(sheet.x, sheet.y + 8.0 + k as f32 * H, sheet.w, H);
            if c.y > self.h || c.bottom() < 0.0 {
                continue;
            }
            let picked = self.picked.as_ref().is_some_and(|p| p.contains(&i));
            if picked {
                self.scene.under.chosen(rect(c.x + 8.0, c.y + 2.0, c.w - 16.0, H - 4.0), 12.0);
            }
            let r = rect(c.x + 20.0, c.y + 11.0, 54.0, 62.0);
            self.mini(i, 0, r, false);
            let caption = self.caption(i);
            let n = &self.notes[i];
            let folder = self.shelf.folders.iter().find(|f| Some(f.id) == n.folder).map_or("", |f| &f.name);
            let l = &mut self.scene.mid;
            let t = &mut self.scene.text;
            l.crop(r, 6.0, if picked { LIME } else { PAPER }, INK, false);
            if k > 0 && !picked {
                l.fill(rect(c.x + 94.0, c.y, c.w - 118.0, 1.0), LINE);
            }
            let name = t.fit(Face::SemiBold, 18.0, &n.name, c.w * 0.5);
            let end = l.text(t, Face::SemiBold, 18.0, c.x + 94.0, c.y + 38.0, INK, &name);
            if n.starred {
                icon(l, STAR, end + 16.0, c.y + 32.0, 0.6, INK);
            }
            l.text(t, Face::Regular, 15.0, c.x + 94.0, c.y + 62.0, if picked { INK } else { SOFT }, &caption);
            if self.picked.is_none() {
                let fw = t.width(Face::Regular, 15.0, folder);
                l.text(t, Face::Regular, 15.0, c.right() - 28.0 - fw, c.y + 48.0, SOFT, folder);
            }
            self.draw_tick(i, c.right() - 56.0, c.y + 28.0);
            self.hit(c, Hit::Card(i));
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
        // They rise one after another.
        let rise = |n: usize| (self.rise.now(self.now) * 1.6 - 0.6 * n as f32 / count as f32).clamp(0.0, 1.0);
        let high: Vec<f32> = shown.iter().enumerate().map(|(n, &i)| top * rise(n) * (0.14 + 0.86 * much(i) / most)).collect();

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
            l.round(b, 8.0, EDGE, if picked { LIME } else { PAPER }, INK);
            l.text_mid(t, Face::SemiBold, 15.0, p[0], p[1] + 5.0, INK, &name);
            self.hit(b.grow(6.0), Hit::Card(n));
        }
    }
}
