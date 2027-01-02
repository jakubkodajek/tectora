//! Every geometric decision of the kernel and the tolerance it is made
//! with (`docs/spec/model.md`, MODEL-013). The dormer ends keep
//! theirs in `join/dormer_ends.rs`, the join its `PIECE_EPS` in
//! `join/mod.rs`.

use std::ops::{Add, Mul, Neg, Sub};

/// Two points closer than this are one point, metres.
pub const POINT_EPS: f64 = 1e-7;
/// Two heights closer than this are one level, metres.
pub(crate) const HEIGHT_EPS: f64 = 1e-9;
/// Two unit directions whose cross product is below this are parallel.
pub const PARALLEL_EPS: f64 = 1e-9;
/// Two unit directions whose scalar product is above this are not square to
/// each other (`MODEL-017`, scope).
pub(crate) const SQUARE_EPS: f64 = 1e-9;
/// A length that changes slower than this per metre of height does not
/// change.
pub(crate) const RATE_EPS: f64 = 1e-12;
/// Two slopes (horizontal run per metre of height) closer than this are
/// one slope.
pub(crate) const SLOPE_EPS: f64 = 1e-12;

/// Two surfaces closer than this at a point are one surface there, and a
/// line this close to a surface lies in it, metres (MODEL-018).
pub const SURFACE_EPS: f64 = 1e-6;
/// How far beside a line its two sides are looked at, and the longest side
/// that is no line: the last decimal of a typed length, whatever turning the
/// plan leaves of its digits (`LEVEL_SLACK`).
pub(crate) const BESIDE_EPS: f64 = 1e-4 + LEVEL_SLACK;

/// Two faces on the two sides of an upright line are one plane where they
/// are this near each other, in metres and as the difference of their unit
/// normals (MODEL-021): heights and pitches come with four decimals, so two
/// planes meant as one differ by up to the last one, whatever turning the plan
/// leaves of its digits (`LEVEL_SLACK`).
pub(crate) const SEAM_EPS: f64 = 1e-4 + LEVEL_SLACK;
/// Two parallel faces this near each other, metres, are one plane as drawn
/// where a line between them is at stake (`MODEL-021`): an eave typed to
/// the centimetre is up to half of one off the plane it is meant to lie
/// in, and a step that low is not built.
/// The eave line of a wall without length this near the corner of the two
/// eave lines beside it passes through that corner as drawn.
pub const DRAWN_EPS: f64 = 5e-3;
/// What the digits of two typed heights add to their difference, metres, and far
/// more: 3.015 - 3.01 is a hair more than `DRAWN_EPS` as binary numbers and
/// 3.005 - 3 a hair less.
pub const LEVEL_SLACK: f64 = 1e-9;

/// Two directions in plan, of any length, are square to each other as drawn,
/// for the name of a verge (`MODEL-010`).
pub(crate) fn square_as_drawn(u: V2, v: V2) -> bool {
    u.dot(v).abs() <= SQUARE_TURN * u.len() * v.len()
}

/// Two heights are level as drawn: no more than `DRAWN_EPS` apart, whatever
/// their last digits (`MODEL-008`, `MODEL-018`).
pub fn level(a: f64, b: f64) -> bool {
    (a - b).abs() <= DRAWN_EPS + LEVEL_SLACK
}

/// The height `low` is below `high` and not level with it as drawn.
pub fn lower(low: f64, high: f64) -> bool {
    low < high && !level(low, high)
}

/// Of each of the heights `of` the lowest one of its group: from the lowest up,
/// each group is what is level with its lowest, so that no height is farther
/// from it than `DRAWN_EPS` and many small steps do not add up (`MODEL-008`).
pub fn on_the_lowest(of: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..of.len()).collect();
    crate::work::tick(of.len());
    order.sort_by(|&a, &b| of[a].total_cmp(&of[b]));
    let mut out = of.to_vec();
    let mut lowest = f64::NAN;
    for i in order {
        if !level(of[i], lowest) {
            lowest = of[i];
        }
        out[i] = lowest;
    }
    out
}

