//! DACAD's flat roof calculation (Berechnung › Flachdach). DACAD.HLP: the
//! flat roof lies at the highest eave, dormers are ignored, windows,
//! chimneys and roof openings are calculated. Measured in DACAD DE.exe
//! 2026-10-29 (cases FD1, FD2): the face is the outline moved out by each
//! wall's overhang, every edge of it is an eave (T), a chimney is a hole
//! with all four sides as front abutments (WV). That outline is the eave
//! outline of the pitched roof on the same walls (`MODEL-002`).
//!
//! Objects are cut as on a pitched roof (`MODEL-019`): what lies past the
//! outline takes nothing off, and what two of them share is taken off once.

use geo::{Area, MultiPolygon};

use crate::check::{boxes_apart, clip, plan_box};
use crate::geom::{Point2, signed_area};
use crate::model::{Chimney, Project, RoofPart, RoofWindow};
use crate::own::{DRAWN_EPS, OwnError, PARALLEL_EPS, POINT_EPS, WindowPlan};
use crate::planar::{near_boundary, to_geo, window_outline};
use crate::result::{
    CalcError, CalcErrorKind, LineKind, Opening, OpeningKind, RoofFace, RoofGeometry, RoofLine,
    WindowCut,
};

/// The flat roof of every part (same order as `project.parts`).
pub fn generate_project(project: &Project) -> Vec<RoofGeometry> {
    let holes: Vec<Hole> = project
        .chimneys
        .iter()
        .map(|c| (c, OpeningKind::Chimney))
        .chain(project.roof_openings.iter().map(|c| (c, OpeningKind::Hole)))
        .filter_map(|(c, kind)| Hole::of(c, kind))
        .collect();
    // The walls on common lines, as those of a pitched roof (`MODEL-026`).
    let walls = crate::own::straighten(project).job;
    let mut refused: Vec<(usize, OwnError)> = Vec::new();
    let outlines: Vec<Vec<Point2>> = (walls.parts.iter().enumerate())
        .map(|(k, p)| {
            eave_outline(p).unwrap_or_else(|e| {
                // Walls that are no valid job are told as that, as of a
                // pitched roof.
                if sound(p) {
                    refused.push((k, e));
                }
                Vec::new()
            })
        })
        .collect();
    let mut windows: Vec<Vec<usize>> = vec![Vec::new(); outlines.len()];
    for (i, w) in project.windows.iter().enumerate() {
        roofs_of(w, &outlines)
            .into_iter()
            .for_each(|k| windows[k].push(i));
    }
    let mut geos: Vec<RoofGeometry> = (walls.parts.iter().zip(&outlines).zip(&windows))
        .map(|((p, poly), its)| {
            let its = its.iter().map(|&i| (i, &project.windows[i]));
            part(p, poly, &holes, its)
        })
        .collect();
    for (k, e) in &refused {
        // With one building there is no other to tell it from.
        let same =
            |(j, o): &(usize, OwnError)| (geos.len() > 1 && o.reason() == e.reason()).then_some(*j);
        let parts = refused.iter().filter_map(same).collect();
        geos[*k].error = Some(CalcError {
            kind: CalcErrorKind::NotCovered,
            code: None,
            message_id: None,
            message: e.to_string(),
            parts,
            edges: Vec::new(),
            towers: Vec::new(),
            reason: Some(e.reason()),
        });
    }
    geos
}

/// Whether the building `part` is a valid job by itself.
fn sound(part: &RoofPart) -> bool {
    let mut alone = Project::new("");
    alone.parts.push(part.clone());
    alone.validate().is_ok()
}

