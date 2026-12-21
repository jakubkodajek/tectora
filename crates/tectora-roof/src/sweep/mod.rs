//! The wavefront sweep (MODEL-003): the lines of a closed outline move
//! into their region as the height rises, each by its own profile, and
//! what they sweep is the surface.
//!
//! The topology of the front is a set of cyclic lists of edge ids; every
//! position is recomputed from the edges' lines at each height, so nothing
//! drifts. Between two events all positions are linear in the height. At an
//! event the front is taken as a plain polygon with labelled sides and
//! cleaned up by [`normalize`]: sides of no length go, sides folded onto
//! each other close into a top line, a corner touching another side splits
//! the loop. Every event that happens at one height within the tolerances
//! of [`crate::predicates`] is resolved in that one clean-up, which is what
//! makes simultaneous events (the rule on real roofs) independent of any
//! order (MODEL-009).

mod events;

use crate::predicates::{
    HEIGHT_EPS, POINT_EPS, RATE_EPS, V2, meet, on_segment, opposite, same_direction, same_point,
    signed_area,
};
use crate::profile::Profile;

/// An edge of the outline: the line `n·p = c + offset(z)` with `n` the left
/// normal of `u`, pointing into the region.
#[derive(Debug, Clone, PartialEq)]
pub struct EdgeIn {
    /// Unit direction; the region lies to its left.
    pub u: V2,
    /// `n·p` of the line at offset 0.
    pub c: f64,
    pub profile: Profile,
    /// Ends where it meets a parallel neighbour in one line (MODEL-008).
    pub yields: bool,
    /// Ends on an upright face in its line that never becomes a plane
    /// (MODEL-008): a plane with priority, where the roof then closes.
    pub ends: bool,
    /// A wall without length: its side starts as a point and stays in the
    /// front as long as it is about to grow (MODEL-021).
    pub point: bool,
    /// A wall that stands back on its wall line until its plane is over
    /// it (MODEL-017): a plane that comes up to its line from outside
    /// ends on its face, which goes on along the line.
    pub stands: bool,
    /// How far in from its line at offset 0 its own wall is: its
    /// overhang, where it starts on its eave line. Out there it hangs in
    /// the open and ends on no face (MODEL-017).
    pub over: f64,
}

/// What happens where two neighbours of the front come to lie in one line
/// and move on at different rates (MODEL-008).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InLine {
    /// Both keep their own side; an upright step grows between them. The
    /// eave outline is made this way (MODEL-002).
    Step,
    /// One of them takes over the other's side: the faster one, unless
    /// exactly one of them yields. The roof is made this way.
    TakeOver,
}

/// An edge of the sweep: an input edge, or a step the sweep put between two
/// edges in line whose offsets differ (MODEL-008).
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    /// Unit direction along which a side of this edge runs (a step's is
    /// turned round when its two neighbours pass each other).
    pub u: V2,
    /// A fixed direction of the line, for coordinates along it.
    pub axis: V2,
    pub n: V2,
    pub c: f64,
    pub profile: Profile,
    pub yields: bool,
    pub ends: bool,
    /// The two edges a step stands between.
    pub step: Option<(usize, usize)>,
    /// A wall without length whose side has not had a length yet
    /// (MODEL-021).
    pub point: bool,
    pub stands: bool,
    over: f64,
}

impl Edge {
    fn k(&self, z: f64) -> f64 {
        self.c + self.profile.offset(z)
    }

    pub fn is_step(&self) -> bool {
        self.step.is_some()
    }

    /// The point of the edge's line at height `z` with coordinate `s` along
    /// [`Edge::axis`].
    pub fn point(&self, s: f64, z: f64) -> V2 {
        self.at(s, self.k(z))
    }

    fn at(&self, s: f64, k: f64) -> V2 {
        let n = self.axis.left();
        let k = if n.dot(self.n) >= 0.0 { k } else { -k };
        self.axis * s + n * k
    }
}

/// What one side of the front swept between two event heights: the
/// quadrilateral `a0 b0 b1 a1`, `a → b` along the edge's axis.
#[derive(Debug, Clone, PartialEq)]
pub struct Strip {
    pub edge: usize,
    /// Segment of the edge's profile.
    pub seg: usize,
    pub z0: f64,
    pub z1: f64,
    pub a0: V2,
    pub b0: V2,
    pub a1: V2,
    pub b1: V2,
}