/// Rounding to centimetres moves a corner by up to `DRAWN_EPS` in x and in
/// y, so by up to this in any direction (`MODEL-026`).
pub(crate) const CM_REACH: f64 = std::f64::consts::SQRT_2 * DRAWN_EPS;
/// The ends of the walls of a drawing rounded to millimetres are no farther
/// apart across them than this: a tenth of twice `CM_REACH`, and a little
/// more for the frame, which is fitted to rounded corners (`MODEL-026`).
pub(crate) const MM_ALIGNED: f64 = 0.0015;
/// Storing to a millimetre moves each of three corners in line by up to half a
/// diagonal, so the middle one comes to lie no farther than this beside the line
/// through the two others: `√2` mm, and the arithmetic (`MODEL-026`, joints).
pub(crate) const JOINT_REACH: f64 = std::f64::consts::SQRT_2 * 1e-3 + EXACT_EPS;
/// What is drawn lies on whole numbers of this along its frame, metres: the
/// corners of a drawing that was turned and stored to a millimetre go back to
/// them where all lie as near one as rounding puts them (`MODEL-026`).
pub(crate) const MEANT_STEP: f64 = 0.01;
/// A wall of a drawing that is finer than centimetres lies along its frame
/// where its ends are no farther apart across it than this: `√2` steps of
/// 2.5 mm, the coarsest such grid, and a little more for the frame
/// (`MODEL-026`).
pub(crate) const FINE_ALIGNED: f64 = 0.00375;
/// What is drawn exactly is where it is meant to this, metres: more than the
/// arithmetic of turning a drawing leaves on corners a thousand kilometres
/// away, less than any rounding a drawing is stored with; the kernel tells
/// two directions apart from there on (`PARALLEL_EPS`, `MODEL-026`).
pub(crate) const EXACT_EPS: f64 = 1e-9;
/// A corner of a drawing that was moved or turned is this near to where it
/// would be without the last digits of the arithmetic, metres: two walls lie
/// on one grid where their products say so to this times their length
/// (`MODEL-026`).
pub(crate) const GRID_EPS: f64 = 1e-10;
/// But never to more than this part of the square of the step: from there on a
/// product that is no whole number passes by chance (`MODEL-026`).
pub(crate) const GRID_PART: f64 = 0.02;
/// Two lines of a drawing rounded to a grid of centimetres are one line where
/// the means of their corners are nearer than this many of its steps. One
/// line is drawn up to `√2` steps apart and a step of two of them down to
/// `2 - √2`: the middle is one, and [`FITTED_STEPS`] on the side of one line,
/// which is what most drawings mean (`MODEL-026`).
pub(crate) const ONE_LINE_STEPS: f64 = 1.0 + FITTED_STEPS;
/// What a drawing says of a second reading of two walls, by the part of what
/// it says of the one taken, from which on it is said (`MODEL-026`): the odds
/// are a decision.
pub(crate) const UNCLEAR: f64 = 0.10;
/// Of the ways a rounded line has to lie, by their number where its corners
/// are not spread at all, so many are left to one spread as wide as rounding
/// spreads it or wider: a wall drawn askew still says something
/// (`MODEL-026`).
pub(crate) const LEAST_LEFT: f64 = 1e-3;
/// So much of the way rounding leaves a wall to lie in counts for one that is
/// farther askew to a direction than that: one corner in eight may be moved
/// by hand, over some five times that way (`MODEL-026`).
pub(crate) const MOVED_LEFT: f64 = 0.03;
/// The longest wall that is looked for on a grid turned against the axes of
/// the drawing, in steps of the grid (3.3 km on one of 0.1 mm): the square of
/// it still has a digit to spare in a float (`MODEL-026`).
pub(crate) const MOST_STEPS: f64 = 33_554_432.0;
/// So many whole numbers are tried as the smaller of `a` and `b` in
/// `a² + b² = n`, which says how a grid is turned (`MODEL-026`).
pub(crate) const TRIED_SQUARES: i128 = 1000;
/// How many steps of the grid the error of a frame fitted to rounded corners
/// puts between two of its lines over the length of a building
/// (`MODEL-026`).
pub(crate) const FITTED_STEPS: f64 = 0.1;
/// The corners of one line rounded to centimetres are spread no wider than
/// this across it: twice `CM_REACH` and the error of the frame over the
/// length of a building (`MODEL-026`).
pub(crate) const CM_SPREAD: f64 = 0.018;
/// No corner is moved farther than this (`MODEL-026`, owner decision
/// 2026-11-15).
pub const CM_SHIFT: f64 = 0.01;
/// So much farther than [`CM_SHIFT`] is still no farther: a front drawn 2 cm
/// askew goes 1 cm at each end, a figure a drawing in centimetres has, and it
/// does so wherever the building stands and however it is turned (`MODEL-012`,
/// `MODEL-027`).
pub const CM_SHIFT_SLACK: f64 = POINT_EPS;
/// So many walls near two directions square to each other, and more than
/// half of the length of all walls, are meant along them (`MODEL-026`):
/// fewer walls of an outline drawn freely come so near by chance.
pub(crate) const FRAME_WALLS: usize = 5;
/// Two walls whose directions cross by less than this have no corner of
/// their own to go to (`MODEL-026`).
pub(crate) const SQUARE_ENOUGH: f64 = 0.1;
/// Two eaves are at one height: neither wall stands back for the other,
/// and their overhangs are put on together (`MODEL-017`).
pub(crate) const LEVEL_EPS: f64 = 1e-9;

