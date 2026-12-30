//! Which two lines of a drawing are joined next (`docs/spec/model.md`,
//! MODEL-026): the two nearest that are one line.

use super::{Common, Drawing, Frame, one_line};
use crate::predicates::POINT_EPS;
use crate::work;

/// Two lines that are one, `gap` apart, and the first of their walls.
#[derive(Debug, Clone, Copy)]
struct Two {
    gap: f64,
    wall: usize,
    lines: (usize, usize),
}

impl Two {
    /// Whether these are nearer than two others `gap` apart, by `by` or more.
    fn nearer(&self, gap: f64, by: f64) -> bool {
        gap >= self.gap + by
    }

    /// Whether two others come before these: nearer, or as near with a wall
    /// before theirs.
    fn after(&self, gap: f64, wall: usize) -> bool {
        !self.nearer(gap, POINT_EPS) && !(self.nearer(gap, -POINT_EPS) && wall >= self.wall)
    }
}

/// What came of asking one line with those after it.
#[derive(Debug, Default)]
struct Row {
    /// Each two that came before what was found till then, in turn.
    taken: Vec<Two>,
    /// The lines before this one were asked.
    asked: usize,
    /// Whether no line from there on is near enough.
    ended: bool,
}

impl Row {
    /// Forgets what was asked of the lines from `changed` on.
    fn forget(&mut self, changed: usize) {
        if self.asked >= changed {
            self.asked = changed;
            self.ended = false;
            let kept = self.taken.partition_point(|t| t.lines.1 < changed);
            self.taken.truncate(kept);
        }
    }
}

/// The search for the two nearest lines, over and over while they are joined.
/// Many equal walls lie on or next to one line, and each two joined are two of
/// hundreds: so it is kept what was asked of the lines before those.
#[derive(Debug, Default)]
pub(super) struct Nearest {
    rows: Vec<Row>,
}

impl Nearest {
    /// The two nearest of the `lines` (by where they run, ascending) that are
    /// one line; of pairs as near as each other the one with the first wall.
    /// Since the last time the lines before `changed` are the same.
    pub fn next(
        &mut self,
        drawing: &Drawing,
        frame: &Frame,
        lines: &[Common],
        changed: usize,
    ) -> Option<(usize, usize)> {
        work::tick(2 * lines.len());
        self.rows.truncate(changed);
        self.rows.iter_mut().for_each(|row| row.forget(changed));
        self.rows.resize_with(lines.len(), Row::default);
        let first = first_there(lines);
        let mut best: Option<Two> = None;
        for (x, (a, row)) in lines.iter().zip(&mut self.rows).enumerate() {
            // Once two that lie on each other are found only others that do and
            // have a wall before theirs come first.
            if best.is_some_and(|b| b.gap <= POINT_EPS && first[x] >= b.wall) {
                continue;
            }
            // Where the line and the next one come first now as they did then, all
            // after them goes as it went.
            let begun = (row.taken.first()).is_some_and(|two| {
                two.lines.1 == x + 1 && best.is_none_or(|b| b.after(two.gap, two.wall))
            });
            if begun {
                best = row.taken.last().copied();
            } else {
                *row = Row {
                    asked: x + 1,
                    ..Row::default()
                };
            }
            while !row.ended && row.asked < lines.len() {
                work::tick(1);
                let y = row.asked;
                let b = &lines[y];
                let gap = b.at - a.at;
                if gap >= frame.one_line() || best.is_some_and(|b| b.nearer(gap, POINT_EPS)) {
                    row.ended = true;
                    break;
                }
                let wall = a.first.min(b.first);
                let before = best.is_none_or(|b| b.after(gap, wall));
                if before && one_line(drawing, frame, a, b, gap) {
                    let two = Two {
                        gap,
                        wall,
                        lines: (x, y),
                    };
                    row.taken.push(two);
                    best = Some(two);
                }
                row.asked += 1;
            }
        }
        best.map(|two| two.lines)
    }
}

/// The first wall of each of the `lines` and of those after it that lie on it,
/// each to the one before.
fn first_there(lines: &[Common]) -> Vec<usize> {
    let mut first: Vec<usize> = lines.iter().map(|l| l.first).collect();
    for x in (1..lines.len()).rev() {
        if lines[x].at - lines[x - 1].at < 2.0 * POINT_EPS {
            first[x - 1] = first[x - 1].min(first[x]);
        }
    }
    first
}
