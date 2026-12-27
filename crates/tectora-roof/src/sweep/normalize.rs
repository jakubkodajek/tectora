//! The clean-up of the front at an event (MODEL-009): sides of no length
//! go, folded sides close into a top line, touching corners split a loop.

use crate::predicates::{
    DRAWN_EPS, POINT_EPS, V2, height_above, lower, on_segment, opposite, same_direction,
    same_height, same_point, same_slope, signed_area,
};
use crate::predicates::{POINT_EPS_SQ, POINT_EPS_X4};
use crate::profile::Profile;

use super::{Cut, Edge, InLine, Node, State, SweepError, Top};

impl State {
    /// Sides without length go, sides folded back close into a top line;
    /// repeated until nothing changes.
    fn reduce(&mut self, l: &mut Vec<Node>, z: f64) {
        loop {
            let mut changed = false;
            // Until nothing changes, so that a side is judged by the
            // neighbours it has once every side without length is gone.
            let mut again = true;
            while again {
                again = false;
                crate::work::tick(l.len());
                let mut i = 0;
                while i < l.len() && l.len() > 1 {
                    let j = (i + 1) % l.len();
                    if same_point(l[i].p, l[j].p)
                        && !self.step_holds(l, i)
                        && !self.point_holds(l, i, z)
                        && !self.woken(l, i, z)
                        && !self.ends_as_point(l, i, z)
                    {
                        // The side i is gone; the next side starts here.
                        l.remove(i);
                        changed = true;
                        again = true;
                        continue;
                    }
                    if l[i].e == l[j].e {
                        l.remove(j);
                        changed = true;
                        again = true;
                        continue;
                    }
                    i += 1;
                }
            }
            // A plane with a side of its own can pass over a step; one
            // whose side has just gone cannot, so this comes after the
            // sides without length are out.
            let mut passed = false;
            crate::work::tick(2 * l.len());
            let mut i = 0;
            while i < l.len() {
                let j = (i + 1) % l.len();
                if l.len() > 2 && self.edge(l[i].e).is_step() && !self.step_holds(l, i) {
                    // A step that no longer stands between its two walls
                    // and has a plane arriving in its own line: the plane
                    // passes over its top and goes on (MODEL-008).
                    let n = l.len();
                    let h = (i + n - 1) % n;
                    let r = self.run(l, i);
                    let over = |s: &Self, k: usize| {
                        let e = s.edge(l[k].e);
                        !e.is_step() && e.profile.slope_after(z) > 0.0 && same_direction(e.u, r)
                    };
                    let by = if over(self, h) {
                        Some(h)
                    } else if over(self, j) {
                        Some(j)
                    } else {
                        None
                    };
                    if let Some(k) = by {
                        self.out.cuts.push(Cut {
                            loser: l[i].e,
                            winner: l[k].e,
                            z,
                            p: l[i].p,
                            q: l[j].p,
                            under: false,
                        });
                        if k == h {
                            l.remove(i);
                        } else {
                            l[i].e = l[j].e;
                            l.remove(j);
                        }
                        passed = true;
                        break;
                    }
                }
                i += 1;
            }
            if passed {
                continue;
            }
            let mut i = 0;
            while l.len() >= 2 && i < l.len() {
                let n = l.len();
                let j = (i + 1) % n;
                let k = (j + 1) % n;
                let (la, lb) = ((l[j].p - l[i].p).len(), (l[k].p - l[j].p).len());
                let over = la.min(lb);
                // Two sides close in one line when they point opposite
                // ways and the shorter one's far end is off the other's
                // line by no more than a point (MODEL-010).
                let (ra, rb) = (self.run(l, i), self.run(l, j));
                let closes = opposite(ra, rb)
                    || (ra.dot(rb) < 0.0 && ra.cross(rb).abs() * over <= POINT_EPS);
                if la <= POINT_EPS || lb <= POINT_EPS || !closes {
                    i += 1;
                    continue;
                }
                self.out.tops.push(Top {
                    a: l[i].e,
                    b: l[j].e,
                    z,
                    p: l[j].p,
                    q: l[j].p - self.run(l, i) * over,
                });
                if (la - lb).abs() <= POINT_EPS {
                    // Both sides are used up.
                    if j > i {
                        l.remove(j);
                        l.remove(i);
                    } else {
                        l.remove(i);
                        l.remove(j);
                    }
                } else if la > lb {
                    l.remove(j);
                } else {
                    l[j].p = l[i].p;
                    l.remove(i);
                }
                changed = true;
                break;
            }
            if !changed || l.is_empty() {
                break;
            }
        }
    }

