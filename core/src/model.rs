//! A note: strokes, question frames, and undo. Nothing here draws.
use crate::draw::{rect, Rect};
use crate::theme::Rgba;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
    pub r: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Pen(u8),
    Marker,
}

/// What a checker said about a stroke's line. Only demo strokes carry one so
/// far; your own ink has none and is never called right or wrong.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub line: u8,
    pub wrong: bool,
}

#[derive(Clone, Debug)]
pub struct Stroke {
    pub points: Vec<Point>,
    pub ink: Ink,
    pub alive: bool,
    pub question: Option<usize>,
    pub reading: Option<Reading>,
    pub bounds: Rect,
}

impl Stroke {
    pub fn new(points: Vec<Point>, ink: Ink) -> Self {
        let mut b: Option<Rect> = None;
        for p in &points {
            let r = rect(p.x, p.y, 0.0, 0.0);
            b = Some(b.map_or(r, |b| b.union(&r)));
        }
        Stroke { bounds: b.unwrap_or_default(), points, ink, alive: true, question: None, reading: None }
    }
    pub fn shift(&mut self, dy: f32) {
        self.points.iter_mut().for_each(|p| p.y += dy);
        self.bounds.y += dy;
    }
    pub fn middle(&self) -> [f32; 2] {
        [self.bounds.x + self.bounds.w / 2.0, self.bounds.y + self.bounds.h / 2.0]
    }
    pub fn touches(&self, x: f32, y: f32, reach: f32) -> bool {
        if !self.bounds.grow(reach + 4.0).has(x, y) {
            return false;
        }
        let near = |a: &Point, b: &Point| {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            let t = (((x - a.x) * dx + (y - a.y) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
            (x - a.x - dx * t).hypot(y - a.y - dy * t) < reach + a.r
        };
        match self.points.as_slice() {
            [p] => near(p, p),
            ps => ps.windows(2).any(|s| near(&s[0], &s[1])),
        }
    }
}

/// How many strokes each demo line has once it is finished, and its hint.
#[derive(Clone, Debug)]
pub struct Script {
    pub lines: Vec<usize>,
    pub hint: &'static str,
    pub ignored: bool,
}

#[derive(Clone, Debug)]
pub struct Question {
    pub frame: Rect,
    pub alive: bool,
    pub script: Option<Script>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// Not read by a checker.
    Unread,
    Reading,
    Right,
    Wrong,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub top: f32,
    pub bottom: f32,
    pub state: State,
}

#[derive(Clone, Debug)]
pub enum Op {
    Draw(usize),
    Erase(Vec<usize>),
    Frame(usize),
    Unframe(usize),
}

#[derive(Clone, Debug, Default)]
pub struct Note {
    pub name: String,
    pub color: Rgba,
    pub mastery: f32,
    pub demo: bool,
    pub strokes: Vec<Stroke>,
    pub questions: Vec<Question>,
    pub done: Vec<Op>,
    pub undone: Vec<Op>,
}

const ROOM: f32 = 36.0;
const GAP: f32 = 28.0;

impl Note {
    pub fn alive(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.questions.len()).filter(|&q| self.questions[q].alive)
    }
    /// 1-based number shown on the tab.
    pub fn number(&self, q: usize) -> usize {
        self.alive().position(|i| i == q).map_or(0, |n| n + 1)
    }
    pub fn at(&self, x: f32, y: f32) -> Option<usize> {
        self.alive().find(|&q| self.questions[q].frame.has(x, y))
    }
    pub fn in_question(&self, q: usize) -> impl Iterator<Item = &Stroke> {
        self.strokes.iter().filter(move |s| s.alive && s.question == Some(q) && s.ink != Ink::Marker)
    }

    /// Rows of handwriting, top to bottom. A fraction stays one row.
    pub fn lines(&self, q: usize) -> Vec<Line> {
        let mut rows: Vec<(f32, f32)> = self.in_question(q).map(|s| (s.bounds.y, s.bounds.bottom())).collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut lines: Vec<Line> = Vec::new();
        for (top, bottom) in rows {
            match lines.last_mut() {
                Some(l) if top < l.bottom + 10.0 => l.bottom = l.bottom.max(bottom),
                _ => lines.push(Line { top, bottom, state: State::Unread }),
            }
        }
        let script = self.questions[q].script.as_ref();
        for (i, l) in lines.iter_mut().enumerate() {
            let Some(script) = script else { continue };
            let (mut count, mut wrong, mut known) = (0, false, true);
            for s in self.in_question(q).filter(|s| (l.top..=l.bottom).contains(&s.middle()[1])) {
                count += 1;
                known &= s.reading.is_some_and(|r| r.line as usize == i);
                wrong |= s.reading.is_some_and(|r| r.wrong);
            }
            let need = script.lines.get(i).copied().unwrap_or(usize::MAX);
            l.state = match () {
                _ if !known => State::Unread,
                _ if wrong && script.ignored => State::Unread,
                _ if count < need => State::Reading,
                _ if wrong => State::Wrong,
                _ if count == need => State::Right,
                _ => State::Unread,
            };
        }
        lines
    }

    pub fn solved(&self, q: usize) -> bool {
        let Some(s) = &self.questions[q].script else { return false };
        let l = self.lines(q);
        l.len() == s.lines.len() && l.iter().all(|l| l.state == State::Right)
    }

    pub fn state(&self, q: usize) -> State {
        let lines = self.lines(q);
        if lines.iter().any(|l| l.state == State::Wrong) {
            State::Wrong
        } else if self.solved(q) {
            State::Right
        } else if lines.iter().any(|l| l.state != State::Unread) {
            State::Reading
        } else {
            State::Unread
        }
    }

    fn record(&mut self, op: Op) {
        self.done.push(op);
        self.undone.clear();
    }

    pub fn add(&mut self, mut s: Stroke) -> usize {
        let [x, y] = s.middle();
        s.question = self.at(x, y);
        let (q, bottom) = (s.question, s.bounds.bottom());
        self.strokes.push(s);
        let id = self.strokes.len() - 1;
        self.record(Op::Draw(id));
        if let Some(q) = q {
            self.make_room(q, bottom + ROOM);
        }
        id
    }

    /// Frames grow as you write towards the bottom, and push what is below.
    fn make_room(&mut self, q: usize, bottom: f32) {
        let f = &mut self.questions[q].frame;
        if f.bottom() >= bottom {
            return;
        }
        f.h = bottom - f.y;
        let f = *f;
        let below: Vec<usize> = self.alive().filter(|&o| o != q && self.questions[o].frame.y > f.y).collect();
        for o in below {
            let g = self.questions[o].frame;
            let dy = f.bottom() + GAP - g.y;
            if dy > 0.0 && g.x < f.right() && f.x < g.right() {
                self.questions[o].frame.y += dy;
                self.strokes.iter_mut().filter(|s| s.question == Some(o)).for_each(|s| s.shift(dy));
                self.make_room_below(o);
            }
        }
    }

    fn make_room_below(&mut self, q: usize) {
        let f = self.questions[q].frame;
        self.questions[q].frame.h -= 1.0;
        self.make_room(q, f.bottom());
    }

    pub fn erase(&mut self, ids: Vec<usize>) {
        if ids.is_empty() {
            return;
        }
        ids.iter().for_each(|&i| self.strokes[i].alive = false);
        self.record(Op::Erase(ids));
    }

    /// Frames a question. Returns None if it would cover another one.
    pub fn frame(&mut self, r: Rect) -> Option<usize> {
        if self.alive().any(|q| self.questions[q].frame.overlaps(&r)) {
            return None;
        }
        self.questions.push(Question { frame: r, alive: true, script: None });
        let q = self.questions.len() - 1;
        self.adopt(q);
        self.record(Op::Frame(q));
        Some(q)
    }

    pub fn unframe(&mut self, q: usize) {
        self.questions[q].alive = false;
        self.release(q);
        self.record(Op::Unframe(q));
    }

    fn adopt(&mut self, q: usize) {
        let f = self.questions[q].frame;
        for s in self.strokes.iter_mut().filter(|s| s.question.is_none()) {
            let [x, y] = s.middle();
            if f.has(x, y) {
                s.question = Some(q);
            }
        }
    }

    fn release(&mut self, q: usize) {
        self.strokes.iter_mut().filter(|s| s.question == Some(q)).for_each(|s| s.question = None);
    }

    fn apply(&mut self, op: &Op, forward: bool) {
        match op {
            Op::Draw(i) => self.strokes[*i].alive = forward,
            Op::Erase(ids) => ids.iter().for_each(|&i| self.strokes[i].alive = !forward),
            Op::Frame(q) | Op::Unframe(q) => {
                let on = matches!(op, Op::Frame(_)) == forward;
                self.questions[*q].alive = on;
                if on { self.adopt(*q) } else { self.release(*q) }
            }
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some(op) = self.done.pop() else { return false };
        self.apply(&op, false);
        self.undone.push(op);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(op) = self.undone.pop() else { return false };
        self.apply(&op, true);
        self.done.push(op);
        true
    }
}
