//! Sheets with the dimensions written on them: the kinds of sheet the three
//! rounds of hunt `2026-12-31-whole-mcp` found a wrong reading on. A change
//! of the dimension reader has to read all of them
//! (`hunt_whole_r3_draw::every_sheet_is_read_as_written`).

use crate::{PageContent, Segment, TextItem};

type P = [f64; 2];

/// A sheet as its lines; mm, origin top left, y down.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sheet {
    pub(crate) lines: Vec<Segment>,
    /// The lengths of every dimension chain drawn, mm on the sheet.
    pub(crate) written: Vec<Vec<f64>>,
    /// Chains that are read too, in doubt, and are true lengths of edges.
    pub(crate) also: Vec<Vec<f64>>,
    /// Of `written`, what is not read: a mark lies under a wall.
    pub(crate) hidden: Vec<Vec<f64>>,
    /// The numbers of the text layer.
    pub(crate) texts: Vec<TextItem>,
    /// How many chains besides those of `also` say that they are in doubt.
    pub(crate) doubts: usize,
}

/// How a dimension is drawn.
#[derive(Clone, Copy)]
struct Style {
    /// Pen of the dimension line, mm.
    dim: f64,
    /// Pen of its extension lines.
    ext: f64,
    /// A slash at each mark; arrowheads and dots are small filled shapes,
    /// which the reader never sees.
    tick: bool,
    /// How far the extension lines run over the line and stop from the edge.
    over: f64,
    gap: f64,
    /// Whether it has extension lines.
    lines: bool,
}

/// How the numbers of a dimension are written: their height, how far they
/// stand off the line, and on which side.
#[derive(Clone, Copy)]
struct Numbers {
    size: f64,
    gap: f64,
    under: bool,
}

const OVER: Numbers = Numbers {
    size: 2.5,
    gap: 1.0,
    under: false,
};

const PLAIN: Style = Style {
    dim: 0.18,
    ext: 0.18,
    tick: false,
    over: 1.5,
    gap: 1.0,
    lines: true,
};

fn pens(dim: f64, ext: f64) -> Style {
    Style { dim, ext, ..PLAIN }
}

fn dist(a: P, b: P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

impl Sheet {
    pub(crate) fn content(&self) -> PageContent {
        PageContent {
            segments: self.lines.clone(),
            numbers: self.texts.clone(),
            ..Default::default()
        }
    }

    fn line(&mut self, a: P, b: P, width: f64) {
        self.lines.push(Segment {
            a,
            b,
            width,
            dashed: false,
        });
    }

    fn ring(&mut self, p: &[P], width: f64) {
        for i in 0..p.len() {
            self.line(p[i], p[(i + 1) % p.len()], width);
        }
    }

    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, width: f64) {
        self.ring(&[[x, y], [x + w, y], [x + w, y + h], [x, y + h]], width);
    }

    /// A line written stroke by stroke: dashes of `on` mm, dots of `dot` mm.
    fn dashes(&mut self, a: P, b: P, width: f64, [on, gap, dot]: [f64; 3]) {
        let len = dist(a, b);
        let at = |t: f64| {
            let k = t.min(len) / len;
            [a[0] + k * (b[0] - a[0]), a[1] + k * (b[1] - a[1])]
        };
        let (mut t, mut dash) = (0.0, true);
        while t < len {
            let piece = if dash { on } else { dot };
            if piece > 0.0 {
                self.line(at(t), at(t + piece), width);
                t += piece + gap;
            }
            dash = !dash;
        }
    }

    /// A chain over `at` (x for an upright one) with marks at `marks` and
    /// extension lines from the edge at `base`.
    fn chain(&mut self, marks: &[f64], at: f64, upright: bool, base: f64, s: Style) {
        let p = |t: f64, c: f64| if upright { [c, t] } else { [t, c] };
        let away = if at > base { 1.0 } else { -1.0 };
        let run = if s.tick { 1.5 } else { 0.0 };
        let (first, last) = (marks[0], marks[marks.len() - 1]);
        self.line(p(first - run, at), p(last + run, at), s.dim);
        for &t in marks {
            if s.lines {
                self.line(p(t, base + away * s.gap), p(t, at + away * s.over), s.ext);
            }
            if s.tick {
                let [x, y] = p(t, at);
                self.line([x - 1.1, y + 1.1], [x + 1.1, y - 1.1], s.dim.max(0.25));
            }
        }
        self.write(marks);
    }

    /// Writes the numbers of a chain 1:100 over its line, 2.5 mm high.
    fn number(&mut self, marks: &[f64], at: f64, upright: bool) {
        self.number_as(marks, at, upright, OVER);
    }

    /// Writes the numbers of a chain 1:100 as `n` says.
    fn number_as(&mut self, marks: &[f64], at: f64, upright: bool, n: Numbers) {
        for w in marks.windows(2) {
            let text = format!("{:.0}", (w[1] - w[0]) * 100.0);
            let (size, mid) = (n.size, (w[0] + w[1]) / 2.0);
            let at = if n.under {
                at + n.gap + size
            } else {
                at - n.gap
            };
            let run = 0.8 * size * (text.len() - 1) as f64;
            let half = (run + 0.8 * size) / 2.0;
            let (from, to, angle_deg) = if upright {
                ([at, mid + half], [at, mid + half - run], -90.0)
            } else {
                ([mid - half, at], [mid - half + run, at], 0.0)
            };
            self.texts.push(TextItem {
                text,
                at: from,
                size,
                angle_deg,
                end: to,
            });
        }
    }

    /// [`Sheet::chain`] with its numbers.
    fn numbered(&mut self, marks: &[f64], at: f64, upright: bool, base: f64, s: Style) {
        self.chain(marks, at, upright, base, s);
        self.number(marks, at, upright);
    }

    fn write(&mut self, marks: &[f64]) {
        (self.written).push(marks.windows(2).map(|w| w[1] - w[0]).collect());
    }
}

