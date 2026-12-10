//! Lays out a text box: lists, sides, and sums.
use crate::draw::{Face, Rect, Text};
use crate::math::Rational;
use crate::model::{List, Look, Side};

/// Line height, in letter sizes.
pub const LEAD: f32 = 1.35;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    None,
    Dot,
    Number(usize),
    /// A box to tick.
    Check(bool),
}

/// One line of text as it will be drawn.
pub struct Run {
    pub text: String,
    /// How far in it starts, and how wide it is.
    pub x: f32,
    pub w: f32,
    pub mark: Mark,
    /// The answer, if it's a sum ending in "=".
    pub sum: Option<String>,
}

pub fn face(look: &Look) -> Face {
    if look.bold { Face::SemiBold } else { Face::Regular }
}

/// How far list items are set in.
pub fn indent(look: &Look, size: f32) -> f32 {
    if look.list == List::None { 0.0 } else { size * 1.45 }
}

pub fn runs(t: &Text, text: &str, size: f32, look: &Look, ticks: u64, room: f32, sums: bool) -> Vec<Run> {
    let (face, from) = (face(look), indent(look, size));
    let room = (room - from).max(size);
    let mut out = Vec::new();
    for (k, para) in text.split('\n').enumerate() {
        let lines = t.wrap(face, size, para, room);
        let last = lines.len() - 1;
        for (i, line) in lines.into_iter().enumerate() {
            let w = t.width(face, size, line.trim_end());
            let x = from
                + match look.side {
                    Side::Left => 0.0,
                    Side::Middle => (room - w) / 2.0,
                    Side::Right => room - w,
                };
            let mark = match look.list {
                _ if i > 0 => Mark::None,
                List::None => Mark::None,
                List::Dots => Mark::Dot,
                List::Numbers => Mark::Number(k + 1),
                List::Checks => Mark::Check(k < 64 && ticks >> k & 1 == 1),
            };
            let sum = if sums && i == last { answer(para) } else { None };
            out.push(Run { text: line, x, w, mark, sum });
        }
    }
    out
}

/// Which checklist line has its box at (x, y).
pub fn check_at(t: &Text, text: &str, size: f32, look: &Look, b: &Rect, x: f32, y: f32) -> Option<usize> {
    if look.list != List::Checks || x < b.x - 12.0 || x > b.x + indent(look, size) {
        return None;
    }
    let at = ((y - b.y) / (size * LEAD)).floor();
    let runs = runs(t, text, size, look, 0, b.w, false);
    if at < 0.0 || !matches!(runs.get(at as usize)?.mark, Mark::Check(_)) {
        return None;
    }
    Some(runs[..at as usize].iter().filter(|r| r.mark != Mark::None).count()).filter(|k| *k < 64)
}

// ---- sums ----

/// Decimals when they come out even, otherwise the fraction.
fn show(v: Rational) -> String {
    let (n, d) = (v.numer(), v.denom());
    let mut scale = 1i128;
    for places in 0..=6usize {
        if scale % d == 0 {
            let Some(v) = n.checked_mul(scale / d) else { break };
            let s = format!("{:0>w$}", v.unsigned_abs(), w = places + 1);
            let (a, b) = s.split_at(s.len() - places);
            let dot = if places > 0 { "." } else { "" };
            return format!("{}{a}{dot}{b}", if v < 0 { "−" } else { "" });
        }
        scale *= 10;
    }
    format!("{}{}/{d}", if n < 0 { "−" } else { "" }, n.unsigned_abs())
}

struct Sum {
    s: Vec<char>,
    at: usize,
    deep: u8,
}

impl Sum {
    fn peek(&self) -> Option<char> {
        self.s.get(self.at).copied()
    }
    fn eat(&mut self, any: &str) -> Option<char> {
        let c = self.peek().filter(|c| any.contains(*c))?;
        self.at += 1;
        Some(c)
    }
    fn add(&mut self) -> Option<Rational> {
        self.deep += 1;
        if self.deep > 40 {
            return None;
        }
        let mut v = self.multiply()?;
        while let Some(c) = self.eat("+-−–") {
            let o = self.multiply()?;
            v = v.plus(if c == '+' { o } else { o.negated()? })?;
        }
        self.deep -= 1;
        Some(v)
    }
    fn multiply(&mut self) -> Option<Rational> {
        let mut v = self.sign()?;
        while let Some(c) = self.eat("*×·/÷") {
            let o = self.sign()?;
            v = if "/÷".contains(c) { v.over(o)? } else { v.times(o)? };
        }
        Some(v)
    }
    fn sign(&mut self) -> Option<Rational> {
        if self.eat("-−–").is_some() {
            let v = self.sign()?;
            return v.negated();
        }
        let v = self.one()?;
        if self.eat("^").is_some() {
            let by = self.sign()?;
            if by.denom() != 1 || by.numer().unsigned_abs() > 64 {
                return None;
            }
            return v.pow(i32::try_from(by.numer()).ok()?);
        }
        if let Some(c) = self.eat("²³") {
            return v.pow(if c == '²' { 2 } else { 3 });
        }
        Some(v)
    }
    fn one(&mut self) -> Option<Rational> {
        if self.eat("(").is_some() {
            let v = self.add()?;
            self.eat(")")?;
            return Some(v);
        }
        let (mut n, mut d, mut seen, mut dot) = (0i128, 1i128, false, false);
        while let Some(c) = self.peek() {
            match c {
                '0'..='9' => {
                    n = n.checked_mul(10)?.checked_add(c as i128 - '0' as i128)?;
                    if dot {
                        d = d.checked_mul(10)?;
                    }
                    seen = true;
                }
                '.' if !dot => dot = true,
                _ => break,
            }
            self.at += 1;
        }
        if seen { Rational::new(n, d) } else { None }
    }
}

/// What "12 × 4 =" comes to. None if it isn't all numbers.
pub fn answer(s: &str) -> Option<String> {
    let s = s.trim_end().strip_suffix('=')?;
    let s = s.rsplit('=').next()?;
    let s: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    if s.iter().all(|c| c.is_ascii_digit() || *c == '.') {
        return None;
    }
    let mut p = Sum { s, at: 0, deep: 0 };
    let v = p.add()?;
    (p.at == p.s.len()).then(|| show(v))
}

#[cfg(test)]
mod tests {
    use super::answer;

    #[test]
    fn sums_stay_exact() {
        assert_eq!(answer("12 × 4 =").as_deref(), Some("48"));
        assert_eq!(answer("1 ÷ 3 + 1 ÷ 6 =").as_deref(), Some("0.5"));
        assert_eq!(answer("2^10 =").as_deref(), Some("1024"));
        assert_eq!(answer("2^-3 =").as_deref(), Some("0.125"));
        assert_eq!(answer("1 ÷ 0 ="), None);
    }
}
