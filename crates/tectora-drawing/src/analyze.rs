//! Finding dimension chains and tracing outlines on a sheet.
//!
//! A model reads a dimension's digits well but places points on an image only
//! roughly. These helpers take the exact geometry from the vector lines:
//! [`PageContent::dimensions`] finds the dimension lines and the marks on
//! them (extension lines or ticks), so every dimension's drawn length is
//! known without placing any point; [`PageContent::trace`] snaps a polygon
//! given roughly (e.g. read off the grid of a rendered crop) to the drawn
//! corners.

use serde::Serialize;

use crate::{
    Joined, PageContent, RectMm, Segment, along_one_line, clearly_wider, direction, dist,
    intersect, merge_collinear, round, seg_point_dist,
};

/// Shortest dimension line considered, sheet mm.
const MIN_DIM_LINE_MM: f64 = 4.0;
/// Marks (extension lines, ticks) are between these lengths, sheet mm.
const MARK_MIN_MM: f64 = 1.2;
pub(crate) const MARK_MAX_MM: f64 = 25.0;
/// A mark that ends this close to the dimension line touches it, sheet mm.
const TOUCH_MM: f64 = 0.35;
/// A line that crosses another at a smaller angle is no mark on it, degrees.
const MIN_MARK_DEG: f64 = 25.0;
/// Marks closer than this along the line are one mark, sheet mm.
const SAME_MARK_MM: f64 = 0.4;
/// A line that meets another at this angle or more stands square on it, as
/// extension lines do; the slashes of a dimension are slanted. Degrees.
const SQUARE_DEG: f64 = 75.0;
/// Strokes of a dimension's text are shorter than this, sheet mm.
const TEXT_MM: f64 = 4.0;
/// An extension line over [`MARK_MAX_MM`] runs over its dimension line by at
/// most this, sheet mm.
const OVERRUN_MM: f64 = 3.0;
/// The narrowest pen of a wall in section, sheet mm: dimension lines are
/// narrow lines of 0.13 to 0.35 mm (ISO 128).
const WIDE_PEN_MM: f64 = 0.45;
/// Places named in [`DimensionChain::possible_marks`] at most.
const MAX_POSSIBLE_MARKS: usize = 10;
/// Shortest dimension between two marks, sheet mm.
const MIN_SPAN_MM: f64 = 1.0;
/// Pieces of a line at most this far apart are the dashes of one, sheet mm.
const DASH_GAP_MM: f64 = 3.0;
/// Dashes of one line, and the gaps between them, differ by less, sheet mm.
const DASH_TOL_MM: f64 = 0.15;
/// So many pieces in a row make a dashed line.
const MIN_DASHES: usize = 5;
/// Most chains returned.
pub const MAX_CHAINS: usize = 400;
/// A traced edge counts as on a drawn line within this distance, mm.
const EDGE_ON_LINE_MM: f64 = 0.3;
/// Most lines looked at for dimensions in one call.
const MAX_LINES: usize = 60_000;

/// One dimension: the part of a dimension line between two marks.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Dimension {
    pub from: [f64; 2],
    pub to: [f64; 2],
    /// Where the dimension text normally sits (the middle of the span).
    pub mid: [f64; 2],
    pub sheet_mm: f64,
}

/// A dimension line with its marks, split into dimensions.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct DimensionChain {
    /// Direction of the line on the sheet, degrees in [0, 180).
    pub angle_deg: f64,
    /// First and last mark.
    pub from: [f64; 2],
    pub to: [f64; 2],
    /// Total length from the first to the last mark, sheet mm.
    pub sheet_mm: f64,
    pub dimensions: Vec<Dimension>,
    /// The line and its outer marks close a box with a fourth line of the same
    /// pen: a dimension of an edge drawn with its pen looks like that, and so
    /// does a chimney. Or all three are drawn with a wide pen, as walls are.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub possible_box_side: bool,
    /// Where another line meets the chain square on, but not as its marks do:
    /// a mark drawn otherwise, which divides a dimension, or a line that only
    /// passes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub possible_marks: Vec<[f64; 2]>,
}

/// What [`PageContent::find_dimensions`] found and what it looked at, so an
/// empty list can be explained.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct DimensionSearch {
    pub chains: Vec<DimensionChain>,
    /// Lines long enough to be a dimension line (4 mm and more).
    pub candidate_lines: usize,
    /// Of the candidate lines, those with fewer than two marks: extension lines or ticks of
    /// 1.2 to 25 mm that cross the line or end on it.
    pub lines_without_marks: usize,
    /// Of the lines without marks, those that are no mark of a chain found
    /// either: walls, and dimensions whose marks were not recognised.
    pub unlisted_lines: usize,
    /// Of the candidate lines, those crossed by a hatch or tile pattern.
    pub pattern_lines: usize,
    /// Of the candidate lines, the sides of a closed box drawn with a wide pen
    /// (a wall in section), which are left out. See
    /// [`DimensionChain::possible_box_side`] for those of a thin one.
    pub box_sides: usize,
    /// More than [`MAX_CHAINS`] chains were found, or the region has more
    /// lines than are looked at (its shortest were left out).
    pub truncated: bool,
}

/// Why a line carries no chain.
#[derive(Clone, Copy, Debug, PartialEq)]
enum NoChain {
    TooFewMarks,
    Pattern,
    BoxSide,
}

/// A chain with what is needed to compare it with the others.
struct Found {
    chain: DimensionChain,
    /// Its dimension line, by its index.
    line: usize,
    /// Distance of its line from the origin, mm.
    offset: f64,
    /// How many places are marked on the line.
    places: usize,
    /// Its marks, by their index.
    marks: Vec<usize>,
    /// How far its line runs on past its outer marks, mm.
    overhang: f64,
}

