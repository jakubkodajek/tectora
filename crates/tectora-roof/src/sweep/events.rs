//! Events of the sweep: the next height something happens at, the
//! edges woken there and the pockets the front leaves.

use crate::predicates::POINT_EPS_X16;
use crate::predicates::{
    HEIGHT_EPS, POINT_EPS, RATE_EPS, V2, height_above, meet, on_segment, same_height, same_point,
};
use crate::profile::Profile;

use super::normalize::{clusters, round_each_other};
use super::{Crease, Cut, Edge, Node, State};

impl State {
    /// The lowest height above `z` at which a side loses its length, a
    /// corner reaches another side or a profile has a knot.
    pub(super) fn next_event(&self, p0: &[Vec<Node>], vel: &[Vec<V2>], z: f64) -> Option<f64> {
        let knot = p0
            .iter()
            .flatten()
            .filter_map(|n| self.edge(n.e).profile.next_knot(z))
            .min_by(f64::total_cmp);
        let mut best = knot;
        let mut take = |t: f64| {
            if t.is_finite() && best.is_none_or(|b| t < b) {
                best = Some(t.max(z));
            }
        };
        // The corner of two edges reaches the line of an edge waiting
        // between them.
        for (l, v) in p0.iter().zip(vel) {
            let n = l.len();
            for i in 0..n {
                let before = l[(i + n - 1) % n].e;
                crate::work::tick(self.waiting.len());
                for w in &self.waiting {
                    if w.with.is_some() {
                        // It comes in on the step between the two.
                        let h = (i + n - 1) % n;
                        if n < 3
                            || w.after != l[i].e
                            || l[(h + n - 1) % n].e != w.before
                            || !self.upright_along(l[h].e, w.edge, z)
                        {
                            continue;
                        }
                    } else if w.before != before || w.after != l[i].e {
                        continue;
                    }
                    let f = self.edge(w.edge);
                    let gap = f.n.dot(l[i].p) - f.k(z);
                    let closing = f.n.dot(v[i]) - f.profile.slope_after(z);
                    if closing < -RATE_EPS && gap > POINT_EPS {
                        take(z + gap / -closing);
                    }
                }
            }
        }
        for (l, v) in p0.iter().zip(vel) {
            let n = l.len();
            let cluster = clusters(l);
            for i in 0..n {
                crate::work::tick(n);
                let j = (i + 1) % n;
                let e = self.edge(l[i].e);
                // The side i loses its length.
                let len = (l[j].p - l[i].p).dot(e.u);
                let rate = (v[j] - v[i]).dot(e.u);
                if rate < -RATE_EPS && len > POINT_EPS {
                    take(z + len / -rate);
                }
                // The corner i reaches the side k.
                for k in 0..n {
                    let k1 = (k + 1) % n;
                    if cluster[k] == cluster[i] || cluster[k1] == cluster[i] {
                        continue;
                    }
                    let f = self.edge(l[k].e);
                    let gap = f.n.dot(l[i].p) - f.k(z);
                    let closing = f.n.dot(v[i]) - f.profile.slope_after(z);
                    if closing >= -RATE_EPS || gap < -POINT_EPS {
                        continue;
                    }
                    let dt = (gap.max(0.0)) / -closing;
                    if knot.is_some_and(|kz| height_above(z + dt, kz)) {
                        continue;
                    }
                    // A slot opened here parts from the step it touches.
                    let h = (i + n - 1) % n;
                    if dt <= HEIGHT_EPS
                        && self.fresh.iter().any(|&(s, y, at)| {
                            same_height(at, z) && l[k].e == y && (l[i].e == s || l[h].e == s)
                        })
                    {
                        continue;
                    }
                    // Two fronts just made one touch in that point still.
                    if dt <= HEIGHT_EPS && self.glued_at(l[i].p, z) {
                        continue;
                    }
                    let q = l[i].p + v[i] * dt;
                    let (a, b) = (l[k].p + v[k] * dt, l[k1].p + v[k1] * dt);
                    if on_segment(q, a, b) {
                        take(z + dt);
                    }
                }
            }
        }
        // The corner of one loop reaches a side of another: the roof
        // round a courtyard closes there (MODEL-002).
        for (a, (la, va)) in p0.iter().zip(vel).enumerate() {
            for (b, (lb, vb)) in p0.iter().zip(vel).enumerate() {
                crate::work::tick(la.len() + lb.len());
                if a == b || !round_each_other(la, lb) {
                    continue;
                }
                let n = lb.len();
                crate::work::tick(la.len() * n);
                for (p, v) in la.iter().zip(va) {
                    for k in 0..n {
                        let k1 = (k + 1) % n;
                        let f = self.edge(lb[k].e);
                        let gap = f.n.dot(p.p) - f.k(z);
                        let closing = f.n.dot(*v) - f.profile.slope_after(z);
                        if closing >= -RATE_EPS || gap < -POINT_EPS {
                            continue;
                        }
                        let dt = (gap.max(0.0)) / -closing;
                        if knot.is_some_and(|kz| height_above(z + dt, kz)) {
                            continue;
                        }
                        let q = p.p + *v * dt;
                        let (s, t) = (lb[k].p + vb[k] * dt, lb[k1].p + vb[k1] * dt);
                        if on_segment(q, s, t) {
                            take(z + dt);
                        }
                    }
                }
            }
        }
        best
    }

