//! The rules of tables: schedules, lists and title blocks. A number in a cell
//! can be as long as the cell by chance, and the rule under it is no
//! dimension line for that.

use std::collections::{HashMap, HashSet};

use super::{GridIndex, TOUCH_MM};
use crate::Segment;
use crate::numbers::Label;

/// The highest row of a table, sheet mm; rooms are higher.
const ROW_MM: f64 = 12.0;
/// How far the sides of a cell are looked for, one reach after the other,
/// sheet mm.
const SIDE_MM: [f64; 3] = [12.0, 40.0, 130.0];
/// Lines at a smaller angle (its sine) are parallel.
const PARALLEL: f64 = 0.035;
/// A line whose own marks make it a chain is a rule only in a table with so
/// many texts.
const MANY_TEXTS: usize = 6;

/// The cells that texts stand in, put together to tables by their rules.
pub(super) struct Tables {
    /// The table of each text, by one of its rules.
    of_text: Vec<Option<usize>>,
    of_rule: HashMap<usize, usize>,
    /// How many texts each table has.
    texts: HashMap<usize, usize>,
}

impl Tables {
    pub(super) fn new(
        labels: &[(Label, &str)],
        lines: &[Segment],
        index: Option<&GridIndex>,
    ) -> Self {
        let cells: Vec<Option<[usize; 2]>> =
            labels.iter().map(|(l, _)| cell(l, lines, index)).collect();
        let mut above: HashMap<usize, usize> = HashMap::new();
        for [a, b] in cells.iter().flatten() {
            let (a, b) = (first(&mut above, *a), first(&mut above, *b));
            above.insert(a.max(b), a.min(b));
        }
        let mut of_rule = HashMap::new();
        for &rule in cells.iter().flatten().flatten() {
            of_rule.insert(rule, first(&mut above, rule));
        }
        let of_text: Vec<Option<usize>> =
            (cells.iter()).map(|c| Some(of_rule[&(*c)?[0]])).collect();
        let mut texts = HashMap::new();
        for table in of_text.iter().flatten() {
            *texts.entry(*table).or_default() += 1;
        }
        Tables {
            of_text,
            of_rule,
            texts,
        }
    }

    /// The table of text `i`, when it stands in a cell.
    pub(super) fn of_text(&self, i: usize) -> Option<usize> {
        self.of_text[i]
    }

    pub(super) fn of_rule(&self, line: usize) -> Option<usize> {
        self.of_rule.get(&line).copied()
    }

    /// Stacked dimension lines and their extension lines close cells too, but
    /// their numbers fit them. Which of these are tables, when of each only
    /// so many texts of `fitting` are as long as their cells.
    pub(super) fn are_tables(&self, fitting: &HashMap<usize, usize>) -> HashSet<usize> {
        let fits = |t: &usize| fitting.get(t).copied().unwrap_or(0);
        let all = self.texts.iter().filter(|(t, n)| fits(t) * 2 < **n);
        all.map(|(t, _)| *t).collect()
    }

    /// Whether `table` has so many texts that even a line with marks of its
    /// own is a rule in it.
    pub(super) fn is_large(&self, table: usize) -> bool {
        self.texts.get(&table).is_some_and(|n| *n >= MANY_TEXTS)
    }
}

/// The first line put together with `line`.
fn first(above: &mut HashMap<usize, usize>, line: usize) -> usize {
    let mut at = line;
    while let Some(&next) = above.get(&at).filter(|n| **n != at) {
        at = next;
    }
    if at != line {
        above.insert(line, at);
    }
    at
}

/// The rules above and below the text `l`, when two lines across close a cell
/// around it with them.
fn cell(l: &Label, lines: &[Segment], index: Option<&GridIndex>) -> Option<[usize; 2]> {
    let (s, c) = l.angle_deg.to_radians().sin_cos();
    let near = |[dx, dy]: [f64; 2], k: f64| -> Vec<usize> {
        let arm = Segment {
            a: [l.mid[0] - k * dx, l.mid[1] - k * dy],
            b: [l.mid[0] + k * dx, l.mid[1] + k * dy],
            width: 0.0,
            dashed: false,
        };
        index.map_or_else(|| (0..lines.len()).collect(), |i| i.near(&arm))
    };
    // Along the text and across it, from its middle.
    let place = |p: [f64; 2]| {
        let (x, y) = (p[0] - l.mid[0], p[1] - l.mid[1]);
        [x * c + y * s, y * c - x * s]
    };
    let mut rules: [Option<(f64, usize)>; 2] = [None; 2];
    for k in near([-s, c], ROW_MM) {
        let (a, b) = (place(lines[k].a), place(lines[k].b));
        let run = b[0] - a[0];
        if a[0] * b[0] > 0.0 || (b[1] - a[1]).abs() > PARALLEL * run.abs() || run == 0.0 {
            continue;
        }
        let off = a[1] - a[0] * (b[1] - a[1]) / run;
        let side = &mut rules[usize::from(off > 0.0)];
        if side.is_none_or(|r| off.abs() < r.0) {
            *side = Some((off.abs(), k));
        }
    }
    let [Some((up, top)), Some((down, bottom))] = rules else {
        return None;
    };
    if up + down > ROW_MM {
        return None;
    }
    let closed = |reach: f64| {
        let mut sides = [false; 2];
        for k in near([c, s], reach) {
            let (a, b) = (place(lines[k].a), place(lines[k].b));
            let (low, high) = (a[1].min(b[1]), a[1].max(b[1]));
            let square = (b[0] - a[0]).abs() <= PARALLEL * (high - low);
            if square && low <= TOUCH_MM - up && high >= down - TOUCH_MM {
                sides[usize::from(a[0] > 0.0)] |= a[0].abs() <= reach;
            }
        }
        sides == [true; 2]
    };
    SIDE_MM.into_iter().any(closed).then_some([top, bottom])
}