/// A polygon snapped to the drawing.
#[derive(Clone, Debug, Serialize)]
pub struct Trace {
    /// Corners on the sheet, mm.
    pub points: Vec<[f64; 2]>,
    /// Whether each corner snapped to a drawn corner or line crossing.
    pub snapped: Vec<bool>,
    /// Edge i runs from point i to point i + 1 (the last one closes the polygon).
    pub edges_sheet_mm: Vec<f64>,
    /// Edge directions on the sheet, degrees in [0, 180).
    pub edges_angle_deg: Vec<f64>,
    /// Enclosed area on the sheet, mm².
    pub area_sheet_mm2: f64,
    /// Share (0–1) of each edge that lies on drawn lines; see
    /// [`PageContent::drawn_share`].
    pub edges_drawn: Vec<f64>,
}

fn angle_of(a: [f64; 2], b: [f64; 2]) -> f64 {
    let ang = (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees();
    ang.rem_euclid(180.0)
}

/// Smallest angle between two undirected directions, degrees in [0, 90].
fn angle_between(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(180.0);
    d.min(180.0 - d)
}

impl PageContent {
    /// Dimension chains that touch `region`: lines with at least two marks
    /// (extension lines or ticks of one kind) touching or crossing them, each
    /// with all its marks, also those outside the region.
    pub fn dimensions(&self, region: Option<RectMm>) -> Vec<DimensionChain> {
        self.find_dimensions(region).chains
    }

    /// [`PageContent::dimensions`] with the counts that tell why a list is
    /// empty or short.
    pub fn find_dimensions(&self, region: Option<RectMm>) -> DimensionSearch {
        let mut search = DimensionSearch::default();
        let lines = merge_collinear(self.segments.clone());
        // A chain of the region can have marks outside it, and these can go on
        // to another dimension: first the lines of the region, then those.
        let here: Vec<bool> = (lines.iter())
            .map(|s| region.is_none_or(|r| r.touches(s)))
            .collect();
        let needed = match region {
            Some(_) => beside(&lines, &beside(&lines, &here)),
            None => here.clone(),
        };
        let mut lines: Vec<(u8, Segment)> = (lines.into_iter().zip(here.iter().zip(needed)))
            .map(|(s, (here, needed))| (if *here { 0 } else { 2 - u8::from(needed) }, s))
            .collect();
        lines.sort_by(|(i, a), (j, b)| i.cmp(j).then(b.length().total_cmp(&a.length())));
        let in_region = lines.partition_point(|l| l.0 == 0);
        let needed = lines.partition_point(|l| l.0 < 2);
        search.truncated = needed > MAX_LINES;
        lines.truncate(MAX_LINES);
        let lines: Vec<Segment> = lines.into_iter().map(|l| l.1).collect();
        let ends = Ends::new(&lines);
        let dashes = dashes(&lines, &ends);
        let sheet = Lines::new(&lines, &ends, &dashes);

        let candidates: Vec<usize> = (0..needed.min(lines.len()))
            .filter(|&i| !dashes[i] && lines[i].length() >= MIN_DIM_LINE_MM)
            .collect();
        search.candidate_lines = candidates.iter().filter(|&&l| l < in_region).count();
        let mut read: Vec<Result<Found, NoChain>> = (candidates.iter())
            .map(|&l| sheet.chain_on(l, &sheet.marks_on(l), None))
            .collect();
        // Extension lines that run on to another dimension cross a line that
        // those of its own may end on, and they can be long.
        let mut marked = vec![0usize; lines.len()];
        for c in read.iter().flatten() {
            c.marks.iter().for_each(|&m| marked[m] += 1);
        }
        let of_chains = (lines.iter().zip(&marked)).filter(|(_, n)| **n > 0);
        let of_chains: Vec<Segment> = of_chains.map(|(s, _)| *s).collect();
        let index = GridIndex::new(&of_chains, CELL_MM);
        let sheet = sheet.with_passing(&marked);
        for (&l, was) in candidates.iter().zip(&mut read) {
            let crosses = |k: &usize| intersect(&of_chains[*k], &lines[l]).is_some();
            if !index.near(&lines[l]).iter().any(crosses) {
                continue;
            }
            let marks = sheet.marks_on(l);
            if !marks.iter().any(|m| m.side == 0 && marked[m.line] > 0) {
                continue;
            }
            let own = |m: usize| was.as_ref().is_ok_and(|c| c.marks.contains(&m));
            let runs_on = |m: usize| marked[m] > usize::from(own(m));
            if let Ok(c) = sheet.chain_on(l, &marks, Some(&runs_on)) {
                *was = Ok(c);
            }
        }
        let mut chains: Vec<Found> = Vec::new();
        let mut unmarked: Vec<usize> = Vec::new();
        for (l, c) in candidates.into_iter().zip(read) {
            match c {
                Ok(c) => chains.push(c),
                Err(_) if l >= in_region => {}
                Err(NoChain::TooFewMarks) => unmarked.push(l),
                Err(NoChain::Pattern) => search.pattern_lines += 1,
                Err(NoChain::BoxSide) => search.box_sides += 1,
            }
        }
        without_extension_lines(&mut chains);
        chains.retain(|c| c.line < in_region);
        search.lines_without_marks = unmarked.len();
        // A doubled line (or a line drawn twice) gives the same chain twice:
        // keep the one with more marks. Chains that can be the side of a box
        // come last, so that a pattern of boxes does not fill the list.
        chains.sort_by_key(|c| (c.chain.possible_box_side, std::cmp::Reverse(c.places)));
        let mut kept: Vec<Found> = Vec::new();
        let mut close_by: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
        for c in chains {
            if c.chain.possible_box_side && kept.len() >= MAX_CHAINS {
                search.truncated = true;
                break;
            }
            let place = Ends::cell([2.0 * c.chain.angle_deg, 2.0 * c.offset]);
            let close = around(place).filter_map(|p| close_by.get(&p)).flatten();
            let dup = close.map(|&k| &kept[k]).any(|k| {
                angle_between(k.chain.angle_deg, c.chain.angle_deg) < 0.5
                    && (k.offset - c.offset).abs() < 0.5
                    && overlap(&k.chain, &c.chain) > 0.8
            });
            if !dup {
                close_by.entry(place).or_default().push(kept.len());
                kept.push(c);
            }
        }
        let used: std::collections::HashSet<usize> =
            kept.iter().flat_map(|c| c.marks.iter().copied()).collect();
        search.unlisted_lines = unmarked.iter().filter(|l| !used.contains(l)).count();
        let mut out: Vec<DimensionChain> = kept.into_iter().map(|c| c.chain).collect();
        out.sort_by(|a, b| {
            let ka = (round(a.from[1].min(a.to[1]), 0), a.from[0].min(a.to[0]));
            let kb = (round(b.from[1].min(b.to[1]), 0), b.from[0].min(b.to[0]));
            ka.0.total_cmp(&kb.0).then(ka.1.total_cmp(&kb.1))
        });
        search.truncated |= out.len() > MAX_CHAINS;
        out.truncate(MAX_CHAINS);
        search.chains = out;
        search
    }

    /// Snaps each of `points` (sheet mm) to the drawing within `snap_mm` and
    /// measures the closed polygon. A corner snaps first to the crossing of
    /// drawn lines that run along its two edges (so hatching and patterns
    /// near the corner do not pull it off), otherwise to the nearest drawn
    /// corner or line crossing.
    pub fn trace(&self, points: &[[f64; 2]], snap_mm: f64) -> Trace {
        let n = points.len();
        let snapped: Vec<Option<[f64; 2]>> = (0..n)
            .map(|i| {
                let p = points[i];
                let before = points[(i + n - 1) % n];
                let after = points[(i + 1) % n];
                let corner = if n >= 3 {
                    self.snap_corner(p, before, after, snap_mm)
                } else {
                    None
                };
                corner.or_else(|| self.snap(p, snap_mm))
            })
            .collect();
        let pts: Vec<[f64; 2]> = points
            .iter()
            .zip(&snapped)
            .map(|(&p, s)| s.unwrap_or(p))
            .collect();
        let n = pts.len();
        let mut edges = Vec::with_capacity(n);
        let mut angles = Vec::with_capacity(n);
        let mut drawn = Vec::with_capacity(n);
        let mut area2 = 0.0;
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            edges.push(round(dist(a, b), 3));
            angles.push(round(angle_of(a, b), 2));
            drawn.push(round(self.drawn_share(a, b, EDGE_ON_LINE_MM), 2));
            area2 += a[0] * b[1] - b[0] * a[1];
        }
        Trace {
            points: pts
                .iter()
                .map(|p| [round(p[0], 3), round(p[1], 3)])
                .collect(),
            snapped: snapped.iter().map(Option::is_some).collect(),
            edges_sheet_mm: edges,
            edges_angle_deg: angles,
            area_sheet_mm2: round(area2.abs() / 2.0, 2),
            edges_drawn: drawn,
        }
    }
}