/// A plan 1:100 of a 12 x 9 m house whose walls are broken by windows, with
/// `stacks` chains over one another on every side.
fn facade(stacks: usize, window: f64, s: Style) -> Sheet {
    let mut d = Sheet::default();
    let (x0, y0, w, h) = (100.0, 90.0, 120.0, 90.0);
    let across = [0.0, 15.0, 27.0, 45.0, 57.0, 72.0, 84.0, 100.0, 112.0, 120.0];
    let down = [0.0, 12.0, 24.0, 36.0, 48.0, 62.0, 74.0, 90.0];
    let pen = |i: usize| if i.is_multiple_of(2) { 0.5 } else { window };
    for (i, p) in across.windows(2).enumerate() {
        for y in [y0, y0 + h] {
            d.line([x0 + p[0], y], [x0 + p[1], y], pen(i));
        }
    }
    for (i, p) in down.windows(2).enumerate() {
        for x in [x0, x0 + w] {
            d.line([x, y0 + p[0]], [x, y0 + p[1]], pen(i));
        }
    }
    for k in 0..stacks {
        let marks = |all: &[f64], from: f64, part: Option<f64>| -> Vec<f64> {
            let len = all[all.len() - 1];
            match part {
                _ if k == 0 => all.iter().map(|t| from + t).collect(),
                Some(t) if k == 1 && stacks > 2 => vec![from, from + t, from + len],
                _ => vec![from, from + len],
            }
        };
        let off = 10.0 + 7.0 * k as f64;
        let style = Style {
            gap: if k == 0 { s.gap } else { 0.0 },
            ..s
        };
        let base = |edge: f64, out: f64| {
            if k == 0 {
                edge
            } else {
                edge + out * (off - 4.5)
            }
        };
        for (edge, out) in [(y0, -1.0), (y0 + h, 1.0)] {
            let m = marks(&across, x0, Some(45.0));
            d.chain(&m, edge + out * off, false, base(edge, out), style);
        }
        for (edge, out) in [(x0, -1.0), (x0 + w, 1.0)] {
            let m = marks(&down, y0, None);
            d.chain(&m, edge + out * off, true, base(edge, out), style);
        }
    }
    d
}

/// A partition broken by doors in one row with its extension line.
fn partition() -> Sheet {
    let mut d = Sheet::default();
    d.rect(100.0, 90.0, 120.0, 100.0, 0.5);
    let ys = [0.0, 16.0, 25.0, 41.0, 50.0, 66.0, 75.0, 100.0];
    for (i, p) in ys.windows(2).enumerate() {
        let pen = if i % 2 == 0 { 0.35 } else { 0.18 };
        d.line([150.0, 90.0 + p[0]], [150.0, 90.0 + p[1]], pen);
    }
    d.line([180.0, 90.0], [180.0, 190.0], 0.35);
    d.chain(&[100.0, 150.0, 180.0, 220.0], 80.0, false, 90.0, PLAIN);
    d
}

/// A 12 x 9 m house with `stack` chains, each with its own extension lines.
fn walls(s: Style, stack: usize) -> Sheet {
    let mut d = Sheet::default();
    d.rect(100.0, 90.0, 120.0, 90.0, 0.5);
    for k in 0..stack {
        let off = 10.0 + 7.0 * k as f64;
        let top: &[f64] = [&[100.0, 150.0, 220.0][..], &[100.0, 220.0]][k.min(1)];
        let left: &[f64] = [&[90.0, 130.0, 180.0][..], &[90.0, 180.0]][k.min(1)];
        d.chain(top, 90.0 - off, false, 90.0, s);
        d.chain(left, 100.0 - off, true, 100.0, s);
    }
    d
}

/// One pair of extension lines through both of two stacked lines, from
/// `gap` mm over the wall to `over` mm over the upper line.
fn through(dim: f64, ext: f64, gap: f64, [inner, outer]: [f64; 2], over: f64) -> Sheet {
    let mut d = Sheet::default();
    d.rect(100.0, 100.0, 120.0, 90.0, 0.5);
    for x in [100.0, 220.0] {
        d.line([x, 100.0 - gap], [x, 100.0 - outer - over], ext);
    }
    d.line([150.0, 100.0 - gap], [150.0, 100.0 - inner - 1.5], ext);
    for off in [inner, outer] {
        d.line([100.0, 100.0 - off], [220.0, 100.0 - off], dim);
    }
    d.write(&[100.0, 150.0, 220.0]);
    d.write(&[100.0, 220.0]);
    d
}

/// An eave, all in one pen, with its dimension ending on both lines, and a
/// thin hatch beside it.
fn eave(pen: f64, hatch: Option<f64>) -> Sheet {
    let mut d = Sheet::default();
    d.ring(&[[100.0, 120.0], [220.0, 120.0], [160.0, 170.0]], pen);
    let style = Style {
        over: 0.0,
        gap: 0.0,
        ..pens(pen, pen)
    };
    d.chain(&[100.0, 220.0], 108.0, false, 120.0, style);
    for i in 0..if hatch.is_some() { 20 } else { 0 } {
        let x = 150.0 + i as f64;
        d.line([x, 130.0], [x + 5.0, 135.0], hatch.unwrap_or(0.0));
    }
    // The eave itself: the same box seen from the other side.
    d.also.push(vec![120.0]);
    d.doubts = 1;
    d
}

/// An L-shaped plan with hatched walls, axes, a title block, chains on every
/// side and room dimensions of slashes alone; `k` mm a metre.
fn plan(k: f64, s: Style, full: bool) -> Sheet {
    let mut d = Sheet::default();
    let (x, y) = (|m: f64| 90.0 + m * k, |m: f64| 80.0 + m * k);
    let t = 0.4;
    let outer = [
        [0.0, 0.0],
        [12.0, 0.0],
        [12.0, 8.0],
        [7.0, 8.0],
        [7.0, 11.0],
        [0.0, 11.0],
    ];
    let inner = [
        [t, t],
        [12.0 - t, t],
        [12.0 - t, 8.0 - t],
        [7.0 - t, 8.0 - t],
        [7.0 - t, 11.0 - t],
        [t, 11.0 - t],
    ];
    for ring in [outer, inner] {
        d.ring(&ring.map(|p| [x(p[0]), y(p[1])]), 0.5);
    }
    for m in [5.0, 5.15] {
        d.line([x(m), y(t)], [x(m), y(8.0 - t)], 0.35);
    }
    if full {
        for j in 0..((12.0 - 2.0 * t) * k / 1.2) as usize {
            let a = x(t) + 1.2 * j as f64;
            let b = a + t * k * 0.999;
            d.line([a, y(t)], [b, y(0.0)], 0.09);
            d.line([a, y(8.0)], [b, y(8.0 - t)], 0.09);
        }
        for m in [2.5, 9.0] {
            d.dashes([x(m), y(-3.4)], [x(m), y(11.8)], 0.13, [8.0, 1.5, 1.0]);
        }
        d.dashes([x(-3.4), y(4.0)], [x(13.0), y(4.0)], 0.13, [8.0, 1.5, 1.0]);
        let (w, h) = if k > 10.0 {
            (594.0, 420.0)
        } else {
            (420.0, 297.0)
        };
        d.rect(5.0, 5.0, w - 10.0, h - 10.0, 0.7);
        let (tx, ty) = (w - 185.0, h - 55.0);
        d.rect(tx, ty, 180.0, 50.0, 0.35);
        for j in 1..5 {
            let y = ty + 10.0 * j as f64;
            d.line([tx, y], [tx + 180.0, y], 0.18);
        }
        for j in [40.0, 90.0, 130.0] {
            d.line([tx + j, ty], [tx + j, ty + 50.0], 0.18);
        }
    }
    let at = |m: &[f64], f: &dyn Fn(f64) -> f64| m.iter().map(|v| f(*v)).collect::<Vec<_>>();
    let on = Style { gap: 0.0, ..s };
    let top = at(&[0.0, 2.2, 3.7, 6.0, 7.5, 12.0], &x);
    d.chain(&top, y(0.0) - 8.0, false, y(0.0), s);
    let base = y(0.0) - 10.5;
    d.chain(&at(&[0.0, 5.0, 12.0], &x), y(0.0) - 15.0, false, base, on);
    d.chain(&at(&[0.0, 12.0], &x), y(0.0) - 22.0, false, base - 7.0, on);
    let left = at(&[0.0, 3.0, 5.0, 11.0], &y);
    d.chain(&left, x(0.0) - 8.0, true, x(0.0), s);
    d.chain(
        &at(&[0.0, 11.0], &y),
        x(0.0) - 15.0,
        true,
        x(0.0) - 10.5,
        on,
    );
    d.chain(&at(&[0.0, 8.0], &y), x(12.0) + 9.0, true, x(12.0), s);
    d.chain(&at(&[7.0, 12.0], &x), y(8.0) + 10.0, false, y(8.0), s);
    if !s.tick {
        // Its left extension line runs in the wall that goes on there.
        d.hidden.extend(d.written.last().cloned());
    }
    d.chain(&at(&[0.0, 7.0], &x), y(11.0) + 10.0, false, y(11.0), s);
    let room = Style {
        tick: true,
        lines: false,
        ..s
    };
    d.chain(&at(&[t, 5.0], &x), y(6.0), false, y(6.0), room);
    d.chain(&at(&[t, 8.0 - t], &y), x(3.8), true, x(3.8), room);
    d
}

