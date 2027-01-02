//! The inputs the roof engine cannot work with ([`Project::problems`]) and
//! the wall-loop geometry behind them.

use super::*;

impl Project {
    /// Checks the input the roof engine cannot work with: non-finite
    /// numbers, parts with fewer than three edges, pitches outside
    /// (0°, 180°) and negative overhangs. Returns one message per problem.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let errors: Vec<String> = self.problems().iter().map(|p| self.describe(p)).collect();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    /// Whether nothing the roofs are calculated from has a problem: a
    /// hand-drawn item has figures of its own.
    pub(crate) fn roofs_sound(&self) -> bool {
        use ProblemItem::{ManualFace, ManualLine};
        let problems = self.problems();
        problems
            .iter()
            .all(|p| matches!(p.item, ManualLine | ManualFace))
    }

    /// The problems [`Project::validate`] reports, as data (for a
    /// translated message in the app).
    pub fn problems(&self) -> Vec<Problem> {
        let mut out = Vec::new();
        let mut edges = |item, index, list: &[EdgeDef]| {
            for (ei, e) in list.iter().enumerate() {
                out.extend(e.problems().map(|(code, _)| Problem {
                    item,
                    index,
                    edge: Some(ei),
                    code,
                }));
            }
        };
        for (pi, part) in self.parts.iter().enumerate() {
            edges(ProblemItem::Part, pi, &part.edges);
        }
        for (di, d) in self.dormers.iter().enumerate() {
            edges(ProblemItem::Dormer, di, &d.edges);
        }
        for (pi, part) in self.parts.iter().enumerate() {
            if part.edges.len() < 3 {
                out.push(Problem::of(ProblemItem::Part, pi, "too_few_edges"));
            }
            for ei in zero_length_walls(part) {
                out.push(Problem {
                    item: ProblemItem::Part,
                    index: pi,
                    edge: Some(ei),
                    code: "zero_length_wall",
                });
            }
            for ei in crossing_walls(part) {
                out.push(Problem {
                    item: ProblemItem::Part,
                    index: pi,
                    edge: Some(ei),
                    code: "walls_cross",
                });
            }
            for ei in overlapping_walls(part) {
                out.push(Problem {
                    item: ProblemItem::Part,
                    index: pi,
                    edge: Some(ei),
                    code: "walls_overlap",
                });
            }
        }
        for (di, d) in self.dormers.iter().enumerate() {
            if !finite_point(d.end) {
                out.push(Problem::of(ProblemItem::Dormer, di, "end_nan"));
            }
        }
        let corners =
            |c: &Chimney| c.corners.len() < 3 || !c.corners.iter().all(|&v| finite_point(v));
        for (ci, c) in self.chimneys.iter().enumerate() {
            if corners(c) {
                out.push(Problem::of(ProblemItem::Chimney, ci, "bad_corners"));
            } else if c.crosses() {
                out.push(Problem::of(ProblemItem::Chimney, ci, "outline_crosses"));
            } else if !c.has_area() {
                out.push(Problem::of(ProblemItem::Chimney, ci, "bad_size"));
            }
        }
        for (ci, c) in self.roof_openings.iter().enumerate() {
            if corners(c) {
                out.push(Problem::of(ProblemItem::Opening, ci, "bad_corners"));
            } else if c.crosses() {
                out.push(Problem::of(ProblemItem::Opening, ci, "outline_crosses"));
            } else if !c.has_area() {
                out.push(Problem::of(ProblemItem::Opening, ci, "bad_size"));
            }
        }
        for (wi, w) in self.windows.iter().enumerate() {
            let ok = [w.x, w.y, w.width, w.height].iter().all(|&v| sane(v))
                && w.width > 0.0
                && w.height > 0.0;
            if !ok {
                out.push(Problem::of(ProblemItem::Window, wi, "bad_size"));
            }
        }
        for (ti, t) in self.towers.iter().enumerate() {
            for (code, _) in t.problems() {
                out.push(Problem::of(ProblemItem::Tower, ti, code));
            }
        }
        for (li, l) in self.manual_lines.iter().enumerate() {
            if !l.length_counts() {
                out.push(Problem::of(ProblemItem::ManualLine, li, "line_length"));
            }
        }
        for (fi, f) in self.manual_faces.iter().enumerate() {
            if !f.pitch_counts() {
                out.push(Problem::of(ProblemItem::ManualFace, fi, "face_pitch"));
            }
        }
        out.sort_by_key(|p| (p.item, p.index, p.edge));
        out
    }