    /// Puts every waiting edge whose line the corner of its two
    /// neighbours has reached into the front between them, as a point
    /// that stays while it is about to grow.
    pub(super) fn wake(&mut self, mut loops: Vec<Vec<Node>>, z: f64) -> Vec<Vec<Node>> {
        if self.waiting.is_empty() {
            return loops;
        }
        for l in &mut loops {
            // The edges that came in on their own line here, and where.
            let mut came: Vec<(usize, V2)> = Vec::new();
            // Those whose line the corner has passed that wait for others
            // at this height, nearest first, and the one coming in now of
            // them.
            let mut deferred: Vec<(f64, usize)> = Vec::new();
            let mut only: Option<usize> = None;
            loop {
                let mut i = 0;
                while i < l.len() {
                    let n = l.len();
                    crate::work::tick(self.waiting.len() + 1);
                    let (h, in_line, found) = self.coming(l, i, z, only, &came);
                    // All that come in at one point and height are one
                    // event (MODEL-009), and which of them the front meets
                    // first depends on the wall drawn first and on the
                    // hand (MODEL-012). So one whose line the corner has
                    // passed waits, at this height, for one whose line a
                    // corner has reached where it would come in, and for
                    // one facing it whose line is nearer: then all those
                    // in the order of how far, which is the same in every
                    // pose.
                    if only.is_none()
                        && let Some((k, g)) = found
                        && g > 0.0
                        && self.waits_here(l, i, z, k, g, &came)
                    {
                        deferred.push((g, self.waiting[k].edge));
                        i += 1;
                        continue;
                    }
                    // A step between the two edges a wall waits between, where
                    // their lines are one line (an overhang that passes the run
                    // exactly, MODEL-017): the step lies on the waiting wall's
                    // line, and the wall is that step's face. It takes the
                    // step's place, the first of its run.
                    let h1 = (i + n - 1) % n;
                    let found = found.map(|(k, _)| k);
                    if found.is_none() && only.is_some() {
                        i += 1;
                        continue;
                    }
                    if found.is_none() && self.pocket(l, i, z) {
                        i += 1;
                        continue;
                    }
                    let on_step = if found.is_none() && h1 != i {
                        let step = self.edge(l[h1].e);
                        step.step.and_then(|(a, b)| {
                            let along = l[i].p - l[h1].p;
                            self.waiting
                                .iter()
                                .enumerate()
                                .filter(|(_, w)| {
                                    let f = self.edge(w.edge);
                                    w.with.is_none()
                                        && w.before == a
                                        && w.after == b
                                        && l[i].e == b
                                        && l[(h1 + n - 1) % n].e == a
                                        && along.dot(f.u) > POINT_EPS
                                        && [l[h1].p, l[i].p]
                                            .iter()
                                            .all(|p| (f.n.dot(*p) - f.k(z)).abs() <= POINT_EPS)
                                })
                                .min_by_key(|(_, w)| w.rank)
                                .map(|(k, _)| k)
                        })
                    } else {
                        None
                    };
                    if let Some(k) = on_step {
                        let w = self.waiting.remove(k);
                        if w.wall.is_some() {
                            self.waiting.retain(|x| x.wall != w.wall);
                        }
                        // The walls of the run whose lines it has reached are
                        // in its face.
                        let f = self.edge(w.edge);
                        let (fn_, fk) = (f.n, f.k(z));
                        let edges = &self.out.edges;
                        // Only the walls of this run, which wait beside the
                        // edges it waited between or beside it: a run in the
                        // same line elsewhere waits on.
                        self.waiting.retain(|x| {
                            let o = &edges[x.edge];
                            let run = x.before == w.before
                                || x.after == w.after
                                || x.before == w.edge
                                || x.after == w.edge;
                            !(run
                                && (o.n - fn_).len() <= crate::predicates::PARALLEL_EPS
                                && (o.k(z) - fk).abs() <= POINT_EPS)
                        });
                        l[h1].e = w.edge;
                        i += 1;
                        continue;
                    }
                    if let Some(k) = found {
                        let w = self.waiting.remove(k);
                        if w.wall.is_some() {
                            self.waiting.retain(|x| x.wall != w.wall);
                        }
                        self.out.edges[w.edge].point = true;
                        let mut at = l[i].p;
                        if in_line {
                            // It takes the place of the steps, where its
                            // line crosses the two.
                            let (f, a) = (self.edge(w.edge), self.edge(l[i].e));
                            if let Some(p) = meet(f.n, f.k(z), a.n, a.k(z)) {
                                at = p;
                            }
                            for _ in 0..(i + n - 1 - h) % n {
                                let j = (i + l.len() - 1) % l.len();
                                l.remove(j);
                                if j < i {
                                    i -= 1;
                                }
                            }
                            l[i].p = at;
                            // Edges before it that now start where it comes
                            // in have no length left: they go, as those after
                            // it do when it comes in at their far end
                            // (MODEL-012). Not the side between it and an edge
                            // that came in at this point before it, if that
                            // side grows from here: all that come in at one
                            // point and height are one event, whichever is
                            // first, and the side between two of them (the
                            // back of a notch between its two sides) is judged
                            // by the directions of the three edges, not by its
                            // length now.
                            while l.len() > 3 {
                                let j = (i + l.len() - 1) % l.len();
                                if j == i
                                    || !same_point(l[j].p, at)
                                    || self.edge(l[j].e).point && self.point_holds(l, j, z)
                                {
                                    break;
                                }
                                let h = (j + l.len() - 1) % l.len();
                                if self.keeps(l[h].e, l[j].e, w.edge, at, z) {
                                    break;
                                }
                                l.remove(j);
                                if j < i {
                                    i -= 1;
                                }
                            }
                        }
                        l.insert(i, Node { p: at, e: w.edge });
                        if in_line {
                            // And edges after it, from where it comes in to
                            // where it comes in.
                            while l.len() > 3 {
                                let j = (i + 1) % l.len();
                                let k = (j + 1) % l.len();
                                if j == i
                                    || !same_point(l[j].p, at)
                                    || !same_point(l[k].p, at)
                                    || self.edge(l[j].e).point && self.point_holds(l, j, z)
                                    || self.keeps(w.edge, l[j].e, l[k].e, at, z)
                                {
                                    break;
                                }
                                l.remove(j);
                                if j < i {
                                    i -= 1;
                                }
                            }
                            came.push((w.edge, at));
                        }
                        i += 1;
                    }
                    i += 1;
                }
                if deferred.is_empty() {
                    break;
                }
                let next = (0..deferred.len())
                    .min_by(|&a, &b| {
                        deferred[a]
                            .0
                            .total_cmp(&deferred[b].0)
                            .then(deferred[a].1.cmp(&deferred[b].1))
                    })
                    .map(|a| deferred.remove(a).1);
                only = next;
            }
        }
        loops
    }