/// The roofs among `outlines` the window `w` is taken off: each that its corner
/// lies well within (buildings on each other each have their own roof), else the
/// one it stands on at the edge, by the distances of `MODEL-019`. Of roofs it is
/// as near to that is the one most of it lies on.
fn roofs_of(w: &RoofWindow, outlines: &[Vec<Point2>]) -> Vec<usize> {
    let at = Point2::new(w.x, w.y);
    if !(w.width > 0.0 && w.height > 0.0) {
        return Vec::new();
    }
    crate::work::tick(outlines.iter().map(Vec::len).sum());
    let well_within =
        |poly: &[Point2]| inside(poly, at) && !near_boundary(poly, at, WindowPlan::ON_LINE);
    let all = (0..outlines.len()).filter(|&k| outlines[k].len() >= 3);
    let within: Vec<usize> = (all.clone().filter(|&k| well_within(&outlines[k]))).collect();
    if !within.is_empty() {
        return within;
    }
    let laid = shape(&window_outline(&[], w));
    for reach in [WindowPlan::ON_LINE, WindowPlan::REACH + POINT_EPS] {
        let held = (all.clone())
            .filter(|&k| near_boundary(&outlines[k], at, reach))
            .map(|k| {
                let on = clip::intersection(&laid, &shape(&outlines[k])).unsigned_area();
                (k, on)
            });
        let most = held
            .filter(|(_, on)| *on > SAME_AREA)
            .reduce(|a, b| if b.1 > a.1 + SAME_AREA { b } else { a });
        if let Some((k, _)) = most {
            return vec![k];
        }
    }
    Vec::new()
}

/// Areas closer than this are one, m²: the clipper puts corners on a grid.
const SAME_AREA: f64 = 1e-5;

/// A chimney or an opening in plan.
struct Hole<'a> {
    kind: OpeningKind,
    corners: &'a [Point2],
    area: f64,
    at: [f64; 4],
}

impl<'a> Hole<'a> {
    /// `None` for one without an area, or whose outline crosses itself: it is
    /// no input for the roof (`MODEL-019`), as on a pitched one.
    fn of(c: &'a Chimney, kind: OpeningKind) -> Option<Self> {
        let finite = c.corners.iter().all(|q| q.x.is_finite() && q.y.is_finite());
        (finite && c.corners.len() >= 3 && c.has_area() && !c.crosses()).then(|| Self {
            kind,
            corners: &c.corners,
            area: signed_area(&c.corners).abs(),
            at: bounds(&c.corners),
        })
    }
}

fn bounds(corners: &[Point2]) -> [f64; 4] {
    plan_box(corners.iter().map(|q| (q.x, q.y)))
}

fn shape(corners: &[Point2]) -> MultiPolygon<f64> {
    clip::one(to_geo(corners))
}

/// The area of `m`, `whole` where it is that but for the clipper's rounding.
fn area_of(m: &MultiPolygon<f64>, whole: f64) -> f64 {
    let a = m.unsigned_area();
    if (a - whole).abs() <= SAME_AREA {
        whole
    } else {
        a
    }
}

/// The outline moved out by the overhangs, counter-clockwise: the eave outline
/// the kernel gives the pitched roof on these walls (`MODEL-002`), `part` with
/// its walls on common lines (`MODEL-026`). Zero-length walls (direction
/// markers) are left out. A courtyard the overhangs close is joined to the
/// outline by a cut without width, there and back ([`is_cut`]).
fn eave_outline(part: &RoofPart) -> Result<Vec<Point2>, OwnError> {
    let Some(loops) = crate::own::eave_outline(part)? else {
        return Ok(whole_sides(corner_by_corner(part)));
    };
    let mut loops = loops.into_iter().map(whole_sides);
    let mut ring = loops.next().unwrap_or_default();
    // It starts where the drawing does.
    if let Some(first) = part.edges.first().map(|e| e.start) {
        let at = nearest(&ring, first);
        ring.rotate_left(at);
    }
    for mut yard in loops {
        crate::work::tick(ring.len() * yard.len());
        let ends = (yard.iter().enumerate())
            .map(|(k, &q)| (nearest(&ring, q), k))
            .min_by(|a, b| {
                let len = |&(i, k): &(usize, usize)| ring[i].distance(yard[k]);
                len(a).total_cmp(&len(b))
            });
        let Some((at, k)) = ends else { continue };
        yard.rotate_left(k);
        yard.extend([yard[0], ring[at]]);
        ring.splice(at + 1..at + 1, yard);
    }
    Ok(ring)
}

