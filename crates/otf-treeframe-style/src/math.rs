//! CSS math functions (CSS Values 4 §10): `calc()`, `min()`, `max()` and
//! `clamp()`, over lengths with percentages, numbers and angles.
//!
//! What a percentage is of is known only in layout, so a computed length may
//! still hold a [`Calc`]. It is shared, so that lengths stay small.

use std::sync::Arc;

use crate::cascade::Media;
use crate::values::{Length, dimension, function};

/// The functions read here.
const FUNCTIONS: &[&str] = &["calc", "min", "max", "clamp"];

/// How deep parentheses go.
const MAX_DEPTH: u32 = 32;

/// A sum of one amount of each unit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Sum {
    px: f32,
    percent: f32,
    em: f32,
    vw: f32,
    vh: f32,
}

impl Sum {
    fn of(length: Length) -> Option<Self> {
        let mut sum = Self::default();
        match length {
            Length::Px(v) => sum.px = v,
            Length::Percent(v) => sum.percent = v,
            Length::Em(v) => sum.em = v,
            Length::Vw(v) => sum.vw = v,
            Length::Vh(v) => sum.vh = v,
            Length::Calc(_) => return None,
        }
        Some(sum)
    }

    fn parts(self) -> [f32; 5] {
        [self.px, self.percent, self.em, self.vw, self.vh]
    }

    fn add(self, other: Self) -> Self {
        Self {
            px: self.px + other.px,
            percent: self.percent + other.percent,
            em: self.em + other.em,
            vw: self.vw + other.vw,
            vh: self.vh + other.vh,
        }
    }

    fn times(self, k: f64) -> Self {
        Self {
            px: scaled(self.px, k),
            percent: scaled(self.percent, k),
            em: scaled(self.em, k),
            vw: scaled(self.vw, k),
            vh: scaled(self.vh, k),
        }
    }

    /// Whether it is never more than `other`. Font sizes, widths and heights
    /// are not negative; what a percentage is of may be.
    fn within(self, other: Self) -> bool {
        self.percent == other.percent
            && self.px <= other.px
            && self.em <= other.em
            && self.vw <= other.vw
            && self.vh <= other.vh
    }
}

fn scaled(v: f32, k: f64) -> f32 {
    (f64::from(v) * k) as f32
}

/// The value of a math function that depends on more than one unit, such as
/// `calc(100% - 40px)` ([`Length::Calc`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Calc {
    expr: Arc<Expr>,
    /// Less than 0 is 0: the property takes nothing negative.
    floor: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Expr {
    Sum(Sum),
    /// The least of them.
    Min(Vec<Expr>),
    /// The greatest of them.
    Max(Vec<Expr>),
    /// All of them together.
    Add(Vec<Expr>),
}

impl Expr {
    fn any(&self, test: &impl Fn(&Sum) -> bool) -> bool {
        match self {
            Self::Sum(sum) => test(sum),
            Self::Min(list) | Self::Max(list) | Self::Add(list) => list.iter().any(|e| e.any(test)),
        }
    }

    /// Each sum changed by `f`, and what is comparable then compared.
    fn map(&self, f: &impl Fn(Sum) -> Sum) -> Self {
        let each = |list: &[Self]| list.iter().map(|e| e.map(f)).collect();
        match self {
            Self::Sum(sum) => Self::Sum(f(*sum)),
            Self::Min(list) => least(each(list)),
            Self::Max(list) => greatest(each(list)),
            Self::Add(list) => (each(list).into_iter())
                .reduce(Self::plus)
                .unwrap_or(Self::Sum(Sum::default())),
        }
    }

    /// `k` times as much. A negative one turns the order around.
    fn times(self, k: f64) -> Self {
        let each = |list: Vec<Self>| list.into_iter().map(|e| e.times(k)).collect();
        match self {
            Self::Sum(sum) => Self::Sum(sum.times(k)),
            Self::Min(list) if k < 0.0 => Self::Max(each(list)),
            Self::Max(list) if k < 0.0 => Self::Min(each(list)),
            Self::Min(list) => Self::Min(each(list)),
            Self::Max(list) => Self::Max(each(list)),
            Self::Add(list) => Self::Add(each(list)),
        }
    }