    /// The English message of a problem (CLI, MCP).
    pub fn describe(&self, p: &Problem) -> String {
        // 0-based, as every MCP tool argument and `calc.problems` (ERR-007).
        let n = p.index;
        let at = match p.item {
            ProblemItem::Part => format!(
                "part index {n} ({})",
                self.parts
                    .get(p.index)
                    .map(|x| x.name.as_str())
                    .unwrap_or("")
            ),
            ProblemItem::Dormer => format!("dormer index {n}"),
            ProblemItem::Chimney => format!("chimney index {n}"),
            ProblemItem::Opening => format!("roof opening index {n}"),
            ProblemItem::Window => format!("window index {n}"),
            ProblemItem::Tower => format!("tower index {n}"),
            ProblemItem::ManualLine => format!("hand-drawn line index {n}"),
            ProblemItem::ManualFace => format!("hand-drawn face index {n}"),
        };
        let what = EdgeDef::PROBLEMS
            .iter()
            .find(|(c, _)| *c == p.code)
            .map(|(_, m)| *m)
            .or_else(|| {
                crate::tower::Tower::PROBLEMS
                    .iter()
                    .find(|(c, _)| *c == p.code)
                    .map(|(_, m)| *m)
            })
            .unwrap_or(match p.code {
                "too_few_edges" => "needs at least 3 edges",
                "zero_length_wall" => {
                    "has no length (two corners on one point); delete one of the corners"
                }
                "walls_cross" => "crosses another wall of the same building; move a corner",
                "walls_overlap" => {
                    "runs over another wall of the same building, or the outline goes round more than once; delete the walls of the extra lap or the wall drawn back"
                }
                "end_nan" => "end point is not a number or out of range",
                "bad_corners" => "needs 3 or more finite corners",
                "bad_size" => "needs a finite position and a positive size",
                "outline_crosses" => {
                    "the outline crosses itself, so it encloses no one area and is left out of the roof; give the corners in order round it"
                }
                "line_length" => {
                    "its typed length must be a number of 0 or more; it is left out of the lines"
                }
                "face_pitch" => {
                    "its pitch must be between 0 and 89.9 degrees; it is left out of the area"
                }
                other => other,
            });
        match p.edge {
            Some(e) => format!("{at}, edge index {e}: {what}"),
            None => format!("{at}: {what}"),
        }
    }
}

/// What a problem found by [`Project::problems`] is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProblemItem {
    Part,
    Dormer,
    Chimney,
    Opening,
    Window,
    Tower,
    ManualLine,
    ManualFace,
}

/// One input the roof engine cannot work with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub item: ProblemItem,
    /// Index of the part, object, tower or hand-drawn item (from 0).
    pub index: usize,
    /// Index of the edge within the part or dormer (from 0), if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge: Option<usize>,
    /// A stable code: `too_few_edges`, `start_nan`, `pitch_range`,
    /// `eave_nan`, `eave_negative`, `overhang_negative`, `overhang_nan`,
    /// `direction_nan`,
    /// `stacked_nan`, `break_below_eave`, `break_duplicate`,
    /// `half_hip_below_eave`, `end_nan`,
    /// `bad_corners`, `bad_size`, `outline_crosses`, `zero_length_wall`,
    /// `walls_cross`, `walls_overlap`, `line_length` or `face_pitch`.
    pub code: &'static str,
}

/// Shortest wall that is not a direction marker, m. Two corners on one
/// point (a corner clicked twice while drawing, the closing corner drawn
/// onto the first one) give a wall of no length and no direction. DACAD
/// has no such wall: every DACAD wall record carries its own direction,
/// and a zero-length one is a direction change (`direction_rad`). Such a
/// part is reported as invalid and left out on its own, like any other
/// invalid input.
pub const MIN_WALL_LENGTH: f64 = 0.01;

/// The edges of `part` that are walls of no length (see
/// [`MIN_WALL_LENGTH`]). Edges imported from a DACAD wall record keep their
/// recorded direction and are not listed.
pub fn zero_length_walls(part: &RoofPart) -> Vec<usize> {
    let n = part.edges.len();
    if n < 3 {
        return Vec::new();
    }
    (0..n)
        .filter(|&i| {
            let e = &part.edges[i];
            let next = part.edges[(i + 1) % n].start;
            e.direction_rad.is_none()
                && e.source.is_none()
                && finite_point(e.start)
                && finite_point(next)
                && e.start.distance(next) < MIN_WALL_LENGTH
        })
        .collect()
}