/// The closed `ring` with every straight side of it one side (`MODEL-013`):
/// without the corners within `POINT_EPS` of the one before, and without those
/// that near to the line from the one before to the one after, between the two.
fn whole_sides(mut ring: Vec<Point2>) -> Vec<Point2> {
    loop {
        let n = ring.len();
        crate::work::tick(n);
        let mut kept: Vec<Point2> = Vec::with_capacity(n);
        for (i, &q) in ring.iter().enumerate() {
            let before = kept.last().copied().unwrap_or(ring[n - 1]);
            let after = ring[(i + 1) % n];
            if !passed_by(before, q, after) {
                kept.push(q);
            }
        }
        if kept.len() == n || kept.len() < 3 {
            return ring;
        }
        ring = kept;
    }
}

/// Whether the side from `a` to `b` goes on through `q`, or `q` is `a`.
fn passed_by(a: Point2, q: Point2, b: Point2) -> bool {
    if a.distance(q) <= POINT_EPS {
        return true;
    }
    let len = a.distance(b);
    let u = Point2::new((b.x - a.x) / len, (b.y - a.y) / len);
    let (x, y) = (q.x - a.x, q.y - a.y);
    let along = x * u.x + y * u.y;
    len > POINT_EPS && (x * u.y - y * u.x).abs() <= POINT_EPS && along > 0.0 && along < len
}

/// The corner of `ring` nearest to `q`.
fn nearest(ring: &[Point2], q: Point2) -> usize {
    let off = |i: &usize| ring[*i].distance(q);
    (0..ring.len())
        .min_by(|a, b| off(a).total_cmp(&off(b)))
        .unwrap_or(0)
}

/// Whether the side of `ring` from its corner `i` is a cut to a courtyard, no
/// eave: the ring comes back along it.
fn is_cut(ring: &[Point2], i: usize) -> bool {
    let n = ring.len();
    let (a, b) = (ring[i], ring[(i + 1) % n]);
    crate::work::tick(n);
    (0..n).any(|k| ring[k] == b && ring[(k + 1) % n] == a)
}

/// The outline of walls the kernel does not take (some cross or touch each
/// other, which a flat roof does not refuse): each corner where the lines of
/// its two walls, moved out, meet; a step where they run in one direction.
fn corner_by_corner(part: &RoofPart) -> Vec<Point2> {
    let mut p = part.clone();
    p.normalize_ccw();
    let ends = p.edges.iter().skip(1).chain(p.edges.first());
    // Each wall by a point, its direction and its overhang.
    let walls: Vec<(Point2, Point2, f64)> = (p.edges.iter().zip(ends))
        .filter_map(|(e, next)| {
            let (a, b) = (e.start, next.start);
            let len = a.distance(b);
            let u = Point2::new((b.x - a.x) / len, (b.y - a.y) / len);
            (len > 1e-9).then_some((a, u, e.overhang))
        })
        .collect();
    let out_by = |a: Point2, u: Point2, by: f64| Point2::new(a.x + u.y * by, a.y - u.x * by);
    let mut out = Vec::with_capacity(walls.len());
    for (i, &(a, u, over)) in walls.iter().enumerate() {
        let (_, v, before) = walls[(i + walls.len() - 1) % walls.len()];
        let (p, q) = (out_by(a, v, before), out_by(a, u, over));
        let turn = v.x * u.y - v.y * u.x;
        if turn.abs() <= PARALLEL_EPS {
            out.push(p);
            out.push(q);
        } else {
            let s = ((q.x - p.x) * u.y - (q.y - p.y) * u.x) / turn;
            out.push(Point2::new(p.x + v.x * s, p.y + v.y * s));
        }
    }
    out
}

fn inside(poly: &[Point2], q: Point2) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.y > q.y) != (b.y > q.y) && q.x < a.x + (b.x - a.x) * (q.y - a.y) / (b.y - a.y) {
            c = !c;
        }
    }
    c
}