    fn plus(self, other: Self) -> Self {
        match (self, other) {
            (Self::Sum(a), Self::Sum(b)) => Self::Sum(a.add(b)),
            (Self::Add(mut list), other) => {
                list.push(other);
                Self::Add(list)
            }
            (one, other) => Self::Add(vec![one, other]),
        }
    }

    fn at(&self, base: f32) -> f32 {
        let each = |list: &[Self], f: fn(f32, f32) -> f32| {
            list.iter().map(|e| e.at(base)).reduce(f).unwrap_or(0.0)
        };
        match self {
            Self::Sum(sum) => sum.px + sum.percent / 100.0 * base,
            Self::Min(list) => each(list, f32::min),
            Self::Max(list) => each(list, f32::max),
            Self::Add(list) => each(list, |a, b| a + b),
        }
    }
}

/// The least of `list`, without the sums that are never it.
fn least(list: Vec<Expr>) -> Expr {
    let mut out: Vec<Expr> = Vec::new();
    for new in list {
        if let Expr::Sum(sum) = new {
            let over = |e: &Expr| matches!(e, Expr::Sum(kept) if kept.within(sum));
            if out.iter().any(over) {
                continue;
            }
            out.retain(|e| !matches!(e, Expr::Sum(kept) if sum.within(*kept)));
        }
        out.push(new);
    }
    one_or(out, Expr::Min)
}

/// The greatest of `list`, without the sums that are never it.
fn greatest(list: Vec<Expr>) -> Expr {
    let mut out: Vec<Expr> = Vec::new();
    for new in list {
        if let Expr::Sum(sum) = new {
            let over = |e: &Expr| matches!(e, Expr::Sum(kept) if sum.within(*kept));
            if out.iter().any(over) {
                continue;
            }
            out.retain(|e| !matches!(e, Expr::Sum(kept) if kept.within(sum)));
        }
        out.push(new);
    }
    one_or(out, Expr::Max)
}

fn one_or(mut list: Vec<Expr>, more: fn(Vec<Expr>) -> Expr) -> Expr {
    match (list.len(), list.pop()) {
        (1, Some(one)) => one,
        (_, last) => {
            list.extend(last);
            more(list)
        }
    }
}

impl Calc {
    /// As the length it is, if one unit does.
    fn simple(self) -> Length {
        let floor = |v: f32| if self.floor { v.max(0.0) } else { v };
        let Expr::Sum(sum) = *self.expr else {
            return Length::Calc(self);
        };
        match sum.parts() {
            [v, 0.0, 0.0, 0.0, 0.0] => Length::Px(floor(v)),
            [0.0, v, 0.0, 0.0, 0.0] => Length::Percent(floor(v)),
            [0.0, 0.0, v, 0.0, 0.0] => Length::Em(floor(v)),
            [0.0, 0.0, 0.0, v, 0.0] => Length::Vw(floor(v)),
            [0.0, 0.0, 0.0, 0.0, v] => Length::Vh(floor(v)),
            _ => Length::Calc(self),
        }
    }

    pub(crate) fn has_percent(&self) -> bool {
        self.expr.any(&|s| s.percent != 0.0)
    }

    /// Whether anything but percentages is part of it.
    pub(crate) fn has_other(&self) -> bool {
        (self.expr).any(&|s| s.parts() != [0.0, s.percent, 0.0, 0.0, 0.0])
    }

    /// Whether it follows a font size or what percentages are of.
    pub(crate) fn is_relative(&self) -> bool {
        self.expr.any(&|s| s.percent != 0.0 || s.em != 0.0)
    }

    /// Its px, with percentages of `base`; units not yet resolved are 0.
    pub(crate) fn at(&self, base: f32) -> f32 {
        let value = self.expr.at(base);
        if self.floor { value.max(0.0) } else { value }
    }

    /// With every unit but percentages in px.
    pub(crate) fn resolve(&self, font_px: f32, media: Media) -> Length {
        let expr = self.expr.map(&|s| Sum {
            px: s.px + s.em * font_px + (s.vw * media.width + s.vh * media.height) / 100.0,
            percent: s.percent,
            ..Sum::default()
        });
        let floor = self.floor;
        Self {
            expr: Arc::new(expr),
            floor,
        }
        .simple()
    }

    /// Never less than 0.
    pub(crate) fn floored(mut self) -> Length {
        self.floor = true;
        self.simple()
    }