/// A wall that says its direction and is no longer than this is drawn as
/// a point: points are typed to the centimetre, so the mark and the corner
/// it belongs to can lie 7 mm apart (MODEL-021). The model's check of
/// walls on each other keeps its 5 mm (`model::MARKER_SNAP`).
pub(crate) const MARKER_LEN: f64 = 1e-2;

/// The corners of `part` the kernel takes, wall by wall.
///
/// A wall that says which way it runs and is drawn shorter than walls
/// are drawn apart is a wall without length at its start: the wall
/// after it starts there (MODEL-021). Each is judged by its length as
/// drawn, and after several in a row the next wall starts where the
/// first of them does, wherever the outline begins.
pub(crate) fn taken_outline(part: &RoofPart) -> Vec<Point2> {
    let n = part.edges.len();
    let drawn: Vec<Point2> = part.edges.iter().map(|e| e.start).collect();
    let mark = |i: usize| {
        let (a, b) = (drawn[i], drawn[(i + 1) % n]);
        part.edges[i].direction_rad.is_some() && (a.x - b.x).hypot(a.y - b.y) <= MARKER_LEN
    };
    (0..n)
        .map(|i| {
            let mut j = i;
            for _ in 0..n {
                let before = (j + n - 1) % n;
                if !mark(before) {
                    break;
                }
                j = before;
            }
            drawn[j]
        })
        .collect()
}

/// The first wall of each pair of walls of `part` that cross each other.
/// A wall loop that crosses itself (a bow tie, a corner dragged over the
/// opposite wall) is not a building: the core still returned a roof for it,
/// with faces of one corner and areas of no meaning, and nothing warned
/// (audit 2026-11-15 HUNTC-002, HUNTIO-009). Only a real crossing counts,
/// between corners or at one ([`corner_crossings`]): an outline that touches
/// itself and turns back, two rooms that meet at a corner (`MODEL-002`), and
/// walls that run along each other are left alone.
/// Judged on the outline the calculation takes: a direction change is no
/// wall of its own (`INP-007`).
pub fn crossing_walls(part: &RoofPart) -> Vec<usize> {
    if part.edges.len() < 4 || part.edges.iter().any(|e| !finite_point(e.start)) {
        return Vec::new();
    }
    let pts = taken_outline(part);
    let mut out = loop_crossings(&pts);
    out.extend(corner_crossings(&pts).iter().map(|c| c.0));
    out.sort_unstable();
    out.dedup();
    out
}

