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

use crate::numbers::{Number, numbers};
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
/// A longer line of the marks' pen that runs over by up to this may be one,
/// sheet mm.
const FAR_OVERRUN_MM: f64 = 10.0;
/// Kinds of marks tried on one line at most, those with the most marks first.
const MAX_KINDS: usize = 16;
/// More long lines than this over one line are a grid.
const MAX_LONG_MARKS: usize = 200;
/// The narrowest pen of a wall in section, sheet mm: dimension lines are
/// narrow lines of 0.13 to 0.35 mm (ISO 128).
const WIDE_PEN_MM: f64 = 0.45;
/// Places named in [`DimensionChain::possible_marks`] at most.
const MAX_POSSIBLE_MARKS: usize = 10;
/// Shortest dimension between two marks, sheet mm.
const MIN_SPAN_MM: f64 = 1.0;
/// Pieces of a line at most this far apart are the dashes of one, sheet mm:
/// the line types of CAD programs have gaps up to a quarter inch.
const DASH_GAP_MM: f64 = 6.5;
/// The longest dash of such a line, sheet mm (1.25 inch).
const DASH_MM: f64 = 32.0;
/// Dashes of one line, and the gaps between them, differ by less, sheet mm.
const DASH_TOL_MM: f64 = 0.15;
/// So many pieces in a row make a dashed line.
const MIN_DASHES: usize = 5;
/// Equal spans shorter than this have no room for a number: a pattern.
const PATTERN_MM: f64 = 5.0;
/// A box in a wide pen narrower than this is a wall in section: a dimension
/// line stands further from its edge. Sheet mm.
const SECTION_MM: f64 = 5.0;
/// Times the marks are looked at again: each finds one more line of a stack.
const MAX_ROUNDS: usize = 8;
/// A number this close to a dimension line, from edge to line, is beside it,
/// sheet mm.
const BESIDE_MM: f64 = 3.0;
/// A number lies this close to the middle of its dimension, sheet mm.
const CENTRED_MM: f64 = 2.5;
/// A number agrees with a drawn length within this share, and with what the
/// plot rounds, sheet mm.
const AGREES: f64 = 0.01;
const AGREES_MM: f64 = 0.15;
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
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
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
    /// a mark drawn otherwise, which divides a dimension or makes the chain
    /// longer, or a line that only passes.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub possible_marks: Vec<[f64; 2]>,
    /// Eight and more equal spans without a number: an evenly divided
    /// dimension, or the lines of a pattern.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub possible_pattern: bool,
    /// No number is written beside it, though numbers are beside other chains
    /// of the page: most likely walls, rafters or the like.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_text: bool,
}

impl DimensionChain {
    /// Whether it may be no dimension at all.
    fn in_doubt(&self) -> bool {
        self.no_text || self.possible_box_side || self.possible_pattern
    }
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
    /// Of the candidate lines, those crossed by a hatch or tile pattern: equal
    /// spans under 5 mm without a number. They are left out.
    pub pattern_lines: usize,
    /// Of the candidate lines, the sides of a closed box narrower than 5 mm
    /// drawn with a wide pen (a wall in section), which are left out. See
    /// [`DimensionChain::possible_box_side`] for the others.
    pub box_sides: usize,
    /// Numbers of the text layer lie beside chains, so that
    /// [`DimensionChain::no_text`] says something.
    pub numbers: bool,
    /// More than [`MAX_CHAINS`] chains were found, or the region has more
    /// lines than are looked at (its shortest were left out).
    pub truncated: bool,
}

/// How sure it is that something is no dimension.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Doubt {
    #[default]
    None,
    /// It is listed and says so.
    Possible,
    /// It is left out, unless a number is written beside it.
    Sure,
}

/// A chain with what is needed to compare it with the others.
struct Found {
    chain: DimensionChain,
    /// Its dimension line, by its index.
    line: usize,
    /// Distance of its line from the origin, mm.
    offset: f64,
    /// The places marked on the line, mm from its start.
    at: Vec<f64>,
    /// Places that may be marks.
    others: Vec<f64>,
    /// Places where a dashed line crosses it, which is no mark.
    dropped: Vec<f64>,
    /// Its marks, by their index.
    marks: Vec<usize>,
    /// How far its line runs on past its outer marks, mm.
    overhang: f64,
    /// A line crossed by a pattern.
    pattern: Doubt,
    /// A side of a box.
    box_side: Doubt,
    /// Only dashed lines mark it, and it does not end at them, or it lies on a
    /// dash itself.
    dashes: bool,
    /// It has a number beside it.
    number: bool,
}

impl Found {
    /// Whether it is left out when it has no number.
    fn is_none(&self) -> bool {
        self.dashes || self.pattern == Doubt::Sure || self.box_side == Doubt::Sure
    }

    /// Whether every mark is longer than an extension line usually is.
    fn all_long(&self, lines: &[Segment]) -> bool {
        (self.marks.iter()).all(|&m| lines[m].length() > MARK_MAX_MM)
    }

    /// Adds places that may be marks.
    fn doubt(&mut self, places: Vec<f64>) {
        self.others.extend(places);
        self.others.sort_by(f64::total_cmp);
        (self.others).dedup_by(|a, b| (*a - *b).abs() < SAME_MARK_MM);
        self.others.truncate(MAX_POSSIBLE_MARKS);
    }