/// Whether the flat roof `geo` takes something off for a chimney or an opening
/// with these corners: some of its plan lies within the outline.
pub(crate) fn takes(geo: &RoofGeometry, corners: &[Point2]) -> bool {
    let Some(face) = geo.faces.first() else {
        return false;
    };
    let poly: Vec<Point2> = face
        .polygon
        .iter()
        .map(|q| Point2::new(q[0], q[1]))
        .collect();
    !boxes_apart(&bounds(corners), &bounds(&poly))
        && clip::intersection(&shape(corners), &shape(&poly)).unsigned_area() > SAME_AREA
}

/// What a hole takes off one roof.
struct Cut<'a> {
    hole: &'a Hole<'a>,
    /// Its plan on the roof.
    lying: MultiPolygon<f64>,
}

/// What holes took together: plans that do not meet, each with its box.
#[derive(Default)]
struct Taken(Vec<(MultiPolygon<f64>, [f64; 4])>);

impl Taken {
    /// What of `lying`, within `at`, is not taken yet.
    fn beside(&self, lying: &MultiPolygon<f64>, at: &[f64; 4]) -> MultiPolygon<f64> {
        crate::work::tick(self.0.len());
        (self.0.iter())
            .filter(|(_, b)| !boxes_apart(b, at))
            .fold(lying.clone(), |rest, (m, _)| clip::difference(&rest, m))
    }

    /// Adds `lying`, within `at`: one plan with those it may meet.
    fn add(&mut self, mut lying: MultiPolygon<f64>, mut at: [f64; 4]) {
        crate::work::tick(self.0.len());
        let mut apart = Vec::with_capacity(self.0.len() + 1);
        for (m, b) in self.0.drain(..) {
            if boxes_apart(&b, &at) {
                apart.push((m, b));
            } else {
                lying = clip::union(&m, &lying);
                at = [
                    at[0].min(b[0]),
                    at[1].min(b[1]),
                    at[2].max(b[2]),
                    at[3].max(b[3]),
                ];
            }
        }
        apart.push((lying, at));
        self.0 = apart;
    }
}

/// The sides of the chimneys among `cuts` the roof `poly` ends on: all of one
/// that stands by itself, and the outline of those that meet or reach the
/// edge of the roof.
fn chimney_sides(cuts: &[Cut], poly: &[Point2]) -> Vec<(Point2, Point2)> {
    let chimneys: Vec<&Cut> = (cuts.iter())
        .filter(|c| c.hole.kind == OpeningKind::Chimney)
        .collect();
    let mut sides = Vec::new();
    let mut meeting = Vec::new();
    crate::work::tick(chimneys.len() * chimneys.len());
    for (i, c) in chimneys.iter().enumerate() {
        let corners = c.hole.corners;
        let [x0, y0, x1, y1] = c.hole.at;
        let near = [
            x0 - DRAWN_EPS,
            y0 - DRAWN_EPS,
            x1 + DRAWN_EPS,
            y1 + DRAWN_EPS,
        ];
        let alone = (chimneys.iter().enumerate())
            .all(|(k, o)| k == i || boxes_apart(&near, &o.hole.at))
            && c.hole.area == area_of(&c.lying, c.hole.area)
            && !corners.iter().any(|&q| near_boundary(poly, q, DRAWN_EPS))
            // The end of a notch may lie on a side between its corners.
            && !poly.iter().any(|&q| near_boundary(corners, q, DRAWN_EPS));
        if alone {
            let ends = corners.iter().skip(1).chain(corners.first());
            sides.extend(corners.iter().copied().zip(ends.copied()));
        } else {
            meeting.push(c.lying.clone());
        }
    }
    if !meeting.is_empty() {
        sides.extend(sides_on_roof(&clip::union_all(meeting), poly));
    }
    sides
}