/// Where the closed outline `pts` crosses itself at one of its corners, as
/// the two walls there, the earlier first: a corner on another one, or on
/// another wall, where the outline goes on to the other side. No pair where
/// it turns back to the side it came from, and none where a wall of the one
/// lies on a wall of the other. O(n²).
fn corner_crossings(pts: &[Point2]) -> Vec<(usize, usize)> {
    // Corners as near as this are one: each within `CROSSING_EPS` of the
    // other's walls.
    const NEAR: f64 = 2.0 * CROSSING_EPS;
    let mut at: Vec<usize> = Vec::with_capacity(pts.len());
    for i in 0..pts.len() {
        if at.last().is_none_or(|&k| pts[k].distance(pts[i]) > NEAR) {
            at.push(i);
        }
    }
    while at.len() > 1 && pts[at[0]].distance(pts[at[at.len() - 1]]) <= NEAR {
        at.pop();
    }
    let n = at.len();
    if n < 4 {
        return Vec::new();
    }
    let p = |k: usize| pts[at[k % n]];
    // How far `q` lies to the left of the line from `a` to `b`, and along it.
    let off = |a: Point2, b: Point2, q: Point2| {
        let len = a.distance(b);
        let (u, v) = ((b.x - a.x) / len, (b.y - a.y) / len);
        let (x, y) = (q.x - a.x, q.y - a.y);
        (u * y - v * x, u * x + v * y)
    };
    let mut out = Vec::new();
    for j in 0..n {
        let (from, c, to) = (p(j + n - 1), p(j), p(j + 1));
        for i in 0..n {
            let next = (i + 1) % n;
            if i == j || next == j {
                continue;
            }
            // Corner `j` between the ends of wall `i`.
            let (a, b) = (p(i), p(next));
            let (side, along) = off(a, b, c);
            let between = along > NEAR && along < a.distance(b) - NEAR && c.distance(a) > NEAR;
            if between && side.abs() <= CROSSING_EPS && c.distance(b) > NEAR {
                let (s, t) = (off(a, b, from).0, off(a, b, to).0);
                if s.abs() > CROSSING_EPS && t.abs() > CROSSING_EPS && s * t < 0.0 {
                    out.push((at[i].min(at[j]), at[i].max(at[j])));
                }
            }
            // Corner `j` on corner `i`.
            if i > j && c.distance(a) <= NEAR {
                let ends = [p(i + n - 1), b];
                let on = |e: Point2, q: Point2| {
                    // The shorter of two walls lies on the longer one.
                    let (e, q) = if c.distance(e) < a.distance(q) {
                        (e, q)
                    } else {
                        (q, e)
                    };
                    let (side, along) = off(c, q, e);
                    along > 0.0 && side.abs() <= NEAR
                };
                if [from, to].iter().any(|&e| ends.iter().any(|&q| on(e, q))) {
                    continue;
                }
                // Whether `q` lies in the angle from `to` on, turning left, to
                // `from`: the inside of the outline there.
                let angle = |o: Point2, q: Point2| (q.y - o.y).atan2(q.x - o.x);
                let turn = |q: f64| (q - angle(c, to)).rem_euclid(std::f64::consts::TAU);
                let inside = |q: Point2| turn(angle(a, q)) < turn(angle(c, from));
                if inside(ends[0]) != inside(ends[1]) {
                    out.push((at[j], at[i]));
                }
            }
        }
    }
    out
}

/// The first edge of each pair of edges of the closed point loop `points`
/// that cross each other: the test of [`crossing_walls`] on a plain point
/// loop (a hand-drawn roof face, audit 2026-11-24 HUNT-1801). Only a proper
/// crossing counts; edges that touch at a corner or run along each other
/// are left alone. A loop of fewer than 4 points or with a point that is
/// not a finite coordinate is not checked.
pub fn crossing_edges(points: &[Point2]) -> Vec<usize> {
    if points.len() < 4 || !points.iter().all(|&p| finite_point(p)) {
        return Vec::new();
    }
    loop_crossings(points)
}

/// Whether the closed point loop `points` (a hand-drawn roof face) touches
/// or folds over itself so that its shoelace area is not the area it
/// shows (audit 2026-11-24 HUNT-1902): a bow tie whose crossing point is
/// clicked as a corner (two lobes of opposite turn, counted 0), the same
/// within 1 mm, an edge that runs back along another one, or a face whose
/// corners lie on one line. Corners within 1 mm of another corner or of an
/// edge count as touching it. The loop is cut at every touch into simple
/// loops: each must have an area (wider than 1 mm on average) and all must
/// turn the same way. Two squares that meet corner to corner, turning the
/// same way, are counted right and pass; proper crossings are
/// [`crossing_edges`]'. Repeated consecutive corners (a double click) are
/// ignored; a loop that is not finite is not checked.
pub fn folded_loop(points: &[Point2]) -> bool {
    const TOL: f64 = TOUCH;
    let Some(loop_pts) = with_touches(points) else {
        return false;
    };
    let signed = |l: &[Point2]| -> f64 {
        (0..l.len())
            .map(|i| {
                let (p, q) = (l[i], l[(i + 1) % l.len()]);
                p.x * q.y - q.x * p.y
            })
            .sum::<f64>()
            / 2.0
    };
    let longest = |l: &[Point2]| -> f64 {
        (0..l.len())
            .map(|i| l[i].distance(l[(i + 1) % l.len()]))
            .fold(0.0, f64::max)
    };
    // Cut at repeated corners until every loop is simple.
    let mut todo = vec![loop_pts];
    let mut turn = 0.0f64;
    while let Some(l) = todo.pop() {
        let m = l.len();
        let pair = (0..m).find_map(|i| {
            (i + 1..m)
                .find(|&j| l[i].distance(l[j]) < TOL)
                .map(|j| (i, j))
        });
        match pair {
            Some((i, j)) => {
                let inner: Vec<Point2> = l[i..j].to_vec();
                let outer: Vec<Point2> = l[j..].iter().chain(&l[..i]).copied().collect();
                todo.push(inner);
                todo.push(outer);
            }
            None => {
                let a = signed(&l);
                // A loop thinner than the tolerance on average folds back.
                if m < 3 || a.abs() < TOL * longest(&l) {
                    return true;
                }
                if turn != 0.0 && turn.signum() != a.signum() {
                    return true;
                }
                turn = a;
            }
        }
    }
    false
}

