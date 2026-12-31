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
use tectora_roof::predicates::{POINT_EPS, parallel};
use tectora_roof::{Knot, Profile, V2, Wall};

use crate::check::{boxes_apart, clip, plan_box};
use crate::geom::{Point2, signed_area};
use crate::model::{Chimney, EdgeDef, Project, RoofPart, RoofWindow};
use crate::own::DRAWN_EPS;
use crate::planar::{near_boundary, to_geo, window_outline};
use crate::result::{LineKind, Opening, OpeningKind, RoofFace, RoofGeometry, RoofLine, WindowCut};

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
    let outlines: Vec<Vec<Point2>> = walls.parts.iter().map(eave_outline).collect();
    let geos = (walls.parts.iter().zip(&outlines))
        .map(|(p, poly)| part(p, poly, &holes, &project.windows))
        .collect();
    let drawn = project.parts.iter().map(|p| p.edges.clone());
    OUTLINES.with(|o| *o.borrow_mut() = drawn.zip(outlines).collect());
    geos
}

thread_local! {
    /// The walls of every building of the flat roofs calculated last on this
    /// thread, as drawn, with its outline: [`takes`] is asked for each object
    /// right after, and answers by the roof there is.
    static OUTLINES: std::cell::RefCell<Vec<(Vec<EdgeDef>, Vec<Point2>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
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

/// The outline of the flat roof of `part`, a building as it is drawn, for `ask`.
fn with_outline<T>(part: &RoofPart, ask: impl Fn(&[Point2]) -> T) -> T {
    let known = OUTLINES.with(|o| {
        let all = o.borrow();
        crate::work::tick(all.len());
        (all.iter().find(|(walls, _)| *walls == part.edges)).map(|(_, poly)| ask(poly))
    });
    known.unwrap_or_else(|| {
        let mut alone = Project::new("");
        alone.parts.push(part.clone());
        let walls = crate::own::straighten(&alone).job;
        ask(&walls.parts.first().map_or_else(Vec::new, eave_outline))
    })
}

/// The outline moved out by the overhangs, counter-clockwise: the eave outline
/// the kernel gives the pitched roof on these walls (`MODEL-002`), `part` with
/// its walls on common lines (`MODEL-026`). Zero-length walls (direction
/// markers) are left out. A courtyard the overhangs close is joined to the
/// outline by a cut without width, there and back ([`is_cut`]).
fn eave_outline(part: &RoofPart) -> Vec<Point2> {
    let mut p = part.clone();
    p.normalize_ccw();
    let Some(loops) = eave_loops(&p) else {
        return corner_by_corner(&p);
    };
    let mut loops = loops.into_iter();
    let mut ring = loops.next().unwrap_or_default();
    // It starts where the drawing does.
    if let Some(first) = p.edges.first().map(|e| e.start) {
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
    ring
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

/// The loops of the eave outline, the outer one first. Of two rooms that meet
/// at a corner it is what the outlines of the two cover together. `None` where
/// the kernel takes the walls for no outline.
fn eave_loops(part: &RoofPart) -> Option<Vec<Vec<Point2>>> {
    // Two gables are apart exactly where they are of two rooms.
    let mut gables = part.clone();
    for e in &mut gables.edges {
        (e.pitch_deg, e.half_hip) = (90.0, None);
        e.breaks.clear();
    }
    let Some(rooms) = crate::own::rooms::room_eaves(&gables) else {
        return kernel_loops(&part.edges);
    };
    let of = |second: bool| {
        let walls = part.edges.iter().zip(&rooms);
        let its: Vec<EdgeDef> = (walls.filter(|(_, r)| r.apart(&rooms[0]) == second))
            .map(|(e, _)| e.clone())
            .collect();
        kernel_loops(&its).map(|l| plan_of(&l))
    };
    let both = clip::union(&of(false)?, &of(true)?);
    let rings = both.iter().map(|p| (p.exterior(), true));
    let holes = both.iter().flat_map(|p| p.interiors()).map(|r| (r, false));
    let loops = rings.chain(holes).map(|(r, outer)| {
        let mut ring = open_ring(r);
        if (signed_area(&ring) > 0.0) != outer {
            ring.reverse();
        }
        ring
    });
    Some(loops.collect())
}

/// What the outline `loops[0]` covers without its courtyards, the others.
fn plan_of(loops: &[Vec<Point2>]) -> MultiPolygon<f64> {
    let (outer, yards) = loops.split_at(loops.len().min(1));
    let of = |l: &[Vec<Point2>]| MultiPolygon::new(l.iter().map(|r| to_geo(r)).collect());
    match yards {
        [] => of(outer),
        _ => clip::difference(&of(outer), &of(yards)),
    }
}

/// The kernel's eave outline of `walls`, counter-clockwise, and the eaves round
/// the courtyards, clockwise: all walls with one eave and one pitch, so that no
/// wall stands back and the outline is that of the overhangs alone.
fn kernel_loops(walls: &[EdgeDef]) -> Option<Vec<Vec<Point2>>> {
    let v = |q: Point2| V2::new(q.x, q.y);
    let profile = Profile::new(vec![Knot { z: 0.0, slope: 1.0 }])?;
    let ends = walls.iter().skip(1).chain(walls.first());
    let walls: Vec<Wall> = (walls.iter().zip(ends))
        .map(|(e, next)| Wall {
            a: v(e.start),
            b: v(next.start),
            overhang: e.overhang,
            profile: profile.clone(),
            yields: false,
            eave_wall: true,
            direction: None,
        })
        .collect();
    let roof = tectora_roof::work::metered(crate::work::charge, || tectora_roof::roof(&walls));
    let roof = roof.ok().filter(|r| r.outline.len() >= 3)?;
    let ring = |l: Vec<V2>| l.into_iter().map(|q| Point2::new(q.x, q.y)).collect();
    let loops = std::iter::once(roof.outline).chain(roof.courtyards);
    Some(loops.map(ring).collect())
}

/// The outline of walls the kernel does not take (some cross or touch each
/// other, which a flat roof does not refuse): each corner where the lines of
/// its two walls, moved out, meet; a step where they run in one direction.
fn corner_by_corner(p: &RoofPart) -> Vec<Point2> {
    let n = p.edges.len();
    // Each wall as a line moved out (to the right of a counter-clockwise wall).
    let lines: Vec<(Point2, V2, f64)> = (0..n)
        .filter_map(|i| {
            let a = p.edges[i].start;
            let b = p.edges[(i + 1) % n].start;
            let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
            let u = V2::new((b.x - a.x) / len, (b.y - a.y) / len);
            (len > 1e-9).then_some((a, u, p.edges[i].overhang))
        })
        .collect();
    let m = lines.len();
    let mut out = Vec::with_capacity(m);
    for i in 0..m {
        let (a0, u0, over0) = lines[(i + m - 1) % m];
        let (a1, u1, over1) = lines[i];
        let moved = |a: Point2, u: V2, by: f64| Point2::new(a.x + u.y * by, a.y - u.x * by);
        let (p0, p1) = (moved(a0, u0, over0), moved(a1, u1, over1));
        if parallel(u0, u1) {
            if (over0 - over1).abs() > POINT_EPS {
                out.push(moved(a1, u0, over0));
            }
            out.push(p1);
            continue;
        }
        let t = ((p1.x - p0.x) * u1.y - (p1.y - p0.y) * u1.x) / u0.cross(u1);
        out.push(Point2::new(p0.x + u0.x * t, p0.y + u0.y * t));
    }
    out
}

/// The corners of `ring`, each once.
fn open_ring(ring: &geo::LineString<f64>) -> Vec<Point2> {
    let mut ring: Vec<Point2> = ring.0.iter().map(|c| Point2::new(c.x, c.y)).collect();
    ring.pop();
    ring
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

/// Whether the flat roof of `part` takes something off for an object with
/// these corners: some of its plan lies within the outline (a window is given
/// by its one corner, which has to).
pub(crate) fn takes(part: &RoofPart, corners: &[Point2]) -> bool {
    with_outline(part, |poly| match corners {
        _ if poly.len() < 3 => false,
        [] => false,
        [q] => inside(poly, *q),
        _ => {
            !boxes_apart(&bounds(corners), &bounds(poly))
                && clip::intersection(&shape(corners), &shape(poly)).unsigned_area() > SAME_AREA
        }
    })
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
        .map(open_ring)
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

fn part(part: &RoofPart, poly: &[Point2], holes: &[Hole], windows: &[RoofWindow]) -> RoofGeometry {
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
    crate::work::tick(windows.len());
    for (window, w) in windows.iter().enumerate() {
        let sized = w.width > 0.0 && w.height > 0.0;
        if !sized || !inside(poly, Point2::new(w.x, w.y)) {
            continue;
        }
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