    /// Whether the waiting edge `k`, whose line the corner `l[i]` has
    /// passed by `g`, waits at this height for others: for one whose line
    /// a corner has reached at the point where `k` would come in, or for
    /// one facing it whose line the corner it would come in at has passed
    /// by less.
    fn waits_here(
        &self,
        l: &[Node],
        i: usize,
        z: f64,
        k: usize,
        g: f64,
        came: &[(usize, V2)],
    ) -> bool {
        let f = self.edge(self.waiting[k].edge);
        let a = self.edge(l[i].e);
        let Some(at) = meet(f.n, f.k(z), a.n, a.k(z)) else {
            return false;
        };
        (0..l.len()).any(|j| {
            j != i
                && self.coming(l, j, z, None, came).2.is_some_and(|(k2, g2)| {
                    let o = self.edge(self.waiting[k2].edge);
                    (g2 <= 0.0 && same_point(l[j].p, at))
                        || (g2 > 0.0
                            && g2 < g - POINT_EPS
                            && (o.n + f.n).len() <= crate::predicates::PARALLEL_EPS)
                })
        })
    }

    /// The edge before `l[i]` past sides that have just lost their length
    /// there, whether the two are in line across them, and the waiting
    /// edge that comes in at `l[i]` (of `only`, if given) with how far the
    /// corner has passed its line.
    fn coming(
        &self,
        l: &[Node],
        i: usize,
        z: f64,
        only: Option<usize>,
        came: &[(usize, V2)],
    ) -> (usize, bool, Option<(usize, f64)>) {
        let n = l.len();
        // The edge before, past sides that have just lost their
        // length here (the step an overhang left beside the end
        // of the waiting wall). Not past a wall without length
        // that stays in the front: that is a side however short
        // (MODEL-021), and the edges beside it are not in line
        // across it.
        let mut h = (i + n - 1) % n;
        while h != i
            && same_point(l[h].p, l[i].p)
            && !(self.edge(l[h].e).point && self.point_holds(l, h, z))
        {
            h = (h + n - 1) % n;
        }
        let before = l[h].e;
        // Where such a step has gone and the two edges are in
        // line there, the waiting edge comes in on its own
        // line, with the front on its inner side.
        let in_line = h != (i + n - 1) % n
            && self.edge(before).u.cross(self.edge(l[i].e).u).abs()
                <= crate::predicates::PARALLEL_EPS;
        // Of several that may come in here: one whose line the
        // corner has reached before one the corner has passed,
        // then the first of its run, then the nearest line.
        // Which that is does not depend on the order the walls
        // were given in (MODEL-012).
        let found = self
            .waiting
            .iter()
            .enumerate()
            .filter_map(|(k, w)| {
                let f = self.edge(w.edge);
                // A line the corner has passed crosses the front on the
                // two edges in line, not beyond the end of either where
                // an edge that came in here ends it, both with their
                // eaves at this height: there the two sides' overhangs
                // pass each other, and it does not come in there.
                let within = |f: &Edge| {
                    let (a, b) = (self.edge(l[i].e), self.edge(before));
                    let eave_here =
                        |e: &Edge| e.profile.first_knot().is_some_and(|k| same_height(k, z));
                    let here = |e: usize| {
                        eave_here(f) && eave_here(self.edge(e)) && came.iter().any(|&(c, _)| c == e)
                    };
                    meet(f.n, f.k(z), a.n, a.k(z)).is_some_and(|at| {
                        (!here(l[(i + 1) % n].e) || (l[(i + 1) % n].p - at).dot(a.u) >= -POINT_EPS)
                            && (!here(l[(h + n - 1) % n].e) || (at - l[h].p).dot(b.u) >= -POINT_EPS)
                    })
                };
                let gap = f.n.dot(l[i].p) - f.k(z);
                let reached = gap.abs() <= POINT_EPS;
                // One that comes in with an edge in line comes in
                // here only where the step between the two has
                // just lost its length at its line and its own
                // plane has come out below this height: it comes
                // in sloping at the corner the step leaves. While
                // it stands upright it waits for the step.
                let sloping = f.profile.slope_after(z) > 0.0
                    && f.profile.first_knot().is_some_and(|k| height_above(z, k));
                (only.is_none_or(|e| e == w.edge)
                    && (w.with.is_none() || (reached && sloping))
                    && w.before == before
                    && w.after == l[i].e
                    && (reached || (in_line && gap > 0.0 && within(f))))
                .then_some((k, (!reached, w.rank), if reached { 0.0 } else { gap }))
            })
            .min_by(|a, b| {
                a.1.cmp(&b.1).then(if (a.2 - b.2).abs() > POINT_EPS {
                    a.2.total_cmp(&b.2)
                } else {
                    std::cmp::Ordering::Equal
                })
            })
            .map(|(k, _, g)| (k, g));
        (h, in_line, found)
    }