/// Two edges of face pieces whose unit directions cross by less than this
/// lie on one line, when their ends do (`faces::union`).
pub(crate) const ALIGNED_EPS: f64 = 1e-7;
/// Two areas that differ by less than this part of the larger, or of one
/// square metre, are one area: the checks of what faces cover (MODEL-014).
pub const AREA_EPS: f64 = 1e-6;

/// Two roofs whose lines of a kind differ in length by no more than this,
/// metres, together, have the same lines of it (`MODEL-017`): far above the
/// rounding of a hundred lines, far below the centimetre walls are drawn to.
pub(crate) const FIGURE_EPS: f64 = 1e-4;

/// A line whose ends differ in height by no more than this, metres, and
/// which rises by less than `FLAT_GRADE` of its plan length, is horizontal
/// for its name (`MODEL-010`).
pub const FLAT_RISE: f64 = 5e-3;
/// See `FLAT_RISE`.
pub(crate) const FLAT_GRADE: f64 = 1e-2;
/// A convex line between two planes whose eave walls do not meet at a corner
/// is a ridge where it runs along both walls in plan: the sine of its angle
/// to each is less than this (`MODEL-010`), 2.87 degrees.
pub(crate) const RIDGE_TURN: f64 = 5e-2;
/// A verge is square to its plane's eave as drawn, and so a left or a right
/// one, where the cosine of the angle between them is no more than this
/// (`MODEL-010`): 5 mm per metre. Rounding the corners of a turned house to
/// millimetres turns two walls of a metre by 2.8 mm per metre.
pub(crate) const SQUARE_TURN: f64 = 5e-3;
/// How far below `RIDGE_TURN` that sine has to be, for the rounding that
/// differs from pose to pose: a line at the limit is a hip in each.
pub(crate) const RIDGE_TURN_SLACK: f64 = 1e-6;
/// Two planes meet along a side only where their difference in height
/// changes by no more than this per metre of the side, with `SURFACE_EPS`:
/// on a short stretch two planes that cross are near each other all along
/// it (`MODEL-017`).
pub(crate) const LEVEL_ALONG: f64 = 1e-2;

// Scaled tolerances. Each factor is the decision of the rules that use
// it, written once here so that every place asks it with the same number.

/// Four times `POINT_EPS`, metres.
pub(crate) const POINT_EPS_X4: f64 = 4.0 * POINT_EPS;
/// Eight times `POINT_EPS`, metres.
pub(crate) const POINT_EPS_X8: f64 = 8.0 * POINT_EPS;
/// Sixteen times `POINT_EPS`, metres.
pub(crate) const POINT_EPS_X16: f64 = 16.0 * POINT_EPS;
/// The square of `POINT_EPS`: an area, or a squared distance, too small
/// to count.
pub(crate) const POINT_EPS_SQ: f64 = POINT_EPS * POINT_EPS;
/// Four times `BESIDE_EPS`, metres.
pub(crate) const BESIDE_EPS_X4: f64 = 4.0 * BESIDE_EPS;
/// The square of `BESIDE_EPS`: an area of a strip too narrow to count.
pub(crate) const BESIDE_EPS_SQ: f64 = BESIDE_EPS * BESIDE_EPS;

/// A point or vector in plan, metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct V2 {
    pub x: f64,
    pub y: f64,
}

impl V2 {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn dot(self, o: V2) -> f64 {
        self.x * o.x + self.y * o.y
    }

    pub fn cross(self, o: V2) -> f64 {
        self.x * o.y - self.y * o.x
    }

    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }

    /// The vector turned a quarter turn to the left.
    pub fn left(self) -> V2 {
        V2::new(-self.y, self.x)
    }

    pub fn unit(self) -> Option<V2> {
        let l = self.len();
        (l > POINT_EPS && l.is_finite()).then(|| V2::new(self.x / l, self.y / l))
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        V2::new(self.x + o.x, self.y + o.y)
    }
}

impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        V2::new(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f64> for V2 {
    type Output = V2;
    fn mul(self, k: f64) -> V2 {
        V2::new(self.x * k, self.y * k)
    }
}

impl Neg for V2 {
    type Output = V2;
    fn neg(self) -> V2 {
        V2::new(-self.x, -self.y)
    }
}

pub fn same_point(a: V2, b: V2) -> bool {
    (a - b).len() <= POINT_EPS
}

pub fn same_height(a: f64, b: f64) -> bool {
    (a - b).abs() <= HEIGHT_EPS
}

/// The height `a` is above `b` and not the same: of any two heights they are the
/// same or one is above the other, however near `HEIGHT_EPS` they lie. Asked as
/// `a > b + HEIGHT_EPS` the sum is rounded, and a height can be neither.
pub(crate) fn height_above(a: f64, b: f64) -> bool {
    a - b > HEIGHT_EPS
}

/// A line of plan length `run` that rises `rise` is horizontal for its
/// name (`MODEL-010`). A rise of exactly `FLAT_RISE` is within it, with
/// `SURFACE_EPS` for the rounding that differs from pose to pose
/// (`MODEL-018`).
pub fn flat(rise: f64, run: f64) -> bool {
    rise.abs() <= FLAT_RISE + SURFACE_EPS && rise.abs() < FLAT_GRADE * run
}

pub fn same_slope(a: f64, b: f64) -> bool {
    (a - b).abs() <= SLOPE_EPS
}

/// Unit directions `u` and `v` lie on parallel lines.
pub fn parallel(u: V2, v: V2) -> bool {
    u.cross(v).abs() < PARALLEL_EPS
}

/// Parallel and pointing the same way.
pub fn same_direction(u: V2, v: V2) -> bool {
    parallel(u, v) && u.dot(v) > 0.0
}

/// Parallel and pointing opposite ways.
pub fn opposite(u: V2, v: V2) -> bool {
    parallel(u, v) && u.dot(v) < 0.0
}

/// The square of the distance of `p` from the segment `a b`: what a hot
/// loop compares with the square of a tolerance.
pub fn segment_distance2(p: V2, a: V2, b: V2) -> f64 {
    let ab = b - a;
    let l2 = ab.dot(ab);
    let d = if l2 <= POINT_EPS * POINT_EPS {
        p - a
    } else {
        p - (a + ab * ((p - a).dot(ab) / l2).clamp(0.0, 1.0))
    };
    d.dot(d)
}

/// Distance of `p` from the segment `a b`.
pub fn segment_distance(p: V2, a: V2, b: V2) -> f64 {
    let ab = b - a;
    let l2 = ab.dot(ab);
    if l2 <= POINT_EPS * POINT_EPS {
        return (p - a).len();
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    (p - (a + ab * t)).len()
}

/// `segment_distance(p, a, b) <= by`, for a `by` well above the least
/// number: decided by the squares unless the two are within a hundredth of
/// each other, far more than any rounding.
pub(crate) fn segment_within(p: V2, a: V2, b: V2, by: f64) -> bool {
    let (d2, by2) = (segment_distance2(p, a, b), by * by);
    if d2 <= 0.98 * by2 {
        true
    } else if d2 >= 1.02 * by2 {
        false
    } else {
        segment_distance(p, a, b) <= by
    }
}

/// `p` lies on the segment `a b`, its ends included.
pub fn on_segment(p: V2, a: V2, b: V2) -> bool {
    segment_within(p, a, b, POINT_EPS)
}

/// The point where the lines `n1·p = k1` and `n2·p = k2` meet; `None` for
/// parallel lines.
pub fn meet(n1: V2, k1: f64, n2: V2, k2: f64) -> Option<V2> {
    let det = n1.cross(n2);
    if det.abs() < PARALLEL_EPS {
        return None;
    }
    Some(V2::new(
        (k1 * n2.y - k2 * n1.y) / det,
        (n1.x * k2 - n2.x * k1) / det,
    ))
}

/// Signed area of a closed polygon, positive counter-clockwise.
pub fn signed_area(pts: &[V2]) -> f64 {
    area_by(pts.len(), |i| pts[i])
}

/// Signed area of the closed polygon of the `n` corners `at(0..n)`,
/// positive counter-clockwise; 0 with fewer than three corners.
pub(crate) fn area_by(n: usize, at: impl Fn(usize) -> V2) -> f64 {
    if n < 3 {
        return 0.0;
    }
    twice_area(n, at) / 2.0
}

/// Twice the signed area of the closed polygon of the `n` corners
/// `at(0..n)`: the sum of the cross products of its sides.
pub(crate) fn twice_area(n: usize, at: impl Fn(usize) -> V2) -> f64 {
    (0..n).map(|i| at(i).cross(at((i + 1) % n))).sum::<f64>()
}