/// The path of a corner of the front between two event heights: the line
/// where the surfaces of `first` and `second` meet (`first` comes before
/// `second` along the front).
#[derive(Debug, Clone, PartialEq)]
pub struct Crease {
    pub first: usize,
    pub second: usize,
    pub z0: f64,
    pub z1: f64,
    pub p0: V2,
    pub p1: V2,
    /// The front turns left at the corner (a hip; right is a valley).
    pub convex: bool,
    /// A corner at a step that has no length: no line in the roof.
    pub joint: bool,
}

/// Two sides of the front that closed onto each other at height `z`: the
/// horizontal line `p q` between the surfaces of `a` and `b`.
#[derive(Debug, Clone, PartialEq)]
pub struct Top {
    pub a: usize,
    pub b: usize,
    pub z: f64,
    pub p: V2,
    pub q: V2,
}

/// The side `p q` of edge `loser` at the height `z` where the parallel
/// neighbour `winner` took it over (MODEL-008). The loser is a plane that
/// ends there, or a step the winner passes over.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    pub loser: usize,
    pub winner: usize,
    pub z: f64,
    pub p: V2,
    pub q: V2,
}

/// A side of the front at a height where its edge's profile has a knot.
#[derive(Debug, Clone, PartialEq)]
pub struct Level {
    pub edge: usize,
    pub z: f64,
    pub below: usize,
    pub above: usize,
    pub p: V2,
    pub q: V2,
}