    /// Whether the side of edge `e` without length at `at`, between the
    /// edges `a` and `b` of which one comes in on its own line there now,
    /// stays: it does where the eave lines of the two lie on each other
    /// (the sides of a recess whose overhangs just close it, `MODEL-002`,
    /// the back's eave having gone out past the eaves beside it first),
    /// whether the other came in there at this height too or stood on that
    /// line already (MODEL-017). It then grows from here between the two,
    /// which point opposite ways on one line and move apart, and it is kept
    /// at this height.
    fn keeps(&mut self, a: usize, e: usize, b: usize, at: V2, z: f64) -> bool {
        let (ea, eb) = (self.edge(a), self.edge(b));
        let on_each_other = (ea.n + eb.n).len() <= crate::predicates::PARALLEL_EPS
            && (ea.c + eb.c).abs() <= POINT_EPS_X16;
        if !on_each_other {
            return false;
        }
        self.woke.push((e, at, z));
        true
    }

    /// Whether the edge `s` is upright at `z` and for good, and in line
    /// with the edge `e` (either way round).
    fn upright_along(&self, s: usize, e: usize, z: f64) -> bool {
        let (s, e) = (self.edge(s), self.edge(e));
        s.profile.slope_after(z) == 0.0
            && s.profile.next_knot(z).is_none()
            && s.u.cross(e.u).abs() <= crate::predicates::PARALLEL_EPS
    }

