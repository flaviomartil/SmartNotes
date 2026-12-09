use smartnotes::app::*;
use smartnotes::model::State;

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
        Self::with(|a| a.open(3))
    }
    fn with(set: impl Fn(&mut App)) -> Self {
        let mut app = App::new(1200.0, 750.0, 2.0);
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
    fn drag(&mut self, kind: Kind, a: [f32; 2], b: [f32; 2]) {
        self.send(1, kind, Phase::Down, a[0], a[1]);
        for i in 1..=10 {
            let k = i as f32 / 10.0;
            self.send(1, kind, Phase::Move, a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k);
        }
        self.send(1, kind, Phase::Up, b[0], b[1]);
        self.app.frame(self.t);
    }
    fn tap(&mut self, x: f32, y: f32) {
        self.send(1, Kind::Pen, Phase::Down, x, y);
        self.send(1, Kind::Pen, Phase::Up, x, y);
        self.wait(1.5);
    }
    fn ink(&self) -> usize {
        self.app.note().unwrap().strokes.iter().filter(|s| s.alive).count()
    }
}

#[test]
fn pen_writes_and_finger_does_not() {
    let mut d = Desk::new();
    d.drag(Kind::Finger, [400.0, 300.0], [500.0, 300.0]);
    assert_eq!(d.ink(), 0);
    d.drag(Kind::Pen, [400.0, 300.0], [500.0, 300.0]);
    assert_eq!(d.ink(), 1);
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
    d.wait(0.5);
    // The rail is gone, so nothing under the pen can be pressed by accident.
    d.send(1, Kind::Pen, Phase::Move, 30.0, 100.0);
    d.send(1, Kind::Pen, Phase::Up, 30.0, 100.0);
    assert_eq!(d.ink(), 1);
    d.wait(2.0);
    d.tap(36.0, 64.0 + 68.0 * 2.5);
    assert_eq!(d.app.tool, Tool::Eraser);
}

#[test]
fn nothing_redraws_when_nothing_happens() {
    let mut d = Desk::new();
    d.drag(Kind::Pen, [400.0, 300.0], [500.0, 300.0]);
    d.wait(3.0);
    assert_eq!(d.app.wake(), None);
    let home = Desk::with(|_| {});
    assert_eq!(home.app.wake(), None);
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
fn dragging_out_a_question_frames_the_ink_inside() {
    let mut d = Desk::new();
    d.drag(Kind::Pen, [400.0, 300.0], [500.0, 300.0]);
    d.wait(2.0);
    d.app.tool = Tool::Question;
    d.drag(Kind::Pen, [300.0, 200.0], [800.0, 400.0]);
    assert_eq!(d.app.note().unwrap().strokes[0].question, Some(0));
    // A second frame may not cover the first.
    d.drag(Kind::Pen, [350.0, 250.0], [900.0, 450.0]);
    assert_eq!(d.app.note().unwrap().questions.len(), 1);
}

#[test]
fn frames_grow_and_push_the_next_one_down() {
    let mut d = Desk::new();
    d.app.tool = Tool::Question;
    d.drag(Kind::Pen, [200.0, 120.0], [900.0, 260.0]);
    d.drag(Kind::Pen, [200.0, 300.0], [900.0, 440.0]);
    d.app.tool = Tool::Pen;
    d.drag(Kind::Pen, [300.0, 240.0], [400.0, 256.0]);
    let q = &d.app.note().unwrap().questions;
    assert!(q[0].frame.bottom() > 200.0 && !q[0].frame.overlaps(&q[1].frame), "{q:?}");
}

#[test]
fn your_own_ink_is_never_marked() {
    let mut d = Desk::demo();
    // A stroke of yours on a line the demo calls right makes it unread.
    let n = d.app.note().unwrap();
    assert_eq!(n.state(0), State::Right);
    let l = n.lines(0)[1];
    let y = 64.0 + (l.top + l.bottom) / 2.0;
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
    d.tap(72.0 + 520.0, 64.0 + (l.top + l.bottom) / 2.0);
    // Writing under the open hint lands where it will be once the hint closes.
    d.drag(Kind::Pen, [720.0, 480.0], [760.0, 480.0]);
    let s = d.app.note().unwrap().strokes.last().unwrap();
    assert!((s.bounds.y - (480.0 - 64.0 - HINT)).abs() < 1.0, "{:?}", s.bounds);
    d.app.undo();
    d.app.tap(Hit::Ignore);
    assert_ne!(d.app.note().unwrap().state(1), State::Wrong);
}

#[test]
fn the_demo_ends_solved() {
    let mut d = Desk::demo();
    d.app.replay();
    d.wait(20.0);
    assert!(d.app.note().unwrap().solved(1));
    assert_eq!(d.app.wake(), None);
}

#[test]
fn one_question_at_a_time() {
    let mut d = Desk::demo();
    d.app.look_at(Some(1));
    d.wait(1.0);
    let wide = d.app.scene.camera.zoom;
    assert!(wide > 1.2);
    d.app.look_at(None);
    d.wait(1.0);
    assert!((d.app.scene.camera.zoom - 1.0).abs() < 0.01);
}