/// Fraction of the shorter chain covered by the other one.
fn overlap(a: &DimensionChain, b: &DimensionChain) -> f64 {
    let r = a.angle_deg.to_radians();
    let (dx, dy) = (r.cos(), r.sin());
    let t = |p: [f64; 2]| p[0] * dx + p[1] * dy;
    let (a0, a1) = minmax(t(a.from), t(a.to));
    let (b0, b1) = minmax(t(b.from), t(b.to));
    let inter = (a1.min(b1) - a0.max(b0)).max(0.0);
    let shorter = (a1 - a0).min(b1 - b0).max(1e-9);
    inter / shorter
}

fn minmax(a: f64, b: f64) -> (f64, f64) {
    if a <= b { (a, b) } else { (b, a) }
}

/// Which of `lines` come within a cell of one that is `chosen`.
fn beside(lines: &[Segment], chosen: &[bool]) -> Vec<bool> {
    let endless = |s: &Segment| s.length() > MAX_CELLS * CELL_MM;
    let chosen = || {
        (lines.iter().zip(chosen))
            .filter(|(_, c)| **c)
            .map(|(s, _)| s)
    };
    if chosen().any(endless) {
        return vec![true; lines.len()];
    }
    let mut cells = std::collections::HashSet::new();
    chosen().for_each(|s| cells_along(s, CELL_MM, |c| _ = cells.insert(c)));
    let near = |s: &Segment| {
        let mut near = endless(s);
        if !near {
            cells_along(s, CELL_MM, |c| near |= cells.contains(&c));
        }
        near
    };
    lines.iter().map(near).collect()
}

/// A line that meets a dimension line as a mark does.
struct Mark {
    /// Its index in the list of lines.
    line: usize,
    /// Where it meets the line, and how far along the line that is, mm.
    at: [f64; 2],
    t: f64,
    angle: f64,
    /// It stands square on the line, as an extension line does.
    square: bool,
    /// 0: it crosses the line; ±1: it ends on it and leaves it to this side.
    side: i8,
    /// How far it reaches to the side -1 and to the side +1, mm.
    reach: [f64; 2],
    /// Where it ends away from the line, when it ends on it.
    far: [f64; 2],
}

