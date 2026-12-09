//! SmartNotes itself: what each pen, finger and button does.
//! Shells call `pointer`, then `frame`, then sleep until `wake`.
use crate::demo::{self, Step};
use crate::draw::{rect, Camera, Rect, Scene};
use crate::model::{Ink, Note, Point, State, Stroke};
use crate::theme::NIBS;
use std::collections::HashMap;

pub const RAIL: f32 = 72.0;
pub const HEAD: f32 = 64.0;
/// Page width in page units. Screens scale to fit it.
pub const PAGE: f32 = 1128.0;
pub const HINT: f32 = 92.0;
const CHROME_BACK: f64 = 1.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Pen,
    Eraser,
    Finger,
    Mouse,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Down,
    Move,
    Up,
    Cancel,
}

/// One touch sample. Positions are in dp, time in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    pub id: i32,
    pub kind: Kind,
    pub phase: Phase,
    pub x: f32,
    pub y: f32,
    pub pressure: f32,
    pub time: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tool {
    Pen,
    Marker,
    Eraser,
    Question,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Home,
    Tool(Tool),
    Colour(u8),
    Nib(u8),
    Undo,
    Redo,
    Replay,
    Question(usize),
    Line(usize, usize),
    Ignore,
    Block(usize),
    Open,
    New,
    /// Covers the paper, does nothing.
    Chrome,
}

#[derive(Clone, Copy)]
pub(crate) enum Area {
    Box(Rect),
    Hex([[f32; 2]; 6]),
}