    /// Writes the chain of its places on the line `on`; false when no span is
    /// long enough.
    fn write(&mut self, on: &Segment) -> bool {
        let len = on.length();
        let (dx, dy) = ((on.b[0] - on.a[0]) / len, (on.b[1] - on.a[1]) / len);
        let at = |t: f64| [on.a[0] + t * dx, on.a[1] + t * dy];
        let place = |t: f64| at(t).map(|v| round(v, 2));
        let spans = self.at.windows(2).filter(|w| w[1] - w[0] >= MIN_SPAN_MM);
        let dimensions: Vec<Dimension> = spans
            .map(|w| Dimension {
                from: place(w[0]),
                to: place(w[1]),
                mid: place((w[0] + w[1]) / 2.0),
                sheet_mm: round(w[1] - w[0], 3),
            })
            .collect();
        let (first, last) = (self.at[0], self.at[self.at.len() - 1]);
        self.chain = DimensionChain {
            angle_deg: round(angle_of(on.a, on.b), 2),
            from: place(first),
            to: place(last),
            sheet_mm: round(dist(at(first), at(last)), 3),
            dimensions,
            possible_box_side: self.box_side != Doubt::None && !self.number,
            possible_marks: self.others.iter().map(|&t| place(t)).collect(),
            possible_pattern: self.pattern != Doubt::None && !self.number,
            no_text: false,
        };
        self.offset = on.a[1] * dx - on.a[0] * dy;
        self.overhang = first.max(len - last);
        !self.chain.dimensions.is_empty()
    }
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
        // What a number tells, the whole sheet tells: its scale, and whether
        // dimensions have numbers at all.
        let numbers = numbers(&self.numbers);
        let needed = match region {
            Some(_) if !numbers.is_empty() && lines.len() <= MAX_LINES => vec![true; lines.len()],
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
        let strokes = dashes(&lines, &ends);
        let mut sheet = Lines::new(&lines, &ends, &strokes);

        let candidates: Vec<usize> = (0..needed.min(lines.len()))
            .filter(|&i| lines[i].length() >= MIN_DIM_LINE_MM)
            .collect();
        search.candidate_lines = candidates.iter().filter(|&&l| l < in_region).count();
        // Lines that only long ones end on, as on the outermost of a stack.
        let mut long_ends = Vec::new();
        let mut read: Vec<Option<Found>> = (candidates.iter().enumerate())
            .map(|(i, &l)| {
                let marks = sheet.marks_on(l);
                let found = sheet.read(l, &marks, None);
                let long =
                    |m: &&Mark| m.square && m.ends_here() && lines[m.line].length() > MARK_MAX_MM;
                if found.is_none() && marks.iter().filter(long).count() >= 2 {
                    long_ends.push(i);
                }
                found
            })
            .collect();
        // Extension lines that run on to another dimension cross a line that
        // those of its own may end on, and they can be long. Each look finds
        // the marks of one more line of a stack.
        // Which lines each marked at the last look, as a sum of theirs.
        let mut known = vec![0usize; lines.len()];
        for _ in 0..MAX_ROUNDS {
            let mut marked = vec![0usize; lines.len()];
            let mut of = vec![0usize; lines.len()];
            // The sides of a frame, such as rafters between two purlins, tell
            // nothing of the lines that run on past them.
            let stacks = Stacks::new(&lines, &read);
            let sure = |c: &&Found| {
                let frame = c.box_side != Doubt::None && c.all_long(&lines);
                let stacked = || stacks.share(c.line, c.marks[0], c.marks[c.marks.len() - 1]);
                !c.is_none() && (!frame || stacked())
            };
            for c in read.iter().flatten().filter(sure) {
                for &m in &c.marks {
                    marked[m] += 1;
                    of[m] += c.line + 1;
                }
            }
            let new: Vec<usize> = (0..lines.len())
                .filter(|&i| of[i] > 0 && of[i] != known[i])
                .collect();
            let of_chains: Vec<Segment> = new.iter().map(|&i| lines[i]).collect();
            if of_chains.is_empty() {
                break;
            }
            known = of;
            let index = GridIndex::new(&of_chains, CELL_MM);
            sheet = sheet.with_passing(&marked);
            let mut again: Vec<usize> = (0..candidates.len())
                .filter(|&i| {
                    let (on, was) = (&lines[candidates[i]], &read[i]);
                    // Only one that stands square on it can be its mark.
                    let marks = |&k: &usize| {
                        let m = &of_chains[k];
                        let own = was.as_ref().is_some_and(|c| c.marks.contains(&new[k]));
                        angle_between(m.angle_deg(), on.angle_deg()) >= SQUARE_DEG
                            && marked[new[k]] > usize::from(own)
                            && intersect(m, on).is_some()
                    };
                    index.near(on).iter().any(marks)
                })
                .collect();
            again.extend(long_ends.iter().filter(|&&i| read[i].is_none()));
            again.sort_unstable();
            again.dedup();
            let mut better = Vec::new();
            for i in again {
                let (l, was) = (candidates[i], &read[i]);
                let marks = sheet.marks_on(l);
                let own = |m: usize| was.as_ref().is_some_and(|c| c.marks.contains(&m));
                let runs_on = |m: usize| marked[m] > usize::from(own(m));
                let others = Others {
                    runs_on: &runs_on,
                    stacks: &stacks,
                };
                if let Some(c) = sheet.read(l, &marks, Some(&others)) {
                    better.push((i, c));
                }
            }
            for (i, c) in better {
                read[i] = Some(c);
            }
        }
        let (mut chains, mut unmarked) = (Vec::new(), Vec::new());
        for (l, c) in candidates.into_iter().zip(read) {
            match c {
                Some(c) => chains.push(c),
                None if l < in_region => unmarked.push(l),
                None => {}
            }
        }
        name_far_overruns(&mut chains, &lines);
        with_numbers(&mut chains, &lines, &numbers);
        chains.retain(|c| {
            let none = c.is_none() && !c.number;
            if none && c.line < in_region {
                match (c.pattern, c.box_side) {
                    (Doubt::Sure, _) => search.pattern_lines += 1,
                    (_, Doubt::Sure) => search.box_sides += 1,
                    _ => unmarked.push(c.line),
                }
            }
            !none
        });
        without_extension_lines(&mut chains);
        search.numbers = chains.iter().any(|c| c.number);
        for c in &mut chains {
            c.chain.no_text = search.numbers && !c.number;
        }
        chains.retain(|c| c.line < in_region);
        search.lines_without_marks = unmarked.len();
        // A doubled line (or a line drawn twice) gives the same chain twice:
        // keep the one with more marks. Chains that can be something else come
        // last, so that a pattern of boxes does not fill the list.
        chains.sort_by_key(|c| (c.chain.in_doubt(), std::cmp::Reverse(c.at.len())));
        let mut kept: Vec<Found> = Vec::new();
        let mut close_by: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
        for c in chains {
            if c.chain.in_doubt() && kept.len() >= MAX_CHAINS {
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
            (a.no_text.cmp(&b.no_text)).then(ka.0.total_cmp(&kb.0).then(ka.1.total_cmp(&kb.1)))
        });
        search.truncated |= out.len() > MAX_CHAINS;
        out.truncate(MAX_CHAINS);
        search.chains = out;
        search
    }