/// The sides of `blocks` with roof beside them: `DRAWN_EPS` off a side, the
/// roof `poly` is there and no block. So a side on the edge of the roof or
/// against the next chimney is none, drawn exactly or to the millimetre.
fn sides_on_roof(blocks: &MultiPolygon<f64>, poly: &[Point2]) -> Vec<(Point2, Point2)> {
    let rings: Vec<Vec<Point2>> = (blocks.iter())
        .flat_map(|p| std::iter::once(p.exterior()).chain(p.interiors()))
        .map(|r| {
            let mut ring: Vec<Point2> = r.0.iter().map(|c| Point2::new(c.x, c.y)).collect();
            ring.pop();
            ring
        })
        .collect();
    let corners: Vec<Point2> = rings.iter().flatten().chain(poly).copied().collect();
    let on_roof = |q: Point2| {
        crate::work::tick(corners.len());
        inside(poly, q) && rings.iter().filter(|r| inside(r, q)).count() % 2 == 0
    };
    let mut out = Vec::new();
    for ring in &rings {
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            let len = a.distance(b);
            if len <= 0.0 {
                continue;
            }
            let u = Point2::new((b.x - a.x) / len, (b.y - a.y) / len);
            let at = |t: f64| Point2::new(a.x + u.x * t, a.y + u.y * t);
            // What is beside the side changes only at a corner close to it.
            crate::work::tick(corners.len());
            let mut stops: Vec<f64> = (corners.iter())
                .map(|q| (q.x - a.x, q.y - a.y))
                .filter(|(x, y)| (u.x * y - u.y * x).abs() <= 2.0 * DRAWN_EPS)
                .map(|(x, y)| u.x * x + u.y * y)
                .filter(|t| *t > 0.0 && *t < len)
                .collect();
            stops.push(len);
            stops.sort_unstable_by(f64::total_cmp);
            let (mut from, mut open) = (0.0, None);
            for to in stops {
                let mid = at((from + to) / 2.0);
                let roof_at = |by: f64| on_roof(Point2::new(mid.x + u.y * by, mid.y - u.x * by));
                if roof_at(DRAWN_EPS) || roof_at(-DRAWN_EPS) {
                    open.get_or_insert(from);
                } else if let Some(start) = open.take() {
                    out.push((at(start), at(from)));
                }
                from = to;
            }
            if let Some(start) = open {
                out.push((at(start), b));
            }
        }
    }
    out
}