/// A house with an axis of dashes and dots through its chain of 5 and 7 m.
fn axis(top: f64, tick: bool, pattern: [f64; 3], side: bool) -> Sheet {
    let mut d = Sheet::default();
    d.rect(100.0, 100.0, 120.0, 90.0, 0.5);
    let s = Style { tick, ..PLAIN };
    d.chain(&[100.0, 150.0, 220.0], 90.0, false, 100.0, s);
    if side {
        d.chain(&[100.0, 190.0], 90.0, true, 100.0, s);
    }
    d.dashes([125.0, top], [125.0, 200.0], 0.13, pattern);
    d
}

/// The corners' extension lines go on to the overall dimension, the middle
/// one ends on the inner line.
fn mixed() -> Sheet {
    let mut d = Sheet::default();
    d.rect(100.0, 100.0, 120.0, 90.0, 0.5);
    let s = Style { over: 0.0, ..PLAIN };
    d.chain(&[100.0, 220.0], 76.0, false, 100.0, s);
    d.line([100.0, 90.0], [220.0, 90.0], 0.18);
    d.line([150.0, 99.0], [150.0, 90.0], 0.18);
    d.write(&[100.0, 150.0, 220.0]);
    d
}

/// A bay whose side walls are broken by windows, in one row with their
/// extension lines; `long` puts the outer ones in too.
fn bay(broken: [bool; 2], tick: bool) -> Sheet {
    let mut d = Sheet::default();
    for (a, b) in [
        ([100.0, 150.0], [150.0, 150.0]),
        ([180.0, 150.0], [220.0, 150.0]),
        ([150.0, 100.0], [180.0, 100.0]),
        ([100.0, 150.0], [100.0, 230.0]),
        ([220.0, 150.0], [220.0, 230.0]),
        ([100.0, 230.0], [220.0, 230.0]),
    ] {
        d.line(a, b, 0.5);
    }
    for (x, broken) in [(150.0, broken[0]), (180.0, broken[1])] {
        for i in 0..5 {
            let y = 100.0 + 10.0 * i as f64;
            let pen = if broken && i % 2 == 1 { 0.18 } else { 0.5 };
            d.line([x, y], [x, y + 10.0], pen);
        }
    }
    d.line([98.5, 85.0], [221.5, 85.0], 0.18);
    for (x, base) in [
        (100.0, 150.0),
        (150.0, 100.0),
        (180.0, 100.0),
        (220.0, 150.0),
    ] {
        d.line([x, base - 1.0], [x, 83.5], 0.18);
        if tick {
            d.line([x - 1.1, 86.1], [x + 1.1, 83.9], 0.25);
        }
    }
    d.write(&[100.0, 150.0, 180.0, 220.0]);
    // The front of the bay between two pieces of its side walls.
    if broken == [true, true] {
        d.also.push(vec![30.0]);
    }
    d
}

/// A bay 1.5 m deep whose side walls go on inside with two door openings.
fn bay15(broken: bool) -> Sheet {
    let mut d = Sheet::default();
    for (a, b) in [
        ([100.0, 115.0], [150.0, 115.0]),
        ([180.0, 115.0], [220.0, 115.0]),
        ([150.0, 100.0], [180.0, 100.0]),
        ([100.0, 115.0], [100.0, 195.0]),
        ([220.0, 115.0], [220.0, 195.0]),
        ([100.0, 195.0], [220.0, 195.0]),
    ] {
        d.line(a, b, 0.5);
    }
    for x in [150.0, 180.0] {
        let ys = [100.0, 115.0, 124.0, 145.0, 154.0, 195.0];
        for (i, p) in ys.windows(2).enumerate() {
            let pen = if broken && i % 2 == 1 { 0.18 } else { 0.5 };
            d.line([x, p[0]], [x, p[1]], pen);
        }
    }
    d.line([100.0, 93.0], [220.0, 93.0], 0.18);
    for (x, base) in [
        (100.0, 115.0),
        (150.0, 100.0),
        (180.0, 100.0),
        (220.0, 115.0),
    ] {
        d.line([x, base - 1.0], [x, 91.5], 0.18);
    }
    d.write(&[100.0, 150.0, 180.0, 220.0]);
    // The front of the bay between two pieces of its side walls.
    if broken {
        d.also.push(vec![30.0]);
    }
    d
}

/// A wall set back by `deep` mm with the axis of its window dimensioned.
fn recess(deep: f64) -> Sheet {
    let mut d = Sheet::default();
    let y = 100.0 + deep;
    d.ring(
        &[
            [100.0, 100.0],
            [150.0, 100.0],
            [150.0, y],
            [180.0, y],
            [180.0, 100.0],
            [220.0, 100.0],
            [220.0, 190.0],
            [100.0, 190.0],
        ],
        0.5,
    );
    d.line([100.0, 90.0], [220.0, 90.0], 0.18);
    for (x, base) in [(100.0, 100.0), (220.0, 100.0), (165.0, y)] {
        d.line([x, base - 1.0], [x, 88.5], 0.18);
    }
    d.write(&[100.0, 165.0, 220.0]);
    if deep < 25.0 {
        d.also.push(vec![30.0]);
    }
    d
}