    /// Every chain of the plainest reading: each line with its marks, nothing
    /// taken for a dash, and whether [`PageContent::find_dimensions`] may
    /// leave it out: a pattern of spans under 5 mm, a wall in section, a line
    /// that only dashed lines cross and that does not end at them, a dash, or
    /// an extension line that stacked dimension lines cross.
    #[cfg(test)]
    pub(crate) fn plain_chains(&self) -> Vec<(DimensionChain, bool)> {
        let lines = merge_collinear(self.segments.clone());
        let ends = Ends::new(&lines);
        let strokes = dashes(&lines, &ends);
        let sheet = Lines::new(&lines, &ends, &strokes);
        let long = (0..lines.len()).filter(|&l| lines[l].length() >= MIN_DIM_LINE_MM);
        let mut all: Vec<Found> = long
            .filter_map(|l| {
                let marks = sheet.marks_on(l);
                let mut c = sheet.chain_on(l, &marks.iter().collect::<Vec<_>>(), None)?;
                let crossed = c.marks.iter().all(|&m| strokes[m].is_some());
                c.dashes = (crossed || strokes[l].is_some()) && c.overhang > TOUCH_MM;
                Some(c)
            })
            .collect();
        let place = |c: &Found| (c.line, c.chain.from);
        let before: Vec<_> = all
            .iter()
            .map(|c| (c.chain.clone(), place(c), c.is_none()))
            .collect();
        without_extension_lines(&mut all);
        let kept: Vec<_> = all.iter().map(place).collect();
        let out = before.into_iter();
        out.map(|(c, at, none)| (c, none || !kept.contains(&at)))
            .collect()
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
    /// It is a stroke of a dashed line, and that line goes on past the end
    /// that is nearer to this one.
    goes_on: Option<bool>,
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

    fn is_stroke(&self) -> bool {
        self.goes_on.is_some()
    }

    /// How far it runs over the line.
    fn overrun(&self) -> f64 {
        self.reach[0].min(self.reach[1])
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

/// Names the places where a long line in the pen of a chain's marks runs over
/// its line by more than an extension line does: one drawn carelessly looks
/// like that.
fn name_far_overruns(chains: &mut [Found], lines: &[Segment]) {
    let on: Vec<Segment> = chains.iter().map(|c| lines[c.line]).collect();
    let index = GridIndex::new(&on, CELL_MM);
    for m in lines.iter().filter(|m| m.length() > MARK_MAX_MM) {
        let k = FAR_OVERRUN_MM / m.length();
        for (a, b) in [(m.a, m.b), (m.b, m.a)] {
            let b = [0, 1].map(|i| a[i] + k * (b[i] - a[i]));
            let end = Segment { a, b, ..*m };
            for i in index.near(&end) {
                let (c, on) = (&mut chains[i], &on[i]);
                let marks_pen = c.marks.first().map(|&m| lines[m].width);
                if c.others.len() >= MAX_POSSIBLE_MARKS
                    || !marks_pen.is_some_and(|w| same_pen(w, m.width))
                    || angle_between(m.angle_deg(), on.angle_deg()) < SQUARE_DEG
                {
                    continue;
                }
                let Some(p) = intersect(&end, on) else {
                    continue;
                };
                let t = dist(on.a, p);
                let inside = t > c.at[0] && t < c.at[c.at.len() - 1];
                if inside && !is_near(&c.at, t, MIN_SPAN_MM) {
                    c.doubt(vec![t]);
                }
            }
        }
    }
    for (c, on) in chains.iter_mut().zip(&on) {
        c.write(on);
    }
}

/// Where a number lies: the chain, how far along its line, and whether it is
/// written along that line.
type Place = (usize, f64, bool);

/// Gives the chains the numbers written beside them. A number is of the chain
/// nearest to it, and where it is as long as two marks are apart that it lies
/// between, no mark lies between these: it was another line.
fn with_numbers(chains: &mut [Found], lines: &[Segment], numbers: &[Number]) {
    if numbers.is_empty() || chains.is_empty() {
        return;
    }
    let on: Vec<Segment> = chains.iter().map(|c| lines[c.line]).collect();
    let index = GridIndex::new(&on, CELL_MM);
    // From the first to the last place that is a mark or may be one.
    let reach = |c: &Found| {
        let all = || c.at.iter().chain(&c.others).copied();
        (
            all().fold(f64::INFINITY, f64::min),
            all().fold(f64::NEG_INFINITY, f64::max),
        )
    };
    let ratio = |n: &Number, span: f64| n.value / span;
    // Each number with the chains it lies beside, the nearest first, and how
    // far along their lines.
    let mut beside: Vec<(&Number, Vec<Place>)> = Vec::new();
    for n in numbers {
        let (s, c) = n.angle_deg.to_radians().sin_cos();
        let arm = |[dx, dy]: [f64; 2], k: f64| Segment {
            a: [n.mid[0] - k * dx, n.mid[1] - k * dy],
            b: [n.mid[0] + k * dx, n.mid[1] + k * dy],
            width: 0.0,
            dashed: false,
        };
        let mut near = index.near(&arm([c, s], n.half[0] + BESIDE_MM));
        near.extend(index.near(&arm([-s, c], n.half[1] + BESIDE_MM)));
        near.sort_unstable();
        near.dedup();
        let mut close: Vec<(f64, usize, f64, bool)> = (near.into_iter())
            .filter_map(|k| {
                let l = &lines[chains[k].line];
                let (dx, dy) = direction(l);
                let turn = (c * dx + s * dy).abs();
                let across = (s * dx - c * dy).abs();
                let (x, y) = (n.mid[0] - l.a[0], n.mid[1] - l.a[1]);
                let back = (l.b[0] - l.a[0]) * dx + (l.b[1] - l.a[1]) * dy < 0.0;
                let t = if back {
                    -(x * dx + y * dy)
                } else {
                    x * dx + y * dy
                };
                let off = (x * dy - y * dx).abs() - across * n.half[0] - turn * n.half[1];
                let room = turn * n.half[0] + across * n.half[1] + BESIDE_MM;
                let (from, to) = reach(&chains[k]);
                let along = turn > 0.98;
                let most = if along { BESIDE_MM } else { BESIDE_MM / 2.0 };
                let beside = off <= most && t >= from - room && t <= to + room;
                beside.then_some({
                    // Of two beside one another, the one it lies over.
                    let past = (from - t).max(t - to).max(0.0);
                    (off.max(0.0) + past, k, t, along)
                })
            })
            .collect();
        close.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        beside.push((n, close.into_iter().map(|c| (c.1, c.2, c.3)).collect()));
    }
    // The scales of the sheet: what number a mm stands for where a number lies
    // at the middle of a span. Two that agree are no chance.
    let mut scales: Vec<f64> = (beside.iter())
        .filter_map(|(n, close)| {
            let &(k, t, _) = close.iter().find(|c| c.2)?;
            let centred = |w: &&[f64]| ((w[0] + w[1]) / 2.0 - t).abs() <= CENTRED_MM;
            let span = chains[k].at.windows(2).find(centred)?;
            Some(ratio(n, span[1] - span[0]))
        })
        .collect();
    scales.sort_by(f64::total_cmp);
    let scales: Vec<f64> = (scales.windows(2))
        .filter(|w| w[1] - w[0] <= AGREES * w[0])
        .map(|w| w[0])
        .collect();
    let agrees = |n: &Number, span: f64| {
        let off = |k: f64| (n.value - k * span).abs() <= k * (AGREES * span + AGREES_MM);
        if scales.is_empty() {
            return round_scale(ratio(n, span));
        }
        // In order, so only those close to it are looked at.
        let first = scales.partition_point(|k| *k < 0.8 * ratio(n, span));
        let near = scales[first..]
            .iter()
            .take_while(|k| **k <= 1.25 * ratio(n, span));
        span > 0.0 && near.copied().any(off)
    };
    let mut told: std::collections::HashMap<usize, Vec<(f64, &Number)>> = Default::default();
    for (n, close) in &beside {
        // Text across a line is beside another one more often than not.
        let fits = |&&(k, t, along): &&Place| {
            let own =
                |w: &[f64]| ((w[0] + w[1]) / 2.0 - t).abs() <= CENTRED_MM && agrees(n, w[1] - w[0]);
            along || chains[k].at.windows(2).any(own)
        };
        if let Some(&(k, t, _)) = close.iter().find(fits) {
            chains[k].number = true;
            told.entry(k).or_default().push((t, n));
        }
    }
    for (k, c) in chains.iter_mut().enumerate() {
        let Some(told) = told.get(&k) else { continue };
        // The pairs of places the numbers are written between.
        let mut places: Vec<f64> = (c.at.iter())
            .chain(&c.others)
            .chain(&c.dropped)
            .copied()
            .collect();
        places.sort_by(f64::total_cmp);
        places.dedup_by(|a, b| (*a - *b).abs() < SAME_MARK_MM);
        let mut spans: Vec<(f64, f64)> = Vec::new();
        for (t, n) in told.iter().take(MAX_CHAINS) {
            let before = places.partition_point(|p| p < t);
            let mut found: Option<(f64, f64, f64)> = None;
            for &a in &places[..before] {
                // It lies at the middle, so the other end is as far from it.
                let other = 2.0 * t - a;
                let from = places.partition_point(|p| *p < other - 2.0 * CENTRED_MM);
                let ends = places[from..].iter();
                for &b in ends.take_while(|p| **p <= other + 2.0 * CENTRED_MM) {
                    let off = ((a + b) / 2.0 - t).abs();
                    if b > *t && found.is_none_or(|f| off < f.0) && agrees(n, b - a) {
                        found = Some((off, a, b));
                    }
                }
            }
            spans.extend(found.map(|f| (f.1, f.2)));
        }
        spans.sort_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)));
        let mut sure: Vec<(f64, f64)> = Vec::new();
        for (a, b) in spans {
            let apart = |s: &(f64, f64)| b <= s.0 + SAME_MARK_MM || a >= s.1 - SAME_MARK_MM;
            if sure.iter().all(apart) {
                sure.push((a, b));
            }
        }
        let inside =
            |t: f64| (sure.iter()).any(|s| t > s.0 + SAME_MARK_MM && t < s.1 - SAME_MARK_MM);
        let end = |t: f64| {
            let at = |p: f64| (p - t).abs() < SAME_MARK_MM;
            sure.iter().any(|s| at(s.0) || at(s.1))
        };
        let ends: Vec<f64> = (sure.iter().flat_map(|s| [s.0, s.1]))
            .filter(|e| c.at.iter().all(|t| (t - e).abs() >= SAME_MARK_MM))
            .collect();
        c.at.extend(ends);
        c.at.retain(|&t| !inside(t));
        c.at.sort_by(f64::total_cmp);
        c.at.dedup_by(|a, b| (*a - *b).abs() < SAME_MARK_MM);
        c.others.retain(|&t| !inside(t) && !end(t));
        c.write(&lines[c.line]);
    }
}

