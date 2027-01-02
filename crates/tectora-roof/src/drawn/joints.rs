//! Joints in straight walls (`docs/spec/model.md`, MODEL-026): a corner as near
//! the line through its two neighbours as storing to the millimetre leaves one
//! that was drawn on it goes back onto it, whether or not a frame says how the
//! walls are meant.

use super::{Drawing, Line, REFITS};
use crate::predicates::{CM_SHIFT, EXACT_EPS, JOINT_REACH, V2, parallel};
use crate::work;

/// A corner in a straight wall.
#[derive(Debug)]
struct Joint {
    /// The points drawn there: its own, those of walls without length, and
    /// those of other corners at one place with it.
    points: Vec<usize>,
    /// The corners at the ends of the straight wall.
    ends: [usize; 2],
    /// The corners before and after it: a joint or an end each.
    beside: [usize; 2],
}

impl Joint {
    /// Whether the walls on its two sides run one way to the kernel with the
    /// points where `at` has them. No distance says so: a nanometre across a
    /// short wall is a turn.
    fn straight(&self, at: &[V2]) -> bool {
        let [a, b] = self.beside.map(|i| at[i]);
        let here = at[self.points[0]];
        match ((here - a).unit(), (b - here).unit()) {
            (Some(u), Some(v)) => parallel(u, v),
            _ => true,
        }
    }
}

/// Puts the joints of the `drawing` onto the lines between the ends of their
/// straight walls, where these have gone: `at` is where each point is on its
/// `lines`. Whether a joint is in line there that is not as drawn.
pub(super) fn put_in_line(drawing: &Drawing, lines: &[Option<Line>], at: &mut [V2]) -> bool {
    let joints = joints(drawing, lines);
    // The end of one straight wall may be a joint in that of another building.
    for _ in 0..REFITS {
        work::tick(joints.len());
        let mut gone = false;
        for joint in &joints {
            let [a, b] = joint.ends.map(|i| at[i]);
            let from = at[joint.points[0]];
            let Some(n) = (b - a).unit().map(V2::left) else {
                continue;
            };
            let to = from + n * (a - from).dot(n);
            let far = (to - drawing.points[joint.points[0]]).len() > CM_SHIFT;
            let there = (to - from).len() <= EXACT_EPS && joint.straight(at);
            if far || there || to == from {
                continue;
            }
            joint.points.iter().for_each(|&i| at[i] = to);
            gone = true;
        }
        if !gone {
            break;
        }
    }
    (joints.iter()).any(|j| !j.straight(&drawing.points) && j.straight(at))
}

/// The joints of all outlines. Where straight walls of several cross at one,
/// it is that of the longest; where another building has a corner of walls
/// there that share their `lines` with others, it stays with that.
fn joints(drawing: &Drawing, lines: &[Option<Line>]) -> Vec<Joint> {
    let n = drawing.points.len();
    work::tick(n);
    let sided: Vec<usize> = (0..n).filter(|&w| drawing.sides[w].is_some()).collect();
    let mut found: Vec<Joint> = (sided.chunk_by(|&v, &w| drawing.ring[v] == drawing.ring[w]))
        .flat_map(|walls| of_outline(drawing, walls))
        .collect();
    if found.is_empty() {
        return found;
    }
    let long = |j: &Joint| (drawing.points[j.ends[1]] - drawing.points[j.ends[0]]).len();
    found.sort_by(|a, b| long(b).total_cmp(&long(a)));
    let mut joint = vec![false; n];
    (found.iter().flat_map(|j| &j.points)).for_each(|&i| joint[i] = true);
    // The points at the place of each, and whether one there stays on its lines
    // or has gone with a joint.
    let order = drawing.by_place();
    let mut place = vec![0; n];
    let mut places: Vec<(&[usize], bool)> = Vec::new();
    for shared in order.chunk_by(|&i, &j| drawing.points[i] == drawing.points[j]) {
        shared.iter().for_each(|&i| place[i] = places.len());
        places.push((shared, false));
    }
    for &w in sided.iter().filter(|&&w| lines[w].is_some_and(|l| l.firm)) {
        for i in [w, drawing.next[w]] {
            places[place[i]].1 |= !joint[i];
        }
    }
    found.retain_mut(|j| {
        let mut here: Vec<usize> = j.points.iter().map(|&i| place[i]).collect();
        here.dedup();
        if here.iter().any(|&p| places[p].1) {
            return false;
        }
        for p in here {
            places[p].1 = true;
            let others = places[p].0.iter().filter(|i| !j.points.contains(i));
            let others: Vec<usize> = others.copied().collect();
            j.points.extend(others);
        }
        true
    });
    found
}

/// The joints of the outline whose `walls` have a length. Of corners that
/// follow each other, each in line with its two neighbours, all are joints that
/// are in line with the corners at the two ends of them; else the farthest off
/// that line is a corner, and the same is asked on either side of it.
fn of_outline(drawing: &Drawing, walls: &[usize]) -> Vec<Joint> {
    let n = walls.len();
    work::tick(n);
    let at = |k: usize| drawing.points[walls[k % n]];
    // Whether the wall from corner `k` on runs its way along `a b`.
    let along = |k: usize, a: V2, b: V2| {
        let (wall, whole) = (at(k + 1) - at(k), b - a);
        let len = wall.len();
        len.min(whole.len()) > JOINT_REACH && 2.0 * wall.dot(whole) >= len * whole.len()
    };
    let in_line = |k: usize, a: V2, b: V2| {
        let whole = b - a;
        whole.cross(at(k) - a).abs() <= JOINT_REACH * whole.len()
    };
    let near = |k: usize| {
        let (a, b) = (at(k + n - 1), at(k + 1));
        in_line(k, a, b) && along(k + n - 1, a, b) && along(k, a, b)
    };
    let corner: Vec<usize> = (0..n).filter(|&k| !near(k)).collect();
    // Round the outline from one corner back to it. With none, or one alone,
    // nothing says where a straight wall ends.
    let Some(&first) = corner.first().filter(|_| corner.len() > 1) else {
        return Vec::new();
    };
    let ends = corner.iter().copied().chain([first + n]);
    let mut left: Vec<(usize, usize)> = corner.iter().copied().zip(ends.skip(1)).collect();
    let mut out = Vec::new();
    while let Some((first, last)) = left.pop() {
        work::tick(last - first);
        let (a, b) = (at(first), at(last));
        let between = || first + 1..last;
        let off = |k: usize| (b - a).cross(at(k) - a).abs();
        let Some(farthest) = between().max_by(|&j, &k| off(j).total_cmp(&off(k))) else {
            continue;
        };
        if !in_line(farthest, a, b) || !(first..last).all(|k| along(k, a, b)) {
            left.extend([(first, farthest), (farthest, last)]);
            continue;
        }
        out.extend(between().map(|k| {
            // The points on from the wall before are of walls without length.
            let mut points = vec![walls[k % n]];
            let mut i = drawing.next[walls[(k - 1) % n]];
            while i != walls[k % n] {
                points.push(i);
                i = drawing.next[i];
            }
            Joint {
                points,
                ends: [walls[first % n], walls[last % n]],
                beside: [walls[(k - 1) % n], walls[(k + 1) % n]],
            }
        }));
    }
    // Without them three corners are left, or it is no outline.
    if n - out.len() < 3 {
        out.clear();
    }
    out
}