/// Nine walls in nine pieces each, turned on the sheet and rounded to
/// `digits` decimals of a pt as in the file.
pub(crate) fn turned(deg: f64, digits: i32) -> Sheet {
    let mut d = Sheet::default();
    let (s, c) = deg.to_radians().sin_cos();
    let f = 10f64.powi(digits) * 72.0 / 25.4;
    let at = |x: f64, y: f64| {
        let p = [200.0 + x * c - y * s, 140.0 + x * s + y * c];
        p.map(|v| (v * f).round() / f)
    };
    let xs = [
        -60.0, -45.0, -44.0, -20.0, -5.0, 10.0, 12.0, 30.0, 48.0, 60.0,
    ];
    for i in 0..9 {
        let y = -40.0 + 10.0 * i as f64;
        for p in xs.windows(2) {
            d.line(at(p[0], y), at(p[1], y), 0.5);
        }
    }
    d.line(at(-60.0, -50.0), at(60.0, -50.0), 0.18);
    for x in [-60.0, 0.0, 60.0] {
        d.line(at(x, -42.0), at(x, -52.0), 0.18);
    }
    d.write(&[-60.0, 0.0, 60.0]);
    d
}

/// The house of round 1: 100 x 60 mm in a wide pen, one dimension over it.
fn round1(gap: f64, over: f64, slash: bool) -> Sheet {
    let mut d = Sheet::default();
    d.rect(40.0, 60.0, 100.0, 60.0, 0.7);
    d.line([38.0, 52.0], [142.0, 52.0], 0.18);
    for x in [40.0, 140.0] {
        d.line([x, 60.0 - gap], [x, 52.0 - over], 0.18);
        if slash {
            d.line([x - 1.0, 53.0], [x + 1.0, 51.0], 0.35);
        }
    }
    d.write(&[40.0, 140.0]);
    d
}

/// Round 2: `n` stacked lines with a shared mark and ends `widen` mm further
/// out from line to line.
fn stacked(n: usize, step: f64, above: f64, below: f64, widen: f64) -> Sheet {
    let mut d = Sheet::default();
    for i in 0..n {
        let (y, out) = (100.0 - step * i as f64, widen * i as f64);
        let (a, b) = (100.0 - out, 200.0 + out);
        d.line([a, y], [b, y], 0.18);
        for x in [a, 140.0, b] {
            d.line([x, y - above], [x, y + below], 0.18);
        }
        d.write(&[a, 140.0, b]);
    }
    d
}

/// Round 2: a house in a pen of its own and two dimensions in another.
fn two_pens(wall: f64, dim: f64) -> Sheet {
    let mut d = Sheet::default();
    d.rect(100.0, 100.0, 120.0, 80.0, wall);
    d.line([98.0, 92.0], [222.0, 92.0], dim);
    for x in [100.0, 140.0, 220.0] {
        d.line([x, 100.0], [x, 90.0], dim);
    }
    d.line([92.0, 98.0], [92.0, 182.0], dim);
    for y in [100.0, 180.0] {
        d.line([100.0, y], [90.0, y], dim);
    }
    d.write(&[100.0, 140.0, 220.0]);
    d.write(&[100.0, 180.0]);
    d
}

/// The hunt's floor plan 1:100 as Chromium prints it: the dashes of the
/// section line are filled outlines. The dimensions right of and below the
/// walls have extension lines that stop 2 mm short, so they are not written
/// down here; the note counts them.
fn house() -> Sheet {
    let mut d = Sheet::default();
    let wall = [
        [40.0, 60.0],
        [160.0, 60.0],
        [160.0, 140.0],
        [110.0, 140.0],
        [110.0, 190.0],
        [40.0, 190.0],
    ];
    d.ring(&wall, 0.7);
    let inner = [
        [44.0, 64.0],
        [156.0, 64.0],
        [156.0, 136.0],
        [106.0, 136.0],
        [106.0, 186.0],
        [44.0, 186.0],
    ];
    d.ring(&inner, 0.25);
    let s = Style {
        over: 2.0,
        gap: 0.0,
        ..PLAIN
    };
    d.chain(&[40.0, 160.0], 52.0, false, 60.0, s);
    d.chain(&[60.0, 190.0], 32.0, true, 40.0, s);
    for (a, b) in [
        ([170.0, 60.0], [170.0, 140.0]),
        ([160.0, 60.0], [168.0, 60.0]),
        ([160.0, 140.0], [168.0, 140.0]),
        ([110.0, 150.0], [160.0, 150.0]),
        ([160.0, 140.0], [160.0, 148.0]),
        ([40.0, 200.0], [110.0, 200.0]),
        ([40.0, 190.0], [40.0, 198.0]),
        ([110.0, 190.0], [110.0, 198.0]),
    ] {
        d.line(a, b, 0.18);
    }
    for i in 0..37 {
        let y = 45.0 + 3.0 * i as f64;
        d.rect(129.87, y, 0.25, 2.0, 0.0);
    }
    // The section: two walls standing on the ground line.
    d.line([205.0, 200.0], [335.0, 200.0], 0.25);
    for x in [230.0, 306.0] {
        d.rect(x, 166.5, 4.0, 33.5, 0.7);
    }
    // Its width stops short too, and is read where it starts, on the ground.
    d.line([230.0, 210.0], [310.0, 210.0], 0.18);
    for x in [230.0, 310.0] {
        d.line([x, 200.0], [x, 208.0], 0.18);
    }
    d.also.push(vec![80.0]);
    d
}

fn roof_plan() -> Sheet {
    let mut d = Sheet::default();
    d.rect(5.0, 5.0, 410.0, 287.0, 0.25);
    d.rect(60.0, 70.0, 150.0, 90.0, 0.7);
    d.line([60.0, 115.0], [210.0, 115.0], 0.7);
    let s = Style {
        over: 2.0,
        gap: 0.0,
        ..PLAIN
    };
    d.chain(&[60.0, 210.0], 62.0, false, 70.0, s);
    d.chain(&[70.0, 160.0], 52.0, true, 60.0, s);
    d
}