/// Whether a mm of the sheet stands for a length of a usual scale (1:10,
/// 1:20, 1:25, 1:50, 1:100, 1:200, …), in mm, cm or m.
fn round_scale(ratio: f64) -> bool {
    if ratio.is_nan() || ratio <= 0.0 || ratio.is_infinite() {
        return false;
    }
    let mantissa = 10f64.powf(ratio.log10().rem_euclid(1.0));
    [1.0, 2.0, 2.5, 5.0, 10.0]
        .iter()
        .any(|k| (mantissa - k).abs() <= AGREES * k)
}

/// A cell and those next to it.
fn around((x, y): (i64, i64)) -> impl Iterator<Item = (i64, i64)> {
    let near = (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j)));
    near.map(move |(i, j)| (x.saturating_add(i), y.saturating_add(j)))
}

/// Which ends of a stroke of a dashed line (`a`, `b`) its line goes on past;
/// `None` for a line that is no such stroke.
type Stroke = Option<[bool; 2]>;

/// What the chains read so far tell about a mark.
struct Others<'a> {
    /// Whether it marks another line too.
    runs_on: &'a dyn Fn(usize) -> bool,
    stacks: &'a Stacks<'a>,
}

/// The dimension lines read so far by where they lie.
struct Stacks<'a> {
    lines: &'a [Segment],
    index: GridIndex,
    chains: Vec<(Segment, f64)>,
}