impl Mark {
    fn ends_here(&self) -> bool {
        self.side != 0
    }

    /// Longer than the strokes of a text and square: an extension line, if
    /// it is a mark at all.
    fn is_extension(&self) -> bool {
        self.square && self.reach[0].max(self.reach[1]) >= TEXT_MM
    }
}

/// Takes the chains off that lie on an extension line: where it crosses
/// stacked dimensions, their lines and slashes mark it as it marks them. But a
/// dimension line ends at its outer marks, and an extension line runs on to
/// the edge it starts from.
fn without_extension_lines(chains: &mut Vec<Found>) {
    let ends_at_marks = |c: &Found| c.overhang <= OVERRUN_MM;
    let marks = |c: &Found| -> Vec<[f64; 2]> {
        let dims = c.chain.dimensions.iter();
        dims.flat_map(|d| [d.from, d.to]).collect()
    };
    type Marked = ([f64; 2], f64);
    let mut at: std::collections::HashMap<(i64, i64), Vec<Marked>> = Default::default();
    for c in chains.iter().filter(|c| ends_at_marks(c)) {
        for p in marks(c) {
            let here = at.entry(Ends::cell(p)).or_default();
            here.push((p, c.chain.angle_deg));
        }
    }
    let crossed = |p: [f64; 2], angle: f64| {
        around(Ends::cell(p))
            .filter_map(|cell| at.get(&cell))
            .flatten()
            .any(|&(q, a)| dist(p, q) < SAME_MARK_MM && angle_between(a, angle) >= MIN_MARK_DEG)
    };
    chains.retain(|c| {
        ends_at_marks(c) || !marks(c).into_iter().all(|p| crossed(p, c.chain.angle_deg))
    });
}

/// A cell and those next to it.
fn around((x, y): (i64, i64)) -> impl Iterator<Item = (i64, i64)> {
    let near = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j)));
    near.map(move |(i, j)| (x.saturating_add(i), y.saturating_add(j)))
}

/// The lines looked at, with those that can be marks by where they lie.
struct Lines<'a> {
    lines: &'a [Segment],
    ends: &'a Ends<'a>,
    dashes: &'a [bool],
    /// Long lines that are marks also where they run on.
    passing: Vec<bool>,
    /// The line of each entry of `index`.
    marks: Vec<usize>,
    index: GridIndex,
}

impl<'a> Lines<'a> {
    /// `dashes` are no marks.
    fn new(lines: &'a [Segment], ends: &'a Ends<'a>, dashes: &'a [bool]) -> Self {
        Self::build(lines, ends, dashes, vec![false; lines.len()])
    }

    /// The same with the long lines that mark one line already.
    fn with_passing(&self, marked: &[usize]) -> Self {
        let passing = marked.iter().map(|n| *n > 0).collect();
        Self::build(self.lines, self.ends, self.dashes, passing)
    }

    fn build(
        lines: &'a [Segment],
        ends: &'a Ends<'a>,
        dashes: &'a [bool],
        passing: Vec<bool>,
    ) -> Self {
        let (mut marks, mut parts) = (Vec::new(), Vec::new());
        for (i, s) in lines.iter().enumerate().filter(|(i, _)| !dashes[*i]) {
            let len = s.length();
            if len < MARK_MIN_MM {
                continue;
            }
            if len <= MARK_MAX_MM || passing[i] {
                marks.push(i);
                parts.push(*s);
                continue;
            }
            // A longer one marks a line only close to its end.
            let k = (OVERRUN_MM + TOUCH_MM) / len;
            for (a, b) in [(s.a, s.b), (s.b, s.a)] {
                let b = [a[0] + k * (b[0] - a[0]), a[1] + k * (b[1] - a[1])];
                marks.push(i);
                parts.push(Segment { a, b, ..*s });
            }
        }
        Lines {
            lines,
            ends,
            dashes,
            passing,
            marks,
            index: GridIndex::new(&parts, CELL_MM),
        }
    }

    /// The lines that touch or cross line `l` as a mark does.
    fn marks_on(&self, l: usize) -> Vec<Mark> {
        let on = &self.lines[l];
        let len = on.length();
        let (dx, dy) = ((on.b[0] - on.a[0]) / len, (on.b[1] - on.a[1]) / len);
        let line_angle = angle_of(on.a, on.b);
        let across = |p: [f64; 2]| (p[1] - on.a[1]) * dx - (p[0] - on.a[0]) * dy;
        let mut out = Vec::new();
        for k in self.index.near(on) {
            let line = self.marks[k];
            let m = &self.lines[line];
            let angle = angle_of(m.a, m.b);
            let turn = angle_between(angle, line_angle);
            if line == l || turn < MIN_MARK_DEG {
                continue;
            }
            let (sa, sb) = (across(m.a), across(m.b));
            let nearer = sa.abs().min(sb.abs());
            let crosses = sa * sb <= 0.0;
            let ends_here = nearer <= TOUCH_MM;
            if !crosses && !ends_here {
                continue;
            }
            let (close, far) = if sa.abs() < sb.abs() {
                (m.a, m.b)
            } else {
                (m.b, m.a)
            };
            let p = if crosses {
                let k = sa / (sa - sb);
                [
                    m.a[0] + k * (m.b[0] - m.a[0]),
                    m.a[1] + k * (m.b[1] - m.a[1]),
                ]
            } else {
                close
            };
            let t = (p[0] - on.a[0]) * dx + (p[1] - on.a[1]) * dy;
            if t < -TOUCH_MM || t > len + TOUCH_MM {
                continue;
            }
            if m.length() > MARK_MAX_MM && nearer > OVERRUN_MM && !self.passing[line] {
                continue;
            }
            out.push(Mark {
                line,
                at: p,
                t,
                angle,
                square: turn >= SQUARE_DEG,
                side: if ends_here {
                    across(far).signum() as i8
                } else {
                    0
                },
                reach: [-sa.min(sb).min(0.0), sa.max(sb).max(0.0)],
                far,
            });
        }
        out
    }