    /// Where `joined` has made one front of the roof's and a courtyard's
    /// ([`State::glued`]) it is not parted into those two again.
    pub(super) fn normalize(&mut self, l: Vec<Node>, z: f64) -> Result<Vec<Vec<Node>>, SweepError> {
        let mut work = vec![l];
        let mut done = Vec::new();
        let mut rounds = 0usize;
        while let Some(mut l) = work.pop() {
            rounds += 1;
            crate::work::tick(l.len());
            if rounds > 100_000 {
                return Err(SweepError::Budget);
            }
            self.reduce(&mut l, z);
            if l.len() < 3 {
                continue;
            }
            // The corner i lies on the side k: two loops. Not where
            // `joined` has just made one front of two: that one is
            // parted at another corner, or goes on as one.
            let parted = pinches(&l).into_iter().find_map(|(i, k)| {
                let n = l.len();
                let fresh = self.fresh.iter().any(|&(s, y, at)| {
                    same_height(at, z) && l[k].e == y && (l[i].e == s || l[(i + n - 1) % n].e == s)
                });
                if fresh {
                    return None;
                }
                let q = l[i].p;
                let mut a = Vec::new();
                let mut x = i;
                loop {
                    a.push(l[x]);
                    if x == k {
                        break;
                    }
                    x = (x + 1) % n;
                }
                let mut b = vec![Node { p: q, e: l[k].e }];
                let mut x = (k + 1) % n;
                while x != i {
                    b.push(l[x]);
                    x = (x + 1) % n;
                }
                let undone = self.glued_at(q, z) && round_each_other(&a, &b);
                (!undone).then_some((a, b))
            });
            if let Some((a, b)) = parted {
                work.push(a);
                work.push(b);
                continue;
            }
            if self.in_line == InLine::TakeOver && self.take_over(&mut l, z) {
                // A side changed hands: clean up again.
                work.push(l);
                continue;
            }
            self.insert_steps(&mut l);
            if signed_area(&l.iter().map(|n| n.p).collect::<Vec<_>>()).abs() <= POINT_EPS_SQ {
                continue;
            }
            done.push(l);
        }
        Ok(done)
    }

    /// Whether two fronts were made one at the point `p` at height `z`.
    pub(super) fn glued_at(&self, p: V2, z: f64) -> bool {
        (self.glued.iter()).any(|&(q, at)| same_height(at, z) && same_point(p, q))
    }

    /// Where planes have caught up with parallel ones and lie in one line
    /// with them, one plane goes on over their stretches and the others end
    /// (MODEL-008). All the sides in one line are settled together, so the
    /// outcome does not depend on where the outline starts (MODEL-009).
    /// Returns whether a side changed hands.
    fn take_over(&mut self, l: &mut [Node], z: f64) -> bool {
        let n = l.len();
        let front: Vec<Node> = l.to_vec();
        let mut seen = vec![false; n];
        for start in 0..n {
            crate::work::tick(1);
            if seen[start] || self.edge(l[start].e).is_step() {
                continue;
            }
            // The run of sides in one line that `start` belongs to, begun
            // at its first side.
            let u = self.edge(l[start].e).u;
            let run = self.line_run(&front, start, u);
            for &k in &run {
                seen[k] = true;
            }
            let mut runs = vec![run];
            while let Some(run) = runs.pop() {
                if run.len() < 2 || self.just_parted(&front, &run, z) {
                    continue;
                }
                let Some(w) = self.run_winner(l, &front, &run, z) else {
                    continue;
                };
                match self.hand_over(l, &front, &run, z, u, w) {
                    Some(beyond) => runs.extend(beyond),
                    None => return true,
                }
            }
        }
        false
    }