/// How near a corner of a hand-drawn face touches another corner or an edge
/// of it, m.
const TOUCH: f64 = 1e-3;

/// The closed point loop `points` with every corner that lies within
/// [`TOUCH`] of another edge put into that edge, so that every touch is a
/// repeated corner; repeated consecutive corners are one. `None` for a loop
/// that is not finite or has fewer than 3 corners.
fn with_touches(points: &[Point2]) -> Option<Vec<Point2>> {
    const TOL: f64 = TOUCH;
    if !points.iter().all(|&p| finite_point(p)) {
        return None;
    }
    // Consecutive corners closer than the tolerance are one corner.
    let mut pts: Vec<Point2> = Vec::with_capacity(points.len());
    for &p in points {
        if pts.last().is_none_or(|q: &Point2| q.distance(p) >= TOL) {
            pts.push(p);
        }
    }
    while pts.len() > 1 && pts[0].distance(pts[pts.len() - 1]) < TOL {
        pts.pop();
    }
    if pts.len() < 3 {
        return None;
    }
    // A corner lying on another edge (not at its ends) becomes a corner of
    // that edge too, so every touch is a repeated corner.
    let n = pts.len();
    let mut loop_pts: Vec<Point2> = Vec::with_capacity(n * 2);
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        loop_pts.push(a);
        let len2 = (b.x - a.x).powi(2) + (b.y - a.y).powi(2);
        if len2 <= 0.0 {
            continue;
        }
        let mut on: Vec<(f64, Point2)> = Vec::new();
        for (k, &c) in pts.iter().enumerate() {
            if k == i || k == (i + 1) % n || c.distance(a) < TOL || c.distance(b) < TOL {
                continue;
            }
            let t = ((c.x - a.x) * (b.x - a.x) + (c.y - a.y) * (b.y - a.y)) / len2;
            if !(0.0..=1.0).contains(&t) {
                continue;
            }
            let foot = Point2::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
            if foot.distance(c) < TOL {
                on.push((t, c));
            }
        }
        on.sort_by(|x, y| x.0.total_cmp(&y.0));
        loop_pts.extend(on.into_iter().map(|(_, c)| c));
    }
    Some(loop_pts)
}