    #[cfg(feature = "tailwind")]
    /// `k` times as much.
    pub(crate) fn times(self, k: f64) -> Length {
        let expr = Arc::new(Arc::unwrap_or_clone(self.expr).times(k));
        Self { expr, floor: false }.simple()
    }
}

/// What a math function gives.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    /// A number.
    Number(f32),
    /// An angle, in degrees.
    Angle(f32),
    /// A length, a percentage or both.
    Length(Length),
}

/// A value while it is worked out.
#[derive(Clone)]
enum Part {
    Number(f32),
    Angle(f32),
    Length(Expr),
}

/// Whether `text` is a math function.
pub(crate) fn is_math(text: &str) -> bool {
    function(text).is_some_and(|(name, _)| FUNCTIONS.contains(&name.as_str()))
}

/// Reads `text` if it is a math function.
pub(crate) fn math(text: &str) -> Option<Result<Value, String>> {
    let text = text.trim();
    if !is_math(text) {
        return None;
    }
    let mut reader = Reader {
        text,
        at: 0,
        depth: 0,
    };
    let value = reader.factor().and_then(|part| {
        reader.space();
        if reader.at < text.len() {
            return Err(reader.unexpected());
        }
        let finite = match &part {
            Part::Number(v) | Part::Angle(v) => v.is_finite(),
            Part::Length(e) => !e.any(&|s| s.parts().iter().any(|v| !v.is_finite())),
        };
        if !finite {
            return Err("it is not a finite value".to_owned());
        }
        Ok(match part {
            Part::Number(v) => Value::Number(v),
            Part::Angle(v) => Value::Angle(v),
            Part::Length(expr) => {
                let calc = Calc {
                    expr: Arc::new(expr),
                    floor: false,
                };
                Value::Length(calc.simple())
            }
        })
    });
    Some(value.map_err(|why| format!("\"{text}\": {why}")))
}

/// Tailwind's names of functions whose operators need no spaces in a class.
#[cfg(feature = "tailwind")]
const SPACED: &[&str] = &[
    "calc", "min", "max", "clamp", "mod", "rem", "sin", "cos", "tan", "asin", "acos", "atan",
    "atan2", "pow", "sqrt", "hypot", "log", "exp", "round",
];

/// `text` with spaces around the operators in its math functions, as
/// Tailwind reads `calc(100%-2rem)` in a class.
#[cfg(feature = "tailwind")]
pub(crate) fn spaced(text: &str) -> String {
    if !SPACED.iter().any(|name| text.contains(name)) {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len() + 8);
    // Whether each open parenthesis is math.
    let mut open: Vec<bool> = Vec::new();
    // Whether the character is in a number or its unit.
    let mut in_value = false;
    let mut before = ' ';
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let after_value = in_value;
        in_value = c.is_ascii_digit() || (in_value && (c == '%' || c.is_ascii_alphabetic()));
        let math = open.last().copied().unwrap_or(false);
        match c {
            '(' => {
                let name = out
                    .rsplit(|c: char| !(c.is_ascii_digit() || c.is_ascii_lowercase()))
                    .next()
                    .unwrap_or_default();
                open.push(SPACED.contains(&name) || (math && name.is_empty()));
                out.push(c);
            }
            ')' => {
                open.pop();
                out.push(c);
            }
            ',' if math => out.push_str(", "),
            ' ' if math && out.ends_with(' ') => {}
            '+' | '-' | '*' | '/' if math => {
                let trimmed = out.trim_end();
                let last = trimmed.chars().next_back().unwrap_or('(');
                let exponent = matches!(last, 'e' | 'E')
                    && (trimmed.chars().rev().nth(1)).is_some_and(|c| c.is_ascii_digit());
                let next = chars.peek().copied().unwrap_or(' ');
                if exponent || matches!(last, '+' | '-' | '*' | '/' | '(' | ',') {
                    out.push(c);
                } else if before == ' ' {
                    out.push(c);
                    out.push(' ');
                } else if after_value
                    || last.is_ascii_digit()
                    || last == ')'
                    || next.is_ascii_digit()
                    || matches!(next, '(' | '+' | '-' | '*' | '/')
                {
                    out.push(' ');
                    out.push(c);
                    out.push(' ');
                } else {
                    out.push(c);
                }
            }
            c => out.push(c),
        }
        before = c;
    }
    out
}

