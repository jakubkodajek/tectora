//! What the sweep records between two heights: the strips swept, the
//! level tops, and the tests of how the front grows.

use crate::predicates::{
    HEIGHT_EPS, PARALLEL_EPS, POINT_EPS, RATE_EPS, V2, meet, same_direction, same_height,
    same_point,
};

use super::{Crease, Edge, Front, InLine, Level, Node, State, Strip};

impl State {
    /// Keeps what the front swept between `z0` and `z1`.
    pub(super) fn record(&mut self, p0: &[Vec<Node>], p1: &[Vec<Node>], z0: f64, z1: f64) {
        if z1 - z0 <= HEIGHT_EPS {
            return;
        }
        let mut grown = Vec::new();
        for (l0, l1) in p0.iter().zip(p1) {
            let n = l0.len();
            for i in 0..n {
                let j = (i + 1) % n;
                let e = self.edge(l0[i].e);
                let seg = e.profile.segment_after(z0);
                let forward = (l0[j].p - l0[i].p + l1[j].p - l1[i].p).dot(e.axis) >= 0.0;
                let (a, b) = if forward { (i, j) } else { (j, i) };
                let flat = same_point(l0[i].p, l0[j].p) && same_point(l1[i].p, l1[j].p);
                if !same_point(l1[i].p, l1[j].p) {
                    grown.push(l0[i].e);
                }
                if !flat {
                    self.out.strips.push(Strip {
                        edge: l0[i].e,
                        seg,
                        z0,
                        z1,
                        a0: l0[a].p,
                        b0: l0[b].p,
                        a1: l1[a].p,
                        b1: l1[b].p,
                    });
                }
                // The corner i, between the sides i - 1 and i.
                let h = (i + n - 1) % n;
                let (first, second) = (l0[h].e, l0[i].e);
                let flat_side = |a: usize, b: usize| {
                    same_point(l0[a].p, l0[b].p) && same_point(l1[a].p, l1[b].p)
                };
                let joint = (self.edge(first).is_step() && flat_side(h, i))
                    || (self.edge(second).is_step() && flat_side(i, j));
                self.out.creases.push(Crease {
                    first,
                    second,
                    z0,
                    z1,
                    p0: l0[i].p,
                    p1: l1[i].p,
                    convex: self.edge(first).u.cross(self.edge(second).u) > 0.0,
                    joint,
                });
            }
        }
        for e in grown {
            self.out.edges[e].point = false;
        }
    }

    /// The sides of the front whose edge has a knot at `z`.
    pub(super) fn levels(&mut self, front: &Front, z: f64) {
        let Ok(located) = self.located(front, z) else {
            return;
        };
        for l in &located {
            let n = l.len();
            for i in 0..n {
                let Some((below, above)) = self.edge(l[i].e).profile.knot_at(z) else {
                    continue;
                };
                let (p, q) = (l[i].p, l[(i + 1) % n].p);
                if !same_point(p, q) {
                    self.out.levels.push(Level {
                        edge: l[i].e,
                        z,
                        below,
                        above,
                        p,
                        q,
                    });
                }
            }
        }
    }

    /// The direction side `i` of `l` runs in.
    pub(super) fn run(&self, l: &[Node], i: usize) -> V2 {
        let e = self.edge(l[i].e);
        if e.is_step() {
            let d = l[(i + 1) % l.len()].p - l[i].p;
            if d.dot(e.u) < 0.0 {
                return -e.u;
            }
        }
        e.u
    }

    /// Whether the step at side `i` still stands between two edges in line.
    pub(super) fn step_holds(&self, l: &[Node], i: usize) -> bool {
        let n = l.len();
        if n < 3 || !self.edge(l[i].e).is_step() {
            return false;
        }
        let (a, b) = (l[(i + n - 1) % n].e, l[(i + 1) % n].e);
        a != b
            && !self.edge(a).is_step()
            && !self.edge(b).is_step()
            && same_direction(self.edge(a).u, self.edge(b).u)
    }

    /// Whether the side `i`, the point a wall without length starts from,
    /// stays in the front (MODEL-021): it does while it is about to grow
    /// between the neighbours it has, as it would with any length however
    /// small. Where nothing moves yet, what happens at the next knot of the
    /// three profiles decides; a side that never moves stays where walls
    /// only take their places (the eave outline) and goes where they close
    /// a roof.
    pub(super) fn point_holds(&self, l: &[Node], i: usize, z: f64) -> bool {
        let n = l.len();
        if n < 3 || !self.edge(l[i].e).point {
            return false;
        }
        self.grows(l[(i + n - 1) % n].e, l[i].e, l[(i + 1) % n].e, z)
            .unwrap_or(self.in_line == InLine::Step)
    }

    /// Whether a side of edge `e` between the edges `a` and `b` is about
    /// to grow, by the directions of the three; `None` where nothing moves
    /// up to the last knot of their profiles.
    fn grows(&self, a: usize, e: usize, b: usize, z: f64) -> Option<bool> {
        let (a, e, b) = (self.edge(a), self.edge(e), self.edge(b));
        // How fast the corner with `o` moves along the side; none where
        // `o` is folded back onto it. A neighbour in line is parted from
        // it by a step that stands still.
        let along = |o: &Edge, z: f64| -> Option<f64> {
            if same_direction(o.u, e.u) {
                return Some(0.0);
            }
            meet(o.n, o.profile.slope_after(z), e.n, e.profile.slope_after(z)).map(|v| v.dot(e.u))
        };
        // Where the walls only take their places the side moves at one
        // rate to the end: it stays a point if by then it has not come to
        // a length, whatever the crossings of lines all but parallel add.
        // In the roof it goes on for as long as the roof rises, and its rate is
        // known only as well as the directions are: slower than that no
        // side comes to a length in a hundred metres of height.
        let still = match (self.in_line, self.end) {
            (InLine::Step, Some(end)) if end > z => (POINT_EPS / (end - z)).max(RATE_EPS),
            _ => PARALLEL_EPS,
        };
        let mut z = z;
        for _ in 0..64 {
            let (Some(va), Some(vb)) = (along(a, z), along(b, z)) else {
                return Some(false);
            };
            let rate = vb - va;
            if rate.abs() > still {
                return Some(rate > 0.0);
            }
            let next = [a, b, e]
                .iter()
                .filter_map(|o| o.profile.next_knot(z))
                .min_by(f64::total_cmp);
            match next {
                Some(k) if k > z => z = k,
                _ => break,
            }
        }
        None
    }

    /// Whether the side `i` without length is one [`State::keeps`] kept at
    /// this height (it grows between the neighbours it has).
    pub(super) fn woken(&self, l: &[Node], i: usize, z: f64) -> bool {
        let n = l.len();
        n >= 3
            && self
                .woke
                .iter()
                .any(|&(e, p, at)| same_height(at, z) && e == l[i].e && same_point(p, l[i].p))
    }

    /// Whether the side `i` has come down to a point just as the walls
    /// have taken their places (the eave outline, MODEL-002): it is then
    /// the point its wall's plane starts from (MODEL-021).
    pub(super) fn ends_as_point(&self, l: &[Node], i: usize, z: f64) -> bool {
        self.in_line == InLine::Step
            && l.len() >= 3
            && !self.edge(l[i].e).is_step()
            && self.end.is_some_and(|end| same_height(z, end))
    }
}