    /// A waiting edge whose line has reached the upright step between the
    /// two edges it waits between, `l[i - 2]` and `l[i]`, with the step
    /// `l[i - 1]` running its way: it comes in on that step, and the edge
    /// in line with one of the two that is one plane with it comes in
    /// with it (MODEL-017). The step's face goes on from the corner of the
    /// one to the line of the other, the new edge stands on that line, and
    /// the waiting edge runs from there back to the other one: a slot that
    /// opens where the waiting plane falls below the plane beside the step.
    /// Returns whether it came in at `i`.
    fn pocket(&mut self, l: &mut Vec<Node>, i: usize, z: f64) -> bool {
        let n = l.len();
        if n < 3 {
            return false;
        }
        let (h, g) = ((i + n - 1) % n, (i + n - 2) % n);
        let (a, s, b) = (l[g].e, l[h].e, l[i].e);
        let (ac, bc) = (l[h].p, l[i].p);
        let found = self.waiting.iter().enumerate().find_map(|(k, w)| {
            let (x, first) = w.with?;
            let f = self.edge(w.edge);
            let along = bc - ac;
            (w.before == a
                && w.after == b
                && self.upright_along(s, w.edge, z)
                && along.dot(f.u) > POINT_EPS
                && [ac, bc]
                    .iter()
                    .all(|p| (f.n.dot(*p) - f.k(z)).abs() <= POINT_EPS))
            .then_some((k, x, first))
        });
        let Some((k, x, first)) = found else {
            return false;
        };
        let (y, ex) = (self.waiting[k].edge, self.edge(x).clone());
        let near = if first { ac } else { bc };
        // The plane of the edge in line has come out already, below this
        // height, and is the plane beside the step there, one plane in
        // space with it: the waiting edge is the step's face from here and
        // takes its place, and the edge in line needs no side of its own.
        // Not where that plane only comes out here, on its wall line.
        if ex.profile.slope_after(z) > 0.0
            && ex.profile.first_knot().is_some_and(|k| height_above(z, k))
            && (ex.n.dot(near) - ex.k(z)).abs() <= POINT_EPS
        {
            let w = self.waiting.remove(k);
            if w.wall.is_some() {
                self.waiting.retain(|o| o.wall != w.wall);
            }
            // Where it passes over the step's top: an eave on the upright
            // face (MODEL-008), as in the slot below.
            self.out.cuts.push(Cut {
                under: false,
                loser: s,
                winner: y,
                z,
                p: ac,
                q: bc,
            });
            l[h].e = y;
            return true;
        }
        // The edge that comes in with it is still upright here, short of
        // where its plane starts.
        if ex.profile.slope_after(z) != 0.0 || ex.profile.next_knot(z).is_none() {
            return false;
        }
        let ey = self.edge(y).clone();
        // The line of the edge that comes with it lies beyond the corner of
        // its own neighbour, away from the other one.
        let (near, far) = if first { (ac, bc) } else { (bc, ac) };
        let Some(xc) = meet(ey.n, ey.k(z), ex.n, ex.k(z)) else {
            return false;
        };
        if (xc - near).dot(far - near) >= -POINT_EPS {
            return false;
        }
        let w = self.waiting.remove(k);
        if w.wall.is_some() {
            self.waiting.retain(|o| o.wall != w.wall);
        }
        self.waiting.retain(|o| o.edge != x);
        // The step's face from the corner of the one to the new edge's line.
        let u = (xc - near).unit().unwrap_or(ey.u);
        let step = Edge {
            u,
            axis: u,
            n: u.left(),
            c: u.left().dot(near),
            profile: Profile::vertical(),
            yields: false,
            ends: false,
            step: Some(if first { (a, x) } else { (x, b) }),
            point: false,
            stands: false,
            over: 0.0,
            came: 0.0,
            holds: false,
        };
        self.out.edges.push(step);
        let s2 = self.out.edges.len() - 1;
        self.fresh.push((s2, y, z));
        self.out.edges[x].point = true;
        // Where the waiting plane passes over the step's top: an eave on
        // the upright face (MODEL-008).
        self.out.cuts.push(Cut {
            loser: s,
            winner: y,
            z,
            p: ac,
            q: bc,
            under: false,
        });
        // Where it runs along the step's face that rises above it.
        self.out.creases.push(Crease {
            first: if first { s2 } else { y },
            second: if first { y } else { s2 },
            z0: z,
            z1: z,
            p0: near,
            p1: xc,
            convex: false,
            joint: false,
        });
        let put = if first {
            [
                Node { p: ac, e: s2 },
                Node { p: xc, e: x },
                Node { p: xc, e: y },
            ]
        } else {
            [
                Node { p: ac, e: y },
                Node { p: xc, e: x },
                Node { p: xc, e: s2 },
            ]
        };
        l.splice(h..=h, put);
        true
    }
}