    /// The chain on line `l`, which `found` meet. `runs_on` tells of a mark
    /// whether it marks another line too.
    fn chain_on(
        &self,
        l: usize,
        found: &[Mark],
        runs_on: Option<&dyn Fn(usize) -> bool>,
    ) -> Result<Found, NoChain> {
        let on = &self.lines[l];
        let pen = |m: &Mark| self.lines[m.line].width;
        let is_long = |m: &Mark| self.lines[m.line].length() > MARK_MAX_MM;
        let alike = |a: &Mark, b: &Mark| same_pen(pen(a), pen(b));
        let same_reach = |a: &Mark, b: &Mark| {
            (0..2).any(|side| (a.reach[side] - b.reach[side]).abs() <= TOUCH_MM)
        };
        // Of one pen, and ending at the line in the same way.
        let ends_as = |m: &Mark, k: &Mark| {
            let same_end = |s: usize| {
                let short = m.reach[s] <= OVERRUN_MM && m.reach[s] <= m.reach[1 - s];
                short && (m.reach[s] - k.reach[s]).abs() <= TOUCH_MM
            };
            k.square
                && alike(m, k)
                && m.ends_here() == k.ends_here()
                && angle_between(m.angle, k.angle) <= 6.0
                && (same_end(0) || same_end(1))
        };
        // The marks of a chain are of one kind: extension lines from one
        // side, or slashes of one pen, slant and size that cross the line. Strokes
        // of the dimension's text touch the line from the other side, and
        // other lines cross it at other angles. Take the largest group.
        let mut group: Vec<&Mark> = Vec::new();
        // A hatch can cross a line a thousand times: one of each kind will do.
        let mut tried = std::collections::HashSet::new();
        let mut first = |m: &Mark| {
            let fine = |v: f64| (v * 100.0).round() as i64;
            let size = [pen(m), m.reach[0], m.reach[1]].map(fine);
            let size = (!m.square || is_long(m)).then_some(size);
            tried.insert((m.side, m.square, fine(m.angle), size))
        };
        for k in found.iter().filter(|m| !is_long(m)) {
            if !first(k) {
                continue;
            }
            let of_its_kind = |m: &&Mark| {
                !is_long(m)
                    && m.side == k.side
                    && angle_between(m.angle, k.angle) <= 6.0
                    && (k.square || alike(m, k) && same_reach(m, k))
            };
            let like: Vec<&Mark> = found.iter().filter(of_its_kind).collect();
            if like.len() > group.len() {
                group = like;
            }
        }
        // Extension lines that run on to another dimension cross this line,
        // where those of its own may end.
        if let Some(runs_on) = runs_on {
            for side in [-1, 0, 1] {
                let mine = |m: &&Mark| {
                    let passes = m.side == 0 && runs_on(m.line);
                    m.is_extension() && (passes || m.side == side && !is_long(m))
                };
                let both: Vec<&Mark> = found.iter().filter(mine).collect();
                if places(&both).len() > places(&group).len() {
                    group = both;
                }
            }
        }
        // All long: they run over the line by one little piece, which walls
        // do not, and the line ends at the outer ones.
        if places(&group).len() < 2 {
            let over = |m: &&Mark| m.square && m.side == 0;
            for k in found.iter().filter(over) {
                if is_long(k) && !first(k) {
                    continue;
                }
                let like = found.iter().filter(over);
                let like: Vec<&Mark> = like.filter(|m| ends_as(m, k)).collect();
                let at = places(&like);
                if at.len() >= 2 && at[0].max(on.length() - at[at.len() - 1]) <= OVERRUN_MM {
                    group = like;
                    break;
                }
            }
        }
        // A longer line is a mark where short ones are marks already and it
        // ends at the line exactly as one of them, in the same pen.
        if places(&group).len() >= 2 {
            let long = found.iter().filter(|m| is_long(m) && m.square);
            let more: Vec<&Mark> = long
                .filter(|m| group.iter().any(|k| ends_as(m, k)))
                .collect();
            group.extend(more);
        }
        let best = places(&group);
        if best.len() < 2 || self.is_outline_edge(l, &group) {
            return Err(NoChain::TooFewMarks);
        }
        self.chain_at(l, &best, &group, found, on)
    }