/// Sheets after those of the verifiers of round 3, all with numbers.
fn verified() -> Vec<(String, Sheet)> {
    let mut all: Vec<(String, Sheet)> = Vec::new();
    let mut add = |name: String, s: Sheet| all.push((name, s));
    let tick = Style {
        tick: true,
        ..PLAIN
    };
    // Equal dimensions in a row, each with its own line.
    for (n, wide, other, gap) in [
        (4, 20.0, 20.0, 2.0),
        (5, 20.0, 20.0, 2.0),
        (5, 20.0, 20.0, 3.0),
        (5, 20.0, 20.0, 3.1),
        (5, 24.9, 24.9, 2.0),
        (5, 25.1, 25.1, 2.0),
        (6, 12.0, 12.0, 2.5),
        (6, 15.0, 9.0, 2.0),
        (7, 20.0, 20.0, 2.0),
    ] {
        for (end, s, upright) in [
            ("arrow", PLAIN, false),
            ("tick", tick, false),
            ("upright", PLAIN, true),
        ] {
            let mut d = Sheet::default();
            let mut from = 50.0;
            for i in 0..n {
                let to = from + if i % 2 == 0 { wide } else { other };
                // A slash stands on the end of its line here.
                let on = if upright { [90.0, from] } else { [from, 90.0] };
                d.numbered(&[from, to], 90.0, upright, 100.0, s);
                if s.tick {
                    let line = d.lines.iter_mut().rev().nth(4).expect("the line");
                    assert_eq!(line.a, [on[0] - 1.5, on[1]]);
                    (line.a, line.b) = (on, [to, 90.0]);
                }
                from = to + gap;
            }
            let (a, b) = if upright {
                ([100.0, 46.0], [100.0, from + 4.0])
            } else {
                ([46.0, 100.0], [from + 4.0, 100.0])
            };
            d.line(a, b, 0.5);
            d.numbered(&[46.0, from + 4.0], 80.0, upright, 100.0, s);
            add(format!("e_n{n}_w{wide}_{other}_g{gap}_{end}"), d);
        }
    }
    // An eave drawn dash by dash, and dimensions from it.
    for (on, gap, ext) in [
        (4.0, 1.0, 1.0),
        (3.0, 1.0, 1.0),
        (6.0, 1.0, 1.0),
        (4.0, 2.0, 2.0),
        (4.0, 1.0, 0.9),
        (4.0, 1.0, 1.1),
        (4.0, 1.5, 1.0),
        (3.0, 1.5, 1.5),
        (12.0, 1.0, 1.0),
        (12.0, 2.0, 2.0),
    ] {
        for over in [0.0, 1.5] {
            let mut d = Sheet::default();
            d.rect(106.0, 106.0, 108.0, 58.0, 0.5);
            let (a, b, c, e) = (100.0, 219.0, 100.0, 169.0);
            for (p, q) in [
                ([a, c], [b, c]),
                ([a, e], [b, e]),
                ([a, c], [a, e]),
                ([b, c], [b, e]),
            ] {
                d.dashes(p, q, 0.18, [on, gap, 0.0]);
            }
            let s = Style {
                gap: ext,
                over,
                ..PLAIN
            };
            d.numbered(&[a, 106.0, 150.0, b], c - 10.0, false, c, s);
            d.numbered(&[a, 160.0, b], e + 10.0, false, e, s);
            d.numbered(&[c, 130.0, e], a - 10.0, true, a, s);
            d.numbered(&[c, e], b + 10.0, true, b, s);
            add(format!("o_on{on}_g{gap}_ext{ext}_over{over}"), d);
        }
    }
    // Six equal panes between posts in one row with the extension lines.
    for (post, corner, gap) in [(2.0, 1.0, 1.0), (1.5, 2.0, 1.0), (1.0, 0.5, 0.6)] {
        let mut d = Sheet::default();
        let deep = 2.0 * corner + 60.0 + 5.0 * post;
        for y in [100.0, 100.0 + deep] {
            d.line([100.0, y], [210.0, y], 0.5);
        }
        for x in [100.0, 210.0] {
            let mut y = 100.0 + corner;
            d.line([x, 100.0], [x, y], 0.5);
            for i in 0..6 {
                let end = y + 10.0 + if i < 5 { post } else { corner };
                d.line([x, y], [x, y + 10.0], 0.18);
                d.line([x, y + 10.0], [x, end], 0.5);
                y = end;
            }
        }
        let s = Style { gap, ..PLAIN };
        d.numbered(&[100.0, 140.0, 210.0], 88.0, false, 100.0, s);
        d.numbered(&[100.0, 160.0, 210.0], 112.0 + deep, false, 100.0 + deep, s);
        if corner == 2.0 {
            d.also.extend([vec![110.0], vec![110.0]]);
        }
        add(format!("p_glazed_{post}_{corner}"), d);
    }
    // Rafters between two purlins that run on past the last.
    for over in [0.0, 0.5, 1.0, 2.0, 5.0] {
        let mut d = Sheet::default();
        for y in [100.0, 160.0] {
            d.line([100.0 - over, y], [220.0 + over, y], 0.25);
        }
        for i in 0..9 {
            let x = 100.0 + 15.0 * i as f64;
            d.line([x, 100.0], [x, 160.0], 0.25);
        }
        d.numbered(&[100.0, 220.0], 80.0, false, 97.0, tick);
        d.numbered(&[100.0, 160.0], 240.0, true, 222.0 + over, tick);
        if (0.5..3.0).contains(&over) {
            d.also.extend([vec![60.0], vec![60.0]]);
        }
        add(format!("k_over{over}"), d);
    }
    // A row of garages: their walls are as long as a dimension line between
    // two marks, and the dimensions in them have no extension lines.
    for (pitch, wall) in [(16.0, 1.0), (20.0, 1.5)] {
        let mut d = Sheet::default();
        for y in [100.0, 130.0] {
            d.line([40.0 - wall, y], [40.0 + 6.0 * pitch, y], 0.5);
        }
        for i in 0..7 {
            let x = 40.0 + pitch * i as f64;
            for x in [x - wall, x] {
                d.line([x, 100.0], [x, 130.0], 0.5);
            }
        }
        for i in 0..6 {
            let (from, to) = (
                40.0 + pitch * i as f64,
                40.0 + pitch * (i + 1) as f64 - wall,
            );
            d.line([from, 118.0], [to, 118.0], 0.18);
            d.number(&[from, to], 118.0, false);
            d.written.push(vec![to - from]);
        }
        d.also.extend([vec![30.0], vec![30.0]]);
        add(format!("d_garages{pitch}_{wall}"), d);
    }
    // Three and four stacked chains, all from the edge.
    for n in [3, 4] {
        for step in [5.0, 7.0, 8.0] {
            for over in [0.0, 1.5] {
                let mut d = Sheet::default();
                d.rect(100.0, 100.0, 120.0, 70.0, 0.5);
                let s = Style {
                    ext: 0.25,
                    over,
                    ..PLAIN
                };
                let marks: [&[f64]; 4] = [
                    &[
                        100.0, 115.0, 130.0, 145.0, 160.0, 175.0, 190.0, 205.0, 220.0,
                    ],
                    &[100.0, 130.0, 160.0, 190.0, 220.0],
                    &[100.0, 160.0, 220.0],
                    &[100.0, 220.0],
                ];
                for (i, marks) in marks[4 - n..].iter().enumerate() {
                    d.numbered(marks, 90.0 - step * i as f64, false, 100.0, s);
                }
                add(format!("v03b_n{n}_step{step}_ov{over}"), d);
            }
        }
    }
    // Axes in the line types of CAD programs, wherever their dashes lie.
    for (on, gap, dot) in [
        (19.05, 3.175, 3.175),
        (15.9, 3.175, 3.175),
        (6.35, 3.175, 0.0),
        (12.0, 3.5, 1.0),
        (12.0, 3.0, 1.0),
        (12.0, 2.9, 1.0),
        (31.75, 6.35, 6.35),
        (12.7, 6.35, 0.0),
    ] {
        for shift in 0..5 {
            let mut d = Sheet::default();
            d.rect(100.0, 100.0, 120.0, 70.0, 0.5);
            let from = 40.0 + 3.6 * shift as f64;
            for x in [125.0, 185.0] {
                d.dashes([x, from], [x, 210.0], 0.13, [on, gap, dot]);
            }
            for (i, marks) in [&[100.0, 150.0, 220.0][..], &[100.0, 220.0]]
                .iter()
                .enumerate()
            {
                let off = 8.0 * i as f64;
                d.numbered(marks, 90.0 - off, false, 100.0, PLAIN);
                d.numbered(marks, 180.0 + off, false, 170.0, PLAIN);
            }
            add(format!("ph_g{gap}_on{on}_{shift}"), d);
        }
    }
    // A dimension divided evenly.
    for (n, span) in [(7, 10.0), (8, 10.0), (10, 10.0), (20, 5.0), (30, 8.0)] {
        let mut d = Sheet::default();
        let marks: Vec<f64> = (0..=n).map(|i| 40.0 + span * i as f64).collect();
        d.numbered(&marks, 60.0, false, 64.0, PLAIN);
        d.numbered(&[100.0, 140.0, 200.0], 180.0, false, 184.5, PLAIN);
        add(format!("bay{n}x{span}"), d);
    }
    // A dimension in the wide pen of its edge on a sheet with thin lines.
    for pen in [0.35, 0.45, 0.5, 0.7] {
        let mut d = Sheet::default();
        let s = Style {
            over: 0.0,
            gap: 0.0,
            ..pens(pen, pen)
        };
        d.line([100.0, 150.0], [200.0, 150.0], pen);
        d.numbered(&[100.0, 200.0], 135.0, false, 150.0, s);
        d.line([300.0, 50.0], [300.0, 90.0], 0.18);
        d.also.push(vec![100.0]);
        add(format!("box_{pen}_thin"), d);
    }
    all
}

