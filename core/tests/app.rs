use smartnotes::app::*;
use smartnotes::model::{page_at, Body, Nib, State};
use smartnotes::shapes::Shape;
use std::path::PathBuf;

struct Desk {
    app: App,
    t: f64,
}

impl Desk {
    /// A blank note, settled.
    fn new() -> Self {
        Self::with(|a| a.new_note())
    }
    fn demo() -> Self {
        Self::with(|a| a.open(0))
    }
    fn with(set: impl Fn(&mut App)) -> Self {
        Self::of(App::new(1200.0, 750.0, 2.0), set)
    }
    fn of(mut app: App, set: impl Fn(&mut App)) -> Self {
        set(&mut app);
        let mut d = Desk { app, t: 0.0 };
        d.wait(1.0);
        d
    }
    fn wait(&mut self, s: f64) {
        let end = self.t + s;
        while self.t < end {
            self.t += 1.0 / 60.0;
            self.app.frame(self.t);
        }
    }
    fn send(&mut self, id: i32, kind: Kind, phase: Phase, x: f32, y: f32) {
        self.t += 0.008;
        self.app.pointer(&Pointer { id, kind, phase, x, y, pressure: 0.5, time: self.t });
    }
    fn path(&mut self, kind: Kind, points: &[[f32; 2]]) {
        self.send(1, kind, Phase::Down, points[0][0], points[0][1]);
        for s in points.windows(2) {
            for i in 1..=10 {
                let k = i as f32 / 10.0;
                self.send(1, kind, Phase::Move, s[0][0] + (s[1][0] - s[0][0]) * k, s[0][1] + (s[1][1] - s[0][1]) * k);
            }
        }
        let end = points[points.len() - 1];
        self.send(1, kind, Phase::Up, end[0], end[1]);
        self.app.frame(self.t);
    }
    fn drag(&mut self, kind: Kind, a: [f32; 2], b: [f32; 2]) {
        self.path(kind, &[a, b]);
    }
    fn tap(&mut self, x: f32, y: f32) {
        self.send(1, Kind::Pen, Phase::Down, x, y);
        self.send(1, Kind::Pen, Phase::Up, x, y);
        self.wait(1.5);
    }
    fn write(&mut self, s: &str) {
        s.chars().for_each(|c| self.app.key(c));
    }
    fn ink(&self) -> usize {
        self.app.note().unwrap().live_items().count()
    }
    /// Screen to page.
    fn page(&self, x: f32, y: f32) -> [f32; 2] {
        self.app.scene.camera.to_world(x, y)
    }
    fn words(&self) -> Vec<String> {
        let n = self.app.note().unwrap();
        n.live_items().filter_map(|i| if let Body::Words { text, .. } = &i.body { Some(text.clone()) } else { None }).collect()
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("smartnotes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

// ---- writing ----

#[test]
fn pen_writes_and_finger_does_not() {
    let mut d = Desk::new();
    d.drag(Kind::Finger, [400.0, 300.0], [500.0, 300.0]);
    assert_eq!(d.ink(), 0);
    d.drag(Kind::Pen, [400.0, 300.0], [500.0, 300.0]);
    assert_eq!(d.ink(), 1);
}

#[test]
fn finger_draws_when_asked_to() {
    let mut d = Desk::new();
    d.app.tap(Hit::Finger);
    d.drag(Kind::Finger, [400.0, 300.0], [500.0, 300.0]);
    assert_eq!(d.ink(), 1);
    // Two fingers still scroll, and leave no mark.
    d.wait(2.0);
    d.send(1, Kind::Finger, Phase::Down, 400.0, 500.0);
    d.send(2, Kind::Finger, Phase::Down, 600.0, 500.0);
    for i in 1..20 {
        d.send(1, Kind::Finger, Phase::Move, 400.0, 500.0 - i as f32 * 8.0);
        d.send(2, Kind::Finger, Phase::Move, 600.0, 500.0 - i as f32 * 8.0);
    }
    d.send(1, Kind::Finger, Phase::Up, 400.0, 340.0);
    d.send(2, Kind::Finger, Phase::Up, 600.0, 340.0);
    d.wait(1.0);
    assert_eq!(d.ink(), 1);
    assert!(d.page(0.0, 64.0)[1] > 50.0);
}

#[test]
fn a_palm_beside_the_pen_does_nothing() {
    let mut d = Desk::new();
    d.send(1, Kind::Pen, Phase::Down, 400.0, 300.0);
    for (id, x) in [(2, 600.0), (3, 700.0)] {
        d.send(id, Kind::Finger, Phase::Down, x, 600.0);
        d.send(id, Kind::Finger, Phase::Up, x, 600.0);
    }
    d.send(1, Kind::Pen, Phase::Move, 500.0, 300.0);
    d.send(1, Kind::Pen, Phase::Up, 500.0, 300.0);
    assert_eq!(d.ink(), 1);
}

#[test]
fn two_finger_tap_undoes() {
    let mut d = Desk::new();
    d.drag(Kind::Pen, [400.0, 300.0], [500.0, 300.0]);
    d.wait(1.0);
    for p in [Phase::Down, Phase::Up] {
        d.send(1, Kind::Finger, p, 500.0, 400.0);
        d.send(2, Kind::Finger, p, 600.0, 400.0);
    }
    assert_eq!(d.ink(), 0);
    d.app.redo();
    assert_eq!(d.ink(), 1);
}

#[test]
fn tools_leave_while_writing_and_come_back() {
    let mut d = Desk::new();
    d.send(1, Kind::Pen, Phase::Down, 400.0, 300.0);
    d.wait(0.4);
    // The bar is gone, so nothing under the pen can be pressed by accident.
    d.send(1, Kind::Pen, Phase::Move, 327.0, 32.0);
    d.send(1, Kind::Pen, Phase::Up, 327.0, 32.0);
    assert_eq!(d.ink(), 1);
    d.wait(2.0);
    d.tap(327.0, 32.0);
    assert_eq!(d.app.tool, Tool::Eraser);
}

#[test]
fn nothing_redraws_when_nothing_happens() {
    let mut d = Desk::new();
    d.drag(Kind::Pen, [400.0, 300.0], [500.0, 300.0]);
    d.wait(3.0);
    assert_eq!(d.app.wake(), None);
    for set in [|a: &mut App| a.tap(Hit::Search), |a: &mut App| a.open(3), |_: &mut App| {}] {
        assert_eq!(Desk::with(set).app.wake(), None);
    }
}

#[test]
fn eraser_takes_whole_strokes_and_undo_returns_them() {
    let mut d = Desk::new();
    d.drag(Kind::Pen, [400.0, 300.0], [500.0, 300.0]);
    d.drag(Kind::Pen, [400.0, 500.0], [500.0, 500.0]);
    d.drag(Kind::Eraser, [450.0, 280.0], [450.0, 320.0]);
    assert_eq!(d.ink(), 1);
    d.app.undo();
    assert_eq!(d.ink(), 2);
}

#[test]
fn area_eraser_cuts_a_stroke_in_two() {
    let mut d = Desk::new();
    d.drag(Kind::Pen, [400.0, 300.0], [600.0, 300.0]);
    d.app.tap(Hit::Rub(true));
    d.drag(Kind::Eraser, [500.0, 270.0], [500.0, 330.0]);
    assert_eq!(d.ink(), 2);
    let [x, _] = d.page(500.0, 300.0);
    assert!(d.app.note().unwrap().live_items().all(|s| s.points().iter().all(|p| (p.x - x).abs() > 8.0)));
    d.app.undo();
    assert_eq!(d.ink(), 1);
    d.app.redo();
    assert_eq!(d.ink(), 2);
}

#[test]
fn holding_the_pen_still_straightens_the_line() {
    let mut d = Desk::new();
    d.send(1, Kind::Pen, Phase::Down, 300.0, 300.0);
    for i in 1..=30 {
        let wobble = (i as f32 * 0.5).sin() * 5.0;
        d.send(1, Kind::Pen, Phase::Move, 300.0 + i as f32 * 8.0, 300.0 + i as f32 * 3.0 + wobble);
    }
    d.send(1, Kind::Pen, Phase::Move, 540.0, 390.0);
    d.wait(0.8);
    d.send(1, Kind::Pen, Phase::Up, 540.0, 390.0);
    let n = d.app.note().unwrap();
    let p = n.live_items().next().unwrap().points();
    let (a, b) = (p[0], p[p.len() - 1]);
    let off = |q: &smartnotes::model::Point| ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)).abs() / (b.x - a.x).hypot(b.y - a.y);
    assert!(p.iter().all(|q| off(q) < 0.1));
}

#[test]
fn rough_shapes_come_out_tidy() {
    let mut d = Desk::new();
    d.app.tool = Tool::Shape;
    d.path(Kind::Pen, &[[300.0, 300.0], [503.0, 296.0], [498.0, 452.0], [304.0, 447.0], [302.0, 304.0]]);
    let n = d.app.note().unwrap();
    let s = n.live_items().next().unwrap();
    let b = s.bounds;
    let on_edge = |x: f32, y: f32| (x - b.x).abs() < 0.1 || (x - b.right()).abs() < 0.1 || (y - b.y).abs() < 0.1 || (y - b.bottom()).abs() < 0.1;
    assert!(s.points().iter().all(|p| on_edge(p.x, p.y)), "not a clean box");
}

#[test]
fn an_arrow_is_one_undo() {
    let mut d = Desk::new();
    d.app.tool = Tool::Shape;
    d.app.tap(Hit::Shape(Shape::Arrow));
    d.drag(Kind::Pen, [300.0, 300.0], [500.0, 400.0]);
    assert_eq!(d.ink(), 2);
    d.app.undo();
    assert_eq!(d.ink(), 0);
}

#[test]
fn harder_presses_make_wider_fountain_lines() {
    let wide = |press: f32| {
        let mut d = Desk::new();
        d.app.tap(Hit::Nib(Nib::Fountain));
        for (i, phase) in [Phase::Down].into_iter().chain([Phase::Move; 20]).chain([Phase::Up]).enumerate() {
            d.app.pointer(&Pointer { id: 1, kind: Kind::Pen, phase, x: 300.0 + i as f32 * 6.0, y: 300.0, pressure: press, time: 1.1 + i as f64 * 0.01 });
        }
        d.app.note().unwrap().items[0].points()[15].r
    };
    assert!(wide(0.9) > wide(0.1) * 1.8);
}

// ---- selecting ----

#[test]
fn lassoed_ink_moves_grows_recolors_and_comes_back() {
    let mut d = Desk::new();
    d.drag(Kind::Pen, [400.0, 300.0], [500.0, 300.0]);
    d.drag(Kind::Pen, [900.0, 300.0], [1000.0, 300.0]);
    d.wait(2.0);
    d.app.tool = Tool::Lasso;
    d.path(Kind::Pen, &[[360.0, 250.0], [560.0, 250.0], [560.0, 350.0], [360.0, 350.0], [360.0, 260.0]]);
    let at = |d: &Desk, i: usize| d.app.note().unwrap().items[i].bounds;
    let (before, other) = (at(&d, 0), at(&d, 1));
    d.wait(2.0);
    d.drag(Kind::Pen, [450.0, 300.0], [450.0, 500.0]);
    let z = d.app.scene.camera.zoom;
    assert!((at(&d, 0).y - before.y - 200.0 / z).abs() < 1.0);
    assert_eq!(at(&d, 1), other);
    d.app.tap(Hit::Menu(Menu::Recolor));
    d.app.tap(Hit::Color(6));
    assert!(matches!(d.app.note().unwrap().items[0].body, Body::Ink { color, .. } if color == smartnotes::theme::PALETTE[6]));
    d.app.undo();
    d.app.undo();
    assert_eq!(at(&d, 0), before);
}

#[test]
fn copied_ink_pastes_into_another_note() {
    let mut d = Desk::new();
    d.drag(Kind::Pen, [400.0, 300.0], [500.0, 300.0]);
    d.wait(2.0);
    d.app.tool = Tool::Lasso;
    d.tap(450.0, 300.0);
    d.app.tap(Hit::Copy);
    d.app.new_note();
    d.wait(1.0);
    assert_eq!(d.ink(), 0);
    d.app.tap(Hit::Paste);
    assert_eq!(d.ink(), 1);
    d.app.tap(Hit::Cut);
    assert_eq!(d.ink(), 0);
}

// ---- text ----

#[test]
fn typing_makes_a_text_box_that_can_be_edited_again() {
    let mut d = Desk::new();
    d.app.tool = Tool::Words;
    d.tap(400.0, 300.0);
    d.write("helo\u{8}lo");
    d.tap(800.0, 200.0);
    d.app.key('\u{1b}');
    assert_eq!(d.words(), ["hello"]);
    // Tapping it opens it again instead of starting another.
    d.tap(410.0, 300.0);
    d.write(" there");
    d.app.tap(Hit::Tool(Tool::Pen));
    assert_eq!(d.words(), ["hello there"]);
    d.app.undo();
    assert_eq!(d.words(), ["hello"]);
}

#[test]
fn a_finger_can_type_and_move_things() {
    let mut d = Desk::new();
    d.app.tool = Tool::Words;
    let touch = |d: &mut Desk, x: f32, y: f32| {
        d.send(1, Kind::Finger, Phase::Down, x, y);
        d.send(1, Kind::Finger, Phase::Up, x, y);
        d.wait(1.0);
    };
    touch(&mut d, 400.0, 250.0);
    d.write("hi");
    // The first tap away only finishes.
    touch(&mut d, 900.0, 250.0);
    assert!(!d.app.is_typing());
    assert_eq!(d.words(), ["hi"]);
    d.app.tool = Tool::Lasso;
    touch(&mut d, 410.0, 250.0);
    let before = d.app.note().unwrap().items[0].bounds;
    d.drag(Kind::Finger, [410.0, 250.0], [410.0, 350.0]);
    let moved = d.app.note().unwrap().items[0].bounds.y - before.y;
    assert!((moved - 100.0 / d.app.scene.camera.zoom).abs() < 1.0, "{moved}");
}

#[test]
fn empty_text_boxes_leave_nothing() {
    let mut d = Desk::new();
    d.app.tool = Tool::Words;
    d.tap(400.0, 300.0);
    d.app.tap(Hit::Tool(Tool::Pen));
    assert_eq!(d.ink(), 0);
    assert!(d.app.note().unwrap().done.is_empty());
}

// ---- pages ----

#[test]
fn pages_can_be_added_moved_copied_and_removed() {
    let mut d = Desk::new();
    d.drag(Kind::Pen, [400.0, 300.0], [500.0, 300.0]);
    d.app.tap(Hit::AddPage);
    d.app.tap(Hit::PageDown(0));
    let page = |d: &Desk| page_at(d.app.note().unwrap().live_items().next().unwrap().middle()[1]);
    assert_eq!(page(&d), 1);
    d.app.tap(Hit::PageCopy(1));
    assert_eq!((d.ink(), d.app.note().unwrap().pages.len()), (2, 3));
    d.app.tap(Hit::PageGone(0));
    assert_eq!(page(&d), 0);
    for _ in 0..4 {
        d.app.undo();
    }
    assert_eq!((d.ink(), d.app.note().unwrap().pages.len(), page(&d)), (1, 1, 0));
}

#[test]
fn a_note_always_has_a_page() {
    let mut d = Desk::new();
    d.app.tap(Hit::PageGone(0));
    assert_eq!(d.app.note().unwrap().pages.len(), 1);
}

#[test]
fn a_pdf_takes_over_a_blank_note_but_not_a_used_one() {
    let mut d = Desk::new();
    d.app.pdf_ready(500, 3, "Homework");
    let n = d.app.note().unwrap();
    assert_eq!((n.pages.len(), n.name.as_str()), (3, "Homework"));
    assert_eq!(n.pages[2].back, Some(502));
    d.app.pdf_ready(900, 2, "More");
    let n = d.app.note().unwrap();
    assert_eq!((n.pages.len(), n.pages[3].back), (5, Some(900)));
}

// ---- library ----

#[test]
fn notes_go_in_folders_and_search_finds_typed_words() {
    let mut d = Desk::with(|_| {});
    d.app.tap(Hit::NewFolder);
    d.write("Chemistry\n");
    let id = d.app.shelf.folders.last().unwrap().id;
    d.app.tap(Hit::MoveNote(5));
    d.app.tap(Hit::MoveTo(Some(id)));
    d.app.tap(Hit::Section(Section::Folder(id)));
    assert_eq!(d.app.shown(), [5]);
    d.app.tap(Hit::Section(Section::All));
    d.app.tap(Hit::Search);
    d.write("QUIZ");
    assert_eq!(d.app.shown().len(), 1);
    d.app.key('\u{1b}');
    assert_eq!(d.app.shown().len(), 7);
    // Removing a folder never removes notes.
    let at = d.app.shelf.folders.len() - 1;
    d.app.tap(Hit::DropFolder(at));
    assert_eq!(d.app.shown().len(), 7);
}

#[test]
fn the_trash_gives_notes_back() {
    let mut d = Desk::with(|_| {});
    d.app.tap(Hit::Trash(2));
    assert!(!d.app.shown().contains(&2));
    d.app.tap(Hit::Section(Section::Trash));
    assert_eq!(d.app.shown(), [2]);
    d.app.tap(Hit::Restore(2));
    d.app.tap(Hit::Section(Section::All));
    assert_eq!(d.app.shown().len(), 7);
    d.app.tap(Hit::Trash(2));
    d.app.tap(Hit::EmptyTrash);
    assert_eq!(d.app.notes.len(), 6);
}

#[test]
fn holding_a_note_opens_its_menu_and_dragging_scrolls() {
    let mut d = Desk::with(|_| {});
    let open = |d: &Desk| d.app.screen != Screen::Library;
    d.send(1, Kind::Finger, Phase::Down, 400.0, 250.0);
    d.wait(0.8);
    d.send(1, Kind::Finger, Phase::Up, 400.0, 250.0);
    assert!(!open(&d));
    // The menu is up: a tap elsewhere only closes it.
    d.tap(1150.0, 250.0);
    assert!(!open(&d));
    d.wait(0.5);
    d.drag(Kind::Finger, [400.0, 500.0], [400.0, 200.0]);
    assert!(!open(&d));
    d.wait(1.0);
    d.drag(Kind::Finger, [400.0, 200.0], [400.0, 600.0]);
    d.wait(1.0);
    d.tap(400.0, 250.0);
    assert!(open(&d));
}

#[test]
fn on_a_small_screen_the_drawer_covers_the_notes_until_tapped_away() {
    let mut d = Desk::of(App::new(700.0, 1100.0, 2.0), |_| {});
    d.tap(36.0, 32.0);
    // This card is under the dimmed part, so tapping it only shuts the drawer.
    d.tap(500.0, 250.0);
    assert_eq!(d.app.screen, Screen::Library);
    d.tap(500.0, 250.0);
    assert_ne!(d.app.screen, Screen::Library);
}

// ---- keeping things ----

#[test]
fn everything_is_there_after_a_restart() {
    let dir = folder("restart");
    let start = || App::load(1200.0, 750.0, 2.0, &dir);
    let mut d = Desk::of(start(), |a| a.new_note());
    d.drag(Kind::Pen, [400.0, 300.0], [500.0, 300.0]);
    d.app.tap(Hit::Tool(Tool::Words));
    d.wait(1.5);
    d.tap(400.0, 500.0);
    d.write("keep me");
    d.app.tap(Hit::Nib(Nib::Pencil));
    // Nothing is told to save: it happens on its own.
    d.wait(2.0);
    let n = d.app.note().unwrap();
    let (id, items) = (n.id, n.items.clone());
    drop(d);
    let app = start();
    let n = app.notes.iter().find(|n| n.id == id).unwrap();
    assert_eq!(n.items, items);
    assert_eq!(app.shelf.kit.nib, Nib::Pencil);
    assert_eq!(app.notes.len(), 8);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_broken_file_never_loses_the_others() {
    let dir = folder("broken");
    App::load(1200.0, 750.0, 2.0, &dir);
    std::fs::write(dir.join("note-3.bin"), b"\x01nonsense").unwrap();
    let app = App::load(1200.0, 750.0, 2.0, &dir);
    assert_eq!(app.notes.len(), 6);
    // The bad file is set aside, not thrown away.
    assert!(dir.join("note-3.unreadable").exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_note_saves_as_a_pdf() {
    let dir = folder("pdf");
    let mut d = Desk::of(App::load(1200.0, 750.0, 2.0, &dir), |a| a.open(1));
    d.app.tap(Hit::Export);
    let Some(Ask::Export(path, name)) = d.app.asks.iter().find(|a| matches!(a, Ask::Export(..))).cloned() else { panic!("nothing to save") };
    assert_eq!(name, d.app.notes[1].name);
    let pdf = std::fs::read(path).unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    // Every entry in the table points at its object.
    let text = String::from_utf8_lossy(&pdf);
    let at: usize = text.trim_end().lines().rev().nth(1).unwrap().parse().unwrap();
    let table = String::from_utf8_lossy(&pdf[at..]).into_owned();
    for (i, line) in table.lines().skip(3).take_while(|l| l.ends_with(" n ")).enumerate() {
        let from: usize = line[..10].parse().unwrap();
        assert!(pdf[from..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
    }
    std::fs::remove_dir_all(dir).unwrap();
}

// ---- questions ----

#[test]
fn dragging_out_a_question_frames_the_ink_inside() {
    let mut d = Desk::new();
    d.drag(Kind::Pen, [400.0, 300.0], [500.0, 300.0]);
    d.wait(2.0);
    d.app.tool = Tool::Question;
    d.drag(Kind::Pen, [300.0, 200.0], [800.0, 400.0]);
    assert_eq!(d.app.note().unwrap().items[0].question, Some(0));
    // A second frame may not cover the first.
    d.drag(Kind::Pen, [350.0, 250.0], [900.0, 450.0]);
    assert_eq!(d.app.note().unwrap().questions.len(), 1);
}

#[test]
fn frames_grow_and_push_the_next_one_down() {
    let mut d = Desk::new();
    d.app.tool = Tool::Question;
    d.drag(Kind::Pen, [200.0, 130.0], [900.0, 260.0]);
    d.drag(Kind::Pen, [200.0, 320.0], [900.0, 460.0]);
    d.app.tool = Tool::Pen;
    d.drag(Kind::Pen, [300.0, 240.0], [400.0, 256.0]);
    let q = &d.app.note().unwrap().questions;
    assert!(q[0].frame.bottom() > 190.0 && !q[0].frame.overlaps(&q[1].frame), "{q:?}");
}

#[test]
fn your_own_ink_is_never_marked() {
    let mut d = Desk::demo();
    // A stroke of yours on a line the demo calls right makes it unread.
    let n = d.app.note().unwrap();
    assert_eq!(n.state(0), State::Right);
    let l = n.lines(0)[1];
    let c = d.app.scene.camera;
    let y = c.y + c.zoom * (l.top + l.bottom) / 2.0;
    d.drag(Kind::Pen, [420.0, y], [460.0, y]);
    let n = d.app.note().unwrap();
    assert_eq!(n.lines(0)[1].state, State::Unread);
    assert!(!n.solved(0));
}

#[test]
fn tapping_a_wrong_line_opens_its_hint_and_ignore_clears_it() {
    let mut d = Desk::demo();
    assert_eq!(d.app.note().unwrap().state(1), State::Wrong);
    let l = d.app.note().unwrap().lines(1)[1];
    let c = d.app.scene.camera;
    d.tap(c.x + c.zoom * 520.0, c.y + c.zoom * (l.top + l.bottom) / 2.0);
    // Writing under the open hint lands where it will be once the hint closes.
    d.drag(Kind::Pen, [720.0, 480.0], [760.0, 480.0]);
    let y = d.page(720.0, 480.0)[1];
    let s = d.app.note().unwrap().items.last().unwrap();
    assert!((s.bounds.y - (y - HINT)).abs() < 1.0, "{:?}", s.bounds);
    d.app.undo();
    d.app.tap(Hit::Ignore);
    assert_ne!(d.app.note().unwrap().state(1), State::Wrong);
}

#[test]
fn the_demo_ends_solved_and_can_be_played_again() {
    let mut d = Desk::demo();
    for _ in 0..2 {
        d.app.replay();
        d.wait(20.0);
        assert!(d.app.note().unwrap().solved(1));
        assert_eq!(d.app.wake(), None);
    }
}

#[test]
fn one_question_at_a_time() {
    let mut d = Desk::demo();
    let page = d.app.scene.camera.zoom;
    d.app.look_at(Some(1));
    d.wait(1.0);
    assert!(d.app.scene.camera.zoom > page * 1.2);
    d.app.look_at(None);
    d.wait(1.0);
    assert!((d.app.scene.camera.zoom - page).abs() < 0.01);
}

#[test]
fn a_colour_in_the_bar_goes_back_to_the_pen() {
    let mut d = Desk::new();
    d.app.tap(Hit::Tool(Tool::Eraser));
    d.wait(0.1);
    // The second of the colours, blue.
    d.tap(603.0, 32.0);
    assert_eq!(d.app.tool, Tool::Pen);
    d.drag(Kind::Pen, [300.0, 300.0], [500.0, 400.0]);
    let n = d.app.note().unwrap();
    assert!(matches!(n.live_items().last().unwrap().body, Body::Ink { color, .. } if color == smartnotes::theme::COBALT));
}

#[test]
fn the_bar_below_steps_through_questions() {
    let mut d = Desk::demo();
    let all: Vec<usize> = d.app.note().unwrap().alive().collect();
    d.app.tap(Hit::Question(all[0]));
    d.wait(1.0);
    // Next, next again, then nowhere further to go.
    for at in [1, 2, 2] {
        d.tap(650.0, 702.0);
        assert_eq!(d.app.focus, Some(all[at]));
        // Its own writing is in full colour.
        let f = d.app.note().unwrap().questions[all[at]].frame;
        let mut ink = d.app.scene.ink.shapes.iter().filter(|s| f.has(s.a[0], s.a[1])).peekable();
        assert!(ink.peek().is_some());
        assert!(ink.all(|s| s.fill == smartnotes::theme::INK));
    }
    d.tap(482.0, 702.0);
    assert_eq!(d.app.focus, Some(all[1]));
    d.tap(718.0, 702.0);
    assert_eq!(d.app.focus, None);
}

#[test]
fn a_menu_opens_then_the_app_rests() {
    let mut d = Desk::new();
    d.app.tap(Hit::Menu(Menu::Pen));
    d.app.frame(d.t + 0.02);
    assert!(d.app.wake().is_some_and(|w| w <= d.t + 0.03));
    d.wait(2.0);
    assert_eq!(d.app.wake(), None);
}

// ---- settings ----

#[test]
fn settings_change_how_writing_works_and_stay_set() {
    use smartnotes::settings::{Button, Set};
    let dir = folder("settings");
    let start = || App::load(1200.0, 750.0, 2.0, &dir);
    let mut d = Desk::of(start(), |a| a.new_note());
    // With hiding off, the bar stays put under the pen.
    d.app.tap(Hit::Set(Set::Hide));
    d.send(1, Kind::Pen, Phase::Down, 400.0, 300.0);
    d.wait(0.4);
    d.send(1, Kind::Pen, Phase::Up, 500.0, 300.0);
    d.tap(327.0, 32.0);
    assert_eq!(d.app.tool, Tool::Eraser);
    // The pen's button erases at first, then selects once asked to.
    d.app.tap(Hit::Tool(Tool::Pen));
    d.drag(Kind::Pen, [400.0, 400.0], [500.0, 400.0]);
    d.wait(1.0);
    assert_eq!(d.ink(), 2);
    d.drag(Kind::Button, [450.0, 380.0], [450.0, 420.0]);
    assert_eq!(d.ink(), 1);
    d.app.tap(Hit::Set(Set::Button(Button::Select)));
    d.path(Kind::Button, &[[300.0, 200.0], [600.0, 200.0], [600.0, 350.0], [300.0, 350.0], [300.0, 210.0]]);
    assert_eq!(d.ink(), 1);
    assert_eq!(d.app.tool, Tool::Pen);
    d.wait(2.0);
    drop(d);
    let app = start();
    assert!(!app.shelf.prefs.hide);
    assert_eq!(app.shelf.prefs.button, Button::Select);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_locked_note_needs_its_pin() {
    let mut d = Desk::new();
    d.app.tap(Hit::Tool(Tool::Words));
    d.wait(1.5);
    d.tap(400.0, 500.0);
    d.write("zebra");
    d.app.go_home();
    d.wait(1.0);
    let i = d.app.notes.iter().position(|n| n.mentions("zebra")).unwrap();
    // The first lock asks for a new PIN, twice.
    d.app.tap(Hit::LockNote(i));
    d.write("12341234");
    assert!(d.app.notes[i].locked);
    // Search can't see into it.
    assert!(!d.app.notes[i].mentions("zebra"));
    d.app.visit(i);
    d.write("0000");
    assert_eq!(d.app.screen, Screen::Library);
    d.write("1234");
    assert_eq!(d.app.screen, Screen::Note(i));
}

#[test]
fn a_forgotten_pin_can_go_with_the_tablets_own_lock() {
    let mut d = Desk::with(|a| a.can.owner = true);
    d.app.tap(Hit::LockNote(1));
    d.write("43214321");
    d.app.tap(Hit::DropPin);
    d.app.tap(Hit::Forgot);
    assert!(d.app.asks.contains(&Ask::Owner));
    d.app.owner_here();
    assert!(d.app.shelf.prefs.pin.is_none());
    assert!(!d.app.notes[1].locked);
}

#[test]
fn a_backup_brings_back_only_what_is_missing() {
    let (from, to) = (folder("backup-from"), folder("backup-to"));
    let mut d = Desk::of(App::load(1200.0, 750.0, 2.0, &from), |a| a.new_note());
    d.drag(Kind::Pen, [400.0, 300.0], [500.0, 300.0]);
    d.app.save();
    let mut app = App::load(1200.0, 750.0, 2.0, &to);
    let had = app.notes.len();
    for again in [false, true] {
        std::fs::create_dir_all(to.join("restore")).unwrap();
        for e in std::fs::read_dir(&from).unwrap().flatten() {
            std::fs::copy(e.path(), to.join("restore").join(e.file_name())).unwrap();
        }
        app.restored();
        // The sample notes are already here, so only the new one comes back, once.
        assert_eq!(app.notes.len(), had + 1, "restored again: {again}");
    }
    assert!(!to.join("restore").exists());
    drop(app);
    assert_eq!(App::load(1200.0, 750.0, 2.0, &to).notes.len(), had + 1);
    std::fs::remove_dir_all(from).unwrap();
    std::fs::remove_dir_all(to).unwrap();
}

#[test]
fn notes_from_the_last_version_still_open() {
    let dir = folder("old");
    std::fs::create_dir_all(&dir).unwrap();
    for e in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/old")).unwrap().flatten() {
        std::fs::copy(e.path(), dir.join(e.file_name())).unwrap();
    }
    let mut app = App::load(1200.0, 750.0, 2.0, &dir);
    let n = app.notes.iter().find(|n| n.name == "Old note").expect("the old note");
    assert!(n.live_items().any(|i| matches!(&i.body, Body::Words { text, .. } if text == "hello")));
    assert!(n.live_items().any(|i| matches!(i.body, Body::Ink { .. })));
    let names: Vec<_> = app.shelf.folders.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Math", "Physics", "Personal"]);
    // Saved again in the new way, and read back the same.
    app.tap(Hit::Set(smartnotes::settings::Set::Party));
    app.save();
    assert!(dir.join("library.json").exists());
    let again = App::load(1200.0, 750.0, 2.0, &dir);
    assert_eq!(again.shelf.folders.len(), 3);
    assert!(again.notes.iter().any(|n| n.name == "Old note"));
    std::fs::remove_dir_all(dir).unwrap();
}

// ---- worksheets ----

/// Where page point (x, y) is on the screen.
fn screen(d: &Desk, x: f32, y: f32) -> [f32; 2] {
    let c = d.app.scene.camera;
    [x * c.zoom + c.x, y * c.zoom + c.y]
}

#[test]
fn the_finder_boxes_each_printed_question() {
    use smartnotes::demo::{built_in, BUILT_IN};
    use smartnotes::find::questions;
    // Four questions down the first page, under a title it leaves out.
    let one = questions(&built_in(BUILT_IN).unwrap(), true);
    assert_eq!(one.len(), 4);
    assert!(one[0].y > 200.0, "the title isn't a question");
    assert!(one.windows(2).all(|w| w[0].bottom() <= w[1].y), "boxes don't overlap");
    assert!(one.iter().all(|r| r.bottom() < 1450.0), "the page number stays out");
    // Two by two, then one across: read row by row.
    let two = questions(&built_in(BUILT_IN + 1).unwrap(), false);
    assert_eq!(two.len(), 5);
    assert!(two[0].x < two[1].x && (two[0].y - two[1].y).abs() < 10.0);
    assert!(two[0].right() <= two[1].x, "side by side, not on top of each other");
    assert!(two[4].w > 900.0, "the last one runs across the page");
    // The "y =" line to write on belongs to question 9, not a question of its own.
    assert!(two[4].bottom() > 1340.0);
}

#[test]
fn the_finder_reads_a_grey_photo_too() {
    use smartnotes::demo::{built_in, BUILT_IN};
    let mut page = built_in(BUILT_IN).unwrap();
    // Dim paper, uneven light and specks.
    let w = page.w as usize;
    for (i, p) in page.rgba.chunks_mut(4).enumerate() {
        let (x, y) = (i % w, i / w);
        let light = 0.72 + 0.1 * (x as f32 / w as f32);
        let speck = if (x * 7919 + y * 104729) % 4001 == 0 { 0.5 } else { 1.0 };
        for c in &mut p[..3] {
            *c = (*c as f32 * light * speck) as u8;
        }
    }
    assert_eq!(smartnotes::find::questions(&page, true).len(), 4);
}

#[test]
fn a_worksheet_comes_in_with_its_questions_boxed_as_one_step() {
    use smartnotes::demo::BUILT_IN;
    let mut d = Desk::new();
    d.app.pdf_ready(BUILT_IN, 2, "Algebra sheet");
    let n = d.app.note().unwrap();
    assert_eq!((n.pages.len(), n.alive().count()), (2, 9));
    assert_eq!(n.name, "Algebra sheet");
    // Numbered in reading order.
    let tops: Vec<f32> = n.alive().map(|q| n.questions[q].frame.y).collect();
    assert!(tops.windows(2).all(|w| w[0] <= w[1] + 10.0));
    // One undo takes back the pages and the boxes together.
    d.app.undo();
    let n = d.app.note().unwrap();
    assert_eq!((n.pages.len(), n.alive().count()), (1, 0));
    d.app.redo();
    assert_eq!(d.app.note().unwrap().alive().count(), 9);
    // Looking again finds nothing new.
    d.app.tap(Hit::FindQuestions);
    assert_eq!(d.app.note().unwrap().alive().count(), 9);
}

#[test]
fn boxes_can_be_left_off_a_new_worksheet() {
    let mut d = Desk::new();
    d.app.tap(Hit::Set(smartnotes::settings::Set::Find));
    d.app.pdf_ready(smartnotes::demo::BUILT_IN, 2, "");
    assert_eq!(d.app.note().unwrap().alive().count(), 0);
    // Asked for, they come.
    d.app.tap(Hit::FindQuestions);
    assert_eq!(d.app.note().unwrap().alive().count(), 9);
    d.app.undo();
    assert_eq!(d.app.note().unwrap().alive().count(), 0);
}

#[test]
fn writing_on_a_worksheet_never_moves_the_print() {
    let mut d = Desk::with(|a| a.open(6));
    let before: Vec<_> = { let n = d.app.note().unwrap(); n.alive().map(|q| n.questions[q].frame).collect() };
    // Down to the very bottom of question 1.
    let (a, b) = (screen(&d, 700.0, 440.0), screen(&d, 720.0, 512.0));
    d.drag(Kind::Pen, a, b);
    let n = d.app.note().unwrap();
    let after: Vec<_> = n.alive().map(|q| n.questions[q].frame).collect();
    assert!(after[0].bottom() > before[0].bottom() && after[0].bottom() < before[1].y, "grows only into the gap");
    assert_eq!(after[1..], before[1..], "nothing below moves");
    assert_eq!(n.pages.len(), 2);
}

#[test]
fn the_sample_worksheet_is_not_marked() {
    let d = Desk::with(|a| a.open(6));
    let n = d.app.note().unwrap();
    assert!(n.alive().all(|q| n.state(q) == State::Unread));
    assert!(n.answered(n.alive().next().unwrap()));
    assert!(!n.answered(n.alive().nth(1).unwrap()));
}
