//! SmartNotes itself: what each tap, key and gesture does.
//! Shells call `pointer` and `key`, then `frame`, then sleep until `wake`.
use crate::demo::{self, Step};
use crate::draw::{rect, Camera, Rect, Scene, Shape as Mark};
use crate::model::{page_at, Clip, Id, Item, Nib, Note, State, Template, Undo, PAGE_W, STRIDE};
use crate::shapes::Shape;
use crate::store::{self, Folder, Shelf, View};
use crate::theme::*;
use crate::tools::{Gap, Live, Selection};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const HEAD: f32 = 64.0;
pub const HINT: f32 = 92.0;
pub const PANEL: f32 = 220.0;
const MARGIN: f32 = 16.0;
/// Windows at least this wide keep the drawer beside the notes.
const ROOMY: f32 = 900.0;
pub(crate) const CHROME_BACK: f64 = 1.1;
const HOLD: f64 = 0.5;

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
    Lasso,
    Shape,
    Words,
    Question,
}

/// How the tools are set up. Remembered between launches.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kit {
    pub nib: Nib,
    pub color: Rgba,
    /// Size of each nib.
    pub sizes: [u8; 4],
    pub marker: Rgba,
    pub marker_size: u8,
    pub straight: bool,
    pub rub: bool,
    pub rub_size: u8,
    pub lasso_box: bool,
    pub shape: Shape,
    pub words: u8,
    pub bold: bool,
    pub finger: bool,
}

impl Default for Kit {
    fn default() -> Self {
        Kit {
            nib: Nib::Ball,
            color: INK,
            sizes: [1, 1, 2, 2],
            marker: MARKERS[0],
            marker_size: 1,
            straight: false,
            rub: false,
            rub_size: 1,
            lasso_box: false,
            shape: Shape::Any,
            words: 1,
            bold: false,
            finger: false,
        }
    }
}