/// The flat roof of `part` with the outline `poly`, less the `holes` on it and
/// its own `windows`, each with its number in the job.
fn part<'a>(
    part: &RoofPart,
    poly: &[Point2],
    holes: &[Hole],
    windows: impl Iterator<Item = (usize, &'a RoofWindow)>,
) -> RoofGeometry {
    let z = part
        .edges
        .iter()
        .map(|e| e.eave_height)
        .fold(f64::NEG_INFINITY, f64::max);
    let mut geo = RoofGeometry::default();
    if poly.len() < 3 || !z.is_finite() {
        return geo;
    }
    let p3 = |p: Point2| [p.x, p.y, z];
    let n = poly.len();
    for i in (0..n).filter(|&i| !is_cut(poly, i)) {
        geo.lines.push(RoofLine {
            kind: LineKind::Eave,
            a: p3(poly[i]),
            b: p3(poly[(i + 1) % n]),
            side: None,
        });
    }
    let (roof, roof_at) = (shape(poly), bounds(poly));
    // What the roof still has: no object takes more (`GEO-005`).
    let gross = signed_area(poly).abs();
    let mut deducted = 0.0;
    let left = |deducted: f64| (gross - deducted).max(0.0);
    let mut cuts: Vec<Cut> = Vec::new();
    let mut taken_by_holes = Taken::default();
    crate::work::tick(holes.len());
    for hole in holes.iter().filter(|h| !boxes_apart(&h.at, &roof_at)) {
        let lying = clip::intersection(&shape(hole.corners), &roof);
        let own = taken_by_holes.beside(&lying, &hole.at);
        let area = area_of(&own, hole.area).min(left(deducted));
        if area > SAME_AREA {
            deducted += area;
            // A flat roof: the plan area is the area.
            geo.openings.push(Opening {
                kind: hole.kind,
                area,
                plan_area: area,
            });
        }
        taken_by_holes.add(lying.clone(), hole.at);
        cuts.push(Cut { hole, lying });
    }
    for (a, b) in chimney_sides(&cuts, poly) {
        geo.lines.push(RoofLine {
            kind: LineKind::AbutmentFront,
            a: p3(a),
            b: p3(b),
            side: None,
        });
    }
    for (window, w) in windows {
        let whole = w.width * w.height;
        let outline = window_outline(&[], w);
        let lying = clip::intersection(&shape(&outline), &roof);
        let on_roof = area_of(&taken_by_holes.beside(&lying, &bounds(&outline)), whole);
        let taken = on_roof.min(left(deducted));
        deducted += taken;
        geo.openings.push(Opening {
            kind: OpeningKind::Window,
            area: taken,
            plan_area: taken,
        });
        // The part's one face: the list and the plan sheet show the window
        // with it at its whole size, as on a pitched roof (`GEO-009`).
        geo.window_cuts.push(WindowCut {
            window,
            face: 0,
            width: w.width,
            height: w.height,
            taken,
            lost: taken,
            short: if on_roof > taken {
                vec![(0, on_roof - taken)]
            } else {
                Vec::new()
            },
        });
    }
    geo.faces.push(RoofFace {
        edge: 0,
        pitch_deg: 0.0,
        polygon: poly.iter().map(|&p| p3(p)).collect(),
        area: left(deducted),
        deducted,
        material: part
            .edges
            .first()
            .map_or(crate::model::DEFAULT_MATERIAL, |e| e.material),
    });
    geo
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::EdgeDef;

    fn wall(x: f64, y: f64, eave: f64, ov: f64) -> EdgeDef {
        EdgeDef {
            start: Point2::new(x, y),
            pitch_deg: 40.0,
            eave_height: eave,
            overhang: ov,
            half_hip: None,
            breaks: Vec::new(),
            priority: 0,
            direction_rad: None,
            clad: false,
            roof_continues: false,
            source: None,
            material: crate::model::DEFAULT_MATERIAL,
        }
    }

    // DACAD case FD2: L-shaped outline, a lower and a higher eave, one wall
    // with overhang 0.3, a 0.6 m chimney: face 82.2 m² less 0.36, eaves
    // 40 m at height 3.5, chimney sides 2.4 m WV.
    #[test]
    fn flat_roof_matches_dacad_fd2() {
        let mut p = Project::new("FD2");
        p.flat_roof = true;
        p.parts.push(RoofPart {
            height: None,
            drawn_to: 0.0,
            name: "L".into(),
            edges: vec![
                wall(0.0, 0.0, 3.0, 0.5),
                wall(10.0, 0.0, 3.0, 0.5),
                wall(10.0, 4.0, 3.5, 0.5),
                wall(6.0, 4.0, 3.5, 0.3),
                wall(6.0, 8.0, 3.0, 0.5),
                wall(0.0, 8.0, 3.0, 0.5),
            ],
        });
        p.chimneys.push(Chimney {
            corners: vec![
                Point2::new(1.0, 1.0),
                Point2::new(1.6, 1.0),
                Point2::new(1.6, 1.6),
                Point2::new(1.0, 1.6),
            ],
            height: 4.0,
        });
        let g = &generate_project(&p)[0];
        assert!((g.faces[0].area - (82.2 - 0.36)).abs() < 1e-6);
        let eave: f64 = g
            .lines
            .iter()
            .filter(|l| l.kind == LineKind::Eave)
            .map(|l| l.length())
            .sum();
        let wv: f64 = g
            .lines
            .iter()
            .filter(|l| l.kind == LineKind::AbutmentFront)
            .map(|l| l.length())
            .sum();
        assert!((eave - 40.0).abs() < 1e-9);
        assert!((wv - 2.4).abs() < 1e-9);
        assert!(g.lines.iter().all(|l| l.a[2] == 3.5));
    }
}