/// Those sheets, and the same with the numbers drawn as lines, as most CAD
/// programs export them: nothing of them is known then.
pub(crate) fn verified_sheets() -> Vec<(String, Sheet)> {
    let plain = |(name, mut s): (String, Sheet)| {
        s.texts.clear();
        // Only their numbers tell the dimensions between the walls.
        if name.starts_with("d_garages") {
            s.written.clear();
        }
        // Eight equal spans can be a pattern, and the dimension of an edge in
        // its own pen the side of a box.
        let even = |c: &Vec<f64>| c.len() >= 8;
        s.doubts = s.written.iter().filter(|c| even(c)).count();
        s.doubts += usize::from(name.starts_with("box"));
        (format!("{name} without numbers"), s)
    };
    let all = verified();
    let more: Vec<_> = all.iter().cloned().map(plain).collect();
    all.into_iter().chain(more).collect()
}

/// Every sheet by its name; a finder's sheet has the finder's name.
pub(crate) fn sheets() -> Vec<(String, Sheet)> {
    let tick = Style {
        tick: true,
        ..PLAIN
    };
    let short = |dim: f64, ext: f64| Style {
        over: 0.0,
        ..pens(dim, ext)
    };
    let mut all: Vec<(String, Sheet)> = Vec::new();
    let mut add = |name: &str, s: Sheet| all.push((name.to_string(), s));
    add("facade", facade(2, 0.25, tick));
    add("facade_arrow", facade(2, 0.25, PLAIN));
    add("facade3", facade(3, 0.25, PLAIN));
    add("facade_samepen", facade(2, 0.18, PLAIN));
    add("facade_gap2", facade(2, 0.25, Style { gap: 2.0, ..PLAIN }));
    add("facade_over0", facade(2, 0.25, short(0.18, 0.18)));
    add("facade_gap0", facade(2, 0.25, Style { gap: 0.0, ..PLAIN }));
    add("partition", partition());
    for (dim, ext) in [(0.25, 0.18), (0.35, 0.18), (0.25, 0.13), (0.18, 0.25)] {
        add(&format!("dim{dim}_ext{ext}"), walls(short(dim, ext), 1));
    }
    add("dim0.25_ext0.18_over", walls(pens(0.25, 0.18), 1));
    for n in [2, 3] {
        let name = format!("dim0.18_ext0.25_stack{n}");
        add(&name, walls(short(0.18, 0.25), n));
    }
    let no_gap = Style {
        gap: 0.0,
        ..short(0.18, 0.25)
    };
    add("dim0.18_ext0.25_gap0", walls(no_gap, 1));
    for (dim, ext, over) in [
        (0.18, 0.25, 0.0),
        (0.18, 0.18, 0.0),
        (0.25, 0.18, 0.0),
        (0.18, 0.25, 1.5),
    ] {
        let name = format!("through{dim}_{ext}_{over}");
        add(&name, through(dim, ext, 1.0, [10.0, 24.0], over));
    }
    for ext in [0.25, 0.18] {
        let name = format!("stack_w{ext}");
        add(&name, through(0.18, ext, 1.0, [10.0, 20.0], 0.0));
    }
    for (dim, ext) in [
        (0.25, 0.18),
        (0.25, 0.2),
        (0.2, 0.18),
        (0.18, 0.13),
        (0.35, 0.25),
        (0.5, 0.25),
    ] {
        let mut d = Sheet::default();
        d.rect(100.0, 100.0, 120.0, 90.0, 0.5);
        d.chain(&[100.0, 150.0, 220.0], 90.0, false, 100.0, short(dim, ext));
        add(&format!("pen_{dim}_{ext}"), d);
    }
    add("slant18", eave(0.18, None));
    add("slant25_h09", eave(0.25, Some(0.09)));
    add("slant25_h13", eave(0.25, Some(0.13)));
    add("slant35_h13", eave(0.35, Some(0.13)));
    add("slant50_h13", eave(0.5, Some(0.13)));
    let thin = pens(0.18, 0.13);
    add("plan_tick", plan(10.0, Style { tick: true, ..thin }, true));
    // The part of the hidden dimension up to an axis that crosses it.
    let part = |mut d: Sheet| {
        d.also.push(vec![30.0]);
        d
    };
    add("plan_arrow", part(plan(10.0, thin, true)));
    // A dash of each axis starts just on the outermost dimension line.
    let mut over0 = plan(10.0, short(0.18, 0.13), true);
    over0.doubts = 1;
    add("plan_over0", over0);
    add("plan_over0_same", plan(10.0, short(0.18, 0.18), true));
    add("plan_dim25", part(plan(10.0, pens(0.25, 0.25), true)));
    add("plan_noaxes", plan(10.0, thin, false));
    add("plan50", plan(20.0, Style { tick: true, ..thin }, true));
    add("plan50a", plan(20.0, thin, true));
    for dot in [0.0, 0.3, 1.0, 1.3] {
        for tick in [true, false] {
            let n = if tick { "" } else { "n" };
            let d = axis(80.0, tick, [8.0, 1.5, dot], true);
            add(&format!("axis_dot{dot}{n}"), d);
        }
        let d = axis(85.0, false, [8.0, 1.5, dot], false);
        add(&format!("axis85_dot{dot}"), d);
    }
    add("axis_gap2", axis(80.0, true, [8.0, 1.2, 0.3], true));
    add("mixed", mixed());
    add("bay_none", bay([true, true], false));
    add("bay_left", bay([true, false], false));
    add("bay_tick", bay([true, true], true));
    add("bay15", bay15(true));
    add("bay15_whole", bay15(false));
    add("recess10", recess(10.0));
    add("recess20", recess(20.0));
    for deg in [0.0, 15.0, 30.0, 45.0, 90.01, 179.99] {
        for digits in [4, 2, 1] {
            add(&format!("turn{deg}_{digits}"), turned(deg, digits));
        }
    }
    add("house", house());
    add("roofplan", roof_plan());
    for gap in [0.0, 0.1, 0.3, 1.0] {
        for slash in [false, true] {
            let end = if slash { "slash" } else { "plain" };
            add(&format!("r1_gap{gap}_{end}"), round1(gap, 2.0, slash));
        }
    }
    add("r1_over0", round1(0.0, 0.0, false));
    let mut section = round1(0.0, 2.0, false);
    section.dashes([110.0, 45.0], [110.0, 135.0], 0.25, [2.0, 1.0, 0.0]);
    add("r1_section_line", section);
    for (n, step, above, below) in [
        (4, 7.0, 1.0, 3.5),
        (6, 7.0, 1.0, 3.5),
        (5, 6.0, 1.5, 2.5),
        (12, 7.0, 1.0, 3.5),
    ] {
        let name = format!("r2_stack{n}");
        add(&name, stacked(n, step, above, below, 0.0));
    }
    let wider = stacked(5, 7.0, 1.25, 3.25, 2.0);
    add("r2_stack_wider", wider.clone());
    let mut wall = wider.clone();
    wall.line([140.0, 105.0], [140.0, 125.0], 0.5);
    add("r2_stack_wall", wall);
    let mut dashed = wider;
    dashed.dashes([170.0, 40.0], [170.0, 139.0], 0.18, [1.5, 1.0, 0.0]);
    add("r2_stack_section", dashed);
    for (wall, dim) in [(0.18, 0.35), (0.7, 0.18)] {
        add(&format!("r2_house_{wall}_{dim}"), two_pens(wall, dim));
    }
    all
}