impl Area {
    fn has(&self, x: f32, y: f32) -> bool {
        match self {
            Area::Box(r) => r.has(x, y),
            Area::Hex(p) => (0..6).all(|i| {
                let (a, b) = (p[i], p[(i + 1) % 6]);
                (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]) >= 0.0
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Screen {
    Home,
    Note(usize),
}

/// A value on its way somewhere.
#[derive(Clone, Copy)]
pub(crate) struct Ease {
    from: f32,
    to: f32,
    start: f64,
    len: f64,
}

impl Ease {
    pub fn at(v: f32) -> Self {
        Ease { from: v, to: v, start: 0.0, len: 0.0 }
    }
    pub fn now(&self, t: f64) -> f32 {
        if t >= self.start + self.len {
            return self.to;
        }
        let k = ((t - self.start) / self.len).clamp(0.0, 1.0) as f32;
        self.from + (self.to - self.from) * (1.0 - (1.0 - k).powi(3))
    }
    pub fn go(&mut self, to: f32, t: f64, len: f64) {
        if self.to != to {
            *self = Ease { from: self.now(t), to, start: t, len };
        }
    }
    pub fn moving(&self, t: f64) -> bool {
        t < self.start + self.len
    }
}

pub(crate) enum Live {
    Draw { points: Vec<Point>, ink: Ink, dy: f32 },
    Erase(Vec<usize>),
    Frame { from: [f32; 2], to: [f32; 2] },
}

/// Opening a hint spreads the page apart below that line.
#[derive(Clone, Copy, Default)]
pub(crate) struct Gap {
    pub q: Option<usize>,
    pub cut: f32,
    pub by: f32,
    frame: Rect,
    push: f32,
}

impl Gap {
    /// How far down something moves while the hint is open.
    pub fn shift(&self, q: Option<usize>, x: f32, y: f32) -> f32 {
        match self.q {
            None => 0.0,
            Some(_) if q == self.q => if y > self.cut { self.by } else { 0.0 },
            _ if y >= self.frame.bottom() && x < self.frame.right() && x >= self.frame.x => self.push,
            _ => 0.0,
        }
    }
    /// Undoes `shift` for a touch. None inside the gap itself.
    fn unshift(&self, note: &Note, x: f32, y: f32) -> Option<f32> {
        if self.q.is_none() {
            return Some(0.0);
        }
        let mut f = self.frame;
        f.h += self.by;
        if !f.has(x, y) {
            return Some(self.shift(note.at(x, y - self.push), x, y - self.push));
        }
        match () {
            _ if y <= self.cut => Some(0.0),
            _ if y < self.cut + self.by => None,
            _ => Some(self.by),
        }
    }
}

struct Player {
    steps: std::vec::IntoIter<Step>,
    at: f64,
    /// Stroke being written, when it started, how long it takes.
    writing: Option<(Stroke, f64, f64)>,
}

#[derive(Default)]
struct Touches {
    down: Vec<(i32, f32, f32)>,
    most: usize,
    moved: f32,
    start: f64,
    speed: [f32; 2],
    last: f64,
}

pub struct App {
    pub w: f32,
    pub h: f32,
    pub screen: Screen,
    pub notes: Vec<Note>,
    pub selected: usize,
    pub tool: Tool,
    pub colour: u8,
    pub nib: u8,
    pub focus: Option<usize>,
    pub scene: Scene,
    pub(crate) hits: Vec<(Area, Hit)>,
    pub(crate) now: f64,
    pub(crate) flyout: bool,
    pub(crate) camera: Camera,
    travel: Option<(Camera, Camera, f64)>,
    pub(crate) chrome: Ease,
    chrome_at: Option<f64>,
    pub(crate) focus_fade: Ease,
    pub(crate) faded: Option<usize>,
    pub(crate) hint: Option<(usize, usize)>,
    pub(crate) hint_open: Ease,
    /// When each question was solved, for its closing animation.
    pub(crate) solved: HashMap<usize, f64>,
    pub(crate) entered: f64,
    pub(crate) live: Option<(i32, Live)>,
    pressed: Option<(i32, Hit, f32, f32)>,
    touches: Touches,
    fling: Option<([f32; 2], f64)>,
    last_pen: f64,
    player: Option<Player>,
    dirty: bool,
    pub(crate) ink_stale: bool,
}

impl App {
    pub fn new(w: f32, h: f32, density: f32) -> Self {
        let mut scene = Scene::new();
        scene.density = density;
        App {
            w,
            h,
            screen: Screen::Home,
            notes: demo::notes(),
            selected: 3,
            tool: Tool::Pen,
            colour: 0,
            nib: 1,
            focus: None,
            scene,
            hits: Vec::new(),
            now: 0.0,
            flyout: false,
            camera: Camera { x: 0.0, y: 0.0, zoom: 1.0 },
            travel: None,
            chrome: Ease::at(1.0),
            chrome_at: None,
            focus_fade: Ease::at(0.0),
            faded: None,
            hint: None,
            hint_open: Ease::at(0.0),
            solved: HashMap::new(),
            entered: 0.0,
            live: None,
            pressed: None,
            touches: Touches::default(),
            fling: None,
            last_pen: -10.0,
            player: None,
            dirty: true,
            ink_stale: true,
        }
    }

    pub fn resize(&mut self, w: f32, h: f32, density: f32) {
        (self.w, self.h, self.scene.density) = (w, h, density);
        self.travel = None;
        self.camera = self.rest();
        self.dirty = true;
    }

    pub fn note(&self) -> Option<&Note> {
        match self.screen {
            Screen::Note(i) => Some(&self.notes[i]),
            Screen::Home => None,
        }
    }

    pub(crate) fn note_mut(&mut self) -> Option<&mut Note> {
        match self.screen {
            Screen::Note(i) => Some(&mut self.notes[i]),
            Screen::Home => None,
        }
    }

    pub fn open(&mut self, i: usize) {
        self.screen = Screen::Note(i);
        self.selected = i;
        self.leave();
        let n = &self.notes[i];
        self.solved = n.alive().filter(|&q| n.solved(q)).map(|q| (q, -10.0)).collect();
        self.camera = self.rest();
    }

    pub fn go_home(&mut self) {
        self.screen = Screen::Home;
        self.leave();
        self.entered = self.now;
    }

    fn leave(&mut self) {
        self.focus = None;
        self.focus_fade = Ease::at(0.0);
        self.hint = None;
        self.hint_open = Ease::at(0.0);
        self.player = None;
        self.live = None;
        self.fling = None;
        self.travel = None;
        self.flyout = false;
        self.chrome = Ease::at(1.0);
        self.chrome_at = None;
        self.touches = Touches::default();
        self.ink_stale = true;
        self.dirty = true;
    }

    // ---- time ----

    /// Advances animations and lays out the next frame.
    pub fn frame(&mut self, now: f64) -> &mut Scene {
        self.now = now;
        self.play();
        if self.chrome_at.is_some_and(|t| now >= t) {
            self.chrome_at = None;
            self.chrome.go(1.0, now, 0.22);
        }
        if self.hint.is_some() && self.hint_open.to == 0.0 && !self.hint_open.moving(now) {
            self.hint = None;
            self.ink_stale = true;
        }
        if let Some((from, to, start)) = self.travel {
            let k = ((now - start) / 0.38).clamp(0.0, 1.0) as f32;
            let e = 1.0 - (1.0 - k).powi(3);
            let m = |a: f32, b: f32| a + (b - a) * e;
            self.camera = Camera { x: m(from.x, to.x), y: m(from.y, to.y), zoom: m(from.zoom, to.zoom) };
            if k >= 1.0 {
                self.travel = None;
            }
        }
        if let Some((v, last)) = self.fling {
            let dt = (now - last).clamp(0.0, 0.05) as f32;
            let v = v.map(|v| v * (-4.5 * dt).exp());
            self.camera.x += v[0] * dt;
            self.camera.y += v[1] * dt;
            self.clamp();
            self.fling = (v[0].hypot(v[1]) > 12.0).then_some((v, now));
        }
        self.dirty = false;
        self.lay_out();
        if std::mem::take(&mut self.scene.text.spilled) {
            self.lay_out();
        }
        &mut self.scene
    }

    /// When the next frame is due. None means nothing will change until input.
    pub fn wake(&self) -> Option<f64> {
        let t = self.now;
        let moving = self.dirty
            || self.chrome.moving(t)
            || self.focus_fade.moving(t)
            || self.hint_open.moving(t)
            || (self.hint.is_some() && self.hint_open.to == 0.0)
            || self.travel.is_some()
            || self.fling.is_some()
            || self.solved.values().any(|s| t < s + 1.2)
            || (self.screen == Screen::Home && t < self.entered + 0.9)
            || self.player.as_ref().is_some_and(|p| p.writing.is_some());
        if moving {
            return Some(t);
        }
        [self.chrome_at, self.player.as_ref().map(|p| p.at)].into_iter().flatten().reduce(f64::min)
    }

    fn lay_out(&mut self) {
        self.hits.clear();
        let d = self.scene.density;
        self.scene.ui.clear(d, true);
        match self.screen {
            Screen::Home => self.draw_home(),
            Screen::Note(_) => self.draw_note(),
        }
    }

    pub(crate) fn hit(&mut self, r: Rect, h: Hit) {
        self.hits.push((Area::Box(r), h));
    }

    // ---- input ----

    pub fn pointer(&mut self, p: &Pointer) {
        self.now = self.now.max(p.time);
        let pen = p.kind != Kind::Finger;
        match p.phase {
            Phase::Down => {
                // A palm resting beside the pen is not a gesture.
                if !pen && (self.live.is_some() || self.now - self.last_pen < 0.35) {
                    return;
                }
                self.player = None;
                self.fling = None;
                self.dirty = true;
                if let Some(h) = self.hits.iter().rev().find(|(a, _)| a.has(p.x, p.y)).map(|(_, h)| *h) {
                    self.pressed = Some((p.id, h, p.x, p.y));
                    return;
                }
                self.flyout = false;
                if self.screen == Screen::Home {
                    return;
                }
                if pen {
                    self.touches = Touches::default();
                    self.begin(p);
                } else {
                    self.touch_down(p);
                }
            }
            Phase::Move => {
                if let Some((id, _, x, y)) = self.pressed {
                    if id == p.id && (p.x - x).hypot(p.y - y) > 18.0 {
                        self.pressed = None;
                    }
                }
                if self.live.as_ref().is_some_and(|l| l.0 == p.id) {
                    self.extend(p);
                } else {
                    self.touch_move(p);
                }
            }
            Phase::Up => {
                if let Some((id, h, ..)) = self.pressed {
                    if id == p.id {
                        self.pressed = None;
                        self.tap(h);
                        return;
                    }
                }
                if self.live.as_ref().is_some_and(|l| l.0 == p.id) {
                    self.extend(p);
                    self.end();
                } else {
                    self.touch_up(p);
                }
            }
            Phase::Cancel => {
                self.pressed = None;
                self.touches = Touches::default();
                if let Some((_, Live::Erase(ids))) = self.live.take() {
                    let n = self.note_mut().unwrap();
                    ids.iter().for_each(|&i| n.strokes[i].alive = true);
                }
                self.chrome_at = Some(self.now);
                self.ink_changed();
            }
        }
        if pen {
            self.last_pen = self.now;
        }
    }

    pub fn tap(&mut self, h: Hit) {
        self.dirty = true;
        let keep = matches!(h, Hit::Tool(Tool::Pen) | Hit::Colour(_) | Hit::Nib(_));
        self.flyout &= keep;
        match h {
            Hit::Home => self.go_home(),
            Hit::Tool(t) => {
                self.flyout = t == Tool::Pen && self.tool == Tool::Pen && !self.flyout;
                self.tool = t;
            }
            Hit::Colour(c) => self.colour = c,
            Hit::Nib(n) => self.nib = n,
            Hit::Undo => self.undo(),
            Hit::Redo => self.redo(),
            Hit::Replay => self.replay(),
            Hit::Question(q) if self.tool == Tool::Eraser && self.focus.is_none() => {
                if let Some(n) = self.note_mut() {
                    n.unframe(q);
                }
                self.ink_changed();
            }
            Hit::Question(q) => self.look_at(if self.focus == Some(q) { None } else { Some(q) }),
            Hit::Line(q, l) => {
                if self.hint == Some((q, l)) && self.hint_open.to == 1.0 {
                    self.hint_open.go(0.0, self.now, 0.25);
                } else {
                    self.open_hint(q, l);
                }
            }
            Hit::Ignore => {
                if let Some((q, _)) = self.hint {
                    if let Some(s) = self.note_mut().and_then(|n| n.questions[q].script.as_mut()) {
                        s.ignored = true;
                    }
                    self.ink_changed();
                }
            }
            Hit::Block(i) if self.selected == i => self.open(i),
            Hit::Block(i) => self.selected = i,
            Hit::Open => self.open(self.selected),
            Hit::New => self.new_note(),
            Hit::Chrome => {}
        }
    }

    pub fn new_note(&mut self) {
        let k = self.notes.iter().filter(|n| !n.demo).count();
        let name = if k == 0 { "Untitled".into() } else { format!("Untitled {}", k + 1) };
        let color = crate::theme::BLOCKS[self.notes.len() % crate::theme::BLOCKS.len()];
        self.notes.push(Note { name, color, ..Default::default() });
        self.open(self.notes.len() - 1);
    }

    pub fn undo(&mut self) {
        if self.note_mut().is_some_and(|n| n.undo()) {
            self.ink_changed();
        }
    }

    pub fn redo(&mut self) {
        if self.note_mut().is_some_and(|n| n.redo()) {
            self.ink_changed();
        }
    }

    /// Scroll wheel and trackpad.
    pub fn scroll(&mut self, dx: f32, dy: f32) {
        self.stop_moving();
        self.camera.x += dx;
        self.camera.y += dy;
        self.clamp();
    }

    pub fn zoom(&mut self, x: f32, y: f32, by: f32) {
        self.stop_moving();
        let fit = self.fit();
        let c = self.camera;
        let z = (c.zoom * by).clamp(fit * 0.6, fit * 4.0);
        let k = z / c.zoom;
        self.camera = Camera { x: x - (x - c.x) * k, y: y - (y - c.y) * k, zoom: z };
        self.clamp();
    }

    fn stop_moving(&mut self) {
        self.travel = None;
        self.fling = None;
        self.dirty = true;
        if self.focus.take().is_some() {
            self.focus_fade.go(0.0, self.now, 0.2);
        }
    }

    /// The pen is hovering, so a palm may be down.
    pub fn hover(&mut self, now: f64) {
        self.last_pen = now;
    }

    /// The system back button. False means the app should close.
    pub fn back(&mut self) -> bool {
        let inside = self.screen != Screen::Home;
        if inside {
            self.go_home();
        }
        inside
    }

    // ---- pen ----

    pub(crate) fn gap(&self) -> Gap {
        let (Some((q, l)), Some(n)) = (self.hint, self.note()) else { return Gap::default() };
        let lines = n.lines(q);
        let Some(line) = lines.get(l) else { return Gap::default() };
        let by = HINT * self.hint_open.now(self.now);
        let frame = n.questions[q].frame;
        let next = n
            .alive()
            .map(|o| n.questions[o].frame)
            .filter(|g| g.y >= frame.bottom() && g.x < frame.right() && frame.x < g.right())
            .map(|g| g.y)
            .fold(f32::MAX, f32::min);
        let push = (frame.bottom() + by + 28.0 - next).max(0.0);
        let cut = lines.get(l + 1).map_or(line.bottom + 16.0, |m| (line.bottom + m.top) / 2.0);
        Gap { q: Some(q), cut, by, frame, push }
    }

    fn begin(&mut self, p: &Pointer) {
        let [x, y] = self.camera.to_world(p.x, p.y);
        let tool = if p.kind == Kind::Eraser { Tool::Eraser } else { self.tool };
        let live = match tool {
            Tool::Pen | Tool::Marker => {
                let Some(dy) = self.note().and_then(|n| self.gap().unshift(n, x, y)) else { return };
                let ink = if tool == Tool::Pen { Ink::Pen(self.colour) } else { Ink::Marker };
                Live::Draw { points: vec![Point { x, y, r: self.width(ink, p) }], ink, dy }
            }
            Tool::Eraser => Live::Erase(Vec::new()),
            Tool::Question => Live::Frame { from: [x, y], to: [x, y] },
        };
        self.live = Some((p.id, live));
        self.chrome_at = None;
        self.chrome.go(0.0, self.now, 0.16);
        if tool == Tool::Eraser {
            self.extend(p);
        }
    }

    fn width(&self, ink: Ink, p: &Pointer) -> f32 {
        match ink {
            Ink::Marker => 9.0,
            Ink::Pen(_) if p.kind == Kind::Mouse => NIBS[self.nib as usize],
            Ink::Pen(_) => NIBS[self.nib as usize] * (0.55 + 0.75 * p.pressure.clamp(0.0, 1.0)),
        }
    }

    fn extend(&mut self, p: &Pointer) {
        let [x, y] = self.camera.to_world(p.x, p.y);
        let gap = self.gap();
        let (w, reach) = (|ink| self.width(ink, p), 9.0 / self.camera.zoom.max(0.7));
        let r = match &self.live {
            Some((_, Live::Draw { ink, .. })) => w(*ink),
            _ => 0.0,
        };
        self.dirty = true;
        match &mut self.live {
            Some((_, Live::Draw { points, .. })) => {
                let q = points[points.len() - 1];
                if (q.x - x).hypot(q.y - y) > 0.35 {
                    // Pressure steps would show as bumps; ease into them.
                    points.push(Point { x, y, r: q.r + (r - q.r) * 0.4 });
                }
            }
            Some((_, Live::Frame { to, .. })) => *to = [x, y],
            Some((_, Live::Erase(ids))) => {
                let Screen::Note(i) = self.screen else { return };
                let mut hit = false;
                for (k, s) in self.notes[i].strokes.iter_mut().enumerate().filter(|(_, s)| s.alive) {
                    let [mx, my] = s.middle();
                    if s.touches(x, y - gap.shift(s.question, mx, my), reach) {
                        s.alive = false;
                        ids.push(k);
                        hit = true;
                    }
                }
                if hit {
                    self.ink_changed();
                }
            }
            None => {}
        }
    }

    fn end(&mut self) {
        let Some((_, live)) = self.live.take() else { return };
        self.chrome_at = Some(self.now + CHROME_BACK);
        let Some(n) = self.note_mut() else { return };
        match live {
            Live::Draw { points, ink, dy } => {
                let mut s = Stroke::new(points, ink);
                s.shift(-dy);
                n.add(s);
            }
            Live::Erase(ids) => n.erase(ids),
            Live::Frame { from, to } => {
                n.frame(Self::framed(from, to));
            }
        }
        self.ink_changed();
    }

    /// The box a Question drag makes. A bare tap makes a full-width one.
    pub(crate) fn framed(a: [f32; 2], b: [f32; 2]) -> Rect {
        let grid = |v: f32| (v / 12.0).round() * 12.0;
        if (a[0] - b[0]).hypot(a[1] - b[1]) < 24.0 {
            return rect(48.0, grid(a[1]), PAGE - 96.0, 240.0);
        }
        let x = grid(a[0].min(b[0]).clamp(24.0, PAGE - 220.0));
        let y = grid(a[1].min(b[1]).max(24.0));
        rect(x, y, grid((a[0] - b[0]).abs()).max(192.0).min(PAGE - 24.0 - x), grid((a[1] - b[1]).abs()).max(120.0))
    }

    /// Call after any change to the page.
    pub(crate) fn ink_changed(&mut self) {
        self.ink_stale = true;
        self.dirty = true;
        let Screen::Note(i) = self.screen else { return };
        let n = &self.notes[i];
        let (now, solved) = (self.now, &mut self.solved);
        for q in 0..n.questions.len() {
            if n.questions[q].alive && n.solved(q) {
                solved.entry(q).or_insert(now);
            } else {
                solved.remove(&q);
            }
        }
        if let Some((q, l)) = self.hint {
            if n.lines(q).get(l).is_none_or(|l| l.state != State::Wrong) {
                self.hint_open.go(0.0, now, 0.3);
            }
        }
        if self.focus.is_some_and(|q| !n.questions[q].alive) {
            self.look_at(None);
        }
    }

    fn open_hint(&mut self, q: usize, l: usize) {
        self.hint = Some((q, l));
        self.hint_open = Ease::at(0.0);
        self.hint_open.go(1.0, self.now, 0.32);
    }

    // ---- fingers ----

    fn touch_down(&mut self, p: &Pointer) {
        let now = self.now;
        let t = &mut self.touches;
        if t.down.is_empty() {
            *t = Touches { start: now, last: now, ..Default::default() };
        }
        t.down.push((p.id, p.x, p.y));
        t.most = t.most.max(t.down.len());
        t.speed = [0.0; 2];
    }

    fn touch_move(&mut self, p: &Pointer) {
        let now = self.now;
        let t = &mut self.touches;
        let Some(i) = t.down.iter().position(|d| d.0 == p.id) else { return };
        let was = t.down[i];
        t.down[i] = (p.id, p.x, p.y);
        let (dx, dy) = (p.x - was.1, p.y - was.2);
        t.moved += dx.hypot(dy);
        if t.moved < 8.0 {
            return;
        }
        match t.down.len() {
            1 => {
                let dt = (now - t.last).max(0.004) as f32;
                t.speed = [t.speed[0] * 0.6 + dx / dt * 0.4, t.speed[1] * 0.6 + dy / dt * 0.4];
                t.last = now;
                self.scroll(dx, dy);
            }
            2 => {
                let o = t.down[1 - i];
                let d = |a: (i32, f32, f32)| (a.1 - o.1).hypot(a.2 - o.2).max(20.0);
                let by = d((p.id, p.x, p.y)) / d(was);
                let mid = [(p.x + o.1) / 2.0, (p.y + o.2) / 2.0];
                self.zoom(mid[0], mid[1], by);
                self.scroll(dx / 2.0, dy / 2.0);
            }
            _ => {}
        }
    }

    fn touch_up(&mut self, p: &Pointer) {
        let now = self.now;
        let t = &mut self.touches;
        let Some(i) = t.down.iter().position(|d| d.0 == p.id) else { return };
        t.down.remove(i);
        if !t.down.is_empty() {
            return;
        }
        let tap = t.moved < 16.0 && now - t.start < 0.35;
        match t.most {
            2 if tap => self.undo(),
            3 if tap => self.redo(),
            1 if !tap && now - t.last < 0.06 => self.fling = Some((t.speed, now)),
            _ => {}
        }
    }

    // ---- camera ----

    fn fit(&self) -> f32 {
        ((self.w - RAIL) / PAGE).max(0.1)
    }

    fn rest(&self) -> Camera {
        Camera { x: RAIL, y: HEAD, zoom: self.fit() }
    }

    fn clamp(&mut self) {
        let low = self.note().map_or(0.0, |n| {
            let ink = n.strokes.iter().filter(|s| s.alive).map(|s| s.bounds.bottom());
            n.alive().map(|q| n.questions[q].frame.bottom()).chain(ink).fold(0.0, f32::max)
        });
        let z = self.camera.zoom;
        let wide = PAGE * z;
        let room = self.w - RAIL;
        self.camera.x = if wide <= room { RAIL + (room - wide) / 2.0 } else { self.camera.x.clamp(self.w - wide, RAIL) };
        self.camera.y = self.camera.y.clamp((self.h * 0.45 - low * z).min(HEAD), HEAD);
    }

    /// Zoom to one question, or back to the page.
    pub fn look_at(&mut self, q: Option<usize>) {
        self.focus = q;
        let to = match (q, self.note()) {
            (Some(q), Some(n)) => {
                let f = n.questions[q].frame;
                let (w, h) = (self.w - RAIL - 112.0, self.h - HEAD - 96.0);
                let zoom = (w / f.w).min(h / f.h).min(self.fit() * 2.2);
                Camera {
                    x: RAIL + (self.w - RAIL - f.w * zoom) / 2.0 - f.x * zoom,
                    y: HEAD + (self.h - HEAD - f.h * zoom) / 2.0 - f.y * zoom,
                    zoom,
                }
            }
            _ => self.rest(),
        };
        self.travel = Some((self.camera, to, self.now));
        self.fling = None;
        self.faded = q.or(self.faded);
        self.focus_fade.go(q.is_some() as u8 as f32, self.now, 0.3);
        self.dirty = true;
    }

    // ---- replay ----

    pub fn replay(&mut self) {
        let Screen::Note(i) = self.screen else { return };
        self.notes[i] = demo::equations();
        self.open(i);
        self.player = Some(Player { steps: demo::replay().into_iter(), at: self.now, writing: None });
    }

    fn play(&mut self) {
        let now = self.now;
        let Some(mut p) = self.player.take() else { return };
        if let Some((s, start, len)) = &p.writing {
            let k = ((now - start) / len).clamp(0.0, 1.0);
            let shown = ((s.points.len() as f64 * k) as usize).max(1);
            self.live = Some((-1, Live::Draw { points: s.points[..shown].to_vec(), ink: s.ink, dy: 0.0 }));
            self.chrome.go(0.0, now, 0.16);
            if k >= 1.0 {
                let (s, ..) = p.writing.take().unwrap();
                self.live = None;
                self.chrome_at = Some(now + CHROME_BACK);
                if let Some(n) = self.note_mut() {
                    n.add(s);
                }
                self.ink_changed();
                p.at = now;
            }
        }
        while p.writing.is_none() && now >= p.at {
            match p.steps.next() {
                None => return,
                Some(Step::Wait(s)) => p.at = now + s,
                Some(Step::OpenHint(q, l)) => self.open_hint(q, l),
                Some(Step::EraseWrong(q)) => {
                    if let Some(n) = self.note_mut() {
                        let wrong = |s: &Stroke| s.alive && s.question == Some(q) && s.reading.is_some_and(|r| r.wrong);
                        let ids = (0..n.strokes.len()).filter(|&i| wrong(&n.strokes[i])).collect();
                        n.erase(ids);
                    }
                    self.ink_changed();
                }
                Some(Step::Write(s)) => {
                    let long: f32 = s.points.windows(2).map(|p| (p[0].x - p[1].x).hypot(p[0].y - p[1].y)).sum();
                    self.chrome_at = None;
                    p.writing = Some((s, now, (long as f64 / 260.0).max(0.08)));
                }
            }
        }
        self.player = Some(p);
    }
}
