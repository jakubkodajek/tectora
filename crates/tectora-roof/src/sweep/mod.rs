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
mod normalize;
mod record;

use crate::Refusal;
use crate::predicates::{HEIGHT_EPS, POINT_EPS, RATE_EPS, V2, height_above, meet, same_height};
use crate::profile::Profile;

use normalize::joined;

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
    /// The slope with which its plane comes in to where the edge starts: a
    /// wall of the walls' roof stands on its wall line, and its plane comes
    /// in to it over its overhang (MODEL-008). 0 where it starts there.
    pub came: f64,
    /// A plane of a lower eave does not go on over it while its own plane is
    /// not over its wall line: the wall is upright there (MODEL-008).
    pub holds: bool,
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
    pub came: f64,
    holds: bool,
}

impl Edge {
    fn k(&self, z: f64) -> f64 {
        self.c + self.profile.offset(z)
    }

    /// The slope of its plane just below `z`: the one it came in with where
    /// the edge starts at `z` ([`EdgeIn::came`]).
    pub fn slope_to(&self, z: f64) -> f64 {
        match self.profile.first_knot() {
            Some(k) if (k - z).abs() <= HEIGHT_EPS => self.came,
            _ => self.profile.slope_before(z),
        }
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
    /// The winner is an overhang the loser's plane runs on beneath
    /// (MODEL-017).
    pub under: bool,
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
    NotCovered(Refusal),
}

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
        glued: Vec::new(),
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
                    came: e.came,
                    holds: e.holds,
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
        if z_end.is_some_and(|end| !height_above(end, z)) {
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
            return Err(SweepError::NotCovered(Refusal::LeansApart));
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
    /// The points where the front round a courtyard and the roof's have been
    /// made one ([`normalize::joined`]), and the height. The corners there
    /// part from each other above it: that touch parts no loop and is no
    /// event.
    glued: Vec<(V2, f64)>,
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
        self.glued.retain(|(_, at)| same_height(*at, z));
        self.glued.extend(glued.into_iter().map(|p| (p, z)));
        let mut done = Vec::new();
        for l in loops {
            done.extend(self.normalize(l, z)?);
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
}

#[cfg(test)]
mod tests;