/// Houses with chains in every mix of pens, overrun, gap and slashes, and
/// `stack` lines over one another.
pub(crate) fn every_style() -> Vec<(String, Sheet)> {
    let mut all = Vec::new();
    for dim in [0.13, 0.18, 0.25, 0.35, 0.5] {
        for ext in [0.13, 0.18, 0.25, 0.35] {
            for (over, gap) in [(0.0, 0.0), (0.0, 1.0), (1.5, 0.0), (1.5, 1.0), (2.5, 0.2)] {
                for (tick, stack) in [(false, 1), (false, 3), (true, 2)] {
                    let s = Style {
                        dim,
                        ext,
                        tick,
                        over,
                        gap,
                        lines: true,
                    };
                    let name = format!("{dim}/{ext} over {over} gap {gap} {tick} {stack}");
                    all.push((format!("walls {name}"), walls(s, stack)));
                    all.push((format!("facade {name}"), facade(stack, 0.25, s)));
                }
            }
        }
    }
    all
}

/// A house of 140 x 80 mm with `stacks` over it and `sides` left of it, the
/// first `off` mm away and the others `step` mm apart.
struct House<'a> {
    stacks: &'a [&'a [f64]],
    sides: &'a [&'a [f64]],
    off: f64,
    step: f64,
    below: bool,
}

const LEFT: f64 = 130.0;
const TOP: f64 = 130.0;
const RIGHT: f64 = 270.0;
const LOW: f64 = 210.0;

impl House<'_> {
    fn draw(&self, d: &mut Sheet, style: Style, n: Numbers) {
        d.rect(LEFT, TOP, RIGHT - LEFT, LOW - TOP, 0.5);
        for (i, marks) in self.stacks.iter().enumerate() {
            let away = self.off + self.step * i as f64;
            let (at, base) = if self.below {
                (LOW + away, LOW)
            } else {
                (TOP - away, TOP)
            };
            d.chain(marks, at, false, base, style);
            d.number_as(marks, at, false, n);
        }
        for (i, marks) in self.sides.iter().enumerate() {
            let at = LEFT - self.off - self.step * i as f64;
            d.chain(marks, at, true, LEFT, style);
            d.number_as(marks, at, true, n);
        }
    }
}

