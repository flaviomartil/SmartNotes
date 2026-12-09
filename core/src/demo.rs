//! The notes you start with, and the replay that shows how checking will feel.
//! Everything here is made up: no real handwriting, and no real checker.
use crate::draw::rect;
use crate::hand::write;
use crate::model::{Ink, Note, Question, Reading, Script, Stroke};
use crate::theme::BLOCKS;

const SIZE: f32 = 37.0;
const STEP: f32 = 78.0;

pub enum Step {
    Wait(f64),
    Write(Stroke),
    OpenHint(usize, usize),
    EraseWrong(usize),
}

fn strokes(text: &str, x: f32, y: f32, line: usize, wrong_at: Option<usize>) -> Vec<Stroke> {
    let seed = (x * 3.0 + y * 7.0) as u32 + text.len() as u32;
    let mut out = Vec::new();
    for (i, (_, made)) in write(text, x, y, SIZE, Ink::Pen(0), seed).into_iter().enumerate() {
        for mut s in made {
            s.reading = Some(Reading { line: line as u8, wrong: wrong_at == Some(i) });
            out.push(s);
        }
    }
    out
}

fn count(text: &str) -> usize {
    strokes(text, 0.0, 0.0, 0, None).len()
}

struct Page(Note);

impl Page {
    fn new(name: &str, color: usize, mastery: f32) -> Self {
        Page(Note { name: name.into(), color: BLOCKS[color], mastery, demo: true, ..Default::default() })
    }
    /// A question whose finished form is `lines`, with the first `written` already on the page.
    fn ask(mut self, f: [f32; 4], lines: &[&str], written: usize) -> Self {
        let frame = rect(f[0], f[1], f[2], f[3]);
        let script = Script { lines: lines.iter().map(|l| count(l)).collect(), hint: "", ignored: false };
        self.0.questions.push(Question { frame, alive: true, script: Some(script) });
        for (i, l) in lines.iter().take(written).enumerate() {
            self = self.put(strokes(l, f[0] + 84.0, f[1] + 92.0 + i as f32 * STEP, i, None));
        }
        self
    }
    fn put(mut self, s: Vec<Stroke>) -> Self {
        for s in s {
            self.0.add(s);
        }
        self
    }
    fn done(mut self) -> Note {
        self.0.done.clear();
        self.0
    }
}

const FIX: [f32; 4] = [524.0, 44.0, 556.0, 384.0];
const LINES: [&str; 4] = ["x+3−2(x+1)=0", "x+3−2x−2=0", "1−x=0", "x=1"];
const SLIP: &str = "x+3−2x+2=0";
const SLIP_AT: usize = 6;

pub fn equations() -> Note {
    let mut p = Page::new("Equations", 4, 0.35)
        .ask([44.0, 44.0, 424.0, 306.0], &["2(x+3)=14", "x+3=7", "x=4"], 3)
        .ask(FIX, &LINES, 1)
        .ask([44.0, 394.0, 424.0, 228.0], &["x²−9=0", "x=3"], 1)
        .put(strokes(SLIP, FIX[0] + 84.0, FIX[1] + 92.0 + STEP, 1, Some(SLIP_AT)));
    p.0.questions[1].script.as_mut().unwrap().hint = "Look again at −2(x + 1).";
    p.done()
}

pub fn notes() -> Vec<Note> {
    let one = |name: &str, color, mastery, lines: &[&str], n| Page::new(name, color, mastery).ask([44.0, 44.0, 480.0, 84.0 + lines.len() as f32 * STEP], lines, n).done();
    vec![
        one("Functions", 0, 0.95, &["f(x)=2x+3", "f(4)=2(4)+3", "f(4)=11"], 3),
        one("Polynomials", 1, 0.74, &["(x+2)(x−2)", "x²−4"], 2),
        one("Logs", 2, 0.6, &["log(x)=2", "x=100"], 1),
        equations(),
        one("Complex", 3, 0.46, &["(1+i)(1−i)", "1−i²", "2"], 2),
        one("Lines", 0, 0.16, &["y=3x−5"], 0),
    ]
}

/// Opens the hint, fixes the sign, finishes the question.
pub fn replay() -> Vec<Step> {
    let mut steps = vec![Step::Wait(0.7), Step::OpenHint(1, 1), Step::Wait(1.9), Step::EraseWrong(1), Step::Wait(0.7)];
    let y = FIX[1] + 92.0;
    let fixed = write(LINES[1], FIX[0] + 84.0, y + STEP, SIZE, Ink::Pen(0), 0);
    // The minus goes where the plus was.
    let plus = strokes(SLIP, FIX[0] + 84.0, y + STEP, 1, Some(SLIP_AT)).into_iter().find(|s| s.reading.unwrap().wrong).unwrap();
    for (_, made) in fixed.into_iter().skip(SLIP_AT).take(1) {
        for mut s in made {
            let (from, to) = (s.middle(), plus.middle());
            s.points.iter_mut().for_each(|p| {
                p.x += to[0] - from[0];
                p.y += to[1] - from[1];
            });
            let mut s = Stroke::new(s.points, s.ink);
            s.reading = Some(Reading { line: 1, wrong: false });
            steps.push(Step::Write(s));
        }
    }
    steps.push(Step::Wait(1.0));
    for (i, l) in LINES.iter().enumerate().skip(2) {
        for s in strokes(l, FIX[0] + 84.0, y + i as f32 * STEP, i, None) {
            steps.push(Step::Write(s));
            steps.push(Step::Wait(0.09));
        }
        steps.push(Step::Wait(0.8));
    }
    steps
}