struct Reader<'t> {
    text: &'t str,
    at: usize,
    depth: u32,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        self.text.get(self.at..).unwrap_or_default()
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    /// Skips spaces; whether there were any.
    fn space(&mut self) -> bool {
        let rest = self.rest();
        let skipped = rest.len()
            - rest
                .trim_start_matches(|c: char| c.is_ascii_whitespace())
                .len();
        self.at += skipped;
        skipped > 0
    }

    fn take(&mut self, c: char) -> bool {
        let here = self.peek() == Some(c);
        if here {
            self.at += c.len_utf8();
        }
        here
    }

    fn unexpected(&self) -> String {
        match self.peek() {
            Some(c) => format!("`{c}` is not expected there"),
            None => "it ends too early".to_owned(),
        }
    }

    fn sum(&mut self) -> Result<Part, String> {
        let mut value = self.product()?;
        loop {
            self.space();
            let before = (self.text.get(..self.at))
                .is_some_and(|t| t.ends_with(|c: char| c.is_ascii_whitespace()));
            let sign = match self.peek() {
                Some('+') => 1.0,
                Some('-') => -1.0,
                _ => return Ok(value),
            };
            self.at += 1;
            if !(before && self.space()) {
                return Err("`+` and `-` need a space on both sides".to_owned());
            }
            let next = times(self.product()?, sign);
            value = match (value, next) {
                (Part::Number(a), Part::Number(b)) => Part::Number(a + b),
                (Part::Angle(a), Part::Angle(b)) => Part::Angle(a + b),
                (Part::Length(a), Part::Length(b)) => Part::Length(a.plus(b)),
                _ => return Err(MIXED.to_owned()),
            };
        }
    }

    fn product(&mut self) -> Result<Part, String> {
        let mut value = self.factor()?;
        loop {
            self.space();
            if self.take('*') {
                value = match (value, self.factor()?) {
                    (Part::Number(k), other) | (other, Part::Number(k)) => {
                        times(other, f64::from(k))
                    }
                    _ => return Err("one side of `*` must be a number".to_owned()),
                };
            } else if self.take('/') {
                value = match self.factor()? {
                    Part::Number(0.0) => return Err("it divides by zero".to_owned()),
                    Part::Number(k) => times(value, 1.0 / f64::from(k)),
                    _ => return Err("only a number can come after `/`".to_owned()),
                };
            } else {
                return Ok(value);
            }
        }
    }

    fn factor(&mut self) -> Result<Part, String> {
        self.space();
        let rest = self.rest();
        let name = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .and_then(|end| rest.get(..end))
            .filter(|_| rest.starts_with(|c: char| c.is_ascii_alphabetic() || c == '('));
        if let Some(name) = name.map(str::to_ascii_lowercase)
            && rest.get(name.len()..).is_some_and(|r| r.starts_with('('))
        {
            self.at += name.len() + 1;
            return self.call(&name);
        }
        let mut last = ' ';
        let end = rest
            .char_indices()
            .find(|&(i, c)| {
                let sign = matches!(c, '+' | '-') && (i == 0 || matches!(last, 'e' | 'E'));
                last = c;
                !(sign || c.is_ascii_alphanumeric() || matches!(c, '.' | '%'))
            })
            .map_or(rest.len(), |(i, _)| i);
        let token = rest.get(..end).unwrap_or_default();
        let part = if token.eq_ignore_ascii_case("pi") {
            Part::Number(std::f32::consts::PI)
        } else {
            leaf(token).ok_or_else(|| {
                if token.is_empty() {
                    self.unexpected()
                } else {
                    format!("`{token}` is no number, length, percentage or angle")
                }
            })?
        };
        self.at += end;
        Ok(part)
    }

    /// A function's arguments and what it makes of them; its name and `(`
    /// are read.
    fn call(&mut self, name: &str) -> Result<Part, String> {
        if !name.is_empty() && !FUNCTIONS.contains(&name) {
            return Err(format!("`{name}()` is not read there"));
        }
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(format!("it goes more than {MAX_DEPTH} levels deep"));
        }
        let mut args = vec![self.sum()?];
        while self.take(',') {
            args.push(self.sum()?);
        }
        if !self.take(')') {
            return Err(self.unexpected());
        }
        self.depth -= 1;
        match (name, args.as_slice()) {
            ("" | "calc", [one]) => Ok(one.clone()),
            ("min", _) => compare(args, least, f32::min),
            ("max", _) => compare(args, greatest, f32::max),
            ("clamp", [low, value, high]) => {
                let under = compare(vec![value.clone(), high.clone()], least, f32::min)?;
                compare(vec![low.clone(), under], greatest, f32::max)
            }
            ("clamp", _) => Err("clamp() takes a least, a value and a most".to_owned()),
            _ => Err(format!("{name}() takes one value")),
        }
    }
}