    /// The chain on line `l` with its marks at `best`.
    fn chain_at(
        &self,
        l: usize,
        best: &[f64],
        group: &[&Mark],
        found: &[Mark],
        on: &Segment,
    ) -> Result<Found, NoChain> {
        let len = on.length();
        let (dx, dy) = ((on.b[0] - on.a[0]) / len, (on.b[1] - on.a[1]) / len);
        let at = |t: f64| [on.a[0] + t * dx, on.a[1] + t * dy];
        let mut dims = Vec::new();
        for w in best.windows(2) {
            let span = w[1] - w[0];
            if span < MIN_SPAN_MM {
                continue;
            }
            let (f, t) = (at(w[0]), at(w[1]));
            dims.push(Dimension {
                from: [round(f[0], 2), round(f[1], 2)],
                to: [round(t[0], 2), round(t[1], 2)],
                mid: [round((f[0] + t[0]) / 2.0, 2), round((f[1] + t[1]) / 2.0, 2)],
                sheet_mm: round(span, 3),
            });
        }
        if dims.is_empty() {
            return Err(NoChain::TooFewMarks);
        }
        if is_pattern(&dims) {
            return Err(NoChain::Pattern);
        }
        let far_ends = |end: f64| {
            let there = move |m: &&Mark| m.ends_here() && (m.t - end).abs() <= TOUCH_MM;
            found.iter().filter(there).map(|m| m.far)
        };
        let opposite =
            far_ends(0.0).find_map(|p| far_ends(len).find_map(|q| self.ends.joined(p, q, on)));
        if let Some(opposite) = opposite
            && best.len() == 2
            && self.ends.is_wide(on)
            && !(self.turns_off(opposite, group) && !self.turns_off(l, group))
        {
            return Err(NoChain::BoxSide);
        }
        // Three walls in a row look like a dimension line and its marks.
        let walls = best.len() == 2
            && self.ends.is_wide(on)
            && (group.iter()).all(|m| {
                m.ends_here()
                    && m.t.min(len - m.t) <= TOUCH_MM
                    && same_pen(self.lines[m.line].width, on.width)
            });
        let (first, last) = (best[0], best[best.len() - 1]);
        let mut others: Vec<f64> = (found.iter())
            .filter(|m| m.is_extension() && m.t > first && m.t < last)
            .map(|m| m.t)
            .filter(|t| best.iter().all(|b| (b - t).abs() >= MIN_SPAN_MM))
            .collect();
        others.sort_by(f64::total_cmp);
        others.dedup_by(|a, b| (*a - *b).abs() < SAME_MARK_MM);
        others.truncate(MAX_POSSIBLE_MARKS);
        let (f, t) = (at(first), at(last));
        Ok(Found {
            chain: DimensionChain {
                angle_deg: round(angle_of(on.a, on.b), 2),
                from: [round(f[0], 2), round(f[1], 2)],
                to: [round(t[0], 2), round(t[1], 2)],
                sheet_mm: round(dist(f, t), 3),
                dimensions: dims,
                possible_box_side: opposite.is_some() || walls,
                possible_marks: (others.iter())
                    .map(|&t| at(t).map(|v| round(v, 2)))
                    .collect(),
            },
            line: l,
            offset: on.a[1] * dx - on.a[0] * dy,
            places: best.len(),
            marks: group.iter().map(|m| m.line).collect(),
            overhang: first.max(len - last),
        })
    }

    /// Whether `l` is an edge that extension lines start from, not the line
    /// they lead to: they only end on it, and at its end the outline goes on,
    /// straight in another pen, or round a corner in its own, which is not
    /// that of the marks. A dimension line ends free.
    fn is_outline_edge(&self, l: usize, marks: &[&Mark]) -> bool {
        let on = &self.lines[l];
        if !marks.iter().all(|m| m.ends_here()) {
            return false;
        }
        let other_pen = |m: &&Mark| !same_pen(self.lines[m.line].width, on.width);
        let goes_on = |k: usize| {
            let s = &self.lines[k];
            angle_between(s.angle_deg(), on.angle_deg()) < 1.0 && s.length() >= MARK_MIN_MM
        };
        marks.iter().all(other_pen) && self.turns_off(l, marks)
            || [on.a, on.b]
                .iter()
                .any(|&p| self.ends.at(p).any(|k| k != l && goes_on(k)))
    }

    /// Whether a line of its own pen that is none of `marks` ends at an end
    /// of `l` in another direction.
    fn turns_off(&self, l: usize, marks: &[&Mark]) -> bool {
        let on = &self.lines[l];
        let turns = |k: usize| {
            let s = &self.lines[k];
            k != l
                && s.length() >= MIN_DIM_LINE_MM
                && same_pen(s.width, on.width)
                && angle_between(s.angle_deg(), on.angle_deg()) >= MIN_MARK_DEG
                && marks.iter().all(|m| m.line != k)
        };
        [on.a, on.b].iter().any(|&p| self.ends.at(p).any(turns))
    }
}

/// The places of marks along their line, in order.
fn places(marks: &[&Mark]) -> Vec<f64> {
    let mut at: Vec<f64> = marks.iter().map(|m| m.t).collect();
    at.sort_by(f64::total_cmp);
    at.dedup_by(|a, b| (*a - *b).abs() < SAME_MARK_MM);
    at
}

fn same_pen(a: f64, b: f64) -> bool {
    !clearly_wider(a, b) && !clearly_wider(b, a)
}

/// Many equal short spans are a hatch or tile pattern crossing a line,
/// not a dimension chain.
fn is_pattern(dims: &[Dimension]) -> bool {
    if dims.len() < 8 {
        return false;
    }
    let mut spans: Vec<f64> = dims.iter().map(|d| d.sheet_mm).collect();
    spans.sort_by(f64::total_cmp);
    let median = spans[spans.len() / 2];
    let alike = spans
        .iter()
        .filter(|s| (*s - median).abs() <= median * 0.05)
        .count();
    // Tiles drawn in plan give a dozen and more marks a few mm apart.
    alike * 10 >= spans.len() * 7 || (spans.len() >= 12 && median < 5.0)
}