/// Whether the closed point loop `points` (a hand-drawn roof face) runs
/// round some of its area more than once, which the shoelace then counts as
/// often: the outline walked twice, or a loop inside it that turns the same
/// way. Decided by the winding number beside the middle of every edge, cut
/// where the loop touches itself. For a loop that neither crosses nor folds
/// over itself ([`crossing_edges`], [`folded_loop`]); a loop that is not
/// finite is not checked.
pub fn covers_twice(points: &[Point2]) -> bool {
    /// Beside an edge, past the tolerance of a touch, m.
    const BESIDE: f64 = 2.0 * TOUCH;
    let Some(l) = with_touches(points) else {
        return false;
    };
    let edge = |i: usize| (l[i], l[(i + 1) % l.len()]);
    let winding = |p: Point2| -> i32 {
        (0..l.len())
            .map(|i| {
                let (a, b) = edge(i);
                let left = (b.x - a.x) * (p.y - a.y) - (p.x - a.x) * (b.y - a.y) > 0.0;
                match (a.y <= p.y, b.y <= p.y) {
                    (true, false) if left => 1,
                    (false, true) if !left => -1,
                    _ => 0,
                }
            })
            .sum()
    };
    (0..l.len()).any(|i| {
        let (a, b) = edge(i);
        let len = a.distance(b);
        let (nx, ny) = ((a.y - b.y) / len * BESIDE, (b.x - a.x) / len * BESIDE);
        let (x, y) = ((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        len > 0.0
            && [1.0, -1.0]
                .into_iter()
                .any(|s| winding(Point2::new(x + s * nx, y + s * ny)).abs() > 1)
    })
}

/// Corners of an outline this near one after the other are one corner, m:
/// the first one repeated at the end a rounding away is no side of its own.
const SAME_CORNER: f64 = 1e-6;

/// Whether the closed outline `corners` of a chimney or a roof opening
/// crosses itself: two sides that are no neighbours have a point in common,
/// where they cross or where a corner of one lies on the other (MODEL-019).
/// Decided exactly on the coordinates, by the sign of the turn (`geo`'s
/// robust predicate), unlike [`crossing_edges`], which lets a corner within
/// 1 mm of a side pass. False for what is another problem: fewer than 4
/// corners, a coordinate that is no number or out of range, or all corners
/// on one line. The work grows with the square of the corners, so an
/// outline of more than [`MAX_PART_WALLS`] is not looked at:
/// [`Project::check_limits`] refuses its job.
pub fn outline_crosses(corners: &[Point2]) -> bool {
    use geo::kernels::{Kernel, Orientation};
    use geo::{Coord, GeoNum, Intersects, Line};
    if corners.len() > MAX_PART_WALLS || !corners.iter().all(|&p| finite_point(p)) {
        return false;
    }
    let mut pts: Vec<Point2> = Vec::with_capacity(corners.len());
    for &p in corners {
        if pts.last().is_none_or(|q| q.distance(p) > SAME_CORNER) {
            pts.push(p);
        }
    }
    while pts.len() > 1 && pts[0].distance(pts[pts.len() - 1]) <= SAME_CORNER {
        pts.pop();
    }
    let n = pts.len();
    if n < 4 {
        return false;
    }
    let at = |i: usize| Coord {
        x: pts[i % n].x,
        y: pts[i % n].y,
    };
    let in_line = (2..n)
        .all(|i| <f64 as GeoNum>::Ker::orient2d(at(0), at(1), at(i)) == Orientation::Collinear);
    if in_line {
        return false;
    }
    let sides: Vec<Line<f64>> = (0..n).map(|i| Line::new(at(i), at(i + 1))).collect();
    // The first and the last side are neighbours too.
    (0..n).any(|i| {
        (i + 2..n)
            .filter(|&j| i > 0 || j + 1 < n)
            .any(|j| sides[i].intersects(&sides[j]))
    })
}

/// The walls of a footprint being drawn that cross an earlier one
/// (`walls_cross`) or run back over it (`walls_overlap`), by the index of
/// their first corner. `points` are the corners so far, the pointer's last;
/// the last wall is the one that closing now would add, from the last corner
/// to the first. While the drawing is still on one line that wall lies on the
/// others, which is no fault of it yet. The same tests as [`crossing_walls`]
/// and [`overlapping_walls`], but the later wall of a pair is named: the one
/// being drawn.
pub fn draft_faults(points: &[Point2]) -> Vec<(usize, &'static str)> {
    let n = points.len();
    if n < 3 || !points.iter().all(|&p| finite_point(p)) {
        return Vec::new();
    }
    let wall = |i: usize| (points[i], points[(i + 1) % n]);
    let long = |(a, b): (Point2, Point2)| a.distance(b) >= MIN_WALL_LENGTH;
    let at_corners = corner_crossings(points);
    let mut out = Vec::new();
    for j in 1..n {
        let closing = j == n - 1;
        if !long(wall(j)) {
            continue;
        }
        let earlier = |test: fn((Point2, Point2), (Point2, Point2)) -> bool| {
            (0..j).any(|i| long(wall(i)) && test(wall(i), wall(j)))
        };
        if earlier(walls_cross) || at_corners.iter().any(|c| c.1 == j) {
            out.push((j, "walls_cross"));
        } else if (!closing || n > 3) && earlier(walls_overlap) {
            out.push((j, "walls_overlap"));
        }
    }
    out
}

/// How far the ends of two walls lie on either side of each other's line at
/// the least for the walls to cross, m: a corner drawn nearer to a wall lies
/// on it (`MODEL-002`).
pub(crate) const CROSSING_EPS: f64 = 1e-3;

/// Whether walls `a`-`b` and `c`-`d` cross properly: the ends of each lie on
/// either side of the other. An end lying on the other wall within
/// [`CROSSING_EPS`], a shared corner too, is no crossing.
fn walls_cross((a, b): (Point2, Point2), (c, d): (Point2, Point2)) -> bool {
    let side = |a: Point2, b: Point2, c: Point2| {
        let len = a.distance(b);
        let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if len <= 0.0 || cross.abs() <= CROSSING_EPS * len {
            0
        } else if cross > 0.0 {
            1
        } else {
            -1
        }
    };
    let (s1, s2) = (side(a, b, c), side(a, b, d));
    let (s3, s4) = (side(c, d, a), side(c, d, b));
    s1 * s2 < 0 && s3 * s4 < 0
}

/// Whether walls `a`-`b` and `c`-`d` lie on each other along more than 1 mm.
fn walls_overlap((a, b): (Point2, Point2), (c, d): (Point2, Point2)) -> bool {
    const TOL: f64 = 1e-3;
    let len = a.distance(b);
    let (ux, uy) = ((b.x - a.x) / len, (b.y - a.y) / len);
    // Distance of a point from the line a-b and its position along it.
    let off = |p: Point2| ((p.x - a.x) * uy - (p.y - a.y) * ux).abs();
    let along = |p: Point2| (p.x - a.x) * ux + (p.y - a.y) * uy;
    if off(c) > TOL || off(d) > TOL {
        return false;
    }
    let (lo, hi) = {
        let (s, t) = (along(c), along(d));
        (s.min(t), s.max(t))
    };
    lo.max(0.0) + TOL < hi.min(len)
}

pub(super) fn loop_crossings(pts: &[Point2]) -> Vec<usize> {
    let n = pts.len();
    let seg = |i: usize| (pts[i], pts[(i + 1) % n]);
    (0..n)
        .filter(|&i| {
            // Neighbours share a corner.
            (i + 2..n).any(|j| (j + 1) % n != i && walls_cross(seg(i), seg(j)))
        })
        .collect()
}

/// A direction marker shorter than this is a point to the check of
/// walls on each other, m (the core's own limit is [`MARKER_LEN`]).
pub(crate) const MARKER_SNAP: f64 = 0.005;

/// The later wall of each pair of walls of `part` that lie on each other
/// along more than 1 mm: an outline that runs round the building twice,
/// or a wall drawn back over another one. The core still returned a roof
/// for it, each face twice and no eave (audit 2026-11-21 HUNT-106).
/// Walls that only touch, at a wall or at a corner (two wings meeting
/// corner to corner, which the core calculates, HUNT-202), that continue
/// one another in a line, or that run side by side apart (a second lap a
/// centimetre inside the first is two walls, not one) are left alone.
/// Direction markers (zero-length walls with a direction) are skipped on
/// their own, not with the whole part (HUNT-201). Parts with imported
/// wall records are checked too (HUNT-302): of 3102 parts in 2670 DACAD
/// files, none has walls on each other.
pub fn overlapping_walls(part: &RoofPart) -> Vec<usize> {
    let n = part.edges.len();
    if n < 4 || part.edges.iter().any(|e| !finite_point(e.start)) {
        return Vec::new();
    }
    // A marker a few millimetres long is taken as a point, or the
    // wall after it runs those millimetres back over the wall before it
    // (sample HPS01 without its wall records, HUNT-304).
    let mut pts: Vec<Point2> = part.edges.iter().map(|e| e.start).collect();
    for i in 0..n {
        let j = (i + 1) % n;
        let d = pts[i].distance(pts[j]);
        if part.edges[i].direction_rad.is_some() && d > 0.0 && d < MARKER_SNAP {
            pts[j] = pts[i];
        }
    }
    // The walls with a length, by their index in `part.edges`; markers
    // and walls of no length (reported as `zero_length_wall`) are left out.
    let walls: Vec<(usize, Point2, Point2)> = (0..n)
        .map(|i| (i, pts[i], pts[(i + 1) % n]))
        .filter(|&(_, a, b)| a.distance(b) >= MIN_WALL_LENGTH)
        .collect();
    if walls.len() < 3 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (k, &(j, c, d)) in walls.iter().enumerate().skip(1) {
        let on_top = walls[..k]
            .iter()
            .any(|&(_, a, b)| walls_overlap((a, b), (c, d)));
        if on_top {
            out.push(j);
        }
    }
    out
}

impl Problem {
    fn of(item: ProblemItem, index: usize, code: &'static str) -> Problem {
        Problem {
            item,
            index,
            edge: None,
            code,
        }
    }
}