impl<'a> Stacks<'a> {
    /// Of `read`, the lines with an extension line of their own.
    fn new(lines: &'a [Segment], read: &[Option<Found>]) -> Self {
        let chains: Vec<(Segment, f64)> = (read.iter().flatten())
            .filter_map(|c| {
                let on = lines[c.line];
                let own = |m: &&usize| {
                    let m = &lines[**m];
                    (TEXT_MM..=MARK_MAX_MM).contains(&m.length())
                        && angle_between(m.angle_deg(), on.angle_deg()) >= SQUARE_DEG
                };
                let own = c.marks.iter().find(own)?;
                Some((on, lines[*own].width))
            })
            .collect();
        let on: Vec<Segment> = chains.iter().map(|c| c.0).collect();
        Stacks {
            lines,
            index: GridIndex::new(&on, CELL_MM),
            chains,
        }
    }

    /// Whether the lines `a` and `b`, which end on line `l`, cross another
    /// dimension line close to it, whose own extension lines are of their pen.
    fn share(&self, l: usize, a: usize, b: usize) -> bool {
        let (on, a, b) = (&self.lines[l], &self.lines[a], &self.lines[b]);
        self.index.near(a).into_iter().any(|k| {
            let (inner, pen) = &self.chains[k];
            let apart = seg_point_dist(on, inner.a);
            (MIN_SPAN_MM..MARK_MAX_MM).contains(&apart)
                && angle_between(inner.angle_deg(), on.angle_deg()) < 1.0
                && same_pen(*pen, a.width)
                && same_pen(*pen, b.width)
                && intersect(inner, a).is_some()
                && intersect(inner, b).is_some()
        })
    }
}

/// The lines looked at, with those that can be marks by where they lie.
struct Lines<'a> {
    lines: &'a [Segment],
    ends: &'a Ends<'a>,
    strokes: &'a [Stroke],
    /// Long lines that are marks also where they run on.
    passing: Vec<bool>,
    /// The line of each entry of `index`.
    marks: Vec<usize>,
    index: GridIndex,
}

impl<'a> Lines<'a> {
    fn new(lines: &'a [Segment], ends: &'a Ends<'a>, strokes: &'a [Stroke]) -> Self {
        Self::build(lines, ends, strokes, vec![false; lines.len()])
    }

    /// The same with the long lines that mark one line already.
    fn with_passing(&self, marked: &[usize]) -> Self {
        let passing = marked.iter().map(|n| *n > 0).collect();
        Self::build(self.lines, self.ends, self.strokes, passing)
    }