pub const SIZES: [f32; 5] = [0.8, 1.3, 1.9, 2.8, 4.4];
pub const MARKER_SIZES: [f32; 3] = [6.0, 10.0, 16.0];
pub const RUB_SIZES: [f32; 3] = [8.0, 16.0, 30.0];
pub const WORD_SIZES: [f32; 4] = [18.0, 24.0, 34.0, 52.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Section {
    All,
    Starred,
    Folder(Id),
    Trash,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Menu {
    Pen,
    Marker,
    Eraser,
    Lasso,
    Shape,
    Words,
    Insert,
    More,
    Style,
    Clips,
    Recolor,
    Paste,
    Note(usize),
    Move,
    Folder(usize),
    Page(usize),
    Sort,
    Bin,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    // Library
    Drawer,
    Section(Section),
    NewFolder,
    RenameFolder(usize),
    DropFolder(usize),
    Search,
    Look(View),
    SortBy(bool),
    Card(usize),
    New,
    Select(usize),
    DoneSelecting,
    StarPicked,
    MovePicked,
    TrashPicked,
    EmptyTrash,
    OpenNote(usize),
    Rename(usize),
    Star(usize),
    CopyNote(usize),
    Trash(usize),
    Restore(usize),
    Destroy(usize),
    MoveNote(usize),
    MoveTo(Option<Id>),
    // Editor
    Home,
    Tool(Tool),
    Nib(Nib),
    Size(u8),
    Color(u8),
    Marker(u8),
    MarkerSize(u8),
    Straight(bool),
    Rub(bool),
    RubSize(u8),
    ClearPage,
    LassoBox(bool),
    Shape(Shape),
    Words(u8),
    Bold,
    Undo,
    Redo,
    Replay,
    Question(usize),
    Line(usize, usize),
    Ignore,
    ReadMode,
    Panel,
    AddPage,
    GoPage(usize),
    PageBefore(usize),
    PageCopy(usize),
    PageUp(usize),
    PageDown(usize),
    PageGone(usize),
    Template(Template),
    Tint(u8),
    Finger,
    Picture,
    Pdf,
    Export,
    Record,
    StopRecording,
    Clip(usize),
    DropClip(usize),
    // Selected ink
    Cut,
    Copy,
    Twin,
    Delete,
    Paste,
    SelectAll,
    // Anywhere
    Menu(Menu),
    Save,
    Dismiss,
    /// Covers the page, does nothing.
    Chrome,
}

#[derive(Clone, Copy)]
enum Area {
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
    Library,
    Note(usize),
}

/// Something only the shell can do.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Keyboard(bool),
    /// Save the chosen picture as this asset, then call `picture_ready`.
    Picture(Id),
    /// Save PDF pages as this asset and the ones after it, then `pdf_ready`.
    Pdf(Id),
    /// Offer this file to the person, under this name.
    Export(PathBuf, String),
    Record(Id),
    StopRecording,
    Play(Id),
    StopPlaying,
}

/// What this shell can do, so there are no dead buttons.
#[derive(Clone, Copy, Debug, Default)]
pub struct Can {
    pub pictures: bool,
    pub pdfs: bool,
    pub audio: bool,
    pub export: bool,
}

/// A value on its way somewhere.
#[derive(Clone, Copy)]
pub(crate) struct Ease {
    from: f32,
    pub to: f32,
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

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Field {
    NoteName(usize),
    FolderName(usize),
    NewFolder,
    Search,
    /// A text box, and how it was before (None if it is new).
    Words(usize, Option<Box<Item>>),
}

pub(crate) struct Typing {
    pub field: Field,
    pub text: String,
}

struct Player {
    steps: std::vec::IntoIter<Step>,
    at: f64,
    /// Stroke being written, when it started, how long it takes.
    writing: Option<(Item, f64, f64)>,
}

#[derive(Default)]
struct Touches {
    /// This tap has already done something.
    tapped: bool,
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
    pub shelf: Shelf,
    pub section: Section,
    pub search: String,
    pub tool: Tool,
    pub focus: Option<usize>,
    pub reading: bool,
    pub panel: bool,
    pub can: Can,
    /// Drained by the shell after every frame.
    pub asks: Vec<Ask>,
    pub scene: Scene,
    /// The library's drawer, and how far out it is.
    pub(crate) drawer: bool,
    pub(crate) drawn: Ease,
    /// How far the screen has come into view.
    enter: Ease,
    /// How far an opening menu has dropped, and which one it is.
    pub(crate) pop: Ease,
    popped: Option<Menu>,
    /// How far the library's blocks have risen.
    pub(crate) rise: Ease,
    pub(crate) picked: Option<Vec<usize>>,
    pub(crate) menu: Option<Menu>,
    /// Where menus open: the last tap.
    pub menu_at: [f32; 2],
    pub(crate) typing: Option<Typing>,
    pub(crate) toast: Option<(String, f64)>,
    hits: Vec<(Area, Hit)>,
    pub(crate) now: f64,
    pub(crate) camera: Camera,
    pub(crate) scroll_y: f32,
    pub(crate) panel_y: f32,
    /// How tall the library's list and the page panel are.
    pub(crate) tall: f32,
    pub(crate) panel_tall: f32,
    travel: Option<(Camera, Camera, f64)>,
    pub(crate) chrome: Ease,
    pub(crate) chrome_at: Option<f64>,
    pub(crate) focus_fade: Ease,
    pub(crate) faded: Option<usize>,
    pub(crate) hint: Option<(usize, usize)>,
    pub(crate) hint_open: Ease,
    /// When each question was solved, for its closing animation.
    pub(crate) solved: HashMap<usize, f64>,
    pub(crate) live: Option<(i32, Live)>,
    pub(crate) selection: Option<Selection>,
    pub(crate) clipboard: Vec<Item>,
    /// Where to paste, in page units.
    pub(crate) paste_at: [f32; 2],
    pub(crate) recording: Option<(Id, f64)>,
    pub(crate) playing: Option<usize>,
    pub(crate) minis: HashMap<(Id, usize), (u32, u32, Vec<Mark>)>,
    pub(crate) pressed: Option<(i32, Hit, f32, f32)>,
    held: Option<(i32, f32, f32, f64)>,
    touches: Touches,
    fling: Option<([f32; 2], f64)>,
    pub(crate) last_pen: f64,
    player: Option<Player>,
    store: Option<PathBuf>,
    save_at: Option<f64>,
    shelf_unsaved: bool,
    pub(crate) dirty: bool,
    pub(crate) ink_stale: bool,
}

impl App {
    /// With sample notes and nothing saved.
    pub fn new(w: f32, h: f32, density: f32) -> Self {
        let (shelf, notes) = demo::samples();
        let mut scene = Scene::new();
        scene.density = density;
        App {
            w,
            h,
            screen: Screen::Library,
            notes,
            shelf,
            section: Section::All,
            search: String::new(),
            tool: Tool::Pen,
            focus: None,
            reading: false,
            panel: false,
            can: Can::default(),
            asks: Vec::new(),
            scene,
            drawer: w >= ROOMY,
            drawn: Ease::at((w >= ROOMY) as u8 as f32),
            enter: Ease::at(1.0),
            pop: Ease::at(1.0),
            popped: None,
            rise: Ease::at(1.0),
            picked: None,
            menu: None,
            menu_at: [0.0; 2],
            typing: None,
            toast: None,
            hits: Vec::new(),
            now: 0.0,
            camera: Camera { x: 0.0, y: 0.0, zoom: 1.0 },
            scroll_y: 0.0,
            panel_y: 0.0,
            tall: 0.0,
            panel_tall: 0.0,
            travel: None,
            chrome: Ease::at(1.0),
            chrome_at: None,
            focus_fade: Ease::at(0.0),
            faded: None,
            hint: None,
            hint_open: Ease::at(0.0),
            solved: HashMap::new(),
            live: None,
            selection: None,
            clipboard: Vec::new(),
            paste_at: [0.0; 2],
            recording: None,
            playing: None,
            minis: HashMap::new(),
            pressed: None,
            held: None,
            touches: Touches::default(),
            fling: None,
            last_pen: -10.0,
            player: None,
            store: None,
            save_at: None,
            shelf_unsaved: false,
            dirty: true,
            ink_stale: true,
        }
    }

    /// Opens the notes kept in `dir`, or starts there with the samples.
    pub fn load(w: f32, h: f32, density: f32, dir: &Path) -> Self {
        let mut app = App::new(w, h, density);
        match store::load(dir) {
            Ok(Some((shelf, notes))) => (app.shelf, app.notes) = (shelf, notes),
            Ok(None) => {
                app.notes.iter_mut().for_each(|n| n.unsaved = true);
                app.shelf_unsaved = true;
            }
            Err(_) => {
                app.say("Notes can't be saved on this device");
                return app;
            }
        }
        app.store = Some(dir.into());
        app.scene.assets = Some(dir.into());
        app.save();
        app
    }

    pub fn resize(&mut self, w: f32, h: f32, density: f32) {
        if (w >= ROOMY) != (self.w >= ROOMY) {
            self.drawer = w >= ROOMY;
            self.drawn = Ease::at(self.drawer as u8 as f32);
        }
        (self.w, self.h, self.scene.density) = (w, h, density);
        self.travel = None;
        self.minis.clear();
        self.camera = self.rest();
        self.dirty = true;
        self.ink_stale = true;
    }

    pub fn note(&self) -> Option<&Note> {
        match self.screen {
            Screen::Note(i) => Some(&self.notes[i]),
            Screen::Library => None,
        }
    }

    pub(crate) fn note_mut(&mut self) -> Option<&mut Note> {
        match self.screen {
            Screen::Note(i) => Some(&mut self.notes[i]),
            Screen::Library => None,
        }
    }

    pub fn open(&mut self, i: usize) {
        self.leave();
        if self.screen == Screen::Library {
            self.fade_in();
        }
        self.screen = Screen::Note(i);
        let n = &self.notes[i];
        self.solved = n.alive().filter(|&q| n.solved(q)).map(|q| (q, -10.0)).collect();
        self.camera = self.rest();
    }

    pub fn go_home(&mut self) {
        self.leave();
        self.fade_in();
        self.screen = Screen::Library;
        self.save();
    }

    fn fade_in(&mut self) {
        self.enter = Ease::at(0.0);
        self.enter.go(1.0, self.now, 0.22);
    }

    fn leave(&mut self) {
        self.stop_typing(true);
        self.stop_recording();
        self.stop_playing();
        self.focus = None;
        self.focus_fade = Ease::at(0.0);
        self.hint = None;
        self.hint_open = Ease::at(0.0);
        self.player = None;
        self.live = None;
        self.selection = None;
        self.fling = None;
        self.travel = None;
        self.menu = None;
        self.reading = false;
        self.panel = false;
        self.panel_y = 0.0;
        self.picked = None;
        self.chrome = Ease::at(1.0);
        self.chrome_at = None;
        self.touches = Touches::default();
        self.hits.clear();
        self.ink_stale = true;
        self.dirty = true;
    }

    pub(crate) fn say(&mut self, s: &str) {
        self.toast = Some((s.into(), self.now + 2.4));
        self.dirty = true;
    }

    // ---- saving ----

    /// Writes whatever changed. Shells call this before they close.
    pub fn save(&mut self) {
        self.save_at = None;
        let Some(dir) = self.store.clone() else { return };
        let mut failed = false;
        for n in self.notes.iter_mut().filter(|n| n.unsaved) {
            n.unsaved = store::save_note(&dir, n).is_err();
            failed |= n.unsaved;
        }
        if self.shelf_unsaved {
            self.shelf_unsaved = store::save_shelf(&dir, &self.shelf).is_err();
            failed |= self.shelf_unsaved;
        }
        if failed {
            self.say("Couldn't save. Is the tablet full?");
            self.save_at = Some(self.now + 10.0);
        }
    }

    /// Note `i` changed.
    pub(crate) fn touch(&mut self, i: usize) {
        let n = &mut self.notes[i];
        n.unsaved = true;
        n.rev += 1;
        self.save_at = Some(self.now + 0.8);
        self.dirty = true;
    }

    pub(crate) fn shelf_changed(&mut self) {
        self.shelf_unsaved = true;
        self.save_at = Some(self.now + 0.8);
        self.dirty = true;
    }

    fn new_id(&mut self) -> Id {
        self.shelf.next += 1;
        self.shelf_changed();
        self.shelf.next
    }

    // ---- time ----

    /// Advances animations and lays out the next frame.
    pub fn frame(&mut self, now: f64) -> &mut Scene {
        self.now = now;
        self.play();
        self.hold();
        if self.save_at.is_some_and(|t| now >= t) {
            self.save();
        }
        if self.toast.as_ref().is_some_and(|t| now >= t.1) {
            self.toast = None;
        }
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
            let v = v.map(|v| v * (-4.0 * dt).exp());
            self.slide(v[0] * dt, v[1] * dt);
            self.fling = (v[0].hypot(v[1]) > 12.0).then_some((v, now));
        }
        self.dirty = false;
        if self.menu != self.popped {
            self.popped = self.menu;
            self.pop = Ease::at(0.0);
            self.pop.go(1.0, now, 0.14);
        }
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
            || self.drawn.moving(t)
            || self.enter.moving(t)
            || self.pop.moving(t)
            || self.rise.moving(t)
            || self.focus_fade.moving(t)
            || self.hint_open.moving(t)
            || (self.hint.is_some() && self.hint_open.to == 0.0)
            || self.travel.is_some()
            || self.fling.is_some()
            || self.solved.values().any(|s| t < s + 1.2)
            || self.player.as_ref().is_some_and(|p| p.writing.is_some());
        if moving {
            return Some(t);
        }
        let still = match &self.live {
            Some((_, Live::Draw { still, held: false, .. })) => Some(still.2 + HOLD),
            _ => None,
        };
        [
            self.chrome_at,
            self.player.as_ref().map(|p| p.at),
            self.held.map(|h| h.3 + HOLD),
            still.filter(|s| *s > t && s.is_finite()),
            self.toast.as_ref().map(|t| t.1),
            self.save_at,
            // The clock on a recording ticks.
            self.recording.map(|(_, s)| s + (t - s).floor() + 1.0),
        ]
        .into_iter()
        .flatten()
        .reduce(f64::min)
    }

    fn lay_out(&mut self) {
        self.hits.clear();
        let d = self.scene.density;
        self.scene.ui.clear(d, true);
        self.scene.pictures.clear();
        self.scene.ui_pictures.clear();
        match self.screen {
            Screen::Library => self.draw_library(),
            Screen::Note(_) => self.draw_note(),
        }
        self.draw_menu();
        self.draw_dialog();
        self.draw_toast();
        self.draw_press();
        if self.enter.moving(self.now) {
            let c = alpha(BASE, 1.0 - self.enter.now(self.now));
            self.scene.ui.fill(rect(0.0, 0.0, self.w, self.h), c);
        }
    }

    /// Shades whatever is under the finger.
    fn draw_press(&mut self) {
        let Some((_, h, x, y)) = self.pressed else { return };
        // Notes in the grid pop out instead.
        if matches!(h, Hit::Chrome | Hit::Dismiss | Hit::Line(..)) || matches!(h, Hit::Card(_)) && self.shelf.view == View::Grid {
            return;
        }
        if let Some((Area::Box(r), _)) = self.hits.iter().rev().find(|(a, _)| a.has(x, y)) {
            let c = alpha(INK, 0.08);
            self.scene.ui.round(*r, (r.w.min(r.h) / 2.0).min(16.0), 0.0, c, c);
        }
    }

    pub(crate) fn hit(&mut self, r: Rect, h: Hit) {
        self.hits.push((Area::Box(r), h));
    }

    pub(crate) fn hit_hex(&mut self, p: [[f32; 2]; 6], h: Hit) {
        self.hits.push((Area::Hex(p), h));
    }

    // ---- input ----

    pub fn pointer(&mut self, p: &Pointer) {
        self.now = self.now.max(p.time);
        let finger = p.kind == Kind::Finger;
        match p.phase {
            Phase::Down => self.down(p),
            Phase::Move => {
                let far = |x: f32, y: f32, d: f32| (p.x - x).hypot(p.y - y) > d;
                if self.pressed.is_some_and(|(id, _, x, y)| id == p.id && far(x, y, 18.0)) {
                    self.pressed = None;
                    self.dirty = true;
                }
                if self.held.is_some_and(|(id, x, y, _)| id == p.id && far(x, y, 10.0)) {
                    self.held = None;
                }
                if self.live.as_ref().is_some_and(|l| l.0 == p.id) {
                    self.extend(p);
                } else if self.pressed.is_none_or(|h| h.0 != p.id) {
                    self.touch_move(p);
                }
            }
            Phase::Up => {
                self.held = None;
                if let Some((_, h, ..)) = self.pressed.filter(|h| h.0 == p.id) {
                    self.pressed = None;
                    self.touches = Touches::default();
                    self.tap(h);
                } else if self.live.as_ref().is_some_and(|l| l.0 == p.id) {
                    self.extend(p);
                    self.end();
                } else {
                    self.touch_up(p);
                }
            }
            Phase::Cancel => {
                self.dirty = true;
                self.pressed = None;
                self.held = None;
                self.touches = Touches::default();
                self.cancel();
            }
        }
        if !finger {
            self.last_pen = self.now;
        }
    }

    fn down(&mut self, p: &Pointer) {
        let finger = p.kind == Kind::Finger;
        // A palm resting beside the pen is not a gesture.
        if finger && (self.live.as_ref().is_some_and(|l| l.0 >= 0) && !self.shelf.kit.finger || self.now - self.last_pen < 0.35) {
            return;
        }
        self.player = None;
        self.fling = None;
        self.dirty = true;
        let hit = self.hits.iter().rev().find(|(a, _)| a.has(p.x, p.y)).map(|(_, h)| *h);
        if let Some(h) = hit {
            self.menu_at = [p.x, p.y];
            self.pressed = Some((p.id, h, p.x, p.y));
            if matches!(h, Hit::Card(_) | Hit::Section(Section::Folder(_)) | Hit::GoPage(_)) {
                self.held = Some((p.id, p.x, p.y, self.now));
            }
            // Dragging a card or a page scrolls the list it's in.
            if finger || self.screen == Screen::Library {
                self.touch_down(p);
            }
            return;
        }
        if self.menu.take().is_some() && self.screen == Screen::Library {
            return;
        }
        let wrote = matches!(&self.typing, Some(t) if matches!(t.field, Field::Words(..)));
        self.stop_typing(true);
        if self.screen == Screen::Library {
            return self.touch_down(p);
        }
        // The tap that puts a text box down doesn't start another.
        if wrote && self.tool == Tool::Words {
            if finger {
                self.touch_down(p);
                self.touches.tapped = true;
            }
            return;
        }
        let fresh = self.touches.down.is_empty() && self.live.is_none();
        let draws = !self.reading && (!finger || fresh && (self.shelf.kit.finger || self.on_selection(p.x, p.y)));
        if draws {
            self.touches = Touches::default();
            self.begin(p);
            if finger {
                self.touch_down(p);
            }
        } else {
            // A second finger means a gesture, not a stroke.
            if finger && self.shelf.kit.finger {
                self.cancel();
                self.chrome.go(1.0, self.now, 0.2);
            }
            if self.touches.down.is_empty() {
                self.held = Some((p.id, p.x, p.y, self.now));
            }
            self.touch_down(p);
        }
    }

    /// Long presses.
    fn hold(&mut self) {
        self.hold_shape(HOLD);
        let Some((_, x, y, since)) = self.held else { return };
        if self.now < since + HOLD {
            return;
        }
        self.held = None;
        let target = self.pressed.take().map(|p| p.1);
        self.touches = Touches::default();
        self.menu_at = [x, y];
        match target {
            Some(Hit::Card(i)) => self.menu = Some(Menu::Note(i)),
            Some(Hit::GoPage(i)) => self.menu = Some(Menu::Page(i)),
            Some(Hit::Section(Section::Folder(id))) => self.menu = self.shelf.folders.iter().position(|f| f.id == id).map(Menu::Folder),
            None if self.note().is_some() && !self.reading => {
                self.paste_at = self.camera.to_world(x, y);
                self.menu = Some(Menu::Paste);
            }
            _ => {}
        }
        self.dirty = true;
    }

    pub fn tap(&mut self, h: Hit) {
        self.dirty = true;
        let setting = matches!(
            h,
            Hit::Nib(_) | Hit::Size(_) | Hit::Color(_) | Hit::Marker(_) | Hit::MarkerSize(_) | Hit::Straight(_) | Hit::Rub(_) | Hit::RubSize(_) | Hit::LassoBox(_) | Hit::Words(_) | Hit::Bold | Hit::Shape(_) | Hit::Template(_) | Hit::Tint(_) | Hit::Clip(_) | Hit::DropClip(_) | Hit::Chrome | Hit::Finger
        );
        let menu = if setting { self.menu } else { self.menu.take() };
        if !matches!(h, Hit::Chrome | Hit::Save | Hit::Dismiss | Hit::Words(_) | Hit::Bold | Hit::Color(_)) {
            self.stop_typing(true);
        }
        self.tap_library(h);
        self.tap_note(h, menu);
    }

    fn tap_library(&mut self, h: Hit) {
        match h {
            Hit::Drawer => self.slide_drawer(!self.drawer),
            Hit::Section(s) => {
                if self.w < ROOMY {
                    self.slide_drawer(false);
                }
                (self.section, self.scroll_y, self.picked) = (s, 0.0, None);
            }
            Hit::NewFolder => self.type_into(Field::NewFolder, String::new()),
            Hit::RenameFolder(i) => self.type_into(Field::FolderName(i), self.shelf.folders[i].name.clone()),
            Hit::DropFolder(i) => {
                let f = self.shelf.folders.remove(i);
                for k in 0..self.notes.len() {
                    if self.notes[k].folder == Some(f.id) {
                        self.notes[k].folder = None;
                        self.touch(k);
                    }
                }
                self.section = Section::All;
                self.shelf_changed();
                self.say("Folder removed. Its notes are in All notes.");
            }
            Hit::Search => self.type_into(Field::Search, self.search.clone()),
            Hit::Look(v) => {
                (self.shelf.view, self.scroll_y) = (v, 0.0);
                if v == View::Blocks {
                    self.rise = Ease::at(0.0);
                    self.rise.go(1.0, self.now, 0.7);
                }
                self.shelf_changed();
            }
            Hit::SortBy(name) => {
                self.shelf.by_name = name;
                self.shelf_changed();
            }
            Hit::Card(i) => match &mut self.picked {
                Some(p) => match p.iter().position(|&k| k == i) {
                    Some(at) => {
                        p.remove(at);
                    }
                    None => p.push(i),
                },
                None if self.section == Section::Trash => self.menu = Some(Menu::Note(i)),
                None => self.open(i),
            },
            Hit::New => self.new_note(),
            Hit::Select(i) => self.picked = Some(vec![i]),
            Hit::DoneSelecting => self.picked = None,
            Hit::StarPicked => {
                let p = self.picked.take().unwrap_or_default();
                let on = p.iter().any(|&i| !self.notes[i].starred);
                for i in p {
                    self.notes[i].starred = on;
                    self.touch(i);
                }
            }
            Hit::MovePicked => self.menu = Some(Menu::Move),
            Hit::TrashPicked => {
                for i in self.picked.take().unwrap_or_default() {
                    self.trash(i);
                }
            }
            Hit::EmptyTrash => {
                let gone: Vec<usize> = (0..self.notes.len()).rev().filter(|&i| self.notes[i].trashed.is_some()).collect();
                gone.into_iter().for_each(|i| self.destroy(i));
            }
            Hit::OpenNote(i) => self.open(i),
            Hit::Rename(i) => self.type_into(Field::NoteName(i), self.notes[i].name.clone()),
            Hit::Star(i) => {
                self.notes[i].starred ^= true;
                self.touch(i);
            }
            Hit::CopyNote(i) => {
                let id = self.new_id();
                let mut n = self.notes[i].tidy();
                (n.id, n.edited, n.name) = (id, store::now(), format!("{} copy", n.name));
                // Recordings stay with the original.
                n.clips.clear();
                n.done.clear();
                n.undone.clear();
                self.notes.push(n);
                self.touch(self.notes.len() - 1);
            }
            Hit::Trash(i) => {
                self.trash(i);
                if self.note().is_some() {
                    self.go_home();
                }
                self.say("Moved to Trash");
            }
            Hit::Restore(i) => {
                self.notes[i].trashed = None;
                self.touch(i);
            }
            Hit::Destroy(i) => self.destroy(i),
            Hit::MoveNote(i) => {
                if self.screen == Screen::Library {
                    self.picked = Some(vec![i]);
                }
                self.menu = Some(Menu::Move);
            }
            Hit::MoveTo(f) => {
                let moving = match self.screen {
                    Screen::Note(i) => vec![i],
                    Screen::Library => self.picked.take().unwrap_or_default(),
                };
                for i in moving {
                    self.notes[i].folder = f;
                    self.touch(i);
                }
            }
            _ => {}
        }
    }

    fn tap_note(&mut self, h: Hit, menu: Option<Menu>) {
        let kit = &mut self.shelf.kit;
        match h {
            Hit::Nib(n) => kit.nib = n,
            Hit::Size(s) => kit.sizes[kit.nib as usize] = s,
            Hit::Marker(m) => kit.marker = MARKERS[m as usize],
            Hit::MarkerSize(s) => kit.marker_size = s,
            Hit::Straight(on) => kit.straight = on,
            Hit::Rub(on) => kit.rub = on,
            Hit::RubSize(s) => kit.rub_size = s,
            Hit::LassoBox(on) => kit.lasso_box = on,
            Hit::Shape(s) => kit.shape = s,
            Hit::Finger => kit.finger ^= true,
            Hit::Color(c) if menu == Some(Menu::Recolor) || self.selection.is_some() => self.recolor(PALETTE[c as usize]),
            Hit::Color(c) => {
                kit.color = PALETTE[c as usize];
                // Picking a colour means wanting to write with it.
                if matches!(self.tool, Tool::Eraser | Tool::Lasso | Tool::Question) {
                    self.tool = Tool::Pen;
                }
                self.style_words();
            }
            Hit::Words(s) => {
                kit.words = s;
                self.style_words();
            }
            Hit::Bold => {
                kit.bold ^= true;
                self.style_words();
            }
            _ => {}
        }
        match h {
            Hit::Nib(_) | Hit::Size(_) | Hit::Marker(_) | Hit::MarkerSize(_) | Hit::Straight(_) | Hit::Rub(_) | Hit::RubSize(_) | Hit::LassoBox(_) | Hit::Shape(_) | Hit::Finger | Hit::Color(_) | Hit::Words(_) | Hit::Bold => return self.shelf_changed(),
            Hit::Home => return self.go_home(),
            Hit::Save => return self.stop_typing(true),
            Hit::Dismiss if self.typing.is_some() => return self.stop_typing(false),
            Hit::Dismiss if menu.is_none() => return self.search.clear(),
            Hit::Menu(m) => {
                self.menu = (menu != Some(m)).then_some(m);
                return;
            }
            _ => {}
        }
        let Screen::Note(i) = self.screen else { return };
        match h {
            Hit::Tool(t) => {
                let again = self.tool == t;
                self.tool = t;
                self.selection = None;
                self.menu = match t {
                    Tool::Pen => Some(Menu::Pen),
                    Tool::Marker => Some(Menu::Marker),
                    Tool::Eraser => Some(Menu::Eraser),
                    Tool::Lasso => Some(Menu::Lasso),
                    Tool::Shape => Some(Menu::Shape),
                    Tool::Words => Some(Menu::Words),
                    Tool::Question => None,
                }
                .filter(|m| again && menu != Some(*m));
            }
            Hit::ClearPage => {
                let page = page_at(self.camera.to_world(0.0, self.h / 2.0)[1]);
                let n = &mut self.notes[i];
                let ids: Vec<usize> = (0..n.items.len()).filter(|&k| n.items[k].alive && page_at(n.items[k].middle()[1]) == page).collect();
                ids.iter().for_each(|&k| n.items[k].alive = false);
                if !ids.is_empty() {
                    n.record(Undo::Flip(ids));
                }
                self.ink_changed();
            }
            Hit::Undo => self.undo(),
            Hit::Redo => self.redo(),
            Hit::Replay => self.replay(),
            Hit::Question(q) if self.tool == Tool::Eraser && self.focus.is_none() => {
                self.notes[i].unframe(q);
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
                    if let Some(s) = self.notes[i].questions[q].script.as_mut() {
                        s.ignored = true;
                    }
                    self.ink_changed();
                }
            }
            Hit::ReadMode => {
                self.reading ^= true;
                self.selection = None;
                self.panel = false;
                self.chrome.go(1.0, self.now, 0.2);
            }
            Hit::Panel => {
                self.panel ^= true;
                self.panel_y = 0.0;
            }
            Hit::GoPage(p) => self.go_page(p),
            Hit::AddPage => {
                let last = self.notes[i].pages.len();
                self.arrange(|v| v.push(None));
                self.go_page(last);
            }
            Hit::PageBefore(p) => self.arrange(|v| v.insert(p, None)),
            Hit::PageCopy(p) => self.arrange(|v| v.insert(p + 1, Some(p))),
            Hit::PageUp(p) if p > 0 => self.arrange(|v| v.swap(p, p - 1)),
            Hit::PageDown(p) if p + 1 < self.notes[i].pages.len() => self.arrange(|v| v.swap(p, p + 1)),
            Hit::PageGone(p) => self.arrange(|v| {
                v.remove(p);
                if v.is_empty() {
                    v.push(None);
                }
            }),
            Hit::Template(t) => {
                self.notes[i].template = t;
                self.touch(i);
            }
            Hit::Tint(t) => {
                self.notes[i].tint = t;
                self.ink_stale = true;
                self.touch(i);
            }
            Hit::Picture => {
                let id = self.new_id();
                self.asks.push(Ask::Picture(id));
            }
            Hit::Pdf => {
                let id = self.new_id();
                // Room for one picture per page.
                self.shelf.next += 1000;
                self.asks.push(Ask::Pdf(id));
            }
            Hit::Export => self.export(i),
            Hit::Record => {
                self.stop_playing();
                let id = self.new_id();
                self.recording = Some((id, self.now));
                self.asks.push(Ask::Record(id));
            }
            Hit::StopRecording => self.stop_recording(),
            Hit::Clip(k) => {
                let same = self.playing == Some(k);
                self.stop_playing();
                if !same {
                    self.playing = Some(k);
                    self.asks.push(Ask::Play(self.notes[i].clips[k].id));
                }
            }
            Hit::DropClip(k) => {
                self.stop_playing();
                let c = self.notes[i].clips.remove(k);
                if let Some(dir) = &self.store {
                    let _ = std::fs::remove_file(dir.join(format!("clip-{}.m4a", c.id)));
                }
                if self.notes[i].clips.is_empty() {
                    self.menu = None;
                }
                self.touch(i);
            }
            Hit::Cut => {
                self.copy_selected();
                self.delete_selected();
            }
            Hit::Copy => {
                self.copy_selected();
                self.say("Copied");
            }
            Hit::Twin => {
                self.copy_selected();
                self.paste([28.0, 28.0], true);
            }
            Hit::Delete => self.delete_selected(),
            Hit::Paste => self.paste(self.paste_at, false),
            Hit::SelectAll => {
                let page = page_at(self.paste_at[1]);
                let n = &self.notes[i];
                let ids = (0..n.items.len()).filter(|&k| n.items[k].alive && page_at(n.items[k].middle()[1]) == page).collect();
                self.tool = Tool::Lasso;
                self.select(ids);
            }
            _ => {}
        }
    }

    // ---- library ----

    fn slide_drawer(&mut self, out: bool) {
        self.drawer = out;
        self.drawn.go(out as u8 as f32, self.now, 0.24);
    }

    /// The drawer covers the notes instead of sitting beside them.
    pub(crate) fn drawer_over(&self) -> bool {
        self.w < ROOMY
    }

    pub fn new_note(&mut self) {
        let id = self.new_id();
        let mut n = 1;
        let mut name = "Untitled".to_string();
        while self.notes.iter().any(|o| o.name == name && o.trashed.is_none()) {
            n += 1;
            name = format!("Untitled {n}");
        }
        let mut note = Note::blank(id, &name, BLOCKS[id as usize % BLOCKS.len()]);
        if let Section::Folder(f) = self.section {
            note.folder = Some(f);
        }
        if self.section == Section::Trash {
            self.section = Section::All;
        }
        note.edited = store::now();
        self.notes.push(note);
        let i = self.notes.len() - 1;
        self.touch(i);
        self.open(i);
    }

    fn trash(&mut self, i: usize) {
        self.notes[i].trashed = Some(store::now());
        self.touch(i);
    }

    fn destroy(&mut self, i: usize) {
        let n = self.notes.remove(i);
        if let Some(dir) = &self.store {
            store::remove(dir, &n, &self.notes);
        }
        self.picked = None;
    }

    /// The notes on screen, in order.
    pub fn shown(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.notes.len())
            .filter(|&i| {
                let n = &self.notes[i];
                let here = match self.section {
                    Section::All => n.trashed.is_none(),
                    Section::Starred => n.trashed.is_none() && n.starred,
                    Section::Folder(f) => n.trashed.is_none() && n.folder == Some(f),
                    Section::Trash => n.trashed.is_some(),
                };
                here && n.mentions(&self.search)
            })
            .collect();
        if self.shelf.by_name {
            v.sort_by_key(|&i| self.notes[i].name.to_lowercase());
        } else {
            v.sort_by_key(|&i| std::cmp::Reverse((self.notes[i].edited, self.notes[i].id)));
        }
        v
    }

    // ---- typing ----

    pub(crate) fn type_into(&mut self, field: Field, text: String) {
        self.stop_typing(true);
        self.typing = Some(Typing { field, text });
        self.asks.push(Ask::Keyboard(true));
        self.dirty = true;
    }

    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// A key from any keyboard. Backspace is '\u{8}', Escape '\u{1b}'.
    pub fn key(&mut self, c: char) {
        let Some(t) = &mut self.typing else { return };
        self.dirty = true;
        match c {
            '\u{8}' => {
                t.text.pop();
            }
            '\u{1b}' => return self.stop_typing(false),
            '\n' | '\r' if !matches!(t.field, Field::Words(..)) => return self.stop_typing(true),
            '\r' => t.text.push('\n'),
            c if c == '\n' || !c.is_control() => t.text.push(c),
            _ => {}
        }
        match &t.field {
            Field::Search => {
                self.search = t.text.clone();
                self.scroll_y = 0.0;
            }
            Field::Words(k, _) => {
                let (k, text) = (*k, t.text.clone());
                self.set_words(k, text);
            }
            _ => {}
        }
    }

    /// The on-screen keyboard was put away by hand.
    pub fn keyboard_gone(&mut self) {
        if matches!(&self.typing, Some(t) if matches!(t.field, Field::Search | Field::Words(..))) {
            self.stop_typing(true);
        }
    }

    pub(crate) fn stop_typing(&mut self, keep: bool) {
        let Some(t) = self.typing.take() else { return };
        self.asks.push(Ask::Keyboard(false));
        self.dirty = true;
        let text = t.text.trim().to_string();
        match t.field {
            Field::NoteName(i) if keep && !text.is_empty() => {
                self.notes[i].name = text;
                self.touch(i);
            }
            Field::FolderName(i) if keep && !text.is_empty() => {
                self.shelf.folders[i].name = text;
                self.shelf_changed();
            }
            Field::NewFolder if keep && !text.is_empty() => {
                let id = self.new_id();
                let color = BLOCKS[self.shelf.folders.len() % BLOCKS.len()];
                self.shelf.folders.push(Folder { id, name: text, color });
            }
            Field::Search if !keep => self.search.clear(),
            Field::Words(k, was) => self.finish_words(k, was, text.is_empty()),
            _ => {}
        }
    }

    // ---- pictures, PDFs, sound ----

    fn arrange(&mut self, change: impl FnOnce(&mut Vec<Option<usize>>)) {
        let Screen::Note(i) = self.screen else { return };
        let mut order = (0..self.notes[i].pages.len()).map(Some).collect();
        change(&mut order);
        self.notes[i].arrange(&order);
        self.selection = None;
        self.ink_changed();
    }

    /// A picture the person chose is now in the notes folder.
    pub fn picture_ready(&mut self, id: Id) {
        let Some((w, h)) = self.store.as_deref().and_then(|d| store::picture_size(d, id)) else { return };
        let [cx, cy] = self.camera.to_world(self.w / 2.0, self.h / 2.0);
        let k = (520.0 / w as f32).min(520.0 / h as f32);
        let (w, h) = (w as f32 * k, h as f32 * k);
        let r = rect((cx - w / 2.0).clamp(0.0, PAGE_W - w), (cy - h / 2.0).max(20.0), w, h);
        let Some(n) = self.note_mut() else { return };
        let k = n.add(Item::new(crate::model::Body::Picture(id), r));
        self.ink_changed();
        self.tool = Tool::Lasso;
        self.select(vec![k]);
    }

    /// A PDF's pages are now pictures `first..first + count`.
    pub fn pdf_ready(&mut self, first: Id, count: u64, name: &str) {
        let Screen::Note(i) = self.screen else { return };
        if count == 0 {
            return self.say("That PDF won't open");
        }
        let n = &mut self.notes[i];
        let blank = n.live_items().next().is_none() && n.alive().next().is_none() && n.pages.iter().all(|p| p.back.is_none());
        let order: Vec<Option<usize>> = (0..n.pages.len()).map(Some).chain(vec![None; count as usize]).collect();
        n.arrange(&order[if blank { n.pages.len() } else { 0 }..]);
        let from = n.pages.len() - count as usize;
        for k in 0..count {
            n.pages[from + k as usize].back = Some(first + k);
        }
        if blank && n.name.starts_with("Untitled") && !name.is_empty() {
            n.name = name.into();
        }
        self.ink_changed();
        self.go_page(from);
    }

    fn export(&mut self, i: usize) {
        let Some(dir) = self.store.clone() else { return };
        self.save();
        let path = dir.join("export.pdf");
        match crate::export::pdf(&self.notes[i], &self.scene.text, &dir).and_then(|b| std::fs::write(&path, b)) {
            Ok(()) => self.asks.push(Ask::Export(path, self.notes[i].name.clone())),
            Err(_) => self.say("Couldn't make the PDF"),
        }
    }

    fn stop_recording(&mut self) {
        let Some((id, since)) = self.recording.take() else { return };
        self.asks.push(Ask::StopRecording);
        if let Screen::Note(i) = self.screen {
            self.notes[i].clips.push(Clip { id, seconds: (self.now - since).round() as u32 });
            self.touch(i);
        }
    }

    /// The microphone isn't available.
    pub fn recording_failed(&mut self) {
        self.recording = None;
        self.say("SmartNotes needs the microphone to record");
    }

    fn stop_playing(&mut self) {
        if self.playing.take().is_some() {
            self.asks.push(Ask::StopPlaying);
        }
    }

    /// The recording reached its end.
    pub fn played(&mut self) {
        self.playing = None;
        self.dirty = true;
    }

    // ---- undo ----

    pub fn undo(&mut self) {
        self.selection = None;
        if self.note_mut().is_some_and(|n| n.undo()) {
            self.ink_changed();
        }
    }

    pub fn redo(&mut self) {
        self.selection = None;
        if self.note_mut().is_some_and(|n| n.redo()) {
            self.ink_changed();
        }
    }

    /// The pen is hovering, so a palm may be down.
    pub fn hover(&mut self, now: f64) {
        self.last_pen = now;
    }

    /// The system back button. False means the app should close.
    pub fn back(&mut self) -> bool {
        self.dirty = true;
        if self.typing.is_some() {
            self.stop_typing(false);
        } else if self.menu.take().is_some() || self.selection.take().is_some() || self.picked.take().is_some() {
        } else if self.reading || self.panel {
            (self.reading, self.panel) = (false, false);
        } else if self.focus.is_some() {
            self.look_at(None);
        } else if self.note().is_some() {
            self.go_home();
        } else if self.drawer && self.drawer_over() {
            self.slide_drawer(false);
        } else if self.section != Section::All {
            self.section = Section::All;
        } else {
            return false;
        }
        true
    }

    /// Call after any change to the page.
    pub(crate) fn ink_changed(&mut self) {
        self.ink_stale = true;
        self.dirty = true;
        let Screen::Note(i) = self.screen else { return };
        self.notes[i].edited = store::now();
        self.touch(i);
        let n = &self.notes[i];
        let (now, solved) = (self.now, &mut self.solved);
        solved.retain(|&q, _| q < n.questions.len());
        for q in 0..n.questions.len() {
            if n.questions[q].alive && n.solved(q) {
                solved.entry(q).or_insert(now);
            } else {
                solved.remove(&q);
            }
        }
        let gone = |q: usize| n.questions.get(q).is_none_or(|q| !q.alive);
        match self.hint {
            Some((q, _)) if gone(q) => self.hint = None,
            Some((q, l)) if n.lines(q).get(l).is_none_or(|l| l.state != State::Wrong) => self.hint_open.go(0.0, now, 0.3),
            _ => {}
        }
        if self.focus.is_some_and(gone) {
            self.look_at(None);
        }
    }

    fn open_hint(&mut self, q: usize, l: usize) {
        self.hint = Some((q, l));
        self.hint_open = Ease::at(0.0);
        self.hint_open.go(1.0, self.now, 0.32);
    }

    // ---- moving around ----

    /// Scroll wheel and trackpad.
    pub fn scroll(&mut self, dx: f32, dy: f32) {
        self.stop_moving();
        self.slide(dx, dy);
    }

    fn slide(&mut self, dx: f32, dy: f32) {
        self.dirty = true;
        if self.screen == Screen::Library {
            self.scroll_y = (self.scroll_y - dy).clamp(0.0, (self.tall - self.h).max(0.0));
        } else if self.panel && self.touches.down.first().is_some_and(|t| t.1 > self.w - PANEL) {
            self.panel_y = (self.panel_y - dy).clamp(0.0, (self.panel_tall - self.h).max(0.0));
        } else {
            self.camera.x += dx;
            self.camera.y += dy;
            self.clamp();
        }
    }

    pub fn zoom(&mut self, x: f32, y: f32, by: f32) {
        if self.note().is_none() {
            return;
        }
        self.stop_moving();
        let fit = self.fit();
        let c = self.camera;
        let z = (c.zoom * by).clamp(fit * 0.5, fit * 5.0);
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

    fn touch_down(&mut self, p: &Pointer) {
        let now = self.now;
        let t = &mut self.touches;
        if t.down.is_empty() {
            *t = Touches { start: now, last: now, ..Default::default() };
        }
        t.down.retain(|d| d.0 != p.id);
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
        let done = t.tapped;
        match t.most {
            2 if tap => self.undo(),
            3 if tap => self.redo(),
            1 if tap => {
                self.selection = None;
                self.dirty = true;
                if done || self.reading {
                    return;
                }
                let [x, y] = self.camera.to_world(p.x, p.y);
                match self.tool {
                    Tool::Words => self.words_at(x, y),
                    Tool::Lasso => self.lasso(&[[x, y]]),
                    _ => {}
                }
            }
            1 if now - t.last < 0.06 => self.fling = Some((t.speed, now)),
            _ => {}
        }
    }

    fn fit(&self) -> f32 {
        ((self.w - 2.0 * MARGIN) / PAGE_W).max(0.1)
    }

    fn rest(&self) -> Camera {
        Camera { x: MARGIN, y: self.head() + MARGIN, zoom: self.fit() }
    }

    fn clamp(&mut self) {
        let low = self.note().map_or(0.0, |n| n.bottom());
        let z = self.camera.zoom;
        let wide = PAGE_W * z;
        self.camera.x = if wide + 2.0 * MARGIN <= self.w + 1.0 {
            (self.w - wide) / 2.0
        } else {
            self.camera.x.clamp(self.w - wide - MARGIN, MARGIN)
        };
        let top = self.head() + MARGIN;
        self.camera.y = self.camera.y.clamp((self.h - 130.0 - low * z).min(top), top);
    }

    pub(crate) fn go_page(&mut self, p: usize) {
        let z = self.fit();
        let to = Camera { y: self.head() + MARGIN - p as f32 * STRIDE * z, ..self.rest() };
        self.focus = None;
        self.focus_fade.go(0.0, self.now, 0.2);
        self.travel = Some((self.camera, to, self.now));
    }

    /// Zoom to one question, or back to the page.
    pub fn look_at(&mut self, q: Option<usize>) {
        let was = self.focus;
        self.focus = q;
        let Some(n) = self.note() else { return };
        let to = match q.or(was) {
            Some(k) if q.is_some() => {
                let f = n.questions[k].frame;
                let head = self.head();
                // The stepper sits below it.
                let (w, h) = (self.w - 112.0, self.h - head - 132.0);
                let zoom = (w / f.w).min(h / f.h).min(self.fit() * 2.2);
                Camera {
                    x: (self.w - f.w * zoom) / 2.0 - f.x * zoom,
                    y: head + (self.h - head - 76.0 - f.h * zoom) / 2.0 - f.y * zoom,
                    zoom,
                }
            }
            Some(k) => {
                let r = self.rest();
                let y = n.questions.get(k).map_or(0.0, |q| q.frame.y);
                Camera { y: (r.y - (y - 44.0).max(0.0) * r.zoom), ..r }
            }
            None => self.rest(),
        };
        self.travel = Some((self.camera, to, self.now));
        self.fling = None;
        self.faded = q.or(self.faded);
        self.focus_fade.go(q.is_some() as u8 as f32, self.now, 0.3);
        self.ink_stale = true;
        self.dirty = true;
    }

    pub(crate) fn gap(&self) -> Gap {
        let (Some((q, l)), Some(n)) = (self.hint, self.note()) else { return Gap::default() };
        Gap::open(n, q, l, HINT * self.hint_open.now(self.now))
    }

    // ---- the checking demo ----

    pub fn replay(&mut self) {
        let Screen::Note(i) = self.screen else { return };
        demo::reset(&mut self.notes[i]);
        self.touch(i);
        self.open(i);
        self.player = Some(Player { steps: demo::replay().into_iter(), at: self.now, writing: None });
    }

    fn play(&mut self) {
        let now = self.now;
        let Some(mut p) = self.player.take() else { return };
        if let Some((s, start, len)) = &p.writing {
            let k = ((now - start) / len).clamp(0.0, 1.0);
            let points = s.points();
            let shown = ((points.len() as f64 * k) as usize).max(1);
            self.live = Some((-1, Live::replay(points[..shown].to_vec())));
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
        } else {
            self.live = None;
        }
        while p.writing.is_none() && now >= p.at {
            match p.steps.next() {
                None => return,
                Some(Step::Wait(s)) => p.at = now + s,
                Some(Step::OpenHint(q, l)) => self.open_hint(q, l),
                Some(Step::EraseWrong(q)) => {
                    if let Some(n) = self.note_mut() {
                        let wrong = |s: &Item| s.alive && s.question == Some(q) && s.reading.is_some_and(|r| r.wrong);
                        let ids: Vec<usize> = (0..n.items.len()).filter(|&i| wrong(&n.items[i])).collect();
                        ids.iter().for_each(|&i| n.items[i].alive = false);
                        n.record(Undo::Flip(ids));
                    }
                    self.ink_changed();
                }
                Some(Step::Write(s)) => {
                    let long: f32 = s.points().windows(2).map(|p| (p[0].x - p[1].x).hypot(p[0].y - p[1].y)).sum();
                    self.chrome_at = None;
                    p.writing = Some((s, now, (long as f64 / 260.0).max(0.08)));
                }
            }
        }
        self.player = Some(p);
    }
}