    /// Whether the planes of the sides `run`, not all of one pitch, have all
    /// started on their line at one height and are still in their first
    /// pitch: they part from the line, and are on one yet only because they
    /// have hardly moved. One that comes in from further out moved more. None has caught up with another (MODEL-008).
    fn just_parted(&self, front: &[Node], run: &[usize], z: f64) -> bool {
        crate::work::tick(run.len());
        let profile = |k: usize| &self.edge(front[k].e).profile;
        let Some(from) = profile(run[0]).first_knot() else {
            return false;
        };
        let (slope, moved) = (profile(run[0]).slope_after(z), profile(run[0]).offset(z));
        run.iter().all(|&k| {
            let p = profile(k);
            (p.first_knot()).is_some_and(|own| same_height(own, from))
                && p.offset(z) > 0.0
                && (p.offset(z) - moved).abs() <= POINT_EPS_X4
                && p.segment_after(z) == 1
        }) && (run.iter()).any(|&k| !same_slope(profile(k).slope_after(z), slope))
    }

    /// The run of sides in one line (direction `u`) that side `start` of
    /// the front belongs to, begun at its first side.
    fn line_run(&self, front: &[Node], start: usize, u: V2) -> Vec<usize> {
        let n = front.len();
        // A step without length between two sides does not part them.
        let passed = |s: &Self, k: usize| {
            s.edge(front[k].e).is_step() && same_point(front[k].p, front[(k + 1) % n].p)
        };
        let in_run = |s: &Self, k: usize| {
            !s.edge(front[k].e).is_step() && same_direction(s.edge(front[k].e).u, u)
        };
        let mut first = start;
        for _ in 0..n {
            let mut k = (first + n - 1) % n;
            if passed(self, k) && k != start {
                k = (k + n - 1) % n;
            }
            if k == start || !in_run(self, k) {
                break;
            }
            first = k;
        }
        crate::work::tick(n);
        let mut run = vec![first];
        let mut k = first;
        for _ in 0..n {
            let mut j = (k + 1) % n;
            if passed(self, j) && j != first {
                j = (j + 1) % n;
            }
            if j == first || !in_run(self, j) {
                break;
            }
            run.push(j);
            k = j;
        }
        run
    }