/// Which of `lines` are strokes of a line written stroke by stroke, as some
/// programs write dashed and dash-dotted lines: they divide no dimension and
/// are none. Such strokes repeat: in one pen and one row, with one gap and one
/// or two lengths. A wall broken by windows, with the extension line at its
/// corner, lies in a row too, but repeats nothing. The extension lines of
/// dimensions stacked at one distance do, but each crosses a dimension line
/// at the same place of its own, and dashes meet lines anywhere.
fn dashes(lines: &[Segment], ends: &Ends<'_>) -> Vec<bool> {
    let mut dash = vec![false; lines.len()];
    let pieces: Vec<usize> = (0..lines.len())
        .filter(|&i| !lines[i].dashed && lines[i].length() <= MARK_MAX_MM)
        .collect();
    let segs: Vec<Segment> = pieces.iter().map(|&i| lines[i]).collect();
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for row in along_one_line(&segs) {
        if row.len() < MIN_DASHES {
            continue;
        }
        let (dx, dy) = direction(&segs[row[0]]);
        let along = |p: [f64; 2]| p[0] * dx + p[1] * dy;
        let mut row: Vec<(f64, f64, usize)> = (row.iter().map(|&k| (&segs[k], pieces[k])))
            .map(|(s, i)| {
                let (from, to) = minmax(along(s.a), along(s.b));
                (from, to, i)
            })
            .collect();
        row.sort_by(|a, b| lines[a.2].width.total_cmp(&lines[b.2].width));
        for pen in row.chunk_by_mut(|a, b| !clearly_wider(lines[b.2].width, lines[a.2].width)) {
            pen.sort_by(|a, b| a.0.total_cmp(&b.0));
            for near in pen.chunk_by(|a, b| b.0 - a.1 <= DASH_GAP_MM) {
                rows.extend(repeating(near));
            }
        }
    }
    if rows.is_empty() {
        return dash;
    }
    // Where each stroke is met by the lines it marks.
    let mut met: Vec<Vec<[f64; 2]>> = vec![Vec::new(); lines.len()];
    let strokes: Vec<Segment> = rows.iter().flatten().map(|&i| lines[i]).collect();
    let strokes = GridIndex::new(&strokes, CELL_MM);
    let sheet = Lines::new(lines, ends, &dash);
    for (l, on) in lines.iter().enumerate() {
        if on.length() < MIN_DIM_LINE_MM || strokes.near(on).is_empty() {
            continue;
        }
        let marks = sheet.marks_on(l);
        if let Ok(c) = sheet.chain_on(l, &marks, None) {
            for m in marks.iter().filter(|m| c.marks.contains(&m.line)) {
                met[m.line].push(m.at);
            }
        }
    }
    for row in rows {
        // How far from the start of its stroke each lies.
        let (dx, dy) = direction(&lines[row[0]]);
        let along = |p: [f64; 2]| p[0] * dx + p[1] * dy;
        let offsets = |i: usize| {
            let start = along(lines[i].a).min(along(lines[i].b));
            met[i].iter().map(move |&p| along(p) - start)
        };
        let alike = |t: f64| {
            let same = |&&i: &&usize| offsets(i).any(|u| (u - t).abs() <= DASH_TOL_MM);
            row.iter().filter(same).count()
        };
        let own = row.iter().flat_map(|&i| offsets(i)).map(alike).max();
        if own.unwrap_or(0) * 2 <= row.len() {
            row.iter().for_each(|&i| dash[i] = true);
        }
    }
    dash
}

/// The strokes of `row` (from, to and index of pieces one after the other)
/// that repeat as the dashes and dots of a line do, when it is such a line.
fn repeating(row: &[(f64, f64, usize)]) -> Option<Vec<usize>> {
    let same = |a: f64, b: f64| (a - b).abs() <= DASH_TOL_MM;
    let length = |k: usize| row[k].1 - row[k].0;
    if row.len() < MIN_DASHES {
        return None;
    }
    let gaps: Vec<f64> = row.windows(2).map(|w| w[1].0 - w[0].1).collect();
    let mut sorted = gaps.clone();
    sorted.sort_by(f64::total_cmp);
    let gap = sorted[sorted.len() / 2];
    let beside = |k: usize| k > 0 && same(gaps[k - 1], gap) || k < gaps.len() && same(gaps[k], gap);
    let repeats = |k: usize| {
        (0..row.len())
            .filter(|&o| same(length(o), length(k)))
            .count()
            > 1
    };
    let regular: Vec<usize> = (0..row.len())
        .filter(|&k| beside(k) && repeats(k))
        .collect();
    let longest = regular.iter().map(|&k| length(k)).fold(0.0, f64::max);
    // A line of two kinds of strokes at most, besides those cut at its ends.
    let others = (regular.iter()).filter(|&&k| !same(length(k), longest));
    let lengths: Vec<f64> = others.map(|&k| length(k)).collect();
    if regular.len() < MIN_DASHES || lengths.iter().any(|&a| !same(a, lengths[0])) {
        return None;
    }
    let cut = |k: usize| beside(k) && length(k) < longest;
    let strokes = (0..row.len()).filter(|&k| regular.contains(&k) || cut(k));
    Some(strokes.map(|k| row[k].2).collect())
}

/// The ends of lines by the place they lie at.
struct Ends<'a> {
    lines: &'a [Segment],
    /// The thinnest pen of the lines, mm, without the edges of filled shapes
    /// and hairlines.
    thinnest: f64,
    map: std::collections::HashMap<(i64, i64), Vec<usize>>,
}

impl<'a> Ends<'a> {
    fn new(lines: &'a [Segment]) -> Self {
        let mut map: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
        for (i, l) in lines.iter().enumerate() {
            for p in [l.a, l.b] {
                map.entry(Self::cell(p)).or_default().push(i);
            }
        }
        let pens = lines.iter().map(|l| l.width).filter(|w| *w > 0.0);
        Ends {
            lines,
            thinnest: pens.fold(f64::INFINITY, f64::min),
            map,
        }
    }

    /// Whether `l` is drawn with a wide pen, as walls in section are beside
    /// dimension lines: one that is wide by itself and more than twice as
    /// wide as the thinnest of the sheet (ISO 128).
    fn is_wide(&self, l: &Segment) -> bool {
        l.width >= WIDE_PEN_MM && l.width > 2.0 * self.thinnest + 0.01
    }