    fn build(
        lines: &'a [Segment],
        ends: &'a Ends<'a>,
        strokes: &'a [Stroke],
        passing: Vec<bool>,
    ) -> Self {
        let (mut marks, mut parts) = (Vec::new(), Vec::new());
        for (i, s) in lines.iter().enumerate() {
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
            strokes,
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
        let mut longs = 0;
        for k in self.index.near(on) {
            let line = self.marks[k];
            let m = &self.lines[line];
            let is_long = m.length() > MARK_MAX_MM && !self.passing[line];
            if is_long && longs > MAX_LONG_MARKS {
                continue;
            }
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
            if is_long && nearer > OVERRUN_MM {
                continue;
            }
            longs += usize::from(is_long);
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
                goes_on: self.strokes[line].map(|on| on[usize::from(sb.abs() < sa.abs())]),
            });
        }
        out
    }

    /// The chain on line `l`, which `marks` meet. No stroke of a dashed line
    /// can take a chain away or shorten it: without them the spans they split
    /// are one again, but never is an end of the chain lost that it has with
    /// them.
    fn read(&self, l: usize, marks: &[Mark], others: Option<&Others>) -> Option<Found> {
        let all: Vec<&Mark> = marks.iter().collect();
        let mut best = self.chain_on(l, &all, others)?;
        let pen = |m: &Mark| self.lines[m.line].width;
        let used =
            |c: &Found| -> std::collections::HashSet<usize> { c.marks.iter().copied().collect() };
        let ends = |c: &Found| (c.at[0], c.at[c.at.len() - 1]);
        if all.iter().any(|m| m.is_stroke()) {
            // An extension line can lie in a row with a dashed edge, and looks
            // at the line like those that do not.
            let way = |m: &Mark| {
                let over = (m.overrun() / TOUCH_MM) as i64;
                (m.side, m.reach[0] <= m.reach[1], over)
            };
            let mut solid: std::collections::HashMap<_, Vec<(f64, f64)>> = Default::default();
            for m in all.iter().filter(|m| !m.is_stroke() && m.square) {
                let known = solid.entry(way(m)).or_default();
                let this = (m.overrun(), pen(m));
                if known.len() < MAX_KINDS && !known.contains(&this) {
                    known.push(this);
                }
            }
            let like_solid = |m: &Mark| {
                let (side, first, over) = way(m);
                m.square
                    && m.overrun() <= OVERRUN_MM
                    && (over - 1..=over + 1)
                        .filter_map(|o| solid.get(&(side, first, o)))
                        .flatten()
                        .any(|k| (m.overrun() - k.0).abs() <= TOUCH_MM && same_pen(pen(m), k.1))
            };
            let is_mark = |m: &Mark| !m.is_stroke() || m.goes_on == Some(false) && like_solid(m);
            let (first, last) = ends(&best);
            let covers = |c: &Found| {
                let (from, to) = ends(c);
                from <= first + SAME_MARK_MM && to >= last - SAME_MARK_MM
            };
            let sure: Vec<&Mark> = all.iter().copied().filter(|m| is_mark(m)).collect();
            if let Some(c) = self.chain_on(l, &sure, others).filter(|c| covers(c)) {
                best = c;
            } else {
                let plain = used(&best);
                let at_end = |m: &Mark| {
                    plain.contains(&m.line)
                        && (m.t - first).abs().min((m.t - last).abs()) < SAME_MARK_MM
                };
                let with_ends = all.iter().copied().filter(|m| is_mark(m) || at_end(m));
                let with_ends: Vec<&Mark> = with_ends.collect();
                // What marks an end but is not drawn as the marks between.
                let len = self.lines[l].length();
                let odd = with_ends
                    .iter()
                    .filter(|m| m.is_stroke() && !like_solid(m) && m.t.min(len - m.t) > TOUCH_MM);
                let odd: Vec<f64> = odd.map(|m| m.t).collect();
                let c = self.chain_on(l, &with_ends, others);
                best = c.filter(|c| covers(c)).unwrap_or(best);
                best.doubt(odd);
            }
            // A dashed line with the end of a dash just where an extension
            // line would end.
            let strokes = || all.iter().filter(|m| m.is_stroke());
            let (first, last) = ends(&best);
            let doubtful = strokes().filter(|m| {
                let inner = m.t > first + SAME_MARK_MM && m.t < last - SAME_MARK_MM;
                m.goes_on == Some(true) && inner && like_solid(m)
            });
            let doubtful: Vec<f64> = doubtful.map(|m| m.t).collect();
            best.doubt(doubtful);
            best.dropped = (strokes().map(|m| m.t))
                .filter(|&t| !is_near(&best.at, t, SAME_MARK_MM))
                .collect();
            let of_strokes = |m: &usize| self.strokes[*m].is_some();
            best.dashes = best.marks.iter().all(of_strokes) && best.overhang > TOUCH_MM;
        }
        if self.strokes[l].is_some() {
            // A dimension line has marks at both of its own ends.
            let over = [
                best.at[0],
                self.lines[l].length() - best.at[best.at.len() - 1],
            ];
            let used = used(&best);
            let slashes = (marks.iter().filter(|m| used.contains(&m.line))).all(|m| !m.square);
            best.dashes = best.overhang > TOUCH_MM
                && !(best.overhang <= OVERRUN_MM
                    && (slashes || (over[0] - over[1]).abs() <= DASH_TOL_MM));
        }
        best.write(&self.lines[l]).then_some(best)
    }

    /// The chain on line `l` with the marks `found`.
    fn chain_on(&self, l: usize, found: &[&Mark], others: Option<&Others>) -> Option<Found> {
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
        // A hatch can cross a line a thousand times: one of each kind will do,
        // and of these the ones that can have the most marks.
        let short: Vec<&Mark> = found.iter().copied().filter(|m| !is_long(m)).collect();
        for (most, k) in kinds(&short, |m| pen(m)) {
            if most < group.len() {
                break;
            }
            let of_its_kind = |m: &&Mark| {
                m.side == k.side
                    && angle_between(m.angle, k.angle) <= 6.0
                    && (k.square || alike(m, k) && same_reach(m, k))
            };
            let like: Vec<&Mark> = short.iter().copied().filter(of_its_kind).collect();
            let before = like.len() == group.len() && like[0].line < group[0].line;
            if like.len() > group.len() || before {
                group = like;
            }
        }
        // Extension lines that run on to another dimension cross this line,
        // where those of its own may end.
        if let Some(others) = others {
            let passes = |m: &&Mark| m.side == 0 && m.is_extension() && (others.runs_on)(m.line);
            let passing: Vec<&Mark> = found.iter().copied().filter(passes).collect();
            // A long one of their pen that ends here starts as far off.
            let ends_long =
                |m: &Mark| m.overrun() <= OVERRUN_MM && passing.iter().any(|k| alike(m, k));
            for side in [-1, 0, 1] {
                let mine = |m: &&Mark| {
                    let own = m.side == side && (!is_long(m) || ends_long(m));
                    m.is_extension() && (passes(m) || own)
                };
                let both: Vec<&Mark> = found.iter().copied().filter(mine).collect();
                if places(&both).len() > places(&group).len() {
                    group = both;
                }
            }
        }
        // All long: they run over the line by one little piece, which walls
        // do not, and the line ends at the outer ones.
        let longs = found.iter().filter(|m| is_long(m)).count();
        if places(&group).len() < 2 && longs <= MAX_LONG_MARKS {
            // Those that end on it are as often the corners of a room: they
            // count where they cross the next line of a stack.
            let over = |m: &&&Mark| m.square && (m.side == 0 || others.is_some() && is_long(m));
            let mut tried = std::collections::HashSet::new();
            for &k in found.iter().filter(over) {
                let fine = |v: f64| (v * 20.0).round() as i64;
                let kind = (k.side, [pen(k), k.reach[0], k.reach[1], k.angle].map(fine));
                if tried.len() >= MAX_KINDS || !tried.insert(kind) {
                    continue;
                }
                let like = found.iter().filter(over).copied();
                let like: Vec<&Mark> = like.filter(|m| ends_as(m, k)).collect();
                let at = places(&like);
                if at.len() < 2 || at[0].max(on.length() - at[at.len() - 1]) > OVERRUN_MM {
                    continue;
                }
                let outer = |t: f64| like.iter().find(|m| m.t == t).map(|m| m.line);
                let stacked = || {
                    let (a, b) = (outer(at[0]), outer(at[at.len() - 1]));
                    (others.zip(a).zip(b)).is_some_and(|((o, a), b)| o.stacks.share(l, a, b))
                };
                if k.side == 0 || stacked() {
                    group = like;
                    break;
                }
            }
        }
        // A longer line is a mark where short ones are marks already and it
        // ends at the line exactly as one of them, in the same pen.
        if places(&group).len() >= 2 {
            let long = found.iter().copied().filter(|m| is_long(m) && m.square);
            let more: Vec<&Mark> = long
                .filter(|m| group.iter().any(|k| ends_as(m, k)))
                .collect();
            group.extend(more);
        }
        let best = places(&group);
        if best.len() < 2 || self.is_outline_edge(l, &group) {
            return None;
        }
        self.chain_at(l, best, &group, found)
    }

    /// The chain on line `l` with its marks at `best`.
    fn chain_at(
        &self,
        l: usize,
        best: Vec<f64>,
        group: &[&Mark],
        found: &[&Mark],
    ) -> Option<Found> {
        let on = &self.lines[l];
        let len = on.length();
        let far_ends = |end: f64| {
            let there = move |m: &&&Mark| m.ends_here() && (m.t - end).abs() <= TOUCH_MM;
            found.iter().filter(there).map(|m| m.far)
        };
        let opposite =
            far_ends(0.0).find_map(|p| far_ends(len).find_map(|q| self.ends.joined(p, q, on)));
        // Three walls in a row look like a dimension line and its marks.
        let wide = best.len() == 2 && self.ends.is_wide(on);
        let walls = wide
            && (group.iter()).all(|m| {
                m.ends_here()
                    && m.t.min(len - m.t) <= TOUCH_MM
                    && same_pen(self.lines[m.line].width, on.width)
            });
        let narrow = |m: &&Mark| m.reach[0].max(m.reach[1]) < SECTION_MM;
        let section = |o: usize| {
            wide && same_pen(self.lines[o].width, on.width)
                && group.iter().all(narrow)
                && !(self.turns_off(o, group) && !self.turns_off(l, group))
        };
        let box_side = match opposite {
            Some(o) if section(o) => Doubt::Sure,
            None if !walls && !self.is_framed(l, group) => Doubt::None,
            _ => Doubt::Possible,
        };
        let mut others: Vec<f64> = (found.iter())
            .filter(|m| m.is_extension())
            .map(|m| m.t)
            .filter(|&t| !is_near(&best, t, MIN_SPAN_MM))
            .collect();
        others.sort_by(f64::total_cmp);
        others.dedup_by(|a, b| (*a - *b).abs() < SAME_MARK_MM);
        others.truncate(MAX_POSSIBLE_MARKS);
        let mut found = Found {
            chain: DimensionChain::default(),
            line: l,
            offset: 0.0,
            at: best,
            others,
            dropped: Vec::new(),
            marks: group.iter().map(|m| m.line).collect(),
            overhang: 0.0,
            pattern: Doubt::None,
            box_side,
            dashes: false,
            number: false,
        };
        if !found.write(on) {
            return None;
        }
        found.pattern = pattern(&found.chain.dimensions);
        Some(found)
    }

    /// Whether the marks of `l` are long lines that end at a parallel line of
    /// its pen as they end at `l`: rafters between two purlins and the walls
    /// of garages look like that.
    fn is_framed(&self, l: usize, marks: &[&Mark]) -> bool {
        let on = &self.lines[l];
        let long = |m: &&Mark| self.lines[m.line].length() > MARK_MAX_MM;
        let of_its_pen = |m: &&Mark| same_pen(self.lines[m.line].width, on.width);
        if !marks.iter().all(|m| long(m) && of_its_pen(m)) {
            return false;
        }
        // The last piece of each mark away from the line.
        let tail = |m: &Mark| {
            let s = &self.lines[m.line];
            let (near, far) = if seg_point_dist(on, s.a) < seg_point_dist(on, s.b) {
                (s.a, s.b)
            } else {
                (s.b, s.a)
            };
            let k = (OVERRUN_MM + TOUCH_MM) / s.length();
            let b = [0, 1].map(|i| far[i] + k * (near[i] - far[i]));
            Segment { a: far, b, ..*s }
        };
        let meets = |s: &Segment, t: &Segment| {
            intersect(s, t).is_some()
                || [s.a, s.b].iter().any(|&p| seg_point_dist(t, p) <= TOUCH_MM)
        };
        let (Some(first), Some(last)) = (
            marks.iter().min_by(|a, b| a.t.total_cmp(&b.t)),
            marks.iter().max_by(|a, b| a.t.total_cmp(&b.t)),
        ) else {
            return false;
        };
        let (first, last) = (tail(first), tail(last));
        self.index.near(&first).into_iter().any(|k| {
            let o = self.marks[k];
            let s = &self.lines[o];
            o != l
                && same_pen(s.width, on.width)
                && angle_between(s.angle_deg(), on.angle_deg()) < 1.0
                && meets(s, &first)
                && meets(s, &last)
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

/// Whether one of `places`, which are in order, is closer to `t` than `apart`.
fn is_near(places: &[f64], t: f64, apart: f64) -> bool {
    let from = places.partition_point(|p| *p <= t - apart);
    places.get(from).is_some_and(|p| *p < t + apart)
}

/// One mark of each kind among `marks` with the most marks that can be like
/// it, the largest number first; at most [`MAX_KINDS`]. Every mark is counted
/// once, however many kinds there are.
fn kinds<'a>(marks: &[&'a Mark], pen: impl Fn(&Mark) -> f64) -> Vec<(usize, &'a Mark)> {
    const STEP_DEG: f64 = 6.0;
    let steps = (180.0 / STEP_DEG) as i64;
    let turn = |m: &Mark| (m.angle / STEP_DEG).floor() as i64 % steps;
    let reach = |m: &Mark, side: usize| (m.reach[side] / TOUCH_MM).floor() as i64;
    let mut count: std::collections::HashMap<(i8, i64, usize, i64), usize> = Default::default();
    for m in marks {
        *count.entry((m.side, turn(m), 2, 0)).or_default() += 1;
        for side in 0..2 {
            *count
                .entry((m.side, turn(m), side, reach(m, side)))
                .or_default() += 1;
        }
    }
    let most = |m: &Mark| -> usize {
        let of = |angle: i64, by: usize, at: i64| {
            let key = (m.side, angle.rem_euclid(steps), by, at);
            count.get(&key).copied().unwrap_or(0)
        };
        (-1..=1)
            .map(|k| turn(m) + k)
            .map(|angle| {
                let all = of(angle, 2, 0);
                if m.square {
                    return all;
                }
                let alike = (0..2).flat_map(|s| (-1..=1).map(move |k| (s, k)));
                let alike: usize = alike.map(|(s, k)| of(angle, s, reach(m, s) + k)).sum();
                alike.min(all)
            })
            .sum()
    };
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<(usize, &Mark)> = Vec::new();
    for &m in marks {
        let fine = |v: f64| (v * 100.0).round() as i64;
        let size = [pen(m), m.reach[0], m.reach[1]].map(fine);
        let size = (!m.square).then_some(size);
        if seen.insert((m.side, m.square, fine(m.angle), size)) {
            out.push((most(m), m));
        }
    }
    out.sort_by_key(|k| std::cmp::Reverse(k.0));
    out.truncate(MAX_KINDS);
    out
}

fn same_pen(a: f64, b: f64) -> bool {
    !clearly_wider(a, b) && !clearly_wider(b, a)
}

/// Many equal spans are a hatch or tile pattern crossing a line, or a
/// dimension divided evenly.
fn pattern(dims: &[Dimension]) -> Doubt {
    if dims.len() < 8 {
        return Doubt::None;
    }
    let mut spans: Vec<f64> = dims.iter().map(|d| d.sheet_mm).collect();
    spans.sort_by(f64::total_cmp);
    let median = spans[spans.len() / 2];
    let alike = spans
        .iter()
        .filter(|s| (*s - median).abs() <= median * 0.05)
        .count();
    // Tiles drawn in plan give a dozen and more marks a few mm apart.
    if median < PATTERN_MM && (alike * 10 >= spans.len() * 7 || spans.len() >= 12) {
        Doubt::Sure
    } else if alike * 10 >= spans.len() * 7 {
        Doubt::Possible
    } else {
        Doubt::None
    }
}

/// Which of `lines` are strokes of a line written stroke by stroke, as some
/// programs write dashed and dash-dotted lines: they divide no dimension and
/// are none. Such strokes repeat: in one pen and one row, with one gap and one
/// or two lengths. A wall broken by windows, with the extension line at its
/// corner, lies in a row too, but repeats nothing. The extension lines of
/// dimensions stacked at one distance do, but each crosses a dimension line
/// at the same place of its own, and dashes meet lines anywhere.
fn dashes(lines: &[Segment], ends: &Ends<'_>) -> Vec<Stroke> {
    let mut dash = vec![None; lines.len()];
    let pieces: Vec<usize> = (0..lines.len())
        .filter(|&i| !lines[i].dashed && lines[i].length() <= DASH_MM)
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
        let marks: Vec<&Mark> = marks.iter().collect();
        if let Some(c) = sheet.chain_on(l, &marks, None) {
            let used: std::collections::HashSet<usize> = c.marks.iter().copied().collect();
            for m in marks.iter().filter(|m| used.contains(&m.line)) {
                met[m.line].push(m.at);
            }
        }
    }
    for row in rows {
        // How far from the start of its stroke each lies.
        let (dx, dy) = direction(&lines[row[0]]);
        let along = |p: [f64; 2]| p[0] * dx + p[1] * dy;
        let mut offsets: Vec<f64> = (row.iter())
            .flat_map(|&i| {
                let start = along(lines[i].a).min(along(lines[i].b));
                met[i].iter().map(move |&p| along(p) - start)
            })
            .collect();
        offsets.sort_by(f64::total_cmp);
        let alike = |&t: &f64| {
            offsets.partition_point(|u| *u <= t + DASH_TOL_MM)
                - offsets.partition_point(|u| *u < t - DASH_TOL_MM)
        };
        let own = offsets.iter().map(alike).max();
        if own.unwrap_or(0) * 2 <= row.len() {
            let low = |i: usize| along(lines[i].a).min(along(lines[i].b));
            let (first, last) = (low(row[0]), low(row[row.len() - 1]));
            for &i in &row {
                let goes_on = [low(i) > first, low(i) < last];
                let turned = along(lines[i].a) > along(lines[i].b);
                dash[i] = Some(if turned {
                    [goes_on[1], goes_on[0]]
                } else {
                    goes_on
                });
            }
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
    let mut lengths: Vec<f64> = (0..row.len()).map(length).collect();
    lengths.sort_by(f64::total_cmp);
    let repeats = |k: usize| {
        let l = length(k);
        lengths.partition_point(|o| *o <= l + DASH_TOL_MM)
            - lengths.partition_point(|o| *o < l - DASH_TOL_MM)
            > 1
    };
    let is_regular: Vec<bool> = (0..row.len()).map(|k| beside(k) && repeats(k)).collect();
    let regular: Vec<usize> = (0..row.len()).filter(|&k| is_regular[k]).collect();
    let longest = regular.iter().map(|&k| length(k)).fold(0.0, f64::max);
    // A line of two kinds of strokes at most, besides those cut at its ends.
    let others = (regular.iter()).filter(|&&k| !same(length(k), longest));
    let lengths: Vec<f64> = others.map(|&k| length(k)).collect();
    if regular.len() < MIN_DASHES || lengths.iter().any(|&a| !same(a, lengths[0])) {
        return None;
    }
    let cut = |k: usize| beside(k) && length(k) < longest;
    let strokes = (0..row.len()).filter(|&k| is_regular[k] || cut(k));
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

    /// The line from `p` to `q` drawn with the pen of `like` or a thinner one.
    fn joined(&self, p: [f64; 2], q: [f64; 2], like: &Segment) -> Option<usize> {
        self.at(p).find(|&i| {
            let l = &self.lines[i];
            let touches = |a, b| dist(a, p) <= TOUCH_MM && dist(b, q) <= TOUCH_MM;
            (touches(l.a, l.b) || touches(l.b, l.a)) && !clearly_wider(l.width, like.width)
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
    /// The last call of [`GridIndex::near`] that gave each, and its number.
    seen: std::cell::RefCell<(Vec<usize>, usize)>,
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
            seen: std::cell::RefCell::new((vec![0; segs.len()], 0)),
        }
    }

    /// Indices of the segments that may touch `l`, each once: those in the
    /// cells along it, as they lie along it, or all of them where they are fewer than the cells to
    /// walk. So a call never takes more steps than there are segments, however
    /// long the line is (`INP-004`).
    fn near(&self, l: &Segment) -> Vec<usize> {
        let steps = l.length() / self.cell;
        if steps.is_nan() || steps >= self.count as f64 {
            return (0..self.count).collect();
        }
        let mut out = self.everywhere.clone();
        let (seen, call) = &mut *self.seen.borrow_mut();
        *call += 1;
        cells_along(l, self.cell, |c| {
            for &i in self.map.get(&c).into_iter().flatten() {
                if seen[i] != *call {
                    seen[i] = *call;
                    out.push(i);
                }
            }
        });
        out
    }
}