    /// The plane that goes on over the run `run` of the front `l` at
    /// height `z`, and the planes alike with it, if any goes on.
    fn run_winner(&self, l: &[Node], front: &[Node], run: &[usize], z: f64) -> Option<Winner> {
        // What follows compares the sides of the run with each other.
        crate::work::tick(run.len() * run.len());
        // The plane that goes on: one without priority before one with
        // it, then the flattest; what is left is decided by the rest
        // of the profiles, which is the same however the outline is
        // drawn.
        let key = |s: &Self, k: usize| {
            let e = s.edge(front[k].e);
            let rest: Vec<(f64, f64)> = e
                .profile
                .knots()
                .iter()
                // A knot at this height within `HEIGHT_EPS` is passed:
                // the event's height and a delayed knot come out of
                // the arithmetic a little apart (MODEL-012).
                .filter(|kn| height_above(kn.z, z))
                .map(|kn| (kn.z, kn.slope))
                .collect();
            (!e.yields, e.profile.slope_after(z), rest)
        };
        let order = |s: &Self, x: usize, y: usize| {
            let (a, b) = (key(s, x), key(s, y));
            a.0.cmp(&b.0)
                .then(a.1.total_cmp(&b.1))
                .then_with(|| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
        };
        let &best = run
            .iter()
            .filter(|&&k| self.edge(l[k].e).profile.slope_after(z) > 0.0)
            .max_by(|&&x, &&y| order(self, x, y))?;
        let plain = best;
        // A plane whose wall has priority does not pass over an
        // upright face that never becomes a plane: it ends on it, and
        // the face goes on along its line (MODEL-008).
        let faces: Vec<usize> = (run.iter().copied())
            .filter(|&k| {
                let e = self.edge(l[k].e);
                !e.is_step() && e.profile.slope_after(z) <= 0.0 && e.profile.next_knot(z).is_none()
            })
            .collect();
        let best = match faces.first() {
            Some(&face) if self.edge(l[best].e).ends => face,
            _ => best,
        };
        // A plane whose own wall lies in front that comes in up to the
        // line of walls that stand back on both sides of it, whose faces
        // are still upright, ends on that line: the higher building
        // lies behind it, and the face goes on across the gap between
        // the two walls (MODEL-017). With such a wall on one side
        // only, the plane has its own ground ahead and goes on beside
        // it. Of several the one whose plane starts lowest, whatever
        // the order of the walls (MODEL-009).
        let upright = |k: usize| {
            let e = self.edge(l[k].e);
            e.stands
                && e.profile.slope_before(z) <= 0.0
                && e.profile.slope_after(z) <= 0.0
                && e.profile.next_knot(z).is_some()
        };
        // Planes alike by every key lie in one line here and are one
        // plane in space from here on: they are judged together, not
        // by the last of them in the order of the front, which the
        // hand of the outline decides (MODEL-012). The plane has come
        // in only where each of them has, and the walls that stand
        // back lie on both sides of all of them.
        let tied: Vec<usize> = run
            .iter()
            .copied()
            .filter(|&k| {
                self.edge(l[k].e).profile.slope_after(z) > 0.0
                    && order(self, k, plain) == std::cmp::Ordering::Equal
            })
            .collect();
        let group: Vec<usize> = if best == plain {
            tied.clone()
        } else {
            vec![best]
        };
        let first = run.iter().position(|k| group.contains(k)).unwrap_or(0);
        let last = run.iter().rposition(|k| group.contains(k)).unwrap_or(first);
        let upright = |k: usize| upright(k) && self.in_front(l, &group, k, z);
        let between =
            run[..first].iter().any(|&k| upright(k)) && run[last + 1..].iter().any(|&k| upright(k));
        // Of walls that stand there the one whose plane starts lowest, then the
        // flattest.
        let up = |k: usize| {
            let p = &self.edge(l[k].e).profile;
            let at = p.next_knot(z).unwrap_or(f64::INFINITY);
            (at, p.slope_after(at))
        };
        let by_up = |&x: &usize, &y: &usize| {
            let (a, b) = (up(x), up(y));
            a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
        };
        let standing: Vec<usize> = run.iter().copied().filter(|&k| upright(k)).collect();
        let stands = standing.iter().copied().min_by(by_up);
        let arrived = group
            .iter()
            .all(|&k| self.edge(l[k].e).profile.slope_before(z) > 0.0);
        let mut under = Vec::new();
        let best = match (stands, self.over_lower(l, run, &group, z)) {
            (Some(s), _) if arrived && between => s,
            (_, Some(over)) => {
                under = group;
                over
            }
            _ => best,
        };
        // A side that ends goes to the one of the planes alike nearest
        // to it along the line, then to the one with the longer side,
        // not to the last in the order of the front (MODEL-012).
        let alike: Vec<usize> = match () {
            () if best == plain => tied,
            // Upright faces of one line are one face.
            () if faces.contains(&best) => faces,
            // So are walls that stand on it alike, and one wall with sides on
            // both hands of the planes that come in.
            () if stands == Some(best) => (standing.into_iter())
                .filter(|k| by_up(k, &best).is_eq())
                .collect(),
            () => (run.iter().copied())
                .filter(|&k| l[k].e == l[best].e)
                .collect(),
        };
        Some(Winner { best, alike, under })
    }

    /// Whether the walls of the sides `group`, whose planes come in along the
    /// line of side `k` at height `z`, stand in front of the wall of `k`: the
    /// building of `k` lies behind them, and their planes run in under its
    /// overhang. A plane over its own wall already is in front of a wall that
    /// stands on that line; one still out in the open whose wall lies further
    /// in goes on to it (MODEL-017).
    fn in_front(&self, l: &[Node], group: &[usize], k: usize, z: f64) -> bool {
        // How far in from here its wall still is.
        let left = |k: usize| {
            let e = self.edge(l[k].e);
            e.over - e.profile.offset(z)
        };
        let to = left(k);
        group.iter().all(|&g| {
            let own = left(g);
            own <= POINT_EPS || own < to - DRAWN_EPS
        })
    }

    /// The side whose plane goes on where the planes of the sides `group` of
    /// `run` come up to the line of overhangs on both sides of them that hang
    /// over them: planes of walls behind them that stand back, with a higher
    /// eave and not over their wall lines yet. The lower plane runs on under
    /// the overhang and ends on the wall behind it, so the plane of the
    /// overhang goes on across the gap between the two walls, however steep
    /// it is (MODEL-017). Of several the one whose eave is lowest, then the
    /// flattest (MODEL-009).
    fn over_lower(&self, l: &[Node], run: &[usize], group: &[usize], z: f64) -> Option<usize> {
        let eave = |k: usize| self.edge(l[k].e).profile.first_knot();
        let highest = group
            .iter()
            .filter_map(|&k| eave(k))
            .max_by(f64::total_cmp)?;
        let hangs = |k: usize| {
            let e = self.edge(l[k].e);
            e.stands
                && e.profile.slope_after(z) > 0.0
                && e.profile.offset(z) < e.over - POINT_EPS
                && eave(k).is_some_and(|at| lower(highest, at))
                && self.in_front(l, group, k, z)
        };
        let first = run.iter().position(|k| group.contains(k))?;
        let last = run.iter().rposition(|k| group.contains(k))?;
        let on = |sides: &[usize]| sides.iter().any(|&k| hangs(k));
        if !(on(&run[..first]) && on(&run[last + 1..])) {
            return None;
        }
        let key = |k: usize| {
            let at = eave(k).unwrap_or(f64::INFINITY);
            (at, -self.edge(l[k].e).profile.slope_after(z))
        };
        run.iter().copied().filter(|&k| hangs(k)).min_by(|&x, &y| {
            let (a, b) = (key(x), key(y));
            a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
        })
    }

    /// Hands the sides of the run `run` that end over to the winner `w`
    /// (direction `u`, height `z`). `None` where a side changed hands, else what
    /// of the run lies beyond a side that keeps its own, seen from the winner:
    /// each such part is settled by itself.
    fn hand_over(
        &mut self,
        l: &mut [Node],
        front: &[Node],
        run: &[usize],
        z: f64,
        u: V2,
        w: Winner,
    ) -> Option<Vec<Vec<usize>>> {
        let n = front.len();
        let Winner { best, alike, under } = w;
        let span = |k: usize| {
            let (a, b) = (u.dot(front[k].p), u.dot(front[(k + 1) % n].p));
            (a.min(b), a.max(b))
        };
        // The side of the winner nearest to `k` of those `free` says.
        let nearest_of = |k: usize, free: &dyn Fn(usize) -> bool| {
            let (a0, a1) = span(k);
            let gap = |t: usize| {
                let (b0, b1) = span(t);
                (b0 - a1).max(a0 - b1).max(0.0)
            };
            let len = |t: usize| span(t).1 - span(t).0;
            alike.iter().copied().filter(|&t| free(t)).min_by(|&x, &y| {
                let (gx, gy) = (gap(x), gap(y));
                if (gx - gy).abs() > POINT_EPS {
                    gx.total_cmp(&gy)
                } else {
                    len(y).total_cmp(&len(x))
                }
            })
        };
        let nearest = |k: usize| nearest_of(k, &|_| true).unwrap_or(best);
        let winner = l[best].e;
        let sw = self.edge(winner).profile.slope_after(z);
        // Whether the planes alike moved with an upright face before:
        // judged of all of them, not of one the order of the front
        // picks. One plane in space has caught up with a line if any
        // wall of it has (MODEL-008, MODEL-012).
        let before: Vec<f64> = alike
            .iter()
            .map(|&t| self.edge(l[t].e).slope_to(z))
            .collect();
        // A wall that was upright before moved with the plane only if
        // every wall of it did; one that was sloping, if a sloping wall
        // of it had its slope: it then parts from that plane (at its
        // pitch break, say) and keeps a step (MODEL-008).
        let with_it = |bx: f64| {
            if bx > 0.0 {
                before
                    .iter()
                    .any(|&bw| bw > 0.0 && crate::predicates::same_slope(bx, bw))
            } else {
                before
                    .iter()
                    .all(|&bw| crate::predicates::same_slope(bx, bw))
            }
        };
        // Only a plane that has caught up with the other, or been caught up
        // with, ends: walls that part from one line, and a face that is still
        // upright, keep a step (MODEL-008).
        let keeps = |k: usize| {
            let e = self.edge(l[k].e);
            let (sx, bx) = (e.profile.slope_after(z), e.slope_to(z));
            (sx <= 0.0 && e.profile.next_knot(z).is_some())
                || crate::predicates::same_slope(sx, sw)
                || with_it(bx)
                || self.held(l[k].e, l[nearest(k)].e, z)
        };
        let of_the_winner = |k: usize| l[k].e == winner || alike.iter().any(|&t| l[t].e == l[k].e);
        // The plane goes on from its own side: not beyond a side between the
        // two that keeps its own.
        let place = |k: usize| run.iter().position(|&r| r == k).unwrap_or(0);
        let parts = |t: usize| !of_the_winner(t) && span(t).1 - span(t).0 > POINT_EPS && keeps(t);
        let parted = |k: usize, from: usize| {
            let (a, b) = (place(k), place(from));
            run[a.min(b)..=a.max(b)].iter().any(|&t| t != k && parts(t))
        };
        crate::work::tick(run.len() * run.len());
        let over: Vec<(usize, usize)> = (run.iter())
            .filter(|&&k| !of_the_winner(k) && !keeps(k))
            .filter_map(|&k| Some((k, l[nearest_of(k, &|t| !parted(k, t))?].e)))
            .collect();
        if over.is_empty() {
            // With a wall that is still upright at an end of it: a plane that
            // has come in between two of them ends on them (MODEL-017).
            let upright = |k: usize| {
                let p = &self.edge(l[k].e).profile;
                p.slope_after(z) <= 0.0 && p.next_knot(z).is_some()
            };
            let ends: Vec<usize> = (0..run.len()).filter(|&i| parts(run[i])).collect();
            let firsts = std::iter::once(None).chain(ends.iter().map(|&i| Some(i)));
            let lasts = (ends.iter().map(|&i| Some(i))).chain(std::iter::once(None));
            let mut beyond = Vec::new();
            for (a, b) in firsts.zip(lasts) {
                let (from, to) = (a.map_or(0, |i| i + 1), b.unwrap_or(run.len()));
                if from == to || run[from..to].iter().any(|&k| of_the_winner(k)) {
                    continue;
                }
                let end = |i: Option<usize>| i.map(|i| run[i]).filter(|&k| upright(k));
                let within = run[from..to].iter().copied();
                beyond.push((end(a).into_iter()).chain(within).chain(end(b)).collect());
            }
            return Some(beyond);
        }
        for (k, winner) in over {
            let x = l[k].e;
            self.out.cuts.push(Cut {
                loser: x,
                winner,
                z,
                p: l[k].p,
                q: l[(k + 1) % n].p,
                under: under.contains(&k),
            });
            l[k].e = winner;
        }
        None
    }

    /// Whether the plane of edge `x` keeps its side although the plane of the
    /// lower eave `winner` has come up to its line: its own is not over its
    /// wall line yet, so the wall behind it is upright there (MODEL-008).
    fn held(&self, x: usize, winner: usize, z: f64) -> bool {
        let (e, w) = (self.edge(x), self.edge(winner));
        e.holds
            && e.profile.offset(z) < e.over - POINT_EPS
            && matches!((e.profile.first_knot(), w.profile.first_knot()),
                (Some(own), Some(low)) if lower(low, own))
    }

    /// Puts a step between neighbours in line (MODEL-008).
    fn insert_steps(&mut self, l: &mut Vec<Node>) {
        let n = l.len();
        let wanted: Vec<bool> = (0..n)
            .map(|i| {
                let j = (i + 1) % n;
                l[i].e != l[j].e && same_direction(self.run(l, i), self.run(l, j))
            })
            .collect();
        if !wanted.contains(&true) {
            return;
        }
        let mut out = Vec::with_capacity(n + 2);
        for i in 0..n {
            out.push(l[i]);
            if wanted[i] {
                let (a, b) = (l[i].e, l[(i + 1) % n].e);
                let u = self.edge(a).n;
                let normal = u.left();
                let q = l[(i + 1) % n].p;
                self.out.edges.push(Edge {
                    u,
                    axis: u,
                    n: normal,
                    c: normal.dot(q),
                    profile: Profile::vertical(),
                    yields: false,
                    ends: false,
                    step: Some((a, b)),
                    point: false,
                    stands: false,
                    over: 0.0,
                    came: 0.0,
                    holds: false,
                });
                out.push(Node {
                    p: q,
                    e: self.out.edges.len() - 1,
                });
            }
        }
        *l = out;
    }
}

/// Numbers the runs of corners that lie on one point.
pub(super) fn clusters(l: &[Node]) -> Vec<usize> {
    let n = l.len();
    let mut id = vec![0usize; n];
    for i in 1..n {
        id[i] = if same_point(l[i].p, l[i - 1].p) {
            id[i - 1]
        } else {
            id[i - 1] + 1
        };
    }
    if n > 1 && same_point(l[0].p, l[n - 1].p) {
        let last = id[n - 1];
        for v in id.iter_mut().filter(|v| **v == last) {
            *v = 0;
        }
    }
    id
}

/// One loop runs round a courtyard and the other round the roof, the region
/// between the two: they run opposite ways, neither has closed to a line (a
/// loop without area runs no way round), and the courtyard's is not the
/// larger (they are alike where the two fronts meet in a ridge all round).
/// Where the eave outline is made the region is the plan outside it: a recess
/// the overhangs close parts from it into a loop of its own, which touches the
/// outline there, and no region lies between the two (MODEL-002).
pub(super) fn round_each_other(a: &[Node], b: &[Node]) -> bool {
    let turned = |l: &[Node]| {
        let pts: Vec<V2> = l.iter().map(|n| n.p).collect();
        let around: f64 = (0..pts.len())
            .map(|i| (pts[(i + 1) % pts.len()] - pts[i]).len())
            .sum();
        (signed_area(&pts), POINT_EPS * around)
    };
    let ((a, eps_a), (b, eps_b)) = (turned(a), turned(b));
    a.abs() > eps_a && b.abs() > eps_b && a * b < 0.0 && a + b >= -(eps_a + eps_b)
}

/// A loop round a courtyard and the loop round it are one loop through
/// the point where a corner of the one lies on the other: the two fronts
/// have met there (MODEL-002). The two run opposite ways round; loops a
/// front has parted into run the same way and stay apart.
pub(super) fn joined(mut loops: Vec<Vec<Node>>) -> (Vec<Vec<Node>>, Vec<V2>) {
    let mut glued = Vec::new();
    if loops.len() < 2 {
        return (loops, glued);
    }
    'again: loop {
        for a in 0..loops.len() {
            for b in 0..loops.len() {
                crate::work::tick(loops[a].len() + loops[b].len());
                if a == b || !round_each_other(&loops[a], &loops[b]) {
                    continue;
                }
                let (la, lb) = (&loops[a], &loops[b]);
                let n = lb.len();
                for i in 0..la.len() {
                    crate::work::tick(n);
                    let q = la[i].p;
                    for k in 0..n {
                        let (s, t) = (lb[k].p, lb[(k + 1) % n].p);
                        // At the end of the side the next side has it.
                        if (same_point(q, t) && !same_point(q, s)) || !on_segment(q, s, t) {
                            continue;
                        }
                        let mut one = Vec::with_capacity(la.len() + n + 1);
                        if same_point(q, s) {
                            one.extend_from_slice(&lb[..k]);
                            one.extend_from_slice(&la[i..]);
                            one.extend_from_slice(&la[..i]);
                            one.extend_from_slice(&lb[k..]);
                        } else {
                            one.extend_from_slice(&lb[..=k]);
                            one.extend_from_slice(&la[i..]);
                            one.extend_from_slice(&la[..i]);
                            one.push(Node { p: q, e: lb[k].e });
                            one.extend_from_slice(&lb[k + 1..]);
                        }
                        let (lo, hi) = (a.min(b), a.max(b));
                        loops.remove(hi);
                        loops[lo] = one;
                        glued.push(q);
                        continue 'again;
                    }
                }
            }
        }
        return (loops, glued);
    }
}

/// The corners that lie on a side they do not belong to, each with the
/// side.
fn pinches(l: &[Node]) -> Vec<(usize, usize)> {
    let n = l.len();
    let cluster = clusters(l);
    let mut out = Vec::new();
    for i in 0..n {
        crate::work::tick(n);
        for k in 0..n {
            let k1 = (k + 1) % n;
            if cluster[k] == cluster[i] || cluster[k1] == cluster[i] {
                continue;
            }
            if on_segment(l[i].p, l[k].p, l[k1].p) {
                out.push((i, k));
            }
        }
    }
    out
}

/// The plane that goes on over a run of sides in one line: its side in
/// the run, and the sides of the planes alike with it (MODEL-012).
struct Winner {
    best: usize,
    alike: Vec<usize>,
    /// The sides whose planes run on beneath the plane that goes on, an
    /// overhang (MODEL-017).
    under: Vec<usize>,
}