    /// Millimetre cells: larger than [`TOUCH_MM`], so an end that touches a
    /// point lies in its cell or next to it.
    fn cell(p: [f64; 2]) -> (i64, i64) {
        (p[0].floor() as i64, p[1].floor() as i64)
    }

    /// The lines with an end at `p`.
    fn at(&self, p: [f64; 2]) -> impl Iterator<Item = usize> + '_ {
        around(Self::cell(p))
            .filter_map(|cell| self.map.get(&cell))
            .flatten()
            .copied()
            .filter(move |&i| {
                let l = &self.lines[i];
                dist(l.a, p).min(dist(l.b, p)) <= TOUCH_MM
            })
    }

    /// The line from `p` to `q` drawn with the pen of `like`.
    fn joined(&self, p: [f64; 2], q: [f64; 2], like: &Segment) -> Option<usize> {
        self.at(p).find(|&i| {
            let l = &self.lines[i];
            let touches = |a, b| dist(a, p) <= TOUCH_MM && dist(b, q) <= TOUCH_MM;
            (touches(l.a, l.b) || touches(l.b, l.a)) && same_pen(l.width, like.width)
        })
    }
}

/// The `places` of each joined line (see [`crate::JoinedLine`]) where a line
/// of its pen in another direction meets it.
pub(crate) fn met_by_a_line(segments: &[Segment], joined: Vec<Joined>) -> Vec<Joined> {
    let places: Vec<(usize, [f64; 2])> = (joined.iter().enumerate())
        .flat_map(|(i, (_, at))| at.iter().map(move |&p| (i, p)))
        .collect();
    if places.is_empty() {
        return joined;
    }
    // Small cells: a dense plan has thousands of places, and a line meets few.
    let points = places.iter().map(|&(_, p)| Segment {
        a: p,
        b: p,
        width: 0.0,
        dashed: false,
    });
    let index = GridIndex::new(&points.collect::<Vec<_>>(), 1.0);
    let angles: Vec<f64> = joined.iter().map(|(l, _)| l.angle_deg()).collect();
    let mut met = vec![false; places.len()];
    for s in segments.iter().filter(|s| s.length() >= MARK_MIN_MM) {
        for k in index.near(s) {
            let (i, p) = places[k];
            met[k] = met[k]
                || same_pen(s.width, joined[i].0.width)
                    && seg_point_dist(s, p) <= TOUCH_MM
                    && angle_between(s.angle_deg(), angles[i]) >= MIN_MARK_DEG;
        }
    }
    let mut out: Vec<_> = joined.into_iter().map(|(l, _)| (l, Vec::new())).collect();
    for ((i, p), _) in places.iter().zip(met).filter(|(_, met)| *met) {
        out[*i].1.push(*p);
    }
    out
}

/// Size of the cells lines are looked up by, mm.
const CELL_MM: f64 = 5.0;
/// A line through more cells than this is near every other: no sheet of paper
/// is 5 m long, and a page box of a file can have any size (`INP-004`).
const MAX_CELLS: f64 = 1000.0;

/// Calls `each` with the cells of `cell` mm that come within [`TOUCH_MM`] of
/// `s`, row by row.
fn cells_along(s: &Segment, cell: f64, mut each: impl FnMut((i64, i64))) {
    let at = |v: f64| (v / cell).floor() as i64;
    let (y0, y1) = minmax(s.a[1], s.b[1]);
    let d = [s.b[0] - s.a[0], s.b[1] - s.a[1]];
    for row in at(y0 - TOUCH_MM)..=at(y1 + TOUCH_MM) {
        // The part of the line in the row.
        let (mut x0, mut x1) = minmax(s.a[0], s.b[0]);
        if d[1] != 0.0 {
            let x = |y: f64| s.a[0] + ((y - s.a[1]) / d[1]).clamp(0.0, 1.0) * d[0];
            let (lo, hi) = (row as f64 * cell, (row as f64 + 1.0) * cell);
            (x0, x1) = minmax(x(lo - TOUCH_MM), x(hi + TOUCH_MM));
        }
        (at(x0 - TOUCH_MM)..=at(x1 + TOUCH_MM)).for_each(|column| each((column, row)));
    }
}

/// Segments by the cells they lie in.
struct GridIndex {
    /// How many segments there are.
    count: usize,
    cell: f64,
    map: std::collections::HashMap<(i64, i64), Vec<usize>>,
    /// Those too long to lie in cells.
    everywhere: Vec<usize>,
}

impl GridIndex {
    fn new(segs: &[Segment], cell: f64) -> Self {
        let mut map: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
        let mut everywhere = Vec::new();
        for (i, s) in segs.iter().enumerate() {
            if s.length() > MAX_CELLS * cell {
                everywhere.push(i);
                continue;
            }
            cells_along(s, cell, |c| map.entry(c).or_default().push(i));
        }
        GridIndex {
            count: segs.len(),
            cell,
            map,
            everywhere,
        }
    }

    /// Indices of the segments that may touch `l`, in order: those in the
    /// cells along it, or all of them where they are fewer than the cells to
    /// walk. So a call never takes more steps than there are segments, however
    /// long the line is (`INP-004`).
    fn near(&self, l: &Segment) -> Vec<usize> {
        let steps = l.length() / self.cell;
        if steps.is_nan() || steps >= self.count as f64 {
            return (0..self.count).collect();
        }
        let mut out = self.everywhere.clone();
        cells_along(l, self.cell, |c| {
            out.extend(self.map.get(&c).into_iter().flatten());
        });
        out.sort_unstable();
        out.dedup();
        out
    }
}