/// Sheets whose chains only their numbers tell, by the names the last verifier
/// of round 3 gave them or after these.
pub(crate) fn told_sheets() -> Vec<(String, Sheet)> {
    let mut all: Vec<(String, Sheet)> = Vec::new();
    let mut add = |name: String, d: Sheet| all.push((name, d));
    let slashes = Style {
        tick: true,
        ..PLAIN
    };
    // Five columns on axes of a thinner pen, drawn stroke by stroke.
    for dist in [18.0, 20.0, 22.0, 24.0, 24.4] {
        for (start, pattern) in [(70.0, [12.0, 1.5, 1.5]), (67.0, [19.0, 3.2, 3.2])] {
            let mut d = Sheet::default();
            let columns = [100.0, 160.0, 220.0, 280.0, 340.0];
            for x in columns {
                d.dashes([x, start], [x, 240.0], 0.13, pattern);
            }
            for (marks, at) in [
                (&columns[..], 116.0 - dist),
                (&[100.0, 340.0], 108.0 - dist),
            ] {
                d.numbered(marks, at, false, 116.0, slashes);
            }
            add(format!("dist{dist}_{start}"), d);
        }
    }
    // Axes in the pen of the extension lines through four stacked chains.
    let mut d = Sheet::default();
    let columns = [130.0, 174.0, 210.0, 226.0, 246.0, 270.0];
    let rows = [130.0, 166.0, 174.0, 210.0];
    for x in columns {
        d.dashes([x, 60.0], [x, 222.0], 0.18, [12.0, 1.5, 0.3]);
    }
    for y in rows {
        d.dashes([60.0, y], [282.0, y], 0.18, [12.0, 1.5, 0.3]);
    }
    let house = House {
        stacks: &[
            &columns,
            &[130.0, 210.0, 246.0, 270.0],
            &[130.0, 198.0, 270.0],
            &[130.0, 270.0],
        ],
        sides: &[&rows, &[130.0, 210.0]],
        off: 28.0,
        step: 6.0,
        below: false,
    };
    let small = Numbers { size: 2.0, ..OVER };
    house.draw(&mut d, slashes, small);
    add("f21_60_axes".into(), d);
    // Numbers as near to the next line of the stack as to their own.
    for (step, size, gap) in [
        (5.0, 2.5, 1.5),
        (6.0, 3.5, 1.25),
        (6.0, 3.5, 1.5),
        (7.0, 3.5, 1.75),
        (7.0, 3.5, 2.0),
    ] {
        for (below, under) in [(false, false), (true, false), (false, true), (true, true)] {
            let house = House {
                stacks: &[
                    &[130.0, 160.0, 175.0, 205.0, 220.0, 270.0],
                    &[130.0, 175.0, 220.0, 270.0],
                    &[130.0, 270.0],
                ],
                sides: &[],
                off: 10.0,
                step,
                below,
            };
            let mut d = Sheet::default();
            let style = Style {
                over: 1.25,
                ..PLAIN
            };
            house.draw(&mut d, style, Numbers { size, gap, under });
            add(format!("st{step}_th{size}_gap{gap}_{below}_{under}"), d);
        }
    }
    // Shared extension lines over 25 mm long that end on the outermost line.
    for (pen, over) in [(0.18, 0.0), (0.13, 0.0), (0.25, 0.3)] {
        for off in [12.0, 14.0, 20.0, 28.0] {
            let house = House {
                stacks: &[
                    &[130.0, 162.0, 210.0, 270.0],
                    &[130.0, 210.0, 270.0],
                    &[130.0, 270.0],
                ],
                sides: &[&[130.0, 154.0, 190.0, 210.0], &[130.0, 210.0]],
                off,
                step: 7.0,
                below: false,
            };
            let mut d = Sheet::default();
            let style = Style {
                over,
                ..pens(0.18, pen)
            };
            house.draw(&mut d, style, OVER);
            add(format!("O_ew{pen}_over{over}_d{off}"), d);
        }
    }
    // The same over the ribs of a roof.
    let mut d = Sheet::default();
    for i in 1..46 {
        let x = 130.0 + 3.0 * f64::from(i);
        d.line([x, 130.0], [x, 210.0], 0.09);
    }
    let house = House {
        stacks: &[
            &[130.0, 154.0, 178.0, 198.0, 210.0, 270.0],
            &[130.0, 178.0, 210.0, 270.0],
            &[130.0, 270.0],
        ],
        sides: &[&[130.0, 138.0, 146.0, 210.0], &[130.0, 210.0]],
        off: 28.0,
        step: 10.0,
        below: false,
    };
    house.draw(&mut d, Style { over: 0.0, ..PLAIN }, OVER);
    add("keep_tiles36".into(), d);
    // Two roof windows with their size in cm beside them.
    let mut d = Sheet::default();
    for x in [160.0, 210.0] {
        d.rect(x, 155.0, 7.8, 11.8, 0.25);
        d.texts.push(TextItem {
            text: "78/118".into(),
            at: [x - 0.5, 153.5],
            size: 1.8,
            angle_deg: 0.0,
            end: [x + 6.7, 153.5],
        });
    }
    let house = House {
        stacks: &[&[130.0, 160.0, 167.8, 210.0, 217.8, 270.0], &[130.0, 270.0]],
        sides: &[&[130.0, 155.0, 166.8, 210.0]],
        off: 10.0,
        step: 7.0,
        below: false,
    };
    house.draw(&mut d, slashes, OVER);
    add("H3_window_labels".into(), d);
    all
}

/// Houses with stacked chains, with and without axes through them, in every
/// mix of pens, distances and ways to write the numbers, as the verifier's
/// `fuzz3.py` and `fuzz4.py` draw them: the same ones each time.
pub(crate) fn random_sheets(count: u64) -> Vec<(String, Sheet)> {
    (0..count)
        .map(|i| (format!("random {i}"), random(i)))
        .collect()
}

fn random(seed: u64) -> Sheet {
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5DEE_CE66;
    let mut next = move |n: usize| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % n
    };
    macro_rules! one_of {
        ($($v:expr),+ $(,)?) => {{
            let all = [$($v),+];
            all[next(all.len())]
        }};
    }
    let mut d = Sheet::default();
    let style = Style {
        dim: one_of!(0.13, 0.18),
        ext: one_of!(0.13, 0.18, 0.25),
        tick: one_of!(true, false),
        over: one_of!(0.0, 1.0, 1.5, 2.0),
        gap: one_of!(0.5, 1.0, 1.5, 2.0),
        lines: true,
    };
    let n = Numbers {
        size: one_of!(1.8, 2.5, 3.5),
        gap: one_of!(0.4, 0.8, 1.0, 1.5, 2.0),
        under: one_of!(false, false, true),
    };
    let mut inner: Vec<f64> = (0..1 + next(4))
        .map(|_| LEFT + 4.0 * (3 + next(28)) as f64)
        .collect();
    inner.sort_by(f64::total_cmp);
    // A dimension under 12 mm has no room for its number over it.
    inner.dedup_by(|a, b| *a - *b < 12.0);
    let columns: Vec<f64> = [LEFT].into_iter().chain(inner).chain([RIGHT]).collect();
    let second: Vec<f64> = (columns.iter().enumerate())
        .filter(|(i, _)| i % 2 == 0 || i + 1 == columns.len())
        .map(|(_, x)| *x)
        .collect();
    let rows = [TOP, TOP + 4.0 * (3 + next(6)) as f64, LOW - 20.0, LOW];
    if one_of!(true, true, false) {
        let pen = one_of!(0.13, 0.18);
        let pattern = one_of!(
            [12.0, 1.5, 1.5],
            [12.0, 1.5, 0.3],
            [8.0, 2.0, 1.0],
            [19.0, 3.2, 3.2],
            [4.0, 1.5, 0.0],
            [6.0, 2.0, 0.0],
            [25.0, 3.0, 3.0],
        );
        let start = 50.0 + next(100) as f64 / 10.0;
        for x in &columns {
            d.dashes([*x, start], [*x, LOW + 12.0], pen, pattern);
        }
        for y in rows {
            d.dashes([start, y], [RIGHT + 12.0, y], pen, pattern);
        }
    }
    let all = [&columns[..], &second[..], &[LEFT, RIGHT]];
    let mut stacks: Vec<&[f64]> = all[next(2)..].to_vec();
    stacks.dedup();
    let house = House {
        stacks: &stacks,
        sides: &[&rows, &[TOP, LOW]],
        off: one_of!(8.0, 10.0, 12.0, 15.0, 20.0, 22.0, 25.0, 28.0),
        step: one_of!(5.0, 6.0, 7.0, 8.0, 10.0),
        below: false,
    };
    house.draw(&mut d, style, n);
    d
}