const MIXED: &str = "it mixes numbers, lengths or angles";

/// A number with or without a unit.
fn leaf(token: &str) -> Option<Part> {
    let (value, unit) = dimension(token)?;
    if unit.is_empty() {
        return Some(Part::Number(value));
    }
    if let Ok(length) = crate::values::length(token) {
        let sum = Sum::of(length)?;
        return Some(Part::Length(Expr::Sum(sum)));
    }
    crate::values::angle(token).ok().map(Part::Angle)
}

fn times(part: Part, k: f64) -> Part {
    match part {
        Part::Number(v) => Part::Number(scaled(v, k)),
        Part::Angle(v) => Part::Angle(scaled(v, k)),
        Part::Length(expr) => Part::Length(expr.times(k)),
    }
}

fn compare(
    list: Vec<Part>,
    lengths: fn(Vec<Expr>) -> Expr,
    numbers: fn(f32, f32) -> f32,
) -> Result<Part, String> {
    let (mut calcs, mut plain, mut angles) = (Vec::new(), Vec::new(), Vec::new());
    for part in list {
        match part {
            Part::Number(v) => plain.push(v),
            Part::Angle(v) => angles.push(v),
            Part::Length(expr) => calcs.push(expr),
        }
    }
    let one = |list: Vec<f32>| list.into_iter().reduce(numbers).unwrap_or(0.0);
    match (calcs.len(), plain.len(), angles.len()) {
        (_, 0, 0) => Ok(Part::Length(lengths(calcs))),
        (0, _, 0) => Ok(Part::Number(one(plain))),
        (0, 0, _) => Ok(Part::Angle(one(angles))),
        _ => Err(MIXED.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEDIA: (f32, f32) = (1000.0, 500.0);

    fn length(text: &str) -> Length {
        match math(text) {
            Some(Ok(Value::Length(l))) => l,
            other => panic!("{text}: {other:?}"),
        }
    }

    /// At a font size of 20 px in 1000 × 500, with percentages of `base`.
    fn at(text: &str, base: f32) -> f32 {
        let media = Media::new(MEDIA.0, MEDIA.1);
        match length(text) {
            Length::Calc(c) => c.resolve(20.0, media).at(base),
            other => other.at(base),
        }
    }

    #[test]
    fn sums_and_products() {
        assert_eq!(length("calc(2px + 3 * 4px)"), Length::Px(14.0));
        assert_eq!(length("calc((2px + 3px) * 4 / 2)"), Length::Px(10.0));
        assert_eq!(length("CALC(1rem - -4px)"), Length::Px(20.0));
        assert_eq!(length("calc(100% / 3)"), Length::Percent(100.0 / 3.0));
        assert_eq!(length("calc(1in - 1e1px)"), Length::Px(86.0));
        assert_eq!(length("calc(1em * 2)"), Length::Em(2.0));
        assert_eq!(at("calc(100% - 40px)", 200.0), 160.0);
        assert_eq!(at("calc(50% + 1em - 10vw + 2vh)", 200.0), 30.0);
        assert_eq!(at("calc(100% - (10px + 5%))", 200.0), 180.0);
        assert!(matches!(
            math("calc(1 + 2 * 3)"),
            Some(Ok(Value::Number(7.0)))
        ));
        assert!(matches!(
            math("calc(45deg * 2)"),
            Some(Ok(Value::Angle(90.0)))
        ));
        assert!(math("rgb(1, 2, 3)").is_none() && math("12px").is_none());
    }

    #[test]
    fn least_greatest_and_clamp() {
        for (text, base, want) in [
            ("min(100%, 600px)", 800.0, 600.0),
            ("min(100%, 600px)", 300.0, 300.0),
            ("max(50%, 100px, 10em)", 100.0, 200.0),
            ("max(50%, 100px, 10em)", 600.0, 300.0),
            ("clamp(100px, 50%, 300px)", 100.0, 100.0),
            ("clamp(100px, 50%, 300px)", 400.0, 200.0),
            ("clamp(100px, 50%, 300px)", 900.0, 300.0),
            // The least wins over the most.
            ("clamp(100px, 50%, 20px)", 900.0, 100.0),
            ("min(100% - 40px, max(30%, 200px))", 1000.0, 300.0),
            ("min(500px, max(30%, 200px))", 2000.0, 500.0),
            ("min(150px, clamp(100px, 50%, 300px))", 900.0, 150.0),
            ("max(150px, clamp(100px, 50%, 300px))", 100.0, 150.0),
            ("max(10%, min(50%, 200px))", 1000.0, 200.0),
            ("calc(100% - min(50%, 200px))", 1000.0, 800.0),
            ("calc(-1 * clamp(100px, 50%, 300px))", 900.0, -300.0),
            ("calc(10px + max(1%, 5px) * 2)", 1000.0, 30.0),
            ("min(10%, 20% - 50px, 30% - 200px, 90px)", 1000.0, 90.0),
            (
                "calc(min(50%, 200px) - max(10%, 50px) + 1px)",
                1000.0,
                101.0,
            ),
        ] {
            assert_eq!(at(text, base), want, "{text}");
        }
        // Known when styles are computed, without a percentage.
        assert_eq!(length("min(10px, 1rem, 12px)"), Length::Px(10.0));
        assert_eq!(length("clamp(1rem, 20px, 3rem)"), Length::Px(20.0));
        assert_eq!(at("clamp(24px, 5vw, 48px)", 0.0), 48.0);
    }

    #[test]
    fn a_floor_keeps_it_from_going_below_zero() {
        let Length::Calc(c) = length("calc(100% - 40px)") else {
            panic!()
        };
        let floored = c.clone().floored();
        assert_eq!((floored.at(10.0), floored.at(100.0)), (0.0, 60.0));
        assert_eq!(c.at(10.0), -30.0);
    }

    #[cfg(feature = "tailwind")]
    #[test]
    fn operators_in_a_class_need_no_spaces() {
        for (class, css) in [
            ("calc(100%-40px)", "calc(100% - 40px)"),
            ("calc(100% - 40px)", "calc(100% - 40px)"),
            ("clamp(24px,5vw,48px)", "clamp(24px, 5vw, 48px)"),
            (
                "min(100%-2rem,-1*(3px+-4px))",
                "min(100% - 2rem, -1 * (3px + -4px))",
            ),
            ("calc(1e-3px*2)", "calc(1e-3px * 2)"),
            ("url(a-b/c)", "url(a-b/c)"),
            ("url(min-a/b)", "url(min-a/b)"),
            ("1px_solid", "1px_solid"),
        ] {
            assert_eq!(spaced(class), css);
        }
    }

    #[test]
    fn what_it_refuses() {
        let deep = format!("calc({}1px{})", "(".repeat(40), ")".repeat(40));
        for (text, why) in [
            ("calc(100%-40px)", "space"),
            ("calc(100% -40px)", "space"),
            ("calc(100% + 40)", "mixes"),
            ("calc(10px * 2px)", "number"),
            ("calc(10 / 2px)", "number"),
            ("calc(10px / 0)", "zero"),
            ("calc(10ch + 2px)", "10ch"),
            ("calc()", "expected"),
            ("calc(1px", ""),
            ("calc(1px 2px)", "expected"),
            ("calc(1px) 2px)", "expected"),
            ("calc(1px, 2px)", "one value"),
            ("clamp(1px, 2px)", "clamp()"),
            ("min(1px, 2)", "mixes"),
            ("calc(sin(1) * 2px)", "sin()"),
            ("calc(1px * 1e38 * 1e38)", "finite"),
            (deep.as_str(), "deep"),
        ] {
            match math(text) {
                Some(Err(e)) => assert!(e.contains(why), "{text}: {e}"),
                None => assert_eq!(text, "calc(1px"),
                other => panic!("{text}: {other:?}"),
            }
        }
    }
}