/// A corner of a loop: the side leaving `p` belongs to edge `e`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Node {
    pub p: V2,
    pub e: usize,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sweep {
    pub edges: Vec<Edge>,
    pub strips: Vec<Strip>,
    pub creases: Vec<Crease>,
    pub tops: Vec<Top>,
    pub levels: Vec<Level>,
    pub cuts: Vec<Cut>,
    /// The front at the end height, when the sweep was stopped there.
    pub front: Vec<Vec<Node>>,
    /// Events handled.
    pub events: usize,
    /// The waiting edges that never came into the front.
    pub asleep: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SweepError {
    /// The front never closes: no remaining edge moves (walls on every
    /// side, no roof plane between them).
    Open,
    /// More events than the budget allows.
    Budget,
    /// The kernel contradicts itself; never a result.
    Internal(&'static str),
    /// A number left the finite range.
    NotFinite,
    /// Outside what the sweep covers, by name.
    NotCovered(&'static str),
}

/// A wall leans outward only while the front is one loop with every edge
/// it started with (MODEL-023): the sweep sees no meeting of two loops,
/// and an edge that has left the front does not come back.
pub const LEANS_APART: &str =
    "a wall leaning outward where the roof has parted or a wall has closed";

/// Runs the sweep from `z_start` over `loops` (corners in order, the region
/// to the left) until every loop has closed, or to `z_end`.
pub fn sweep(
    edges: Vec<EdgeIn>,
    loops: Vec<Vec<Node>>,
    z_start: f64,
    z_end: Option<f64>,
    in_line: InLine,
) -> Result<Sweep, SweepError> {
    sweep_with(edges, loops, Vec::new(), z_start, z_end, in_line)
}

/// An edge that has no side in the front yet: the front lies wholly on
/// its inner side between the edges `before` and `after`, and it comes
/// into the front between them once their corner has reached its line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Waiting {
    pub before: usize,
    pub edge: usize,
    pub after: usize,
    /// Entries with one number here are one wall waiting between several
    /// pairs of edges: it comes in once.
    pub wall: Option<usize>,
    /// Where several walls of one run may come in at one corner, the
    /// one with the lowest number comes first.
    pub rank: usize,
    /// An edge in line with `before` (true) or `after` (false) that is one
    /// plane with it in space and has no side either. The waiting edge
    /// then comes in where its line reaches the upright step between
    /// `before` and `after`, and this edge with it (MODEL-017): only so.
    pub with: Option<(usize, bool)>,
}

/// [`sweep`] with edges that come into the front later (`waiting`).
pub fn sweep_with(
    edges: Vec<EdgeIn>,
    loops: Vec<Vec<Node>>,
    waiting: Vec<Waiting>,
    z_start: f64,
    z_end: Option<f64>,
    in_line: InLine,
) -> Result<Sweep, SweepError> {
    if waiting.iter().any(|w| {
        [w.before, w.edge, w.after]
            .iter()
            .any(|e| *e >= edges.len())
    }) {
        return Err(SweepError::Internal("a waiting edge is unknown"));
    }
    let budget = 2000 + 64 * edges.len() * edges.len();
    let mut s = State {
        in_line,
        end: z_end,
        waiting,
        fresh: Vec::new(),
        woke: Vec::new(),
        out: Sweep {
            edges: edges
                .into_iter()
                .map(|e| Edge {
                    u: e.u,
                    axis: e.u,
                    n: e.u.left(),
                    c: e.c,
                    profile: e.profile,
                    yields: e.yields,
                    ends: e.ends,
                    step: None,
                    point: e.point,
                    stands: e.stands,
                    over: e.over,
                })
                .collect(),
            ..Sweep::default()
        },
    };
    for l in &loops {
        if l.iter()
            .any(|n| n.e >= s.out.edges.len() || !n.p.is_finite())
        {
            return Err(SweepError::Internal("loop names an unknown edge"));
        }
    }
    let mut z = z_start;
    let mut front = s.settle(loops, z)?;
    s.levels(&front, z);
    let mut whole: Vec<usize> = front.iter().flatten().copied().collect();
    whole.extend(s.waiting.iter().map(|w| w.edge));
    whole.sort_unstable();
    whole.dedup();
    loop {
        if front.is_empty() {
            break;
        }
        if z_end.is_some_and(|end| z >= end - HEIGHT_EPS) {
            s.out.front = s.located(&front, z)?;
            break;
        }
        s.out.events += 1;
        crate::work::tick(front.iter().map(Vec::len).sum::<usize>() + s.waiting.len());
        if s.out.events > budget {
            return Err(SweepError::Budget);
        }
        let p0 = s.located(&front, z)?;
        let leans = p0
            .iter()
            .flatten()
            .any(|n| s.edge(n.e).profile.slope_after(z) < 0.0);
        if leans && (p0.len() != 1 || !whole.iter().all(|e| p0[0].iter().any(|n| n.e == *e))) {
            return Err(SweepError::NotCovered(LEANS_APART));
        }
        let vel = s.velocities(&front, z)?;
        s.turn_steps(&p0, &vel);
        let mut next = s.next_event(&p0, &vel, z);
        if let Some(end) = z_end {
            next = Some(next.map_or(end, |n| n.min(end)));
        }
        let Some(z1) = next else {
            return Err(SweepError::Open);
        };
        if !z1.is_finite() {
            return Err(SweepError::NotFinite);
        }
        let dz = z1 - z;
        let p1: Vec<Vec<Node>> = p0
            .iter()
            .zip(&vel)
            .map(|(l, v)| {
                l.iter()
                    .zip(v)
                    .map(|(n, v)| Node {
                        p: n.p + *v * dz,
                        e: n.e,
                    })
                    .collect()
            })
            .collect();
        if p1.iter().flatten().any(|n| !n.p.is_finite()) {
            return Err(SweepError::NotFinite);
        }
        s.record(&p0, &p1, z, z1);
        let p1 = s.wake(p1, z1);
        let settled = s.settle(p1, z1)?;
        if dz <= HEIGHT_EPS && settled == front {
            return Err(SweepError::Internal("an event changed nothing"));
        }
        front = settled;
        z = z1;
        s.levels(&front, z);
    }
    s.out.asleep = s.waiting.iter().map(|w| w.edge).collect();
    Ok(s.out)
}

struct State {
    in_line: InLine,
    /// The height the sweep is stopped at.
    end: Option<f64>,
    /// The edges that have not come into the front yet.
    waiting: Vec<Waiting>,
    /// The slots opened at a height ([`State::pocket`]): the step's face
    /// and the waiting edge, which touch there along a stretch and part
    /// above it. That touch parts no loop.
    fresh: Vec<(usize, usize, f64)>,
    /// Where several waiting edges came in on their own line at one point
    /// and height ([`State::wake`]): the side of no length between two of
    /// them that grows from there, which stays in the front at that
    /// height (MODEL-012).
    woke: Vec<(usize, V2, f64)>,
    out: Sweep,
}

/// The front as cyclic lists of edge ids.
type Front = Vec<Vec<usize>>;

impl State {
    fn edge(&self, e: usize) -> &Edge {
        &self.out.edges[e]
    }

    /// Cleans the loops up at height `z` and returns their topology.
    fn settle(&mut self, loops: Vec<Vec<Node>>, z: f64) -> Result<Front, SweepError> {
        let (loops, glued) = joined(loops);
        let mut done = Vec::new();
        for l in loops {
            done.extend(self.normalize(l, z, &glued)?);
        }
        let front: Front = done
            .iter()
            .map(|l| l.iter().map(|n| n.e).collect())
            .collect();
        // What the topology says must be where the clean-up left it.
        let located = self.located(&front, z)?;
        // Where two neighbours are nearly parallel the point their lines
        // meet in is known only along them: there the corner must be on
        // both lines.
        let tol = 100.0 * POINT_EPS;
        for (want, got) in done.iter().zip(&located) {
            let n = want.len();
            for (i, (w, g)) in want.iter().zip(got).enumerate() {
                if (w.p - g.p).len() <= tol {
                    continue;
                }
                let on = |e: usize| {
                    let e = self.edge(e);
                    (e.n.dot(w.p) - e.k(z)).abs() <= tol
                };
                if !(on(want[(i + n - 1) % n].e) && on(w.e)) {
                    return Err(SweepError::Internal("a corner is not where its lines meet"));
                }
            }
        }
        Ok(front)
    }

    /// The corners of the front at height `z`: corner `i` of a loop is where
    /// the lines of edges `i - 1` and `i` meet.
    fn located(&self, front: &Front, z: f64) -> Result<Vec<Vec<Node>>, SweepError> {
        let k = |e: &Edge| e.k(z);
        front
            .iter()
            .map(|l| {
                let n = l.len();
                (0..n)
                    .map(|i| {
                        let (a, b) = (self.edge(l[(i + n - 1) % n]), self.edge(l[i]));
                        meet(a.n, k(a), b.n, k(b))
                            .map(|p| Node { p, e: l[i] })
                            .ok_or(SweepError::Internal("neighbours in the front are parallel"))
                    })
                    .collect()
            })
            .collect()
    }

    /// How fast each corner moves per metre of height just above `z`.
    fn velocities(&self, front: &Front, z: f64) -> Result<Vec<Vec<V2>>, SweepError> {
        front
            .iter()
            .map(|l| {
                let n = l.len();
                (0..n)
                    .map(|i| {
                        let (a, b) = (self.edge(l[(i + n - 1) % n]), self.edge(l[i]));
                        meet(a.n, a.profile.slope_after(z), b.n, b.profile.slope_after(z))
                            .ok_or(SweepError::Internal("neighbours in the front are parallel"))
                    })
                    .collect()
            })
            .collect()
    }

    /// Points every step along the way its side runs from now on.
    fn turn_steps(&mut self, p0: &[Vec<Node>], vel: &[Vec<V2>]) {
        for (l, v) in p0.iter().zip(vel) {
            let n = l.len();
            for i in 0..n {
                let e = l[i].e;
                if !self.edge(e).is_step() {
                    continue;
                }
                let j = (i + 1) % n;
                let u = self.edge(e).u;
                let len = (l[j].p - l[i].p).dot(u);
                let rate = (v[j] - v[i]).dot(u);
                if len < -POINT_EPS || (len.abs() <= POINT_EPS && rate < -RATE_EPS) {
                    let edge = &mut self.out.edges[e];
                    edge.u = -edge.u;
                    edge.n = -edge.n;
                    edge.c = -edge.c;
                }
            }
        }
    }

    /// Keeps what the front swept between `z0` and `z1`.
    fn record(&mut self, p0: &[Vec<Node>], p1: &[Vec<Node>], z0: f64, z1: f64) {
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
    fn levels(&mut self, front: &Front, z: f64) {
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
    fn run(&self, l: &[Node], i: usize) -> V2 {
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
    fn step_holds(&self, l: &[Node], i: usize) -> bool {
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
    fn point_holds(&self, l: &[Node], i: usize, z: f64) -> bool {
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
        let still = match (self.in_line, self.end) {
            (InLine::Step, Some(end)) if end > z => (POINT_EPS / (end - z)).max(RATE_EPS),
            _ => RATE_EPS,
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
    fn woken(&self, l: &[Node], i: usize, z: f64) -> bool {
        let n = l.len();
        n >= 3
            && self.woke.iter().any(|&(e, p, at)| {
                (at - z).abs() <= HEIGHT_EPS && e == l[i].e && same_point(p, l[i].p)
            })
    }

    /// Whether the side `i` has come down to a point just as the walls
    /// have taken their places (the eave outline, MODEL-002): it is then
    /// the point its wall's plane starts from (MODEL-021).
    fn ends_as_point(&self, l: &[Node], i: usize, z: f64) -> bool {
        self.in_line == InLine::Step
            && l.len() >= 3
            && !self.edge(l[i].e).is_step()
            && self.end.is_some_and(|end| (z - end).abs() <= HEIGHT_EPS)
    }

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

    /// `glued`: the points where `joined` has made one front of the roof's
    /// and a courtyard's; there the front is not parted into those two again.
    fn normalize(
        &mut self,
        l: Vec<Node>,
        z: f64,
        glued: &[V2],
    ) -> Result<Vec<Vec<Node>>, SweepError> {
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
                    (at - z).abs() <= HEIGHT_EPS
                        && l[k].e == y
                        && (l[i].e == s || l[(i + n - 1) % n].e == s)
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
                let undone = glued.iter().any(|g| same_point(*g, q)) && round_each_other(&a, &b);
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
            if signed_area(&l.iter().map(|n| n.p).collect::<Vec<_>>()).abs()
                <= POINT_EPS * POINT_EPS
            {
                continue;
            }
            done.push(l);
        }
        Ok(done)
    }

    /// Where planes have caught up with parallel ones and lie in one line
    /// with them, one plane goes on over their stretches and the others end
    /// (MODEL-008). All the sides in one line are settled together, so the
    /// outcome does not depend on where the outline starts (MODEL-009).
    /// Returns whether a side changed hands.
    fn take_over(&mut self, l: &mut [Node], z: f64) -> bool {
        let n = l.len();
        let front: Vec<Node> = l.to_vec();
        // A step without length between two sides does not part them.
        let passed = |s: &Self, k: usize| {
            s.edge(front[k].e).is_step() && same_point(front[k].p, front[(k + 1) % n].p)
        };
        let mut seen = vec![false; n];
        for start in 0..n {
            crate::work::tick(1);
            if seen[start] || self.edge(l[start].e).is_step() {
                continue;
            }
            // The run of sides in one line that `start` belongs to, begun
            // at its first side.
            let u = self.edge(l[start].e).u;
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
            for &k in &run {
                seen[k] = true;
            }
            if run.len() < 2 {
                continue;
            }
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
                    .filter(|kn| kn.z > z + HEIGHT_EPS)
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
            let Some(&best) = run
                .iter()
                .filter(|&&k| self.edge(l[k].e).profile.slope_after(z) > 0.0)
                .max_by(|&&x, &&y| order(self, x, y))
            else {
                continue;
            };
            let plain = best;
            // A plane whose wall has priority does not pass over an
            // upright face that never becomes a plane: it ends on it, and
            // the face goes on along its line (MODEL-008).
            let upright = run.iter().copied().find(|&k| {
                let e = self.edge(l[k].e);
                !e.is_step() && e.profile.slope_after(z) <= 0.0 && e.profile.next_knot(z).is_none()
            });
            let best = match upright {
                Some(u) if self.edge(l[best].e).ends => u,
                _ => best,
            };
            // A plane that has come in over its own wall up to the line
            // of walls that stand back on both sides of it, whose faces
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
            let between = run[..first].iter().any(|&k| upright(k))
                && run[last + 1..].iter().any(|&k| upright(k));
            let stands = run
                .iter()
                .copied()
                .filter(|&k| upright(k))
                .min_by(|&x, &y| {
                    let key = |k: usize| {
                        let p = &self.edge(l[k].e).profile;
                        let at = p.next_knot(z).unwrap_or(f64::INFINITY);
                        (at, p.slope_after(at))
                    };
                    let (a, b) = (key(x), key(y));
                    a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
                });
            let arrived = group.iter().all(|&k| {
                let e = self.edge(l[k].e);
                e.profile.slope_before(z) > 0.0 && e.profile.offset(z) >= e.over - POINT_EPS
            });
            let best = match stands {
                Some(s) if arrived && between => s,
                _ => best,
            };
            // A side that ends goes to the one of the planes alike nearest
            // to it along the line, then to the one with the longer side,
            // not to the last in the order of the front (MODEL-012).
            let alike: Vec<usize> = if best == plain { tied } else { vec![best] };
            let span = |k: usize| {
                let (a, b) = (u.dot(front[k].p), u.dot(front[(k + 1) % n].p));
                (a.min(b), a.max(b))
            };
            let nearest = |k: usize| {
                let (a0, a1) = span(k);
                let gap = |t: usize| {
                    let (b0, b1) = span(t);
                    (b0 - a1).max(a0 - b1).max(0.0)
                };
                let len = |t: usize| span(t).1 - span(t).0;
                alike
                    .iter()
                    .copied()
                    .min_by(|&x, &y| {
                        let (gx, gy) = (gap(x), gap(y));
                        if (gx - gy).abs() > POINT_EPS {
                            gx.total_cmp(&gy)
                        } else {
                            len(y).total_cmp(&len(x))
                        }
                    })
                    .unwrap_or(best)
            };
            let winner = l[best].e;
            let sw = self.edge(winner).profile.slope_after(z);
            // Whether the planes alike moved with an upright face before:
            // judged of all of them, not of one the order of the front
            // picks. One plane in space has caught up with a line if any
            // wall of it has (MODEL-008, MODEL-012).
            let before: Vec<f64> = alike
                .iter()
                .map(|&t| self.edge(l[t].e).profile.slope_before(z))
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
            let mut changed = false;
            for &k in &run {
                let x = l[k].e;
                if x == winner || alike.iter().any(|&t| l[t].e == x) {
                    continue;
                }
                let winner = l[nearest(k)].e;
                let e = self.edge(x);
                let (sx, bx) = (e.profile.slope_after(z), e.profile.slope_before(z));
                // Only a plane that has caught up with the other, or been
                // caught up with: walls that part from one line, and a face
                // that is still upright, keep a step (MODEL-008).
                if (sx <= 0.0 && e.profile.next_knot(z).is_some())
                    || crate::predicates::same_slope(sx, sw)
                    || with_it(bx)
                {
                    continue;
                }
                self.out.cuts.push(Cut {
                    loser: x,
                    winner,
                    z,
                    p: l[k].p,
                    q: l[(k + 1) % n].p,
                });
                l[k].e = winner;
                changed = true;
            }
            if changed {
                return true;
            }
        }
        false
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
fn clusters(l: &[Node]) -> Vec<usize> {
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

/// One loop runs round a courtyard and the other round the roof: they
/// run opposite ways, and neither has closed to a line (a loop without
/// area runs no way round).
fn round_each_other(a: &[Node], b: &[Node]) -> bool {
    let way = |l: &[Node]| {
        let pts: Vec<V2> = l.iter().map(|n| n.p).collect();
        let around: f64 = (0..pts.len())
            .map(|i| (pts[(i + 1) % pts.len()] - pts[i]).len())
            .sum();
        let area = signed_area(&pts);
        if area.abs() <= POINT_EPS * around {
            0.0
        } else {
            area.signum()
        }
    };
    way(a) * way(b) < 0.0
}

/// A loop round a courtyard and the loop round it are one loop through
/// the point where a corner of the one lies on the other: the two fronts
/// have met there (MODEL-002). The two run opposite ways round; loops a
/// front has parted into run the same way and stay apart.
fn joined(mut loops: Vec<Vec<Node>>) -> (Vec<Vec<Node>>, Vec<V2>) {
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

#[cfg(test)]
mod tests;
