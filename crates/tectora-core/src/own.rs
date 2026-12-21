//! Tectora's own roof core (`tectora-roof`, ADR-0013) on a project: turns
//! a building's walls into the kernel's walls and profiles
//! (`docs/spec/model.md`) and its roof back into a [`RoofGeometry`] with
//! DACAD's line codes (MODEL-010).
//!
//! Not the engine that ships yet: [`crate::calc::generate_project`] still
//! calculates by the port. This module is what the comparison with the port,
//! the tests of the model and [`crate::calc::Engine::Own`] call, and it
//! refuses by name everything the model does not cover (MODEL-015) instead
//! of guessing.

use tectora_roof::{
    Block, BlockKind, Building, Joiner, Knot, LineKind as K, Profile, Roof, RoofError, V2, Wall,
};

use crate::check::{RoofWarning, WarningKind};
use crate::geom::{Point2, signed_area};
use crate::model::{Dormer, EdgeDef, Project, RoofPart};
use crate::result::{
    LineKind, Opening, OpeningKind, RoofFace, RoofGeometry, RoofLine, VergeSide, WindowCut,
};

/// Why the own core gives no roof for a building.
#[derive(Debug, Clone, PartialEq)]
pub enum OwnError {
    /// The model does not cover this input yet (MODEL-015).
    NotCovered(&'static str),
    /// The kernel refused the outline or stopped.
    Roof(RoofError),
}

impl std::fmt::Display for OwnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OwnError::NotCovered(what) => write!(f, "not covered by the own core: {what}"),
            OwnError::Roof(e) => write!(f, "own core: {e:?}"),
        }
    }
}

/// A pitch this close to 90° is a gable.
const GABLE_EPS: f64 = 1e-9;
/// Walls shorter than this have no length (the kernel's point tolerance).
const MARKER_EPS: f64 = 1e-7;
/// A wall that says its direction and is no longer than this is drawn as
/// a point: points are typed to the centimetre, so the mark and the corner
/// it belongs to can lie 7 mm apart (MODEL-021). The model's check of
/// walls on each other and the sweep fallback keep their 5 mm
/// (`model::MARKER_SNAP`) until a rule decides the shipping path.
const MARKER_LEN: f64 = 1e-2;
/// Two lines are parallel where the cross product of their directions is
/// no more than this against the lengths it comes from; a quadratic whose
/// leading coefficient is that small against the others is linear
/// (relative, MODEL-013).
const CROSS_EPS: f64 = 1e-12;
/// Float noise: two breaks along a line, or two points of a ring, this
/// close are one; a crossing this far past a side's end is on it; a face
/// with no more plan than this is upright (m, a fraction or m², MODEL-013).
const NOISE_EPS: f64 = 1e-12;
/// A crossing this fraction of a side past its end lies on it; a dormer's
/// run is followed to this fraction short of where it leaves its walls
/// (MODEL-013, MODEL-020).
const ALONG_EPS: f64 = 1e-9;
/// How slowly a dormer's line is taken to move at least, m per m of run:
/// it bounds only how far the run is followed (MODEL-020).
const RUN_FLOOR: f64 = 1e-3;
/// A side of what is kept of a dormer's roof lies on a side of the plan it
/// is kept in; a wall's corner is the corner a dormer's wall names; a
/// corner of a footprint is put back on a corner this near (m, MODEL-013).
const BORDER_EPS: f64 = 1e-6;
/// Along an upright under its building's roof: two points, stretches and
/// heights this close are one (m, MODEL-013).
const UPRIGHT_EPS: f64 = 1e-6;

fn slope(pitch_deg: f64) -> Result<f64, OwnError> {
    if !pitch_deg.is_finite() || pitch_deg <= 0.0 {
        return Err(OwnError::NotCovered("a pitch that is not positive"));
    }
    if pitch_deg >= 180.0 {
        return Err(OwnError::NotCovered("a pitch of half a turn or more"));
    }
    if (pitch_deg - 90.0).abs() <= GABLE_EPS {
        return Ok(0.0);
    }
    // Over 90° the wall leans outward and its line comes back out
    // (MODEL-023).
    Ok(1.0 / pitch_deg.to_radians().tan())
}

/// A wall's profile above its eave line (MODEL-004 to MODEL-007).
fn profile(e: &EdgeDef) -> Result<Profile, OwnError> {
    let mut knots = Vec::new();
    let first = slope(e.pitch_deg)?;
    // A gable may lean outward from its eave line; with a half-hip or a
    // pitch break above the lean it is refused (MODEL-023).
    if first < 0.0 && (e.half_hip.is_some() || !e.breaks.is_empty()) {
        return Err(OwnError::NotCovered(LEANS_PAST));
    }
    if first != 0.0 {
        knots.push(Knot {
            z: e.eave_height,
            slope: first,
        });
    }
    // A half-hip belongs to a gable; on an eave wall it means nothing
    // (MODEL-007).
    if let Some(h) = e.half_hip.as_ref().filter(|_| first == 0.0) {
        knots.push(Knot {
            z: h.height,
            slope: slope(h.pitch_deg)?,
        });
    }
    for b in &e.breaks {
        knots.push(Knot {
            z: b.height,
            slope: slope(b.pitch_deg)?,
        });
    }
    let profile =
        Profile::new(knots).ok_or(OwnError::NotCovered("a profile that is not finite"))?;
    // Above a plane a wall leans out no further than it has come in.
    if first >= 0.0 && !profile.stays_behind() {
        return Err(OwnError::NotCovered(LEANS_PAST));
    }
    Ok(profile)
}

/// Above a plane a wall may lean outward, never past its eave line
/// (MODEL-023).
const LEANS_PAST: &str = "a wall that leans out past its eave line";

/// Whether one of `edges` leans outward above a plane: there two planes
/// lie over each other. A gable that leans from its eave line has no
/// plane under it.
fn leans(edges: &[EdgeDef]) -> bool {
    let over = |p: f64| p > 90.0 + GABLE_EPS;
    edges.iter().any(|e| {
        e.half_hip.as_ref().is_some_and(|h| over(h.pitch_deg))
            || e.breaks.iter().any(|b| over(b.pitch_deg))
    })
}

/// One building as the kernel takes it: its walls, counter-clockwise, and
/// whether the part was drawn clockwise (wall `k` is then edge `n-1-k`).
fn kernel_walls(part: &RoofPart) -> Result<(Vec<Wall>, bool), OwnError> {
    let n = part.edges.len();
    if n < 3 {
        return Err(OwnError::Roof(RoofError::Input("fewer than three walls")));
    }
    // A wall that says which way it runs and is drawn shorter than walls
    // are drawn apart is a wall without length at its start: the wall
    // after it starts there (MODEL-021). Each is judged by its length as
    // drawn, and after several in a row the next wall starts where the
    // first of them does, wherever the outline begins.
    let drawn: Vec<Point2> = part.edges.iter().map(|e| e.start).collect();
    let mark = |i: usize| {
        let (a, b) = (drawn[i], drawn[(i + 1) % n]);
        part.edges[i].direction_rad.is_some() && (a.x - b.x).hypot(a.y - b.y) <= MARKER_LEN
    };
    let outline: Vec<Point2> = (0..n)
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
        .collect();
    // A wall without length is a marker of the port's input and means
    // nothing in the model.
    if (0..n).any(|i| {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let len = (a.x - b.x).hypot(a.y - b.y);
        // One of exactly no length that says which way it runs is a plane
        // from a point (MODEL-021).
        len <= MARKER_EPS && (len > 0.0 || part.edges[i].direction_rad.is_none())
    }) {
        return Err(OwnError::NotCovered("a wall without length"));
    }
    // Below its eave an eave wall stands on the wall line and its overhang
    // juts out above a lower roof beside it (MODEL-017).
    let is_eave = |e: &EdgeDef| e.pitch_deg < 90.0 - GABLE_EPS;
    // The kernel takes the building to the left of its walls; a part drawn
    // clockwise is handed over turned round.
    let reversed = signed_area(&outline) < 0.0;
    let mut walls = Vec::with_capacity(n);
    for k in 0..n {
        let i = if reversed { n - 1 - k } else { k };
        let e = &part.edges[i];
        let (from, to) = (outline[i], outline[(i + 1) % n]);
        let (a, b) = if reversed { (to, from) } else { (from, to) };
        walls.push(Wall {
            a: V2::new(a.x, a.y),
            b: V2::new(b.x, b.y),
            overhang: e.overhang,
            profile: profile(e)?,
            // Priority: where this plane and a parallel one come to lie
            // in one line, this one ends (MODEL-008).
            yields: e.priority != 0,
            eave_wall: is_eave(e),
            // A wall without length runs the way it says (MODEL-021).
            direction: e.direction_rad.map(|d| {
                let turn = if reversed { -1.0 } else { 1.0 };
                V2::new(d.cos() * turn, d.sin() * turn)
            }),
        });
    }
    Ok((walls, reversed))
}

fn kernel_roof(walls: &[Wall]) -> Result<Roof, OwnError> {
    tectora_roof::roof(walls).map_err(|e| match e {
        RoofError::NotCovered(what) => OwnError::NotCovered(what),
        e => OwnError::Roof(e),
    })
}

/// A kernel line as a result line with DACAD's code (MODEL-010). Left and
/// right are seen from outside the eave and do not depend on the way round
/// the part was drawn.
fn line_out(l: &tectora_roof::Line) -> RoofLine {
    let (kind, side) = match l.kind {
        K::Eave => (LineKind::Eave, None),
        K::Ridge => (LineKind::Ridge, None),
        K::Hip => (LineKind::Hip, None),
        K::Valley => (LineKind::Valley, None),
        K::WallValley => (LineKind::AbutmentSide, None),
        K::Break => (LineKind::Knick, None),
        K::ShedTop => (LineKind::Pult, None),
        K::Gutter => (LineKind::Gorge, None),
        K::WallFront => (LineKind::AbutmentFront, None),
        K::WallRear => (LineKind::AbutmentBack, None),
        K::VergeOblique => (LineKind::Verge, Some(VergeSide::Oblique)),
        K::VergeLeft => (LineKind::Verge, Some(VergeSide::Left)),
        K::VergeRight => (LineKind::Verge, Some(VergeSide::Right)),
    };
    RoofLine {
        side,
        ..RoofLine::new(kind, l.a, l.b)
    }
}

/// The notice naming the walls of `part` that `roof` took without their
/// overhang (MODEL-017, MODEL-024): every wall of each group whose lead is
/// in [`Roof::without_overhang`], as an edge of the part (`reversed`: the
/// part was handed over turned round, wall `k` is edge `n-1-k`), if it was
/// given an overhang above 0. `value` is the largest of those overhangs.
/// None where no such wall is left.
fn left_out(part: &RoofPart, reversed: bool, roof: &Roof) -> Option<RoofWarning> {
    let n = part.edges.len();
    let mut edges: Vec<usize> = roof
        .without_overhang
        .iter()
        .flat_map(|&lead| std::iter::once(lead).chain(roof.walls_of(lead)))
        .filter(|&k| k < n)
        .map(|k| if reversed { n - 1 - k } else { k })
        .filter(|&e| part.edges[e].overhang > 0.0)
        .collect();
    edges.sort_unstable();
    edges.dedup();
    let value = edges
        .iter()
        .map(|&e| part.edges[e].overhang)
        .fold(0.0, f64::max);
    (!edges.is_empty()).then(|| RoofWarning {
        edges,
        ..RoofWarning::new(WarningKind::OverhangLeftOut, value)
    })
}

/// Two faces of `roof` lie in one plane as drawn without lying in one
/// plane: parallel and apart by more than `SURFACE_EPS` and no more than
/// `DRAWN_EPS`, measured square to them (MODEL-017, MODEL-021).
fn planes_one_as_drawn(roof: &Roof) -> bool {
    use tectora_roof::predicates::{DRAWN_EPS, PARALLEL_EPS, SURFACE_EPS};
    let planes: Vec<[f64; 3]> = roof
        .faces
        .iter()
        .filter_map(|f| piece_plane(&f.polygon))
        .collect();
    planes.iter().enumerate().any(|(i, a)| {
        planes[i + 1..].iter().any(|b| {
            let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
            let apart = (a[2] - b[2]).abs();
            dx * dx + dy * dy <= PARALLEL_EPS * PARALLEL_EPS
                && apart > SURFACE_EPS
                && apart <= DRAWN_EPS * (1.0 + a[0] * a[0] + a[1] * a[1]).sqrt()
        })
    })
}

/// The wall a face of `lead`'s plane rises from (MODEL-025): walls in line
/// with one overhang and one profile are one plane to the kernel, which
/// reports its faces under the first of them; each face is the first's of
/// those that lie under its lowest edge (as the port reports a face), `lead`
/// where none does.
fn wall_under(roof: &Roof, walls: &[Wall], lead: usize, polygon: &[[f64; 3]]) -> usize {
    use tectora_roof::predicates::SURFACE_EPS;
    let Some(w) = walls.get(lead) else {
        return lead;
    };
    let (dx, dy) = (w.b.x - w.a.x, w.b.y - w.a.y);
    let len = dx.hypot(dy);
    if len.is_nan() || len <= 0.0 || polygon.is_empty() {
        return lead;
    }
    let at = |p: V2| ((p.x - w.a.x) * dx + (p.y - w.a.y) * dy) / len;
    let low = polygon.iter().map(|v| v[2]).fold(f64::INFINITY, f64::min);
    let (mut s0, mut s1) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in polygon.iter().filter(|v| v[2] <= low + SURFACE_EPS) {
        let s = at(V2::new(v[0], v[1]));
        s0 = s0.min(s);
        s1 = s1.max(s);
    }
    std::iter::once(lead)
        .chain(roof.walls_of(lead))
        .find(|&k| {
            walls.get(k).is_some_and(|o| {
                let (p, q) = (at(o.a), at(o.b));
                s1.min(p.max(q)) - s0.max(p.min(q)) > SURFACE_EPS
            })
        })
        .unwrap_or(lead)
}

/// The roof of one building standing alone, without objects; `None`
/// where two of its planes are one plane as drawn, which only the join of
/// the building with itself settles (MODEL-017: what lies under an
/// overhang that close is not built).
fn generate_part(part: &RoofPart) -> Result<Option<RoofGeometry>, OwnError> {
    let n = part.edges.len();
    let (walls, reversed) = kernel_walls(part)?;
    let edge_of = |k: usize| if reversed { n - 1 - k } else { k };
    let roof = kernel_roof(&walls)?;
    if planes_one_as_drawn(&roof) {
        return Ok(None);
    }
    let mut geo = RoofGeometry::default();
    for f in &roof.faces {
        let edge = edge_of(wall_under(&roof, &walls, f.wall, &f.polygon));
        geo.faces.push(RoofFace {
            edge,
            pitch_deg: (1.0 / f.slope).atan().to_degrees(),
            polygon: f.polygon.clone(),
            area: f.area,
            deducted: 0.0,
            material: part.edges[edge].material,
        });
    }
    for u in &roof.uprights {
        let is_gable = u
            .wall
            .is_some_and(|w| (part.edges[edge_of(w)].pitch_deg - 90.0).abs() <= GABLE_EPS);
        if is_gable {
            geo.gables.push(u.polygon.clone());
        }
    }
    let faces: Vec<Vec<[f64; 3]>> = roof.faces.iter().map(|f| f.polygon.clone()).collect();
    clad_gables(part, &walls, reversed, &faces, &mut geo);
    geo.lines.extend(roof.lines.iter().map(line_out));
    geo.warnings.extend(left_out(part, reversed, &roof));
    Ok(Some(geo))
}

/// How far a roof edge may lie off a gable's eave line and still be over
/// it, m.
const CLAD_EPS: f64 = 1e-6;

/// Books the clad gables of one building (MODEL-022): what of each stands
/// over its stretch of the eave line, from its own eave height up to the
/// edge of the building's roof `faces` over that line.
fn clad_gables(
    part: &RoofPart,
    walls: &[Wall],
    reversed: bool,
    faces: &[Vec<[f64; 3]>],
    geo: &mut RoofGeometry,
) {
    let n = part.edges.len();
    let edge_of = |k: usize| if reversed { n - 1 - k } else { k };
    // Every wall with a length: the way it runs, into the building, where
    // its eave line lies and where it starts and ends along it.
    let frame = |w: &Wall| {
        let d = w.b - w.a;
        let len = d.len();
        (len > MARKER_EPS).then(|| {
            let u = d * (1.0 / len);
            let into = u.left();
            (u, into, into.dot(w.a) - w.overhang, u.dot(w.a), u.dot(w.b))
        })
    };
    for (k, w) in walls.iter().enumerate() {
        let Some(def) = part.edges.get(edge_of(k)) else {
            continue;
        };
        if !(def.clad && (def.pitch_deg - 90.0).abs() <= GABLE_EPS) {
            continue;
        }
        let Some((u, into, line, from, to)) = frame(w) else {
            continue;
        };
        // The edges of the roof over the eave line, as `(s, z)` pairs
        // along the wall.
        let mut edges: Vec<[(f64, f64); 2]> = Vec::new();
        for f in faces {
            for i in 0..f.len() {
                let (p, q) = (f[i], f[(i + 1) % f.len()]);
                let on = |c: [f64; 3]| (into.dot(V2::new(c[0], c[1])) - line).abs() <= CLAD_EPS;
                let (sp, sq) = (u.dot(V2::new(p[0], p[1])), u.dot(V2::new(q[0], q[1])));
                if on(p) && on(q) && (sp - sq).abs() > CLAD_EPS {
                    edges.push(if sp < sq {
                        [(sp, p[2]), (sq, q[2])]
                    } else {
                        [(sq, q[2]), (sp, p[2])]
                    });
                }
            }
        }
        // As far beyond the wall's ends as the roof goes on over the line
        // without a gap (under the overhangs of the walls round the
        // corners), but not over another wall of this line.
        let (mut lo, mut hi) = (from, to);
        loop {
            let (l, h) = edges.iter().fold((lo, hi), |(l, h), e| {
                if e[0].0 <= h + CLAD_EPS && e[1].0 >= l - CLAD_EPS {
                    (l.min(e[0].0), h.max(e[1].0))
                } else {
                    (l, h)
                }
            });
            if l >= lo && h <= hi {
                break;
            }
            (lo, hi) = (l, h);
        }
        for (j, other) in walls.iter().enumerate() {
            let Some((ou, _, oline, ofrom, oto)) = frame(other) else {
                continue;
            };
            if j == k
                || ou.dot(u) < 1.0 - tectora_roof::predicates::PARALLEL_EPS
                || (oline - line).abs() > CLAD_EPS
            {
                continue;
            }
            if oto <= from + CLAD_EPS {
                lo = lo.max(from);
            }
            if ofrom >= to - CLAD_EPS {
                hi = hi.min(to);
            }
        }
        // Stretch by stretch between the ends of the edges: the highest
        // edge over it, from the gable's eave height up.
        let mut cuts: Vec<f64> = edges
            .iter()
            .flat_map(|e| [e[0].0, e[1].0])
            .chain([lo, hi])
            .filter(|s| *s >= lo && *s <= hi)
            .collect();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() <= CLAD_EPS);
        let z0 = def.eave_height;
        let at = |s: f64, z: f64| {
            let p = u * s + into * line;
            [p.x, p.y, z]
        };
        let (mut area, mut pieces) = (0.0, Vec::new());
        for pair in cuts.windows(2) {
            let (s, t) = (pair[0], pair[1]);
            let mid = (s + t) / 2.0;
            let height = |e: &[(f64, f64); 2], x: f64| {
                e[0].1 + (e[1].1 - e[0].1) * (x - e[0].0) / (e[1].0 - e[0].0)
            };
            let mut over: Vec<&[(f64, f64); 2]> = edges
                .iter()
                .filter(|e| e[0].0 <= mid && e[1].0 >= mid)
                .collect();
            over.sort_by(|a, b| height(b, mid).total_cmp(&height(a, mid)));
            let Some(top) = over.first() else { continue };
            // Where a lower plane ends on the wall too, the wall shows
            // from that plane up.
            let under = over
                .iter()
                .find(|e| height(e, mid) < height(top, mid) - CLAD_EPS);
            let foot = |x: f64| under.map_or(z0, |e| height(e, x).max(z0));
            // The stretch in the wall's own plane, `(along, up)`, cut off
            // at the eave height.
            let quad = [
                (s, foot(s)),
                (t, foot(t)),
                (t, height(top, t)),
                (s, height(top, s)),
            ];
            let mut shown: Vec<(f64, f64)> = Vec::with_capacity(6);
            for i in 0..4 {
                let (a, b) = (quad[i], quad[(i + 1) % 4]);
                if a.1 >= z0 {
                    shown.push(a);
                }
                if (a.1 > z0 && b.1 < z0) || (a.1 < z0 && b.1 > z0) {
                    shown.push((a.0 + (b.0 - a.0) * (z0 - a.1) / (b.1 - a.1), z0));
                }
            }
            let twice: f64 = (0..shown.len())
                .map(|i| {
                    let (a, b) = (shown[i], shown[(i + 1) % shown.len()]);
                    a.0 * b.1 - b.0 * a.1
                })
                .sum();
            let piece = twice / 2.0;
            if !(piece.is_finite() && piece > CLAD_EPS * CLAD_EPS) {
                continue;
            }
            area += piece;
            pieces.push(shown.iter().map(|&(x, z)| at(x, z)).collect());
        }
        if pieces.is_empty() {
            continue;
        }
        let edge = edge_of(k);
        geo.clad_area += area;
        crate::result::add_material_area(&mut geo.clad_materials, def.material, area);
        geo.clad_faces.push(crate::result::CladFace {
            edge,
            material: def.material,
            pieces,
            area,
        });
    }
}

/// A dormer's open chain of walls closed behind it by gables along
/// `back` (MODEL-020): its last wall runs back to the first point of
/// `back`, its first wall starts at the last, and a gable runs from each
/// point to the next. A wall without length in the chain only gives a
/// cheek its direction.
fn dormer_part(d: &Dormer, back: &[Point2]) -> Result<RoofPart, OwnError> {
    let n = d.edges.len();
    if n < 2 {
        return Err(OwnError::NotCovered("a dormer with fewer than two walls"));
    }
    let Some(&first_start) = back.last() else {
        return Err(OwnError::NotCovered("a dormer cheek without a direction"));
    };
    let end_of = |i: usize| d.edges.get(i + 1).map_or(d.end, |e| e.start);
    let mut edges: Vec<EdgeDef> = Vec::with_capacity(n + back.len());
    let mut first = d.edges[0].clone();
    first.start = first_start;
    edges.push(first);
    for i in 1..n - 1 {
        let (s, e) = (d.edges[i].start, end_of(i));
        if (s.x - e.x).hypot(s.y - e.y) > MARKER_EPS {
            edges.push(d.edges[i].clone());
        }
    }
    edges.push(d.edges[n - 1].clone());
    for &at in &back[..back.len() - 1] {
        let mut gable = d.edges[0].clone();
        gable.start = at;
        gable.pitch_deg = crate::model::GABLE_PITCH_DEG.ceil();
        gable.overhang = 0.0;
        gable.half_hip = None;
        gable.breaks = Vec::new();
        gable.priority = 0;
        gable.clad = false;
        edges.push(gable);
    }
    for e in &mut edges {
        e.direction_rad = None;
    }
    let part = RoofPart {
        height: None,
        name: "dormer".into(),
        edges,
    };
    if signed_area(&part.outline()) <= 0.0 {
        return Err(OwnError::NotCovered(
            "a dormer whose walls do not have its roof on their left",
        ));
    }
    Ok(part)
}

/// The lines a dormer's roof runs back along (MODEL-020). Line `s` starts
/// on the line through the feet of its cheeks, `f` (the first cheek, `s` =
/// 0) to `l` (the last, `s` = 1), and runs back in the direction between
/// the cheeks' own (each cheek's at its foot), so that the lines between
/// parallel cheeks are parallel and the lines between cheeks that are not
/// fan out between them. Beyond a cheek, over its overhang, the lines run
/// parallel to it, `-s` (or `s - 1`) m out from its foot. Line `s` passes
/// `at(s, t)` `t` along it.
struct Run {
    f: V2,
    l: V2,
    /// Back along the first and the last cheek, unit.
    d0: V2,
    d1: V2,
    /// Out from the first and from the last cheek, unit.
    out0: V2,
    out1: V2,
}

impl Run {
    fn dir(&self, s: f64) -> V2 {
        if s <= 0.0 {
            self.d0
        } else if s >= 1.0 {
            self.d1
        } else {
            self.d0 + (self.d1 - self.d0) * s
        }
    }

    fn foot(&self, s: f64) -> V2 {
        if s < 0.0 {
            self.f - self.out0 * s
        } else if s > 1.0 {
            self.l + self.out1 * (s - 1.0)
        } else {
            self.f + (self.l - self.f) * s
        }
    }

    fn at(&self, s: f64, t: f64) -> V2 {
        self.foot(s) + self.dir(s) * t
    }

    /// The lines through `p`, by their `s`, into `out`.
    fn through(&self, p: V2, out: &mut Vec<f64>) {
        let s = -(p - self.f).dot(self.out0);
        if s < 0.0 {
            out.push(s);
        }
        let s = 1.0 + (p - self.l).dot(self.out1);
        if s > 1.0 {
            out.push(s);
        }
        // Between the cheeks `p - f = s a + t (d0 + s e)`; crossed with the
        // line's direction: `(a x e) s² + (a x d0 - w x e) s - w x d0 = 0`.
        let (a, e, w) = (self.l - self.f, self.d1 - self.d0, p - self.f);
        let (qa, qb, qc) = (a.cross(e), a.cross(self.d0) - w.cross(e), -w.cross(self.d0));
        let roots = if qa.abs() <= CROSS_EPS * (qb.abs() + qc.abs()) {
            if qb == 0.0 {
                [f64::NAN, f64::NAN]
            } else {
                [-qc / qb, f64::NAN]
            }
        } else {
            let disc = qb * qb - 4.0 * qa * qc;
            if disc < 0.0 {
                [f64::NAN, f64::NAN]
            } else {
                let q = -0.5 * (qb + qb.signum() * disc.sqrt());
                [q / qa, if q == 0.0 { f64::NAN } else { qc / q }]
            }
        };
        out.extend(roots.into_iter().filter(|s| (0.0..=1.0).contains(s)));
    }
}

/// Where a dormer's roof may lie, and the walls it is calculated in
/// (MODEL-020).
struct Reach {
    /// The gable that closes the dormer's walls behind everything it may
    /// keep, from the last cheek to the first.
    back: Vec<Point2>,
    /// The plan the dormer's roof is kept in, each counter-clockwise.
    keep: Vec<Vec<V2>>,
    /// Where every line between the cheeks runs from the front over the
    /// building: the points where they leave it, from the last cheek to
    /// the first, which close the dormer's walls along the outline.
    along: Option<Vec<Point2>>,
    /// How wide the dormer's run is where its lines pass beside the
    /// building and it has no roof, measured along its front, m.
    beside: f64,
}

/// Where the roof of the dormer `d` may lie on the building whose eave
/// outline (and the courtyards its overhangs close) is `loops` (MODEL-020):
/// along every line of its [`Run`] up to the first point behind its front
/// where the line leaves the building's plan; a line whose foot lies
/// outside the plan from where it comes over the building, less the
/// overhang of the dormer's front. A line beside the building, never over
/// it, has no roof.
fn dormer_reach(d: &Dormer, loops: &[&[V2]]) -> Result<Reach, OwnError> {
    let n = d.edges.len();
    if n < 2 {
        return Err(OwnError::NotCovered("a dormer with fewer than two walls"));
    }
    let end_of = |i: usize| d.edges.get(i + 1).map_or(d.end, |e| e.start);
    let direction = |i: usize| -> Option<V2> {
        let (s, e) = (d.edges[i].start, end_of(i));
        let (dx, dy) = (e.x - s.x, e.y - s.y);
        let len = dx.hypot(dy);
        if len > MARKER_EPS {
            Some(V2::new(dx / len, dy / len))
        } else {
            let a = d.edges[i].direction_rad?;
            Some(V2::new(a.cos(), a.sin()))
        }
    };
    let (Some(first), Some(last)) = (direction(0), direction(n - 1)) else {
        return Err(OwnError::NotCovered("a dormer cheek without a direction"));
    };
    let (f, l) = (end_of(0), d.edges[n - 1].start);
    let run = Run {
        f: V2::new(f.x, f.y),
        l: V2::new(l.x, l.y),
        d0: -first,
        d1: last,
        out0: (-first).left(),
        out1: -last.left(),
    };
    // The lines cover the plan once where `(a + t e) x (d0 + s e)`, linear
    // in `s` and `t`, is positive: from the front at least to where the
    // cheeks would meet.
    let (a, e) = (run.l - run.f, run.d1 - run.d0);
    let (ja, jb, jc) = (a.cross(run.d0), a.cross(e), e.cross(run.d0));
    let (mut t_lo, mut t_hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for g in [ja, ja + jb] {
        if g.is_nan() || g <= MARKER_EPS * a.len() {
            return Err(OwnError::NotCovered(
                "a dormer whose walls do not have its roof on their left",
            ));
        }
        if jc > 0.0 {
            t_lo = t_lo.max(-g / jc);
        } else if jc < 0.0 {
            t_hi = t_hi.min(-g / jc);
        }
    }
    let (t_lo, t_hi) = (t_lo * (1.0 - ALONG_EPS), t_hi * (1.0 - ALONG_EPS));
    let sides: Vec<(V2, V2)> = loops
        .iter()
        .flat_map(|o| (0..o.len()).map(move |i| (o[i], o[(i + 1) % o.len()])))
        .collect();
    // Within the roof's plan: inside the outline and in no courtyard.
    let within = |p: V2| {
        crate::work::tick(sides.len());
        sides.iter().fold(false, |inside, &(a, b)| {
            if (a.y > p.y) != (b.y > p.y) && a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) > p.x {
                !inside
            } else {
                inside
            }
        })
    };
    // How far along `dir` from `at` the line crosses the line of side
    // `i`, and where along that side.
    let crossing = |at: V2, dir: V2, i: usize| -> Option<(f64, f64)> {
        let (p, q) = sides[i];
        let side = q - p;
        let den = dir.cross(side);
        if den.abs() <= CROSS_EPS * side.len() * dir.len() {
            return None;
        }
        Some(((p - at).cross(side) / den, (p - at).cross(dir) / den))
    };
    // Along a line from its foot: the side it enters the plan by, if its
    // foot lies outside, and the side it leaves by.
    let walk = |at: V2, dir: V2| -> Option<(Option<usize>, usize)> {
        crate::work::tick(sides.len());
        let mut ts: Vec<(f64, usize)> = (0..sides.len())
            .filter_map(|i| {
                let (t, s) = crossing(at, dir, i)?;
                ((-NOISE_EPS..=1.0 + NOISE_EPS).contains(&s) && t > MARKER_EPS).then_some((t, i))
            })
            .collect();
        ts.sort_by(|a, b| a.0.total_cmp(&b.0));
        ts.dedup_by(|a, b| (a.0 - b.0).abs() <= MARKER_EPS);
        let first = ts.first().map_or(2.0, |c| c.0);
        let mut inside = within(at + dir * (first / 2.0));
        let from_front = inside;
        let mut entry = None;
        for (k, &(t, i)) in ts.iter().enumerate() {
            let next = ts.get(k + 1).map_or(t + 1.0, |c| c.0);
            let after = within(at + dir * ((t + next) / 2.0));
            if !inside && after && entry.is_none() {
                entry = Some(i);
            }
            if inside && !after {
                return Some(((!from_front).then_some(entry).flatten(), i));
            }
            inside = after;
        }
        None
    };
    // Where the line that runs over the building may change: the lines
    // through the corners of the plan and through the points where the
    // front's line crosses a side, the cheeks and the ends of the overhangs
    // (with a metre to spare).
    let s_lo = -(1.0 + d.edges[0].overhang.max(0.0));
    let s_hi = 2.0 + d.edges[n - 1].overhang.max(0.0);
    let mut breaks = vec![s_lo, 0.0, 1.0, s_hi];
    let mut more = Vec::new();
    for &(p, q) in &sides {
        crate::work::tick(4);
        run.through(p, &mut more);
        let side = q - p;
        for (o, w, s0, ds, up_to) in [
            (run.f, run.out0, 0.0, -1.0, f64::INFINITY),
            (run.f, a, 0.0, 1.0, 1.0),
            (run.l, run.out1, 1.0, 1.0, f64::INFINITY),
        ] {
            let den = w.cross(side);
            if den.abs() <= CROSS_EPS * w.len() * side.len() {
                continue;
            }
            let (u, v) = ((p - o).cross(side) / den, (p - o).cross(w) / den);
            if (0.0..=1.0).contains(&v) && (0.0..=up_to).contains(&u) {
                more.push(s0 + ds * u);
            }
        }
    }
    breaks.extend(
        more.into_iter()
            .filter(|s| s.is_finite() && *s > s_lo && *s < s_hi),
    );
    breaks.sort_by(f64::total_cmp);
    breaks.dedup_by(|a, b| (*a - *b).abs() <= NOISE_EPS);
    // Between two breaks each line leaves the plan by one side (and enters
    // it by one): how far along at each end of the stretch.
    type Ends = [f64; 2];
    // A stretch's ends, and over the building where its lines enter the
    // outline (none from the front) and leave it.
    type Stretch = (Ends, Option<(Option<Ends>, Ends)>);
    let mut stretches: Vec<Stretch> = Vec::new();
    for w in breaks.windows(2) {
        let m = (w[0] + w[1]) / 2.0;
        let along = |s: f64, i: usize| crossing(run.foot(s), run.dir(s), i).map(|c| c.0);
        let over = walk(run.foot(m), run.dir(m)).and_then(|(entry, exit)| {
            let t = [along(w[0], exit)?.min(t_hi), along(w[1], exit)?.min(t_hi)];
            let entry = match entry {
                Some(i) => Some([along(w[0], i)?, along(w[1], i)?]),
                None => None,
            };
            Some((entry, t))
        });
        stretches.push(([w[0], w[1]], over));
    }
    if !stretches
        .iter()
        .any(|(s, over)| over.is_some() && s[0] < 1.0 && s[1] > 0.0)
    {
        return Err(OwnError::NotCovered(
            "a dormer whose cheeks do not run over the eave outline of its building",
        ));
    }
    // Ahead of the front the roof reaches no farther than the dormer's
    // walls and overhangs.
    let inward = a.left().unit().unwrap_or(run.d0);
    let ahead = d
        .edges
        .iter()
        .map(|e| e.start)
        .chain([d.end])
        .map(|p| -(V2::new(p.x, p.y) - run.f).dot(inward))
        .fold(0.0, f64::max);
    let overhangs: f64 = d.edges.iter().map(|e| e.overhang.max(0.0)).sum();
    let slowest = [run.d0, run.d1, (run.d0 + run.d1) * 0.5]
        .iter()
        .map(|v| v.len())
        .fold(1.0, f64::min);
    let far = ((1.0 + ahead + overhangs) / slowest.max(RUN_FLOOR)).min(-t_lo);
    // A line whose foot lies outside the plan starts where it comes over
    // the building, less the overhang of the dormer's front.
    let front_overhang = d.edges[1..n - 1]
        .iter()
        .map(|e| e.overhang.max(0.0))
        .fold(0.0, f64::max);
    let mut keep = Vec::new();
    let (mut front, mut back) = (Vec::new(), Vec::new());
    let mut deepest = f64::NEG_INFINITY;
    let mut flush = |front: &mut Vec<V2>, back: &mut Vec<V2>| {
        if !front.is_empty() {
            let mut ring: Vec<V2> = front.drain(..).chain(back.drain(..).rev()).collect();
            ring.dedup_by(|p, q| (*p - *q).len() <= NOISE_EPS);
            if ring.len() > 1 && (ring[0] - ring[ring.len() - 1]).len() <= NOISE_EPS {
                ring.pop();
            }
            if ring.len() >= 3 {
                keep.push(ring);
            }
        }
    };
    // The start and the end of the last line of the stretch before.
    let mut before: Option<(f64, f64)> = None;
    for (s, over) in &stretches {
        match over {
            Some((entry, t)) => {
                deepest = deepest.max(t[0]).max(t[1]);
                let start = entry.map_or([-far, -far], |e| {
                    [e[0] - front_overhang, e[1] - front_overhang]
                });
                // Two stretches that share no stretch of the line between
                // them (where the line through a corner of the outline
                // leaves it at once on one side and runs on on the other)
                // are kept in two outlines.
                if before.is_some_and(|(s0, t0)| t0.min(t[0]) - s0.max(start[0]) <= KEEP_EPS) {
                    flush(&mut front, &mut back);
                }
                before = Some((start[1], t[1]));
                front.push(run.at(s[0], start[0]));
                front.push(run.at(s[1], start[1]));
                back.push(run.at(s[0], t[0]));
                back.push(run.at(s[1], t[1]));
            }
            None => {
                before = None;
                flush(&mut front, &mut back);
            }
        }
    }
    flush(&mut front, &mut back);
    // The walls run back to a metre behind the deepest line.
    let t_back = (deepest + 1.0).min(t_hi);
    if t_back.is_nan() || t_back <= 0.0 {
        return Err(OwnError::NotCovered(
            "a dormer whose cheeks do not run over the eave outline of its building",
        ));
    }
    let to_point = |p: V2| Point2::new(p.x, p.y);
    let between: Vec<&Stretch> = stretches
        .iter()
        .filter(|(s, _)| s[0] >= 0.0 && s[1] <= 1.0)
        .collect();
    let along = between
        .iter()
        .all(|(_, over)| over.is_some_and(|(entry, _)| entry.is_none()))
        .then(|| {
            let mut chain: Vec<Point2> = Vec::new();
            for (s, over) in between.iter().rev() {
                let t = over.map_or([0.0, 0.0], |o| o.1);
                for p in [run.at(s[1], t[1]), run.at(s[0], t[0])] {
                    let p = to_point(p);
                    if chain.last().is_none_or(|q| q.distance(p) > MARKER_EPS) {
                        chain.push(p);
                    }
                }
            }
            // Corners on a straight side are no corners.
            let mut k = 1;
            while k + 1 < chain.len() {
                let (a, b, c) = (chain[k - 1], chain[k], chain[k + 1]);
                let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
                if cross.abs() <= MARKER_EPS * a.distance(c) {
                    chain.remove(k);
                } else {
                    k += 1;
                }
            }
            chain
        })
        .filter(|chain| chain.len() >= 2);
    let beside = stretches
        .iter()
        .filter(|(_, over)| over.is_none())
        .map(|(s, _)| (s[1].min(1.0) - s[0].max(0.0)).max(0.0))
        .sum::<f64>()
        * (run.l - run.f).len();
    Ok(Reach {
        back: vec![to_point(run.at(1.0, t_back)), to_point(run.at(0.0, t_back))],
        keep,
        along,
        beside,
    })
}

/// Whether `p` lies in one of the polygons `keep` or on its border.
fn in_keep(keep: &[Vec<V2>], p: V2) -> bool {
    keep.iter().any(|ring| {
        let n = ring.len();
        crate::work::tick(n);
        let mut inside = false;
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            if tectora_roof::predicates::segment_distance(p, a, b) <= KEEP_EPS {
                return true;
            }
            if (a.y > p.y) != (b.y > p.y) && a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) > p.x {
                inside = !inside;
            }
        }
        inside
    })
}

/// A hair beside a point or a line of a dormer, where the face under it
/// is looked for: before and behind the point its host is looked for,
/// either side of its end lines for its own face and the roof under them,
/// m (MODEL-020, MODEL-013).
const SIDE_PROBE: f64 = 1e-4;

/// How near the border of the plan a dormer is kept in a point lies on
/// it, and how near a corner of what is cut lies to where it is computed
/// from, m.
const KEEP_EPS: f64 = 1e-9;

/// The stretches of the segment from `p` to `q` that lie in `keep`, as
/// parts of it from 0 to 1.
fn kept_stretches(keep: &[Vec<V2>], p: V2, q: V2) -> Vec<(f64, f64)> {
    let d = q - p;
    let mut cuts = vec![0.0, 1.0];
    for ring in keep {
        let n = ring.len();
        crate::work::tick(n);
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            // A corner of the ring on the segment is a cut whatever the
            // sides beside it give: through a corner the crossing lies a
            // rounding past the end of both sides, and the cut is lost
            // (MATH-001 of own-core-39: a cheek's line through the corner
            // where the cheek leaves the outline).
            if tectora_roof::predicates::segment_distance(a, p, q) <= KEEP_EPS {
                cuts.push((a - p).dot(d) / d.dot(d));
            }
            let e = b - a;
            let den = d.cross(e);
            if den.abs() <= CROSS_EPS * d.len() * e.len() {
                if tectora_roof::predicates::segment_distance(a, p, q) <= KEEP_EPS
                    || tectora_roof::predicates::segment_distance(b, p, q) <= KEEP_EPS
                {
                    let dd = d.dot(d);
                    cuts.extend([(a - p).dot(d) / dd, (b - p).dot(d) / dd]);
                }
                continue;
            }
            let (u, v) = ((a - p).cross(e) / den, (a - p).cross(d) / den);
            if (0.0..=1.0).contains(&v) {
                cuts.push(u);
            }
        }
    }
    cuts.retain(|u| (0.0..=1.0).contains(u));
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() * d.len() <= KEEP_EPS);
    let mut out: Vec<(f64, f64)> = Vec::new();
    for w in cuts.windows(2) {
        if in_keep(keep, p + d * ((w[0] + w[1]) / 2.0)) {
            match out.last_mut() {
                Some(last) if last.1 == w[0] => last.1 = w[1],
                _ => out.push((w[0], w[1])),
            }
        }
    }
    out
}

/// How far a corner of what geo cuts may lie from the corner it is put
/// back on, m; a piece of a face no wider than this is no piece.
const SNAP_EPS: f64 = 1e-6;

/// `ring` without corners nearer than `POINT_EPS` to the one before, nor
/// corners on a straight side or where it turns straight back,
/// counter-clockwise.
fn tidy_ring(ring: &mut Vec<V2>) {
    use tectora_roof::predicates::POINT_EPS;
    loop {
        crate::work::tick(ring.len());
        ring.dedup_by(|p, q| (*p - *q).len() <= POINT_EPS);
        while ring.len() > 1 && (ring[0] - ring[ring.len() - 1]).len() <= POINT_EPS {
            ring.pop();
        }
        let n = ring.len();
        if n < 3 {
            ring.clear();
            return;
        }
        let Some(i) = (0..n).find(|&i| {
            let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let (u, v) = (b - a, c - b);
            u.cross(v).abs() <= POINT_EPS * (u.len() + v.len())
        }) else {
            break;
        };
        ring.remove(i);
    }
    if tectora_roof::predicates::signed_area(ring) < 0.0 {
        ring.reverse();
    }
}

/// Where the segments `a`-`b` and `c`-`d` cross, computed the same way
/// whichever way round either is given.
fn meet(a: V2, b: V2, c: V2, d: V2) -> Option<V2> {
    let order = |p: V2, q: V2| {
        if (p.x, p.y) <= (q.x, q.y) {
            (p, q)
        } else {
            (q, p)
        }
    };
    let ((a, b), (c, d)) = (order(a, b), order(c, d));
    let ((a, b), (c, d)) = if (a.x, a.y, b.x, b.y) <= (c.x, c.y, d.x, d.y) {
        ((a, b), (c, d))
    } else {
        ((c, d), (a, b))
    };
    let (u, v) = (b - a, d - c);
    let den = u.cross(v);
    if den.abs() <= CROSS_EPS * u.len() * v.len() {
        return None;
    }
    let s = (c - a).cross(v) / den;
    let t = (c - a).cross(u) / den;
    ((-ALONG_EPS..=1.0 + ALONG_EPS).contains(&s) && (-ALONG_EPS..=1.0 + ALONG_EPS).contains(&t))
        .then(|| a + u * s)
}

/// The name of a line where a face of plane gradient `g` ends on the
/// border from `a` to `b` of the plan it is kept in, the face on the
/// line's left: as a side of an opening is named (MODEL-019), level an
/// eave where it is the lowest edge of the face (the plane rises from it)
/// and a shed top where it is the highest (the plane falls away from it),
/// else a verge.
fn edge_kind(g: V2, a: [f64; 3], b: [f64; 3]) -> K {
    let u = V2::new(b[0] - a[0], b[1] - a[1]);
    let into = u.left();
    let level = tectora_roof::predicates::flat(b[2] - a[2], u.len());
    let up = g.unit();
    let u = u.unit().unwrap_or(V2::new(1.0, 0.0));
    if level && g.dot(into) > 0.0 {
        K::Eave
    } else if level {
        K::ShedTop
    } else if up.is_some_and(|up| u.cross(up).abs() > tectora_roof::predicates::PARALLEL_EPS) {
        K::VergeOblique
    } else if up.is_some_and(|up| into.dot(up.left()) < 0.0) {
        K::VergeLeft
    } else {
        K::VergeRight
    }
}

/// The roof of a dormer's closed walls `roof` as far as it lies in the
/// plan `keep` (MODEL-020): its faces, lines and upright faces there, and
/// where a face ends on the border of `keep` a line named by
/// [`edge_kind`] and, along each side of the border it ends on, an upright
/// face from its foot at `foot` (the gable `gable` of its walls) up to the
/// roof.
fn kept_in(roof: &Roof, keep: &[Vec<V2>], gable: usize, foot: f64) -> Result<Roof, OwnError> {
    let to_geo = |ring: &[V2]| {
        geo::Polygon::new(
            geo::LineString::from(ring.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>()),
            vec![],
        )
    };
    let region = geo::MultiPolygon::new(keep.iter().map(|r| to_geo(r)).collect());
    let k_sides: Vec<(V2, V2)> = keep
        .iter()
        .flat_map(|r| (0..r.len()).map(move |i| (r[i], r[(i + 1) % r.len()])))
        .collect();
    let mut out = Roof {
        faces: Vec::new(),
        uprights: Vec::new(),
        lines: Vec::new(),
        ..roof.clone()
    };
    // Per side of the border: the stretch of it faces end on, and how
    // high the roof is at its ends.
    let mut ends: Vec<Option<(f64, f64, f64)>> = vec![None; k_sides.len()];
    for face in &roof.faces {
        let plan: Vec<V2> = face.polygon.iter().map(|q| V2::new(q[0], q[1])).collect();
        let Some(plane) = piece_plane(&face.polygon) else {
            continue;
        };
        let m = plan.len();
        crate::work::tick(m * k_sides.len());
        let face_sides: Vec<(V2, V2)> = (0..m).map(|i| (plan[i], plan[(i + 1) % m])).collect();
        // Whole where it lies in `keep` and no side of the border crosses it.
        let crossed = face_sides
            .iter()
            .any(|&(p, q)| k_sides.iter().any(|&(a, b)| meet(p, q, a, b).is_some()));
        let rings: Vec<Vec<V2>> = if !crossed && plan.iter().all(|&p| in_keep(keep, p)) {
            vec![plan.clone()]
        } else {
            // Every corner of what is cut is a corner of the face or of the
            // border, or where their sides cross: put back on it exactly.
            let mut corners: Vec<V2> = plan.clone();
            corners.extend(keep.iter().flatten().copied());
            let mut crossings: Vec<V2> = Vec::new();
            for &(p, q) in &face_sides {
                for &(a, b) in &k_sides {
                    crossings.extend(meet(p, q, a, b));
                }
            }
            let nearest = |list: &[V2], p: V2| {
                list.iter()
                    .copied()
                    .min_by(|a, b| (*a - p).len().total_cmp(&(*b - p).len()))
                    .filter(|q| (*q - p).len() <= SNAP_EPS)
            };
            let cut = geo::BooleanOps::intersection(&to_geo(&plan), &region);
            let mut rings = Vec::new();
            for poly in &cut.0 {
                if !poly.interiors().is_empty() {
                    return Err(OwnError::NotCovered(
                        "a dormer roof with a hole in the plan it is kept in",
                    ));
                }
                let mut ring: Vec<V2> = poly
                    .exterior()
                    .coords()
                    .map(|c| {
                        let p = V2::new(c.x, c.y);
                        nearest(&corners, p)
                            .or_else(|| nearest(&crossings, p))
                            .unwrap_or(p)
                    })
                    .collect();
                tidy_ring(&mut ring);
                if ring.len() >= 3
                    && tectora_roof::predicates::signed_area(&ring) > SNAP_EPS * SNAP_EPS
                {
                    rings.push(ring);
                }
            }
            rings
        };
        let z = |p: V2| plane[0] * p.x + plane[1] * p.y + plane[2];
        let rise = (1.0 + plane[0] * plane[0] + plane[1] * plane[1]).sqrt();
        for ring in rings {
            let r = ring.len();
            for i in 0..r {
                let (p, q) = (ring[i], ring[(i + 1) % r]);
                let mid = (p + q) * 0.5;
                if (q - p).len() <= tectora_roof::predicates::POINT_EPS
                    || face_sides.iter().any(|&(a, b)| {
                        tectora_roof::predicates::segment_distance(mid, a, b)
                            <= tectora_roof::predicates::POINT_EPS
                    })
                {
                    continue;
                }
                let (a3, b3) = ([p.x, p.y, z(p)], [q.x, q.y, z(q)]);
                out.lines.push(tectora_roof::Line {
                    kind: edge_kind(V2::new(plane[0], plane[1]), a3, b3),
                    a: a3,
                    b: b3,
                    walls: [Some(face.wall), None],
                });
                // The side of the border it lies on: an upright face there.
                if let Some(k) = k_sides.iter().position(|&(a, b)| {
                    tectora_roof::predicates::segment_distance(mid, a, b) <= BORDER_EPS
                }) {
                    let (a, b) = k_sides[k];
                    let len = (b - a).len().max(f64::MIN_POSITIVE);
                    let along = |v: V2| (v - a).dot(b - a) / len;
                    let (s0, s1) = (along(p).min(along(q)), along(p).max(along(q)));
                    ends[k] = Some(match ends[k] {
                        None => (s0, s1, z(p).max(z(q))),
                        Some((lo, hi, top)) => (lo.min(s0), hi.max(s1), top.max(z(p)).max(z(q))),
                    });
                }
            }
            let area = tectora_roof::predicates::signed_area(&ring) * rise;
            out.faces.push(tectora_roof::Face {
                wall: face.wall,
                segment: face.segment,
                slope: face.slope,
                polygon: ring.iter().map(|&p| [p.x, p.y, z(p)]).collect(),
                area,
            });
        }
    }
    for l in &roof.lines {
        let (p, q) = (V2::new(l.a[0], l.a[1]), V2::new(l.b[0], l.b[1]));
        let at = |u: f64| {
            [
                l.a[0] + (l.b[0] - l.a[0]) * u,
                l.a[1] + (l.b[1] - l.a[1]) * u,
                l.a[2] + (l.b[2] - l.a[2]) * u,
            ]
        };
        if (q - p).len() <= tectora_roof::predicates::POINT_EPS {
            // A line straight up: where its foot is.
            if in_keep(keep, p) {
                out.lines.push(l.clone());
            }
            continue;
        }
        for (u0, u1) in kept_stretches(keep, p, q) {
            out.lines.push(tectora_roof::Line {
                a: at(u0),
                b: at(u1),
                ..l.clone()
            });
        }
    }
    for u in &roof.uprights {
        // Its line: its two corners furthest apart in plan.
        let plan = |q: &[f64; 3]| V2::new(q[0], q[1]);
        let mut ends2 = None;
        let mut far = 0.0;
        for a in &u.polygon {
            for b in &u.polygon {
                let d = (plan(b) - plan(a)).len();
                if d > far {
                    far = d;
                    ends2 = Some((plan(a), plan(b)));
                }
            }
        }
        let Some((p, q)) = ends2 else { continue };
        let kept = kept_stretches(keep, p, q);
        if kept == [(0.0, 1.0)] {
            out.uprights.push(u.clone());
            continue;
        }
        let dq = q - p;
        let along = |v: &[f64; 3]| (plan(v) - p).dot(dq) / dq.dot(dq);
        for (u0, u1) in kept {
            // The polygon between the two upright lines at `u0` and `u1`.
            let mut poly: Vec<[f64; 3]> = u.polygon.clone();
            for (bound, keep_above) in [(u0, true), (u1, false)] {
                let inside = |v: &[f64; 3]| {
                    if keep_above {
                        along(v) >= bound
                    } else {
                        along(v) <= bound
                    }
                };
                let mut next = Vec::with_capacity(poly.len() + 2);
                for i in 0..poly.len() {
                    let (v, w) = (poly[i], poly[(i + 1) % poly.len()]);
                    if inside(&v) {
                        next.push(v);
                    }
                    if inside(&v) != inside(&w) {
                        let k = (bound - along(&v)) / (along(&w) - along(&v));
                        next.push([
                            v[0] + (w[0] - v[0]) * k,
                            v[1] + (w[1] - v[1]) * k,
                            v[2] + (w[2] - v[2]) * k,
                        ]);
                    }
                }
                poly = next;
            }
            if poly.len() >= 3 {
                out.uprights.push(tectora_roof::Upright {
                    wall: u.wall,
                    area: u.area * (u1 - u0),
                    polygon: poly,
                });
            }
        }
    }
    for (k, end) in ends.iter().enumerate() {
        let Some((s0, s1, top)) = *end else {
            continue;
        };
        if top <= foot || s1 - s0 <= tectora_roof::predicates::POINT_EPS {
            continue;
        }
        let (a, b) = k_sides[k];
        let u = (b - a) * (1.0 / (b - a).len());
        let (p, q) = (a + u * s0, a + u * s1);
        out.uprights.push(tectora_roof::Upright {
            wall: Some(gable),
            polygon: vec![
                [p.x, p.y, foot],
                [q.x, q.y, foot],
                [q.x, q.y, top],
                [p.x, p.y, top],
            ],
            area: (s1 - s0) * (top - foot),
        });
    }
    Ok(out)
}

/// The plane a dormer stands on and, on a host wall with more than one
/// plane, the stretch of plan that plane has: `lo <= n . p + c <= hi`.
struct Host {
    part: usize,
    plane: [f64; 3],
    stretch: Option<([f64; 3], f64, f64)>,
}

/// How far behind the middle of a dormer's front its host is looked for,
/// m (MODEL-020, MODEL-013).
const HOST_PROBE: f64 = 1e-3;

/// How far a wall's plane may leave its stretch of the profile, m.
const STRETCH_EPS: f64 = 1e-6;

/// What the dormer `d` stands on over the wall of `part` from `a` to `b`:
/// the plane of the stretch of that wall's profile all of the dormer's
/// walls stand over (MODEL-020). `None` where `part` has no such wall.
fn wall_plane(
    k: usize,
    part: &RoofPart,
    a: Point2,
    b: Point2,
    d: &Dormer,
) -> Option<Result<Host, OwnError>> {
    let n = part.edges.len();
    let near = |p: Point2, q: Point2| (p.x - q.x).hypot(p.y - q.y) <= BORDER_EPS;
    let i = (0..n).find(|&i| {
        let (s, e) = (part.edges[i].start, part.edges[(i + 1) % n].start);
        (near(s, a) && near(e, b)) || (near(s, b) && near(e, a))
    })?;
    let def = &part.edges[i];
    let (s, e) = (def.start, part.edges[(i + 1) % n].start);
    let len = (e.x - s.x).hypot(e.y - s.y);
    if len <= MARKER_EPS {
        return None;
    }
    let none = || {
        Some(Err(OwnError::NotCovered(
            "a dormer without one roof plane under it",
        )))
    };
    let Ok(profile) = profile(def) else {
        return none();
    };
    // Into the building: left of the wall on a counter-clockwise outline.
    let turn = signed_area(&part.outline()).signum();
    let (nx, ny) = (-(e.y - s.y) / len * turn, (e.x - s.x) / len * turn);
    // How far in from the wall's eave line a point lies: every plane of
    // the wall starts there, its overhang out from the wall (MODEL-002).
    let c = def.overhang - (nx * s.x + ny * s.y);
    let knots = profile.knots();
    // Each stretch: where it starts (in from the eave line and up) and
    // where it ends, and its run per rise.
    let mut stretches = Vec::with_capacity(knots.len());
    let mut at = 0.0;
    for (j, knot) in knots.iter().enumerate() {
        let end = knots
            .get(j + 1)
            .map_or(f64::INFINITY, |next| at + (next.z - knot.z) * knot.slope);
        if knot.slope > 0.0 {
            stretches.push((at, end, knot.z, knot.slope));
        }
        if end.is_finite() {
            at = end;
        }
    }
    let plane = |&(lo, _, z, slope): &(f64, f64, f64, f64)| {
        let t = 1.0 / slope;
        [nx * t, ny * t, z + t * (c - lo)]
    };
    let host = match stretches.as_slice() {
        [] => return none(),
        // One plane: it counts beyond its face.
        [only] => Host {
            part: k,
            plane: plane(only),
            stretch: None,
        },
        many => {
            let ins: Vec<f64> = d
                .edges
                .iter()
                .map(|e| e.start)
                .chain([d.end])
                .map(|p| nx * p.x + ny * p.y + c)
                .collect();
            let Some(on) = many.iter().find(|&&(lo, hi, ..)| {
                ins.iter()
                    .all(|&v| v >= lo - STRETCH_EPS && v <= hi + STRETCH_EPS)
            }) else {
                return Some(Err(OwnError::NotCovered(
                    "a dormer over a pitch break of its host wall",
                )));
            };
            Host {
                part: k,
                plane: plane(on),
                stretch: Some(([nx, ny, c], on.0, on.1)),
            }
        }
    };
    Some(Ok(host))
}

/// The plane through a piece of roof, as `[gx, gy, c]`.
fn piece_plane(polygon: &[[f64; 3]]) -> Option<[f64; 3]> {
    let n = polygon.len();
    let (mut nx, mut ny, mut nz) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        nx += (a[1] - b[1]) * (a[2] + b[2]);
        ny += (a[2] - b[2]) * (a[0] + b[0]);
        nz += (a[0] - b[0]) * (a[1] + b[1]);
    }
    if nz.abs() <= NOISE_EPS {
        return None;
    }
    let (gx, gy) = (-nx / nz, -ny / nz);
    let c = polygon
        .iter()
        .map(|p| p[2] - gx * p[0] - gy * p[1])
        .sum::<f64>()
        / n as f64;
    (gx.is_finite() && gy.is_finite() && c.is_finite()).then_some([gx, gy, c])
}

fn inside_plan(polygon: &[[f64; 3]], p: Point2) -> bool {
    let n = polygon.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        if (a[1] > p.y) != (b[1] > p.y) && a[0] + (p.y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) > p.x
        {
            inside = !inside;
        }
    }
    inside
}

/// The roofs of several buildings as one (MODEL-018), with their dormers
/// and objects: every face once with the outline it has without the
/// objects and their share deducted on it (MODEL-025), every line where no
/// other building hides it, and the lines where two buildings meet with
/// the first of the two.
fn generate_joined(project: &Project) -> Result<Vec<RoofGeometry>, OwnError> {
    let parts = &project.parts;
    let mut walls = Vec::with_capacity(parts.len());
    let mut roofs = Vec::with_capacity(parts.len());
    for part in parts {
        let (w, reversed) = kernel_walls(part)?;
        roofs.push(kernel_roof(&w)?);
        walls.push((w, reversed));
    }
    let buildings: Vec<Building<'_>> = walls
        .iter()
        .zip(&roofs)
        .map(|((w, _), roof)| Building { walls: w, roof })
        .collect();
    // Every dormer: its closed walls, its roof alone, the building it
    // stands on and the plane of the roof under it.
    // The buildings joined without dormers and blocks: the roof the
    // dormers find their host on and the first of the joins below, joined
    // once.
    let mut joiner = Joiner::new(&buildings);
    let zero = joiner.join(&[], &[]);
    let bare = if project.dormers.is_empty() {
        None
    } else {
        Some(zero.clone().map_err(OwnError::Roof)?)
    };
    let mut dormer_walls = Vec::with_capacity(project.dormers.len());
    // Every dormer's closed walls as a part, and whether it was turned.
    let mut dormer_parts = Vec::with_capacity(project.dormers.len());
    let mut dormer_roofs = Vec::with_capacity(project.dormers.len());
    let mut dormer_hosts: Vec<Host> = Vec::with_capacity(project.dormers.len());
    // How wide each dormer stands beside its building, without roof there.
    let mut dormer_beside: Vec<f64> = Vec::with_capacity(project.dormers.len());
    for d in &project.dormers {
        let host = match d.host_wall {
            Some([a, b]) => parts
                .iter()
                .enumerate()
                .find_map(|(k, p)| wall_plane(k, p, a, b, d))
                .transpose()?,
            None => {
                // The roof just behind the middle of the dormer's first
                // wall with a length.
                let seed = (0..d.edges.len()).find_map(|i| {
                    let (s, e) = (
                        d.edges[i].start,
                        d.edges.get(i + 1).map_or(d.end, |e| e.start),
                    );
                    let len = (e.x - s.x).hypot(e.y - s.y);
                    (len > MARKER_EPS).then(|| {
                        Point2::new(
                            (s.x + e.x) / 2.0 - (e.y - s.y) / len * HOST_PROBE,
                            (s.y + e.y) / 2.0 + (e.x - s.x) / len * HOST_PROBE,
                        )
                    })
                });
                // Of the faces there (on their border too: a seed on the
                // eave outline or on a ridge is decided by geometry, not by
                // rounding) the one seen from above, the highest; between
                // two as high (the seed on a ridge, hip or valley) the one
                // under the front, a hair before the seed, else the one a
                // hair behind it.
                let into = (0..d.edges.len())
                    .find_map(|i| {
                        let (s, e) = (
                            d.edges[i].start,
                            d.edges.get(i + 1).map_or(d.end, |e| e.start),
                        );
                        ((e.x - s.x).hypot(e.y - s.y) > MARKER_EPS)
                            .then(|| V2::new(-(e.y - s.y), e.x - s.x).unit())
                    })
                    .flatten()
                    .unwrap_or(V2::new(0.0, 0.0));
                // On a ridge, hip or valley: the probe on faces of more
                // than one plane (on their border too, as below). Of those the
                // plane the front faces down (its fall has the larger part
                // along the front's outward square), so that where the
                // job lies, and on which side of the line the probe falls
                // by a fraction of a millimetre, decides nothing; a front
                // that faces down none of them, or down two alike, stands
                // on no one plane and is refused (MODEL-020; review
                // own-core-46 GAP-MATH-003, decided: the harness job 87665
                // took the north plane as drawn and the south one turned).
                let on_ridge = seed.and_then(|seed| {
                    use tectora_roof::predicates::DRAWN_EPS;
                    let at = V2::new(seed.x, seed.y);
                    let mut planes: Vec<(usize, [f64; 3])> = Vec::new();
                    for p in bare.iter().flat_map(|j| j.pieces.iter()) {
                        let n = p.polygon.len();
                        crate::work::tick(n);
                        let near = inside_plan(&p.polygon, seed)
                            || (0..n).any(|i| {
                                let (a, b) = (p.polygon[i], p.polygon[(i + 1) % n]);
                                tectora_roof::predicates::segment_distance(
                                    at,
                                    V2::new(a[0], a[1]),
                                    V2::new(b[0], b[1]),
                                ) <= KEEP_EPS
                            });
                        let Some(plane) = near.then(|| piece_plane(&p.polygon)).flatten() else {
                            continue;
                        };
                        let z = |q: [f64; 3]| q[0] * at.x + q[1] * at.y + q[2];
                        let same = |q: &[f64; 3]| {
                            (q[0] - plane[0]).hypot(q[1] - plane[1]) <= 1e-9
                                && (z(*q) - z(plane)).abs()
                                    <= DRAWN_EPS
                                        * (1.0 + plane[0] * plane[0] + plane[1] * plane[1]).sqrt()
                        };
                        if !planes.iter().any(|(_, q)| same(q)) {
                            planes.push((p.part, plane));
                        }
                    }
                    // Of the faces there the highest: only planes as high
                    // as it at the probe are on a ridge with it.
                    let height = |q: &[f64; 3]| q[0] * at.x + q[1] * at.y + q[2];
                    let top = planes
                        .iter()
                        .map(|(_, q)| height(q))
                        .fold(f64::NEG_INFINITY, f64::max);
                    planes.retain(|(_, q)| height(q) >= top - KEEP_EPS);
                    if planes.len() < 2 {
                        return None;
                    }
                    // How far each plane falls along the front's outward
                    // square, per metre of its fall.
                    let down = |q: &[f64; 3]| {
                        let g = q[0].hypot(q[1]);
                        if g <= 1e-9 {
                            0.0
                        } else {
                            (q[0] * into.x + q[1] * into.y) / g
                        }
                    };
                    let mut by: Vec<(f64, usize, [f64; 3])> =
                        planes.iter().map(|&(k, q)| (down(&q), k, q)).collect();
                    by.sort_by(|x, y| y.0.total_cmp(&x.0));
                    let first = *by.first()?;
                    let alike = by.get(1).is_some_and(|second| first.0 - second.0 <= 1e-9);
                    Some((first.0 > 1e-9 && !alike).then_some(Host {
                        part: first.1,
                        plane: first.2,
                        stretch: None,
                    }))
                });
                if let Some(None) = on_ridge {
                    return Err(OwnError::NotCovered(
                        "a dormer on a ridge, hip or valley whose front faces down none of its planes alone",
                    ));
                }
                on_ridge.flatten().or_else(|| {
                    seed.and_then(|seed| {
                        let at = V2::new(seed.x, seed.y);
                        let near = |q: V2| Point2::new(q.x, q.y);
                        let (before, behind) =
                            (near(at - into * SIDE_PROBE), near(at + into * SIDE_PROBE));
                        let mut best: Option<(f64, u8, Host)> = None;
                        for p in bare.iter().flat_map(|j| j.pieces.iter()) {
                            let n = p.polygon.len();
                            crate::work::tick(n);
                            let on = inside_plan(&p.polygon, seed)
                                || (0..n).any(|i| {
                                    let (a, b) = (p.polygon[i], p.polygon[(i + 1) % n]);
                                    tectora_roof::predicates::segment_distance(
                                        at,
                                        V2::new(a[0], a[1]),
                                        V2::new(b[0], b[1]),
                                    ) <= KEEP_EPS
                                });
                            let Some(plane) = on.then(|| piece_plane(&p.polygon)).flatten() else {
                                continue;
                            };
                            let z = plane[0] * at.x + plane[1] * at.y + plane[2];
                            let rank = if inside_plan(&p.polygon, before) {
                                2
                            } else if inside_plan(&p.polygon, behind) {
                                1
                            } else {
                                0
                            };
                            if best.as_ref().is_none_or(|(bz, br, _)| {
                                z > bz + KEEP_EPS || (z >= bz - KEEP_EPS && rank > *br)
                            }) {
                                best = Some((
                                    z,
                                    rank,
                                    Host {
                                        part: p.part,
                                        plane,
                                        stretch: None,
                                    },
                                ));
                            }
                        }
                        best.map(|b| b.2)
                    })
                })
            }
        };
        let Some(host) = host else {
            return Err(OwnError::NotCovered(
                "a dormer without one roof plane under it",
            ));
        };
        // The dormer's roof ends at the first of where it comes down to
        // its host plane and the eave outline of the building it stands
        // on (MODEL-020): its walls run back behind that outline, and of
        // its roof there stays what lies along its lines up to it; the
        // join keeps of that what lies above the host plane.
        let Some(loops) = roofs.get(host.part).map(|r| {
            std::iter::once(r.outline.as_slice())
                .chain(r.courtyards.iter().map(Vec::as_slice))
                .collect::<Vec<&[V2]>>()
        }) else {
            return Err(OwnError::NotCovered(
                "a dormer whose cheeks do not run over the eave outline of its building",
            ));
        };
        let reach = dormer_reach(d, &loops)?;
        dormer_beside.push(reach.beside);
        // Its roof from walls that run back behind all of that; the walls
        // the join takes its solid from closed along the outline where its
        // lines run over the building from the front, else with that gable.
        let behind = dormer_part(d, &reach.back)?;
        let whole = kernel_roof(&kernel_walls(&behind)?.0)?;
        let closed = reach.along.as_ref().and_then(|chain| {
            let part = dormer_part(d, chain).ok()?;
            let (w, reversed) = kernel_walls(&part).ok()?;
            Some((part, w, reversed))
        });
        let (part, w, reversed) = match closed {
            Some(closed) => closed,
            None => {
                let (w, reversed) = kernel_walls(&behind)?;
                (behind, w, reversed)
            }
        };
        // A gable that closes the walls: the last of the part's.
        let last = part.edges.len() - 1;
        let gable = if reversed { 0 } else { last };
        let roof = kept_in(&whole, &reach.keep, gable, d.edges[0].eave_height)?;
        dormer_roofs.push(roof);
        dormer_walls.push(w);
        dormer_parts.push((part, reversed));
        dormer_hosts.push(host);
    }
    let dormers: Vec<tectora_roof::Dormer<'_>> = dormer_walls
        .iter()
        .zip(&dormer_roofs)
        .zip(&dormer_hosts)
        .map(|((walls, roof), host)| tectora_roof::Dormer {
            walls,
            roof,
            host: host.plane,
        })
        .collect();
    // Chimneys and openings with a plan area (one without is a problem of
    // the object, never input for the roof), chimneys first.
    let outlines: Vec<(Vec<V2>, BlockKind)> = project
        .chimneys
        .iter()
        .map(|c| (c, BlockKind::Chimney))
        .chain(
            project
                .roof_openings
                .iter()
                .map(|c| (c, BlockKind::Opening)),
        )
        .filter(|(c, _)| c.has_area())
        .map(|(c, kind)| (c.corners.iter().map(|p| V2::new(p.x, p.y)).collect(), kind))
        .collect();
    let blocks: Vec<Block<'_>> = outlines
        .iter()
        .map(|(outline, kind)| Block {
            outline,
            kind: *kind,
        })
        .collect();
    // The roof with the first `count` dormers and, with all of them, the
    // chimneys and openings: the objects are booked one dormer at a time
    // and the chimneys and openings from the one join that has them all
    // (a join per chimney would cost a join for each of up to 500).
    fn join_of<'a>(
        joiner: &mut Joiner<'a>,
        zero: &Result<tectora_roof::Joined, RoofError>,
        dormers: &[tectora_roof::Dormer<'a>],
        blocks: &[Block<'_>],
    ) -> Result<tectora_roof::Joined, OwnError> {
        if dormers.is_empty() && blocks.is_empty() {
            zero.clone()
        } else {
            joiner.join(dormers, blocks)
        }
        .map_err(|e| match e {
            RoofError::NotCovered(what) => OwnError::NotCovered(what),
            e => OwnError::Roof(e),
        })
    }
    // The roof and its plan every face of a building has.
    type Shares = std::collections::BTreeMap<(usize, usize), (f64, f64)>;
    let sums = |j: &tectora_roof::Joined| -> Shares {
        let mut all = Shares::new();
        for p in j.pieces.iter().filter(|p| p.part < parts.len()) {
            let plan: Vec<V2> = p.polygon.iter().map(|q| V2::new(q[0], q[1])).collect();
            let s = all.entry((p.part, p.face)).or_default();
            s.0 += p.area;
            s.1 += tectora_roof::predicates::signed_area(&plan).abs();
        }
        all
    };
    let mut out = vec![RoofGeometry::default(); parts.len()];
    let book = |out: &mut Vec<RoofGeometry>, kind: OpeningKind, took: &Shares| {
        let mut per_part = vec![(0.0, 0.0); parts.len()];
        for (&(part, _), &(area, plan)) in took {
            if area > 0.0 {
                per_part[part].0 += area;
                per_part[part].1 += plan;
            }
        }
        for (geo, (area, plan_area)) in out.iter_mut().zip(per_part) {
            if area > 0.0 {
                geo.openings.push(Opening {
                    kind,
                    area,
                    plan_area,
                });
            }
        }
    };
    // The buildings joined without objects: the outlines of their faces
    // (which the objects do not cut, as with the port) and which of them
    // are joined.
    let bare = join_of(&mut joiner, &zero, &dormers[..0], &[])?;
    let mut footprints: Vec<Vec<Point2>> = Vec::new();
    let mut footprint_of: Vec<usize> = Vec::new();
    // What each dormer takes of the buildings' faces left by the dormers
    // before it: the dormers are cut in one after the other, each only
    // into the faces it meets.
    // Per dormer: what it took of each face, and the box of what cut them.
    let mut dormer_took: Vec<(Shares, Option<[f64; 4]>)> = Vec::new();
    let stepped = !dormers.is_empty() && {
        // Per face of the buildings: its share and its pieces before the
        // step.
        let mut before: Vec<Option<(f64, f64)>> = Vec::new();
        let mut kept: Vec<Vec<tectora_roof::Piece>> = Vec::new();
        let share = |pieces: &[tectora_roof::Piece]| -> Option<(f64, f64)> {
            let mut s: Option<(f64, f64)> = None;
            for p in pieces {
                let plan: Vec<V2> = p.polygon.iter().map(|q| V2::new(q[0], q[1])).collect();
                let s = s.get_or_insert_default();
                s.0 += p.area;
                s.1 += tectora_roof::predicates::signed_area(&plan).abs();
            }
            s
        };
        joiner
            .each_dormer(&dormers, |k, faces| {
                if k == 0 {
                    before = faces.iter().map(|f| share(f.pieces)).collect();
                    kept = faces.iter().map(|f| f.pieces.to_vec()).collect();
                    return Ok(());
                }
                let mut took = Shares::new();
                let mut lost: Option<[f64; 4]> = None;
                for (i, f) in faces.iter().enumerate() {
                    let Some(m) = f.took else {
                        if before[i].is_some() {
                            took.insert((f.part, f.face), (0.0, 0.0));
                        }
                        continue;
                    };
                    lost = Some(lost.map_or(m, |t| {
                        [
                            t[0].min(m[0]),
                            t[1].min(m[1]),
                            t[2].max(m[2]),
                            t[3].max(m[3]),
                        ]
                    }));
                    let after = share(f.pieces);
                    if let Some(b) = before[i] {
                        let a = after.unwrap_or_default();
                        took.insert((f.part, f.face), (b.0 - a.0, b.1 - a.1));
                    }
                    before[i] = after;
                }
                dormer_took.push((took, lost));
                // The dormer's plan on the roof: what of the buildings'
                // roof it took away. Only the pieces it cut changed: what
                // they covered and what is left of them covers less by
                // that, less what another face covers there.
                if lost.is_some() {
                    let bits = |p: &tectora_roof::Piece| -> Vec<u64> {
                        p.polygon.iter().flatten().map(|v| v.to_bits()).collect()
                    };
                    let mut gone: Vec<&[[f64; 3]]> = Vec::new();
                    let mut new: Vec<&[[f64; 3]]> = Vec::new();
                    let mut same: Vec<&[[f64; 3]]> = Vec::new();
                    for (i, f) in faces.iter().enumerate() {
                        if f.took.is_none() {
                            same.extend(f.pieces.iter().map(|p| p.polygon.as_slice()));
                            continue;
                        }
                        let now: std::collections::HashSet<Vec<u64>> =
                            f.pieces.iter().map(bits).collect();
                        let was: std::collections::HashSet<Vec<u64>> =
                            kept[i].iter().map(bits).collect();
                        for p in &kept[i] {
                            if !now.contains(&bits(p)) {
                                gone.push(&p.polygon);
                            }
                        }
                        for p in f.pieces {
                            if was.contains(&bits(p)) {
                                same.push(&p.polygon);
                            } else {
                                new.push(&p.polygon);
                            }
                        }
                    }
                    // What of the faces lies near what it took: within
                    // the box of what cut them.
                    let reach = lost.unwrap_or_default();
                    let over: Vec<&[[f64; 3]]> = same
                        .into_iter()
                        .filter(|p| {
                            let m = boxed3(p);
                            !(m[0] > reach[2] + LOST_NEAR
                                || reach[0] > m[2] + LOST_NEAR
                                || m[1] > reach[3] + LOST_NEAR
                                || reach[1] > m[3] + LOST_NEAR)
                        })
                        .collect();
                    // A face that lies below the roof the dormer took (under
                    // an overhang there, of its building or of another) was
                    // not seen from above and covers nothing of what the
                    // dormer took (MODEL-020): of each face left there, the
                    // part below a piece the dormer took is in its
                    // footprint, unless another face left there lies over
                    // it. Decided point by point, by where the planes pass
                    // each other (MATH-002 of own-core-40: decided by a
                    // piece's middle against the host plane, a piece of a
                    // lower building hidden under the roof there and in the
                    // open beyond counted whole, or not at all, as the join
                    // had cut it).
                    let left: Vec<&[[f64; 3]]> = new.iter().chain(&over).copied().collect();
                    let hidden: Vec<geo::MultiPolygon<f64>> =
                        left.iter().map(|p| hidden_under(p, &gone)).collect();
                    let hidden = hidden.iter().any(|h| !h.0.is_empty()).then(|| {
                        let all = hidden
                            .iter()
                            .fold(geo::MultiPolygon::new(Vec::new()), |a, h| {
                                geo::BooleanOps::union(&a, h)
                            });
                        let seen = left.iter().zip(&hidden).fold(
                            geo::MultiPolygon::new(Vec::new()),
                            |a, (p, h)| {
                                let plan = plan_overlay(std::iter::once(*p), std::iter::empty());
                                geo::BooleanOps::union(&a, &geo::BooleanOps::difference(&plan, h))
                            },
                        );
                        geo::BooleanOps::difference(&all, &seen)
                    });
                    // The pieces before and after the cut share their
                    // sides only up to rounding: made seamless first, or
                    // the difference keeps slits along those sides that
                    // run round a piece the dormer left (MATH-002).
                    let [gone, new, over] = seamless([gone, new, over]);
                    fn as_slices(v: &[Vec<[f64; 3]>]) -> Vec<&[[f64; 3]]> {
                        v.iter().map(Vec::as_slice).collect()
                    }
                    let (gone, new, over) = (as_slices(&gone), as_slices(&new), as_slices(&over));
                    // In one overlay, so that every corner is rounded
                    // to one grid: a union built up one piece at a time
                    // rounds each step to a grid of its own and leaves
                    // slits between pieces that share a side.
                    let mut lost =
                        plan_overlay(gone.iter().copied(), new.iter().chain(&over).copied());
                    if let Some(hidden) = hidden {
                        lost = geo::BooleanOps::union(&lost, &hidden);
                    }
                    let corners: Vec<Point2> = gone
                        .iter()
                        .chain(&new)
                        .chain(&over)
                        .flat_map(|p| p.iter().map(|q| Point2::new(q[0], q[1])))
                        .collect();
                    for fp in outlines_of(&lost, &corners) {
                        footprints.push(fp);
                        footprint_of.push(dormer_hosts[k - 1].part);
                    }
                }
                for (i, f) in faces.iter().enumerate() {
                    if f.took.is_some() {
                        kept[i] = f.pieces.to_vec();
                    }
                }
                Ok(())
            })
            .map_err(|e| match e {
                RoofError::NotCovered(what) => OwnError::NotCovered(what),
                e => OwnError::Roof(e),
            })?
    };
    // The roof with its dormers and without chimneys and openings.
    let mut with_dormers = if stepped {
        join_of(&mut joiner, &zero, &dormers[..dormers.len()], &[])?
    } else {
        bare.clone()
    };
    if stepped {
        // The steps cut the faces before the strips of MODEL-018 beside
        // lines closer than drawn: a strip the dormers made goes to the
        // last dormer that cut near it (the one with which it came), so
        // that the dormers' shares add up to what the faces lost.
        let (all, after) = (sums(&bare), sums(&with_dormers));
        let mut left: Shares = all
            .iter()
            .map(|(key, b)| {
                let a = after.get(key).copied().unwrap_or_default();
                (*key, (b.0 - a.0, b.1 - a.1))
            })
            .collect();
        for (took, _) in &dormer_took {
            for (key, t) in took {
                if let Some(l) = left.get_mut(key) {
                    l.0 -= t.0;
                    l.1 -= t.1;
                }
            }
        }
        let bits = |s: &tectora_roof::join::Strip| {
            (
                s.part,
                s.face,
                s.outline
                    .iter()
                    .flat_map(|q| [q.x.to_bits(), q.y.to_bits()])
                    .collect::<Vec<u64>>(),
            )
        };
        let had: std::collections::HashSet<_> = bare.strips.iter().map(bits).collect();
        for (&(part, face), &(area, plan)) in &left {
            crate::work::tick(1);
            if area.abs() <= OUTLINE_EPS && plan.abs() <= OUTLINE_EPS {
                continue;
            }
            crate::work::tick(with_dormers.strips.len() + dormer_took.len());
            // The last dormer that cut the face near each new strip.
            let near = |m: &[f64; 4], t: &[f64; 4]| {
                let by = tectora_roof::predicates::DRAWN_EPS + LOST_NEAR;
                !(m[0] > t[2] + by || t[0] > m[2] + by || m[1] > t[3] + by || t[1] > m[3] + by)
            };
            let cut_face = |k: &usize| {
                dormer_took[*k]
                    .0
                    .get(&(part, face))
                    .is_some_and(|t| t.0 > 0.0)
            };
            let mut to: Vec<(usize, f64)> = Vec::new();
            for strip in with_dormers
                .strips
                .iter()
                .filter(|s| s.part == part && s.face == face && !had.contains(&bits(s)))
            {
                let m = strip.outline.iter().fold(
                    [
                        f64::INFINITY,
                        f64::INFINITY,
                        f64::NEG_INFINITY,
                        f64::NEG_INFINITY,
                    ],
                    |m, q| [m[0].min(q.x), m[1].min(q.y), m[2].max(q.x), m[3].max(q.y)],
                );
                if let Some(k) = (0..dormer_took.len())
                    .rev()
                    .find(|k| dormer_took[*k].1.is_some_and(|t| near(&m, &t)))
                {
                    to.push((k, strip.area));
                }
            }
            let weight: f64 = to.iter().map(|t| t.1).sum();
            if to.is_empty() || weight <= 0.0 {
                // No new strip there: the last dormer that cut the face.
                to = (0..dormer_took.len())
                    .rev()
                    .find(cut_face)
                    .map(|k| (k, 1.0))
                    .into_iter()
                    .collect();
            }
            let weight: f64 = to.iter().map(|t| t.1).sum();
            for (k, w) in to {
                let t = dormer_took[k].0.entry((part, face)).or_default();
                t.0 += area * w / weight;
                t.1 += plan * w / weight;
            }
        }
        for (took, _) in &dormer_took {
            book(&mut out, OpeningKind::Dormer, took);
        }
    }
    if !stepped {
        let mut before = sums(&bare);
        for (d, host) in dormer_hosts.iter().enumerate() {
            let next = join_of(&mut joiner, &zero, &dormers[..d + 1], &[])?;
            let after = sums(&next);
            let took: Shares = before
                .iter()
                .map(|(key, b)| {
                    let a = after.get(key).copied().unwrap_or_default();
                    (*key, (b.0 - a.0, b.1 - a.1))
                })
                .collect();
            book(&mut out, OpeningKind::Dormer, &took);
            // The dormer's plan on the roof: what of the buildings' roof it
            // took away.
            for fp in plan_lost(&with_dormers, &next, parts.len()) {
                footprints.push(fp);
                footprint_of.push(host.part);
            }
            before = after;
            with_dormers = next;
        }
    }
    let joined = join_of(&mut joiner, &zero, &dormers[..dormers.len()], &blocks)?;
    // Each dormer taken alone: its roof above its host plane, how much
    // and how high (MODEL-020).
    let by_itself = joiner.dormers_alone(&dormers).map_err(OwnError::Roof)?;
    // What each chimney and opening took off each face, of a building or
    // of a dormer.
    let mut block_took: Vec<Shares> = vec![Shares::new(); blocks.len()];
    for t in &joined.taken {
        if let Some(took) = block_took.get_mut(t.block) {
            let s = took.entry((t.part, t.face)).or_default();
            s.0 += t.area;
            s.1 += t.plan_area;
        }
    }
    // What the faces lost to them beyond that: the strips of MODEL-018
    // beside lines of the objects closer than drawn to a line of the roof
    // (GEO-009). Each goes to the objects that took off that face, by what
    // they took, else to the objects near a new strip on it.
    {
        let every = |j: &tectora_roof::Joined| -> Shares {
            let mut all = Shares::new();
            for p in &j.pieces {
                crate::work::tick(p.polygon.len());
                let plan: Vec<V2> = p.polygon.iter().map(|q| V2::new(q[0], q[1])).collect();
                let s = all.entry((p.part, p.face)).or_default();
                s.0 += p.area;
                s.1 += tectora_roof::predicates::signed_area(&plan).abs();
            }
            all
        };
        let (before, after) = (every(&with_dormers), every(&joined));
        let span = |pts: &mut dyn Iterator<Item = V2>| {
            pts.fold(
                [
                    f64::INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::NEG_INFINITY,
                ],
                |m, q| [m[0].min(q.x), m[1].min(q.y), m[2].max(q.x), m[3].max(q.y)],
            )
        };
        let block_box: Vec<[f64; 4]> = blocks
            .iter()
            .map(|b| span(&mut b.outline.iter().copied()))
            .collect();
        let near = |m: &[f64; 4], t: &[f64; 4]| {
            let by = tectora_roof::predicates::DRAWN_EPS + LOST_NEAR;
            !(m[0] > t[2] + by || t[0] > m[2] + by || m[1] > t[3] + by || t[1] > m[3] + by)
        };
        for (key, b) in &before {
            crate::work::tick(block_took.len() + 1);
            let a = after.get(key).copied().unwrap_or_default();
            let taken: (f64, f64) = block_took
                .iter()
                .filter_map(|t| t.get(key))
                .fold((0.0, 0.0), |s, t| (s.0 + t.0, s.1 + t.1));
            let (area, plan) = (b.0 - a.0 - taken.0, b.1 - a.1 - taken.1);
            if area.abs() <= OUTLINE_EPS * (b.0.abs() + 1.0) {
                continue;
            }
            let mut to: Vec<(usize, f64)> = block_took
                .iter()
                .enumerate()
                .filter_map(|(k, t)| t.get(key).filter(|t| t.0 > 0.0).map(|t| (k, t.0)))
                .collect();
            if to.is_empty() {
                crate::work::tick(joined.strips.len() * (blocks.len() + 1));
                for strip in joined.strips.iter().filter(|s| (s.part, s.face) == *key) {
                    let m = span(&mut strip.outline.iter().copied());
                    if let Some(k) = (0..blocks.len()).find(|&k| near(&m, &block_box[k])) {
                        to.push((k, strip.area.max(OUTLINE_EPS)));
                    }
                }
            }
            let weight: f64 = to.iter().map(|t| t.1).sum();
            if weight <= 0.0 {
                continue;
            }
            for (k, w) in to {
                let t = block_took[k].entry(*key).or_default();
                t.0 += area * w / weight;
                t.1 += plan * w / weight;
            }
        }
    }
    for (b, took) in blocks.iter().zip(&block_took) {
        // What it took off a dormer's face is booked with the building the
        // dormer stands on (GEO-009).
        let mut by_part = Shares::new();
        for (&(part, face), t) in took {
            let key = match part.checked_sub(parts.len()) {
                Some(d) => (dormer_hosts[d].part, usize::MAX - d),
                None => (part, face),
            };
            let s = by_part.entry(key).or_default();
            s.0 += t.0;
            s.1 += t.1;
        }
        let kind = match b.kind {
            BlockKind::Chimney => OpeningKind::Chimney,
            BlockKind::Opening => OpeningKind::Hole,
        };
        book(&mut out, kind, &by_part);
    }
    // One face per plane of a building or a dormer: the pieces of each of
    // its faces as one outline (more than one only where the join parts a
    // face), from the roof before the objects that stand on it, so that,
    // as with the port, the objects do not cut a face's outline and its
    // `area` and `deducted` together are its outline's area (GEO-004).
    let home = |part: usize| {
        part.checked_sub(parts.len())
            .map_or(part, |d| dormer_hosts[d].part)
    };
    // Per face: its outlines, each with the area it had before the
    // objects, and its building's face it becomes.
    let mut outlines: std::collections::BTreeMap<(usize, usize), Vec<(Outline, usize)>> =
        std::collections::BTreeMap::new();
    for (source, dormer_faces) in [(&bare, false), (&with_dormers, true)] {
        let mut by_face: std::collections::BTreeMap<(usize, usize), Vec<&tectora_roof::Piece>> =
            std::collections::BTreeMap::new();
        for p in &source.pieces {
            if (p.part >= parts.len()) == dormer_faces {
                by_face.entry((p.part, p.face)).or_default().push(p);
            }
        }
        for (key, pieces) in by_face {
            let (part, face) = key;
            let (edge, slope, material) = match part.checked_sub(parts.len()) {
                Some(d) => {
                    let edges = &project.dormers[d].edges;
                    (
                        usize::MAX,
                        dormer_roofs[d].faces[face].slope,
                        // The dormer's roof belongs to its front wall, the
                        // middle one of its chain.
                        edges
                            .get(edges.len() / 2)
                            .map_or(crate::model::DEFAULT_MATERIAL, |e| e.material),
                    )
                }
                None => {
                    let f = &roofs[part].faces[face];
                    (f.wall, f.slope, crate::model::DEFAULT_MATERIAL)
                }
            };
            let mut list = Vec::new();
            for o in merged(&pieces) {
                // A face of the building: under the wall it rises from.
                let (edge, material) = match parts.get(part) {
                    Some(p) => {
                        let n = p.edges.len();
                        let k = wall_under(&roofs[part], &walls[part].0, edge, &o.polygon);
                        let e = if walls[part].1 { n - 1 - k } else { k };
                        (e, p.edges[e].material)
                    }
                    None => (edge, material),
                };
                let geo = &mut out[home(part)];
                list.push((o.clone(), geo.faces.len()));
                geo.faces.push(RoofFace {
                    edge,
                    pitch_deg: (1.0 / slope).atan().to_degrees(),
                    polygon: o.polygon,
                    area: 0.0,
                    deducted: o.area,
                    material,
                });
            }
            outlines.insert(key, list);
        }
    }
    // The face of its building every piece of the roof with its objects
    // lies in, and what of each face is left.
    let mut face_of = Vec::with_capacity(joined.pieces.len());
    for p in &joined.pieces {
        if let Some(d) = p.part.checked_sub(parts.len()) {
            // A dormer on one stretch of a wall with pitch breaks must
            // not run on over the next plane (MODEL-020).
            if let Some(([nx, ny, c], lo, hi)) = dormer_hosts[d].stretch
                && p.polygon.iter().any(|q| {
                    let v = nx * q[0] + ny * q[1] + c;
                    v < lo - STRETCH_EPS || v > hi + STRETCH_EPS
                })
            {
                return Err(OwnError::NotCovered(
                    "a dormer over a pitch break of its host wall",
                ));
            }
        }
        let Some(list) = outlines.get(&(p.part, p.face)) else {
            return Err(OwnError::NotCovered(
                "a piece of roof that is no face of the roof without objects",
            ));
        };
        let at = centroid(&p.polygon);
        let face = list
            .iter()
            .find(|(o, _)| inside_plan(&o.polygon, at))
            .or(list.first())
            .map_or(0, |(_, f)| *f);
        let geo = &mut out[home(p.part)];
        if let Some(f) = geo.faces.get_mut(face) {
            f.area += p.area;
            f.deducted -= p.area;
        }
        face_of.push(face);
    }
    // Rounding: a face that lost nothing has nothing deducted.
    for f in out.iter_mut().flat_map(|g| g.faces.iter_mut()) {
        if f.deducted.abs() <= OUTLINE_EPS * (f.area.abs() + 1.0) {
            f.deducted = 0.0;
        }
    }
    for (fp, k) in footprints.into_iter().zip(footprint_of) {
        out[k].footprints.push(fp);
    }
    // The roof a dormer's line may lie above: the roof as built, the
    // buildings' and the other dormers' faces where they are built (MODEL-020:
    // nothing is read inside another dormer's solid or in a slot taken out,
    // review own-core-51 MATH-002).
    let under: Vec<Under<'_>> = with_dormers
        .pieces
        .iter()
        .filter_map(|p| piece_plane(&p.polygon).map(|pl| (p.part, p.polygon.as_slice(), pl)))
        .collect();
    // Where nothing is built under a point: inside another dormer's solid
    // (within its walls, where its roof taken alone stands above its host)
    // the roof that dormer stands on, its host plane; elsewhere (a slot
    // taken out) the buildings' faces without dormers.
    let bare_under: Vec<Under<'_>> = bare
        .pieces
        .iter()
        .filter(|p| p.part < parts.len())
        .filter_map(|p| piece_plane(&p.polygon).map(|pl| (p.part, p.polygon.as_slice(), pl)))
        .collect();
    let solids: Vec<Solid<'_>> = dormer_parts
        .iter()
        .zip(&dormer_roofs)
        .zip(&dormer_hosts)
        .enumerate()
        .map(|(d, (((part, _), roof), host))| {
            let walls: Vec<[f64; 3]> = part
                .edges
                .iter()
                .map(|e| [e.start.x, e.start.y, 0.0])
                .collect();
            (parts.len() + d, walls, roof, host.plane)
        })
        .collect();
    // A difference counts as within a tolerance where it is no more than
    // the tolerance and `SURFACE_EPS` (MODEL-018, GAP-MATH-001 of
    // own-core-43, decided): typed to the tolerance, every pose answers
    // alike.
    use tectora_roof::predicates::{DRAWN_EPS, SURFACE_EPS};
    // How far above that roof each dormer's end lines rise, m.
    let mut raised_by = vec![0.0f64; project.dormers.len()];
    // A dormer's end lines on its host plane, whole: the join may part one
    // where other lines meet it, and the decisions below are taken for the
    // whole line, wherever the join parted it (MATH-002 of own-core-39).
    let mut on_host: Vec<(usize, tectora_roof::Line)> = Vec::new();
    // The other lines, and then the dormers' end lines as named, by part
    // (and whether it is an end line), paired before they are booked.
    let mut rest: Vec<(usize, tectora_roof::Line, bool)> = Vec::new();
    // A face of a dormer that is narrower than drawn between its end on
    // the host and its other sides is not built (MODEL-018), and no line
    // runs where it ends; but its end is still the dormer's end as drawn,
    // under which the upright face stands (MODEL-020, review own-core-51
    // MATH-006): by dormer, the face and its ends on the host.
    type Narrow = (usize, Vec<[f64; 3]>, Vec<([f64; 3], [f64; 3])>);
    let narrow: Vec<Narrow> = dormer_roofs
        .iter()
        .zip(&dormer_hosts)
        .enumerate()
        .flat_map(|(d, (roof, host))| {
            let joined = &joined;
            let pl = host.plane;
            let g = move |v: &[f64; 3]| v[2] - (pl[0] * v[0] + pl[1] * v[1] + pl[2]);
            roof.faces.iter().enumerate().filter_map(move |(fi, f)| {
                let ends = face_ends_on_host(&f.polygon, pl);
                // What of the face stands above the host lies within
                // `DRAWN_EPS` of its end in plan.
                let (a, b) = *ends.first()?;
                let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                let n = dx.hypot(dy);
                let thin = ends.len() == 1
                    && n > DRAWN_EPS
                    && f.polygon.iter().filter(|v| g(v) > SNAP_EPS).all(|v| {
                        ((v[0] - a[0]) * dy - (v[1] - a[1]) * dx).abs() / n
                            <= DRAWN_EPS + SURFACE_EPS
                    });
                // Built, if at all, in slivers: less than a tenth of a
                // strip `DRAWN_EPS` wide along the end.
                let built: f64 = joined
                    .pieces
                    .iter()
                    .filter(|p| p.part == parts.len() + d && p.face == fi)
                    .map(|p| p.area)
                    .sum();
                (thin && built <= 0.1 * DRAWN_EPS * n).then(|| (d, f.polygon.clone(), ends))
            })
        })
        .collect();
    // Within `DRAWN_EPS` of the face `face` in space.
    let by_face = |face: &[[f64; 3]], v: [f64; 3]| {
        (0..face.len()).any(|i| {
            let (a, b) = (face[i], face[(i + 1) % face.len()]);
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let n = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            let k = if n > 0.0 {
                (((v[0] - a[0]) * d[0] + (v[1] - a[1]) * d[1] + (v[2] - a[2]) * d[2]) / n)
                    .clamp(0.0, 1.0)
            } else {
                0.0
            };
            let w = [
                a[0] + d[0] * k - v[0],
                a[1] + d[1] * k - v[1],
                a[2] + d[2] * k - v[2],
            ];
            w[0].hypot(w[1]).hypot(w[2]) <= DRAWN_EPS + SURFACE_EPS
        })
    };
    for l in &joined.lines {
        let ends_on_host = l.part.checked_sub(parts.len()).filter(|&d| {
            matches!(l.line.kind, K::Valley | K::Break | K::Gutter)
                && [l.line.a, l.line.b].iter().all(|q| {
                    let pl = dormer_hosts[d].plane;
                    (q[2] - pl[0] * q[0] - pl[1] * q[1] - pl[2]).abs() <= SNAP_EPS
                })
        });
        match ends_on_host {
            Some(d) => on_host.push((d, l.line.clone())),
            None => {
                let mut line = l.line.clone();
                // A ridge whose second face is not built is the highest
                // edge of the one face it has: a shed top (MODEL-020,
                // review own-core-51 GAP-MATH-004).
                if line.kind == K::Ridge
                    && narrow.iter().any(|(d, face, _)| {
                        parts.len() + d == l.part && by_face(face, line.a) && by_face(face, line.b)
                    })
                {
                    line.kind = K::ShedTop;
                }
                rest.push((l.part, line, false));
            }
        }
    }
    // The stretches of the dormers' ends that the finding names, with
    // their heights.
    let mut raised: Vec<(usize, Vec<Raised>)> = Vec::new();
    // The upright faces under them that stand more than `DRAWN_EPS` high:
    // part, end line and face.
    let mut faces_up: Vec<(usize, tectora_roof::Line, Vec<[f64; 3]>)> = Vec::new();
    for (d, line, of) in whole_lines(on_host) {
        let pieces = above_roof(
            &line,
            &of,
            parts.len() + d,
            (&under, &solids, &bare_under),
            &joined.pieces,
        );
        let home = dormer_hosts[d].part;
        for (line, gable, h, over) in pieces {
            // The finding is told and measured on the roof the end is
            // built over, where it stands above it over more than is
            // drawn: a stretch shorter than `DRAWN_EPS` is a stub of the
            // join, there in one pose and gone in another (review
            // own-core-43 MATH-006).
            if h > 0.0 && line.length() > DRAWN_EPS + SURFACE_EPS {
                raised_by[d] = raised_by[d].max(h);
                raised.push((d, over));
            }
            if h > 0.0 && matches!(line.kind, K::Eave | K::ShedTop) {
                // A level end on the wall of another dormer that stands
                // above it is an abutment there (MODEL-018).
                let walls: Vec<Wall3<'_>> = dormer_parts
                    .iter()
                    .enumerate()
                    .filter(|&(e, _)| e != d)
                    .filter_map(|(e, (part, _))| {
                        let host = dormer_hosts.get(e)?;
                        Some((part, host.plane, parts.len() + e))
                    })
                    .collect();
                for piece in on_walls(&line, &walls, &joined.pieces) {
                    rest.push((parts.len() + d, piece, true));
                }
            } else {
                rest.push((parts.len() + d, line.clone(), true));
            }
            if let Some(g) = gable {
                if h > DRAWN_EPS + SURFACE_EPS {
                    faces_up.push((parts.len() + d, line, g.clone()));
                }
                out[home].gables.push(g);
            }
        }
    }
    // The end of a face that is not built gives the finding as far as it
    // stands above the roof; it is no line of its own.
    // Where nothing is built beside such an end (the face under the
    // dormer's face that is not built is inside its solid), the building's
    // face as drawn is the roof under it.
    let under_or_bare: Vec<Under<'_>> = under.iter().chain(&bare_under).cloned().collect();
    for (d, face, ends) in &narrow {
        // The face beside the end is the face as drawn.
        let beside = [tectora_roof::Piece {
            part: parts.len() + d,
            face: usize::MAX,
            polygon: face.clone(),
            area: 0.0,
        }];
        for &(a, b) in ends {
            let line = tectora_roof::Line {
                kind: K::Valley,
                a,
                b,
                walls: [None, None],
            };
            let of = [line.clone()];
            let at = (&under_or_bare[..], &solids[..], &bare_under[..]);
            for (line, _, h, over) in above_roof(&line, &of, parts.len() + d, at, &beside) {
                if h > 0.0 && line.length() > DRAWN_EPS + SURFACE_EPS {
                    raised_by[*d] = raised_by[*d].max(h);
                    raised.push((*d, over));
                }
            }
        }
    }
    // A line of another part against the upright face under a raised end
    // (MODEL-018, MODEL-020).
    let rest = against_faces(rest, &faces_up);
    for (part, line) in facing_ends_as_gutters(rest, &joined.pieces) {
        out[home(part)].lines.push(line_out(&line));
    }
    // Two dormers in one surface share an end where both their faces end
    // on it, and the join books it once, with one of them: the finding
    // goes to each dormer (with roof) for the part its own end, the dormer
    // taken alone above its own host, shares with the raised stretches
    // (within `DRAWN_EPS` in plan and height, over more than `DRAWN_EPS`):
    // the greatest height of the end over that part (MODEL-020, review
    // own-core-51 MATH-003).
    let own_ends: Vec<Vec<([f64; 3], [f64; 3])>> = dormer_roofs
        .iter()
        .zip(&dormer_hosts)
        .enumerate()
        .map(|(d, (roof, host))| {
            let with_roof = by_itself.get(d).is_some_and(|&(above, _)| above > ROOF_EPS);
            if with_roof {
                ends_on_host(roof, host.plane)
            } else {
                Vec::new()
            }
        })
        .collect();
    for (e, over) in &raised {
        // The raised stretches of one end lie on one line: shared as a
        // whole line, so that how the end is parted (by the pose) does not
        // make a piece at a corner, within `DRAWN_EPS` of another line
        // over a centimetre, share it (harness 5654, turned).
        let Some(&(a0, b0, _, _)) = over.first() else {
            continue;
        };
        let dir = [b0[0] - a0[0], b0[1] - a0[1], b0[2] - a0[2]];
        let key = |v: [f64; 3]| {
            (v[0] - a0[0]) * dir[0] + (v[1] - a0[1]) * dir[1] + (v[2] - a0[2]) * dir[2]
        };
        let ends = over.iter().flat_map(|&(a, b, _, _)| [a, b]);
        let (Some(wa), Some(wb)) = (
            ends.clone().min_by(|x, y| key(*x).total_cmp(&key(*y))),
            ends.max_by(|x, y| key(*x).total_cmp(&key(*y))),
        ) else {
            continue;
        };
        let w = [wb[0] - wa[0], wb[1] - wa[1], wb[2] - wa[2]];
        let ww = w[0] * w[0] + w[1] * w[1] + w[2] * w[2];
        if ww.is_nan() || ww <= 0.0 {
            continue;
        }
        let along = |v: [f64; 3]| {
            ((v[0] - wa[0]) * w[0] + (v[1] - wa[1]) * w[1] + (v[2] - wa[2]) * w[2]) / ww
        };
        for (d, own) in own_ends.iter().enumerate() {
            if d == *e {
                continue;
            }
            crate::work::tick(own.len() * over.len());
            for &o in own {
                let Some((lo, hi)) = shared_stretch((wa, wb), o) else {
                    continue;
                };
                // The greatest height of the raised stretches over it.
                for &(a, b, ha, hb) in over {
                    let (sa, sb) = (along(a), along(b));
                    if (sb - sa).abs() <= 0.0 {
                        continue;
                    }
                    let (c0, c1) = (sa.min(sb).max(lo), sa.max(sb).min(hi));
                    if c0 > c1 {
                        continue;
                    }
                    let h = |c: f64| ha + (hb - ha) * (c - sa) / (sb - sa);
                    raised_by[d] = raised_by[d].max(h(c0)).max(h(c1));
                }
            }
        }
    }
    // A dormer whose end stands above the roof under it, closed with an
    // upright face (MODEL-020): the finding names it with the greatest
    // height of that end above the roof under it.
    for (d, &h) in raised_by.iter().enumerate() {
        if h > 0.0 {
            out[dormer_hosts[d].part].warnings.push(RoofWarning {
                dormer: Some(d),
                ..RoofWarning::new(WarningKind::DormerEndAboveRoof, h)
            });
        }
    }
    // A dormer whose top stands above the highest point of its building's
    // roof (without dormers), as the check of any roof tells it
    // (`check::dormer_above_roof`), by the dormer: its top taken alone,
    // above its host, whatever other dormers leave of it.
    let top = |pieces: &[tectora_roof::Piece], k: usize| {
        pieces
            .iter()
            .filter(|p| p.part == k)
            .flat_map(|p| p.polygon.iter().map(|q| q[2]))
            .filter(|z| z.is_finite())
            .fold(f64::NEG_INFINITY, f64::max)
    };
    for d in 0..project.dormers.len() {
        let (Some(host), Some(&(_, high))) = (dormer_hosts.get(d), by_itself.get(d)) else {
            continue;
        };
        let above = high - top(&bare.pieces, host.part);
        if above.is_finite() && above > crate::check::DORMER_ABOVE_TOL + SURFACE_EPS {
            out[host.part].warnings.push(RoofWarning {
                dormer: Some(d),
                ..RoofWarning::new(WarningKind::DormerAboveRoof, above)
            });
        }
    }
    // A roof window takes what of it lies on its face off that face.
    for w in &project.windows {
        let Some(cut) = joined.window(w.x, w.y, w.width, w.height) else {
            continue;
        };
        let geo = &mut out[home(cut.part)];
        for &(piece, area) in &cut.pieces {
            let face = &mut geo.faces[face_of[piece]];
            face.area -= area;
            face.deducted += area;
        }
        let Some(&(first, _)) = cut.pieces.first() else {
            continue;
        };
        let cos = geo.faces[face_of[first]]
            .pitch_deg
            .to_radians()
            .cos()
            .max(0.0);
        geo.openings.push(Opening {
            kind: OpeningKind::Window,
            area: cut.area,
            plan_area: cut.area * cos,
        });
        geo.window_cuts.push(WindowCut {
            face: face_of[first],
            width: w.width,
            height: w.height,
        });
    }
    // Clad gables (MODEL-022). What of one stays where another building
    // or a dormer stands against it is not in the model yet (MODEL-015).
    type Box4 = (f64, f64, f64, f64);
    let grown = |b: Box4, x: f64, y: f64| (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
    let empty: Box4 = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    let boxes: Vec<Box4> = roofs
        .iter()
        .map(|r| r.outline.iter().fold(empty, |b, p| grown(b, p.x, p.y)))
        .collect();
    // A dormer is where its pieces of the joined roof are.
    let mut dormer_boxes = vec![empty; project.dormers.len()];
    for p in &joined.pieces {
        if let Some(d) = p.part.checked_sub(parts.len()) {
            dormer_boxes[d] = p
                .polygon
                .iter()
                .fold(dormer_boxes[d], |b, c| grown(b, c[0], c[1]));
        }
    }
    for (k, part) in parts.iter().enumerate() {
        let mut geo = RoofGeometry::default();
        let faces: Vec<Vec<[f64; 3]>> = roofs[k].faces.iter().map(|f| f.polygon.clone()).collect();
        clad_gables(part, &walls[k].0, walls[k].1, &faces, &mut geo);
        if geo.clad_faces.is_empty() {
            continue;
        }
        // The gable reaches into the box round another building's eave
        // outline or round a dormer.
        let met = geo.clad_faces.iter().any(|c| {
            let own = c
                .pieces
                .iter()
                .flatten()
                .fold(empty, |b, c| grown(b, c[0], c[1]));
            boxes
                .iter()
                .enumerate()
                .filter(|&(j, _)| j != k)
                .map(|(_, b)| b)
                .chain(&dormer_boxes)
                .any(|b| {
                    own.0 <= b.2 + MARKER_EPS
                        && own.2 >= b.0 - MARKER_EPS
                        && own.1 <= b.3 + MARKER_EPS
                        && own.3 >= b.1 - MARKER_EPS
                })
        });
        if met {
            return Err(OwnError::NotCovered(
                "a clad gable that another building or a dormer stands against",
            ));
        }
        out[k].clad_area = geo.clad_area;
        out[k].clad_materials = geo.clad_materials;
        out[k].clad_faces = geo.clad_faces;
    }
    // The buildings joined with each other: one whose roof the join cut
    // where the other stands (its roof alone loses plan there), as the
    // port names the roofs the Modellverschnitt cut against each other.
    let alone: Vec<geo::MultiPolygon<f64>> = roofs
        .iter()
        .map(|r| plan_union(r.faces.iter().map(|f| f.polygon.as_slice())))
        .collect();
    let left: Vec<geo::MultiPolygon<f64>> = (0..parts.len())
        .map(|k| {
            plan_union(
                bare.pieces
                    .iter()
                    .filter(|p| p.part == k)
                    .map(|p| p.polygon.as_slice()),
            )
        })
        .collect();
    let outline: Vec<geo::MultiPolygon<f64>> = roofs
        .iter()
        .map(|r| {
            let pts: Vec<Point2> = r.outline.iter().map(|p| Point2::new(p.x, p.y)).collect();
            geo::MultiPolygon::new(vec![crate::check::to_geo(&pts)])
        })
        .collect();
    for k in 0..parts.len() {
        let lost = geo::BooleanOps::difference(&alone[k], &left[k]);
        if geo::Area::unsigned_area(&lost) <= JOIN_EPS {
            continue;
        }
        for j in (0..parts.len()).filter(|&j| j != k) {
            let shared = geo::BooleanOps::intersection(&lost, &outline[j]);
            if geo::Area::unsigned_area(&shared) > JOIN_EPS {
                for (a, b) in [(k, j), (j, k)] {
                    if !out[a].joined_with.contains(&b) {
                        out[a].joined_with.push(b);
                    }
                }
            }
        }
    }
    for g in &mut out {
        g.joined_with.sort_unstable();
    }
    // The gables standing in 3D: each gable of a building alone, up to
    // the edges its building's faces in the joined roof have over it.
    for (k, part) in parts.iter().enumerate() {
        let n = part.edges.len();
        let edge_of = |w: usize| if walls[k].1 { n - 1 - w } else { w };
        let tops: Vec<&[[f64; 3]]> = bare
            .pieces
            .iter()
            .filter(|p| p.part == k)
            .map(|p| p.polygon.as_slice())
            .collect();
        for u in &roofs[k].uprights {
            let is_gable = u.wall.is_some_and(|w| {
                part.edges
                    .get(edge_of(w))
                    .is_some_and(|e| (e.pitch_deg - 90.0).abs() <= GABLE_EPS)
            });
            if is_gable {
                out[k].gables.extend(upright_under(&u.polygon, &tops));
            }
        }
    }
    // A dormer's gables, with the building it stands on: the gable that
    // closes its walls behind it lies under the roof and stands nowhere.
    for (d, ((part, reversed), roof)) in dormer_parts.iter().zip(&dormer_roofs).enumerate() {
        let n = part.edges.len();
        let tops: Vec<&[[f64; 3]]> = with_dormers
            .pieces
            .iter()
            .filter(|p| p.part == parts.len() + d)
            .map(|p| p.polygon.as_slice())
            .collect();
        for u in &roof.uprights {
            let is_gable = u.wall.is_some_and(|w| {
                let e = if *reversed { n.wrapping_sub(1 + w) } else { w };
                part.edges
                    .get(e)
                    .is_some_and(|e| (e.pitch_deg - 90.0).abs() <= GABLE_EPS)
            });
            if is_gable {
                out[dormer_hosts[d].part]
                    .gables
                    .extend(upright_under(&u.polygon, &tops));
            }
        }
    }
    // The walls taken without their overhang (MODEL-024): a building's
    // by their edges, a dormer's with the building it stands on, by the
    // dormer (its closed part numbers its walls otherwise than
    // `Dormer::edges`).
    for (k, part) in parts.iter().enumerate() {
        out[k]
            .warnings
            .extend(left_out(part, walls[k].1, &roofs[k]));
    }
    for (d, ((part, reversed), roof)) in dormer_parts.iter().zip(&dormer_roofs).enumerate() {
        if let Some(w) = left_out(part, *reversed, roof) {
            out[dormer_hosts[d].part].warnings.push(RoofWarning {
                dormer: Some(d),
                ..RoofWarning::new(WarningKind::OverhangLeftOut, w.value)
            });
        }
    }
    // A dormer that stands partly beside its building has no roof there
    // (MODEL-020); the finding names it, with how wide that part is along
    // its front (a width, never a height: a kind of its own).
    for (d, &beside) in dormer_beside.iter().enumerate() {
        if beside > MARKER_EPS {
            out[dormer_hosts[d].part].warnings.push(RoofWarning {
                dormer: Some(d),
                ..RoofWarning::new(WarningKind::DormerBesideBuilding, beside)
            });
        }
    }
    // A dormer no part of which, taken alone, lies above the plane it
    // stands on has no roof and does not vanish silently: the finding
    // names it, with its width along its front (GAP-MATH-001 of
    // own-core-40, decided). One that has roof alone but lies wholly
    // under later dormers is no such dormer: its opening says what it
    // took (MATH-002 of own-core-41).
    for (d, dormer) in project.dormers.iter().enumerate() {
        let (Some(host), Some(&(above, _))) = (dormer_hosts.get(d), by_itself.get(d)) else {
            continue;
        };
        if above <= ROOF_EPS {
            let n = dormer.edges.len();
            let f = dormer.edges.get(1).map_or(dormer.end, |e| e.start);
            let l = dormer
                .edges
                .get(n.saturating_sub(1))
                .map_or(dormer.end, |e| e.start);
            out[host.part].warnings.push(RoofWarning {
                dormer: Some(d),
                ..RoofWarning::new(WarningKind::DormerWithoutRoof, f.distance(l))
            });
        }
    }
    // In the result a roof line is whole, wherever the join parted it
    // (MODEL-018, MODEL-025); a whole line no longer than `DRAWN_EPS`
    // (with `SURFACE_EPS`) is no line of the roof as drawn (review
    // own-core-44 GAP-MATH-004, decided): what the join leaves of a cut at
    // the end of a line that went, there in one pose and not in another.
    for g in &mut out {
        whole_and_drawn(g);
    }
    Ok(out)
}

/// The lines of `g` whole (`whole_roof_lines`), without a whole line no
/// longer than `DRAWN_EPS` (with `SURFACE_EPS`): shorter than is drawn,
/// it is no line of the roof, in any result of the own core (MODEL-025;
/// review own-core-44 GAP-MATH-004 and own-core-45, decided: a hip roof
/// 10.004 x 10 m kept a ridge of 4 mm alone and lost it with a chimney).
fn whole_and_drawn(g: &mut RoofGeometry) {
    g.lines = whole_roof_lines(std::mem::take(&mut g.lines));
    g.lines.retain(|l| {
        l.length() > tectora_roof::predicates::DRAWN_EPS + tectora_roof::predicates::SURFACE_EPS
    });
}

/// The lines of one part's result whole: pieces of one code that lie on
/// one straight line in space (within `PIECE_EPS`, the longer one's
/// line) and share an end (within `PIECE_EPS`), or overlap with the one
/// going on past the other's end, are one line, from the
/// one's far end to the other's, measured along its longest piece,
/// wherever the join parted them and whatever faces lie beside each piece
/// (MODEL-025; review own-core-43 MATH-005 and MATH-007). The count of a
/// code is then its straight lines; its length is unchanged but for the
/// gaps of up to `PIECE_EPS` the join left between the pieces. A piece
/// that lies wholly over another rather than going on from or past its
/// end is not joined to it; joined to both through a third piece, the set is one line
/// from its lowest to its highest end (a piece left doubled counts once).
/// Each line stays where its first piece was in the list. The pieces are paired by a sweep of
/// their runs in x, so the work grows with the pairs whose boxes meet, not
/// with all pairs of lines.
fn whole_roof_lines(lines: Vec<RoofLine>) -> Vec<RoofLine> {
    use tectora_roof::join::PIECE_EPS;
    use tectora_roof::predicates::POINT_EPS;
    let sub = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let len = |v: [f64; 3]| v[0].hypot(v[1]).hypot(v[2]);
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    // Where `p` lies along the line through `x` (m from `x.a`), and how
    // far from it.
    let from = |x: &RoofLine, p: [f64; 3]| {
        let d = sub(x.b, x.a);
        let n = len(d);
        let t = dot(sub(p, x.a), d) / n;
        let w = sub(sub(p, x.a), [d[0] * t / n, d[1] * t / n, d[2] * t / n]);
        (t, len(w))
    };
    let usable = |l: &RoofLine| {
        let n = l.length();
        n.is_finite() && n > POINT_EPS && l.a.iter().chain(&l.b).all(|v| v.is_finite())
    };
    // One straight line on from the other's end: on the longer one's
    // line (a short piece's direction is the less certain), on the far
    // side of the shared end, within PIECE_EPS: the join leaves the
    // ends of its pieces micrometres apart.
    let runs_on = |x: &RoofLine, y: &RoofLine| {
        if x.kind != y.kind || x.side != y.side || !usable(x) || !usable(y) {
            return false;
        }
        let (x, y) = if y.length() > x.length() {
            (y, x)
        } else {
            (x, y)
        };
        let n = x.length();
        let ((ta, oa), (tb, ob)) = (from(x, y.a), from(x, y.b));
        if !(oa <= PIECE_EPS && ob <= PIECE_EPS) {
            return false;
        }
        let (lo, hi) = (ta.min(tb), ta.max(tb));
        // From the end or overlapping it, and on past it (review
        // own-core-45 MATH-002: pieces the join left overlapping by half
        // a millimetre stayed two, by pose).
        (lo - n).abs() <= PIECE_EPS
            || hi.abs() <= PIECE_EPS
            || (lo <= n + PIECE_EPS && hi > n + PIECE_EPS)
            || (hi >= -PIECE_EPS && lo < -PIECE_EPS)
    };
    // Both lie on the longer one's line.
    let in_line = |x: &RoofLine, y: &RoofLine| {
        let (x, y) = if y.length() > x.length() {
            (y, x)
        } else {
            (x, y)
        };
        from(x, y.a).1 <= PIECE_EPS && from(x, y.b).1 <= PIECE_EPS
    };
    let n = lines.len();
    let mut root: Vec<usize> = (0..n).collect();
    // The longest piece of each set, at its root.
    let mut longest: Vec<usize> = (0..n).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    // The pairs asked: two pieces of one code whose boxes meet, by a sweep
    // of their runs in x (the work grows with the pairs of pieces whose
    // runs overlap, not with all pairs of lines).
    let run = |l: &RoofLine, k: usize| (l.a[k].min(l.b[k]), l.a[k].max(l.b[k]));
    let mut runs: Vec<usize> = (0..n).filter(|&i| usable(&lines[i])).collect();
    runs.sort_by(|&i, &j| run(&lines[i], 0).0.total_cmp(&run(&lines[j], 0).0));
    for (k, &i) in runs.iter().enumerate() {
        let x = &lines[i];
        let (_, xhi) = run(x, 0);
        for &j in &runs[k + 1..] {
            let y = &lines[j];
            if run(y, 0).0 > xhi + PIECE_EPS {
                break;
            }
            crate::work::tick(1);
            let apart = |c: usize| {
                let ((a0, a1), (b0, b1)) = (run(x, c), run(y, c));
                b0 > a1 + PIECE_EPS || a0 > b1 + PIECE_EPS
            };
            if apart(1) || apart(2) || !runs_on(x, y) {
                continue;
            }
            let (x, y) = (find(&mut root, i), find(&mut root, j));
            // A piece shorter than PIECE_EPS lies on every line
            // through its end: two sets are one only where their
            // longest pieces lie on one line, so such a piece never
            // joins two lines at an angle.
            if x == y || !in_line(&lines[longest[x]], &lines[longest[y]]) {
                continue;
            }
            let (keep, gone) = (x.min(y), x.max(y));
            root[gone] = keep;
            if lines[longest[gone]].length() > lines[longest[keep]].length() {
                longest[keep] = longest[gone];
            }
        }
    }
    // Of each set: its lowest end along its longest line and that end,
    // its highest and that end (along its first line a piece square to the
    // line and under a micrometre long would give it that piece's ends,
    // MATH-005 of own-core-43).
    type Span = (f64, [f64; 3], f64, [f64; 3]);
    let mut span: Vec<Option<Span>> = vec![None; n];
    for i in 0..n {
        let r = find(&mut root, i);
        if r == i && longest[r] == r {
            continue;
        }
        let base = &lines[longest[r]];
        for e in [lines[i].a, lines[i].b] {
            let t = from(base, e).0;
            let s = span[r].get_or_insert((0.0, base.a, base.length(), base.b));
            if t < s.0 {
                (s.0, s.1) = (t, e);
            }
            if t > s.2 {
                (s.2, s.3) = (t, e);
            }
        }
    }
    let mut out = Vec::with_capacity(n);
    for (i, mut l) in lines.into_iter().enumerate() {
        if find(&mut root, i) != i {
            continue;
        }
        if let Some((_, a, _, b)) = span[i] {
            (l.a, l.b) = (a, b);
        }
        out.push(l);
    }
    out
}

/// How far apart points of one outline may lie, and the relative rounding
/// of the areas of a face put together from its pieces.
const OUTLINE_EPS: f64 = 1e-9;
/// Sloped area, m², of a dormer's roof above its host plane below which
/// it has none (MODEL-020).
const ROOF_EPS: f64 = 1e-9;
/// Plan area two buildings' roofs must lose to each other to be joined,
/// m².
const JOIN_EPS: f64 = 1e-4;

/// One outline of a face put together from its pieces of the joined roof,
/// with the area of those pieces.
#[derive(Debug, Clone)]
struct Outline {
    polygon: Vec<[f64; 3]>,
    area: f64,
}

/// A face of the roof under a dormer's line: its part, outline and plane.
type Under<'a> = (usize, &'a [[f64; 3]], [f64; 3]);
/// A dormer's solid: its part, its walls in plan (z unused), its roof taken
/// alone and its host plane.
type Solid<'a> = (usize, Vec<[f64; 3]>, &'a Roof, [f64; 3]);
/// The roof under a dormer's line: the faces as built, the dormers'
/// solids and the buildings' faces without dormers.
type Roofs<'a, 'b> = (&'b [Under<'a>], &'b [Solid<'a>], &'b [Under<'a>]);
/// A stretch of a dormer's end line, the upright face under it where it
/// lies above the roof, and how far above, m.
type EndPiece = (tectora_roof::Line, Option<Vec<[f64; 3]>>, f64, Vec<Raised>);
/// A stretch of a raised end over one plane: its ends and its heights
/// above that plane there, m.
type Raised = ([f64; 3], [f64; 3], f64, f64);

/// A dormer's end line on its host plane put together from the pieces the
/// join gave (each with its own kind), with those pieces.
type WholeLine = (usize, tectora_roof::Line, Vec<tectora_roof::Line>);

/// The lines `lines` (each with its dormer) with every two of one dormer
/// that continue each other in one straight line joined into one: what
/// the join parted where other lines meet it (and named valley, break or
/// gutter piece by piece) whole again, whichever way round and in
/// whichever order the pieces come; each with its pieces.
fn whole_lines(lines: Vec<(usize, tectora_roof::Line)>) -> Vec<WholeLine> {
    let near =
        |p: [f64; 3], q: [f64; 3]| (p[0] - q[0]).hypot(p[1] - q[1]).hypot(p[2] - q[2]) <= SNAP_EPS;
    let dir = |l: &tectora_roof::Line| {
        let d = [l.b[0] - l.a[0], l.b[1] - l.a[1], l.b[2] - l.a[2]];
        let n = d[0].hypot(d[1]).hypot(d[2]);
        (n > 0.0).then(|| [d[0] / n, d[1] / n, d[2] / n])
    };
    let in_line = |x: &tectora_roof::Line, y: &tectora_roof::Line| match (dir(x), dir(y)) {
        (Some(u), Some(v)) => {
            let c = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            c[0].hypot(c[1]).hypot(c[2]) <= tectora_roof::predicates::PARALLEL_EPS.sqrt()
        }
        _ => false,
    };
    let mut lines: Vec<WholeLine> = lines
        .into_iter()
        .map(|(d, l)| (d, l.clone(), vec![l]))
        .collect();
    let mut i = 0;
    while i < lines.len() {
        crate::work::tick(lines.len());
        let found = (i + 1..lines.len()).find_map(|j| {
            let ((d0, x, _), (d1, y, _)) = (&lines[i], &lines[j]);
            if d0 != d1 || !in_line(x, y) {
                return None;
            }
            // The ends the two do not share.
            [
                (x.a, x.b, y.a, y.b),
                (x.a, x.b, y.b, y.a),
                (x.b, x.a, y.a, y.b),
                (x.b, x.a, y.b, y.a),
            ]
            .into_iter()
            .find(|&(_, xs, ys, _)| near(xs, ys))
            .map(|(xa, _, _, yb)| (j, xa, yb))
        });
        match found {
            Some((j, a, b)) => {
                let (_, y, more) = lines.swap_remove(j);
                let (_, x, of) = &mut lines[i];
                // The same line whichever way round: from its lower-sorted end.
                let (a, b) = if (a[0], a[1], a[2]) <= (b[0], b[1], b[2]) {
                    (a, b)
                } else {
                    (b, a)
                };
                x.a = a;
                x.b = b;
                if x.walls[0].is_none() {
                    x.walls = y.walls;
                }
                of.extend(more);
            }
            None => i += 1,
        }
    }
    lines
}

/// The line `line` of the dormer `part` where its roof ends on its host
/// plane, in its stretches (MODEL-020): where it lies on the roof under it
/// or no more than `DRAWN_EPS` above it (`under`: part, outline and plane
/// of each face, the dormer's own left out) the line as it is; where
/// higher, past the edge of its host face, no valley but the end of the
/// dormer's face (in `pieces`) named as at the eave outline
/// ([`edge_kind`]), with the upright face that closes the dormer from it
/// down to that roof. Each with how far it rises above the roof there.
fn above_roof(
    line: &tectora_roof::Line,
    of: &[tectora_roof::Line],
    part: usize,
    roofs: Roofs<'_, '_>,
    pieces: &[tectora_roof::Piece],
) -> Vec<EndPiece> {
    use tectora_roof::predicates::{DRAWN_EPS, SURFACE_EPS};
    let (under, solids, bare) = roofs;
    let (a, b) = (line.a, line.b);
    let (p, q) = (V2::new(a[0], a[1]), V2::new(b[0], b[1]));
    let as_is = || {
        if of.is_empty() {
            vec![(line.clone(), None, 0.0, Vec::new())]
        } else {
            of.iter()
                .map(|l| (l.clone(), None, 0.0, Vec::new()))
                .collect()
        }
    };
    let len = (q - p).len();
    if len.is_nan() || len <= MARKER_EPS {
        return as_is();
    }
    let at = |u: f64| -> [f64; 3] {
        [
            a[0] + (b[0] - a[0]) * u,
            a[1] + (b[1] - a[1]) * u,
            a[2] + (b[2] - a[2]) * u,
        ]
    };
    // The dormer's face beside the line, and the side it lies on.
    let dir = (q - p).unit().unwrap_or(V2::new(1.0, 0.0));
    let mid = at(0.5);
    let off = dir.left() * SIDE_PROBE;
    let mut face: Option<([f64; 3], bool)> = None;
    for (side, sign) in [(true, 1.0), (false, -1.0)] {
        crate::work::tick(pieces.len());
        let pt = Point2::new(mid[0] + off.x * sign, mid[1] + off.y * sign);
        if let Some(pl) = pieces
            .iter()
            .filter(|pc| pc.part == part && inside_plan(&pc.polygon, pt))
            .find_map(|pc| piece_plane(&pc.polygon))
        {
            face = Some((pl, side));
            break;
        }
    }
    let Some((g, left)) = face else {
        return as_is();
    };
    // The roof under the line is the roof beside it away from the
    // dormer's face: a face that ends on the line is under it where it
    // lies on that side, and never where it lies on the dormer's, whatever
    // the rounding of a point on the line says (MATH-002 of own-core-39).
    let away = if left { -off } else { off };
    // Where the line crosses a side of a face under it in plan, and where
    // a corner of such a face lies on it within the band beside it where
    // the roof under it is read: a face the join cut along the line has
    // its corners there, where a crossing is a matter of rounding (review
    // own-core-48 MATH-003: a stretch over another dormer's face was read
    // on the house's plane in one pose).
    let mut breaks = vec![0.0, 1.0];
    // Which faces of `under`, then of `bare`, come within `reach` of the
    // line in plan (by their bounds, read on the corners visited here):
    // only those can lie beside it where the roof under it is read, so
    // only those are asked for a face's extent along it, not every piece
    // of the roof (500 dormers on one roof, INP-004).
    let steps = (DRAWN_EPS / SIDE_PROBE / 5.0).ceil().max(1.0);
    let reach = SIDE_PROBE * (1.0 + 5.0 * steps) + DRAWN_EPS;
    let (lo_x, hi_x) = (p.x.min(q.x) - reach, p.x.max(q.x) + reach);
    let (lo_y, hi_y) = (p.y.min(q.y) - reach, p.y.max(q.y) + reach);
    let mut near = vec![false; under.len() + bare.len()];
    let sides = under
        .iter()
        .chain(bare)
        .map(|(k, polygon, _)| (*k, *polygon))
        .chain(solids.iter().map(|(k, walls, _, _)| (*k, walls.as_slice())));
    for (i, (k, polygon)) in sides.enumerate() {
        if k == part {
            continue;
        }
        let n = polygon.len();
        crate::work::tick(n);
        let mut bounds = [
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        for c in polygon.iter() {
            bounds = [
                bounds[0].min(c[0]),
                bounds[1].max(c[0]),
                bounds[2].min(c[1]),
                bounds[3].max(c[1]),
            ];
            let c = V2::new(c[0], c[1]) - p;
            let r = q - p;
            let u = c.dot(r) / (len * len);
            if u > 0.0 && u < 1.0 && r.cross(c).abs() <= 2.0 * SIDE_PROBE * len {
                breaks.push(u);
            }
        }
        for i in 0..n {
            let (c, e) = (polygon[i], polygon[(i + 1) % n]);
            let (c, e) = (V2::new(c[0], c[1]), V2::new(e[0], e[1]));
            let (r, sd) = (q - p, e - c);
            let den = r.cross(sd);
            if den.abs() <= CROSS_EPS * (r.len() * sd.len()).max(1e-300) {
                continue;
            }
            let u = (c - p).cross(sd) / den;
            let v = (c - p).cross(r) / den;
            // Where the line passes a corner of the face, the crossing is
            // on the side within a length, not within a share of the side:
            // a short side was missed in one pose and found in another
            // (harness seed 6133 of review own-core-43).
            let slack = ALONG_EPS.max(MARKER_EPS / sd.len());
            if u > 0.0 && u < 1.0 && (-slack..=1.0 + slack).contains(&v) {
                breaks.push(u);
            }
        }
        if let Some(near) = near.get_mut(i) {
            *near =
                bounds[0] <= hi_x && bounds[1] >= lo_x && bounds[2] <= hi_y && bounds[3] >= lo_y;
        }
    }
    let (near_under, near_bare) = near.split_at(under.len());
    // Where the line passes through the plane of a face beside it, so that
    // on each stretch every face lies wholly above or wholly below it
    // (review own-core-51 MATH-005, decided).
    for (k, polygon, pl) in under.iter().chain(bare) {
        if *k == part {
            continue;
        }
        crate::work::tick(1);
        let g = |v: [f64; 3]| v[2] - (pl[0] * v[0] + pl[1] * v[1] + pl[2]);
        let (g0, g1) = (g(a), g(b));
        if (g0 > 0.0) == (g1 > 0.0) || g0 == g1 {
            continue;
        }
        let u = g0 / (g0 - g1);
        let m = at(u);
        if u > 0.0 && u < 1.0 && inside_plan(polygon, Point2::new(m[0] + away.x, m[1] + away.y)) {
            breaks.push(u);
        }
    }
    breaks.sort_by(f64::total_cmp);
    breaks.dedup_by(|x, y| (*x - *y).abs() <= NOISE_EPS);
    // The height above the roof along each stretch between breaks, linear
    // in the plane of the highest face under it. A face is under the
    // stretch where it lies below it or no more than `DRAWN_EPS` above it
    // at both its ends (the roof the end lies on); one that rises more
    // than `DRAWN_EPS` above it (another dormer's overhang or face over
    // it) is no roof under it (MODEL-020; review own-core-51 MATH-005,
    // decided: asked at the stretch's outermost points, never its middle).
    // At `far` times `SIDE_PROBE` beside the stretch from `u0` to `u1`:
    // `None` where nothing is there at all (a slot taken out), else the
    // plane read.
    // How far the plane `pl` rises above the line over the whole of the
    // stretch it lies above it in a row, within its face's extent `ext`
    // along the line (0 to 1; the plane is linear along the line, so
    // greatest at one of its ends), where it lies above the stretch from
    // `u0` to `u1`; else how far above it there (0 or less).
    // The extent along the line of the face of part `k` in the plane `pl`
    // among `faces`: where it lies beside the line, on the line `far`
    // times `SIDE_PROBE` beside it, in the run through `um`, every piece
    // of that face together (the join cuts a face into pieces by the
    // pose); not the projection of the whole face, which reaches where
    // another face lies beside the line (review own-core-53 MATH-001).
    // `of`: the faces and which of them come near the line (above); the
    // others lie nowhere beside it.
    let extent = |of: (&[Under<'_>], &[bool]), k: usize, pl: &[f64; 3], far: f64, um: f64| {
        let (faces, near) = of;
        let (p0, r) = (p + away * far, q - p);
        let same = |o: &[f64; 3]| {
            [a, b].iter().all(|v| {
                ((o[0] - pl[0]) * v[0] + (o[1] - pl[1]) * v[1] + o[2] - pl[2]).abs() <= SURFACE_EPS
            })
        };
        let mut runs: Vec<(f64, f64)> = Vec::new();
        for ((kk, polygon, opl), _) in faces.iter().zip(near).filter(|(_, n)| **n) {
            if *kk != k || !same(opl) {
                continue;
            }
            let n = polygon.len();
            crate::work::tick(n);
            let mut us = Vec::new();
            for i in 0..n {
                let (c, e) = (polygon[i], polygon[(i + 1) % n]);
                let (c, sd) = (V2::new(c[0], c[1]), V2::new(e[0] - c[0], e[1] - c[1]));
                let den = r.cross(sd);
                if den.abs() <= CROSS_EPS * (r.len() * sd.len()).max(1e-300) {
                    continue;
                }
                let v = (c - p0).cross(r) / den;
                if (0.0..=1.0).contains(&v) {
                    us.push((c - p0).cross(sd) / den);
                }
            }
            us.sort_by(f64::total_cmp);
            for w in us.windows(2) {
                let m = p0 + r * ((w[0] + w[1]) / 2.0);
                if w[1] > w[0] && inside_plan(polygon, Point2::new(m.x, m.y)) {
                    runs.push((w[0], w[1]));
                }
            }
        }
        // The run through `um`, pieces meeting within `MARKER_EPS` one.
        let gap = MARKER_EPS / len;
        let (mut lo, mut hi) = (um, um);
        let mut grown = true;
        while grown {
            grown = false;
            runs.retain(|&(r0, r1)| {
                let joins = r0 <= hi + gap && r1 >= lo - gap;
                if joins {
                    (lo, hi) = (lo.min(r0), hi.max(r1));
                    grown = true;
                }
                !joins
            });
        }
        (lo.max(0.0), hi.min(1.0))
    };
    let over_by = |pl: &[f64; 3], u0: f64, u1: f64, ext: (f64, f64)| {
        let g = |u: f64| {
            let v = at(u);
            pl[0] * v[0] + pl[1] * v[1] + pl[2] - v[2]
        };
        let (g0, g1) = (g(u0), g(u1));
        if g0.max(g1) <= SURFACE_EPS {
            return g0.max(g1);
        }
        let (e0, e1) = (g(0.0), g(1.0));
        // Where it passes through the line, if it does.
        let c = if (e0 > 0.0) != (e1 > 0.0) {
            e0 / (e0 - e1)
        } else {
            f64::NAN
        };
        let (lo, hi) = if c.is_nan() {
            (0.0, 1.0)
        } else if e0 > 0.0 {
            (0.0, c)
        } else {
            (c, 1.0)
        };
        // Within the face's extent along the line.
        let (lo, hi) = (lo.max(ext.0).min(u0), hi.min(ext.1).max(u1));
        g(lo).max(g(hi)).max(g0).max(g1)
    };
    let read = |u0: f64, u1: f64, far: f64| -> Option<Option<[f64; 3]>> {
        crate::work::tick(under.len());
        let m = at((u0 + u1) / 2.0);
        let pt = Point2::new(m[0] + away.x * far, m[1] + away.y * far);
        let z = |pl: &[f64; 3]| pl[0] * m[0] + pl[1] * m[1] + pl[2];
        let below_in =
            |pl: &[f64; 3], ext: (f64, f64)| over_by(pl, u0, u1, ext) <= DRAWN_EPS + SURFACE_EPS;
        let below = |pl: &[f64; 3]| below_in(pl, (0.0, 1.0));
        let highest = |x: &[f64; 3], y: &[f64; 3]| z(x).total_cmp(&z(y));
        let on = |faces: &[Under<'_>], near: &[bool]| {
            faces
                .iter()
                .filter(|(k, polygon, pl)| {
                    *k != part
                        && inside_plan(polygon, pt)
                        && below_in(pl, extent((faces, near), *k, pl, far, (u0 + u1) / 2.0))
                })
                .map(|(_, _, pl)| *pl)
                .max_by(highest)
        };
        if let Some(pl) = on(under, near_under) {
            return Some(Some(pl));
        }
        // Nothing built there: inside another dormer's solid, where its
        // roof (taken alone, above its host) stands over the end by more
        // than `DRAWN_EPS`, the plane that dormer stands on; where its roof
        // is one surface with the end (the dormers share it), what lies
        // under that roof: the other dormers' roofs taken alone and the
        // buildings' faces without dormers; elsewhere (a slot taken out)
        // the buildings' faces.
        crate::work::tick(solids.len());
        let alone = |k: usize, roof: &Roof, plane: &[f64; 3]| {
            roof.faces
                .iter()
                .filter(|f| inside_plan(&f.polygon, pt))
                .filter_map(|f| piece_plane(&f.polygon))
                .filter(|fp| z(fp) > z(plane) + SURFACE_EPS)
                .map(|fp| (k, fp))
                .collect::<Vec<_>>()
        };
        let (mut over, mut shared) = (false, Vec::new());
        let mut host: Option<[f64; 3]> = None;
        for (k, walls, roof, plane) in solids {
            if *k == part || !inside_plan(walls, pt) {
                continue;
            }
            let Some(top) = alone(*k, roof, plane)
                .into_iter()
                .map(|(_, fp)| z(&fp))
                .max_by(f64::total_cmp)
            else {
                continue;
            };
            if top > m[2] + DRAWN_EPS + SURFACE_EPS {
                over = true;
                if below(plane) && host.is_none_or(|h| highest(plane, &h).is_gt()) {
                    host = Some(*plane);
                }
            } else if top >= m[2] - DRAWN_EPS - SURFACE_EPS {
                shared.push(*k);
            }
        }
        if over {
            return Some(host);
        }
        if shared.is_empty() {
            return None;
        }
        let pl = solids
            .iter()
            .filter(|(k, walls, _, _)| *k != part && !shared.contains(k) && inside_plan(walls, pt))
            .flat_map(|(k, _, roof, plane)| alone(*k, roof, plane))
            .map(|(_, fp)| fp)
            .filter(below)
            .chain(on(bare, near_bare))
            .max_by(highest);
        Some(pl)
    };
    // The roof under the end: beside it, or across a slot narrower than
    // `DRAWN_EPS` taken out beside it, the roof beyond (a slot is no roof,
    // review own-core-51 MATH-002); nothing where nothing is there.
    let plane_under = |u0: f64, u1: f64| -> Option<[f64; 3]> {
        let steps = (DRAWN_EPS / SIDE_PROBE / 5.0).ceil().max(1.0) as usize;
        (0..=steps)
            .map(|k| 1.0 + 5.0 * k as f64)
            .find_map(|far| read(u0, u1, far))
            .flatten()
    };
    let roof_at = |pl: [f64; 3], u: f64| {
        let m = at(u);
        [m[0], m[1], pl[0] * m[0] + pl[1] * m[1] + pl[2]]
    };
    // Stretches: (from, to, plane under, raised).
    let mut cut: Vec<(f64, f64, Option<[f64; 3]>, bool)> = Vec::new();
    for w in breaks.windows(2) {
        let (u0, u1) = (w[0], w[1]);
        let pl = plane_under(u0, u1);
        let h = |u: f64| pl.map_or(f64::NEG_INFINITY, |pl| at(u)[2] - roof_at(pl, u)[2]);
        let (h0, h1) = (h(u0), h(u1));
        if h0.is_finite() && h1.is_finite() && (h0 > SNAP_EPS) != (h1 > SNAP_EPS) {
            // Where it comes off the roof: the height through 0.
            let um = (u0 + (u1 - u0) * (-h0 / (h1 - h0)).clamp(0.0, 1.0)).clamp(u0, u1);
            cut.push((u0, um, pl, h0 > SNAP_EPS));
            cut.push((um, u1, pl, h1 > SNAP_EPS));
        } else {
            let hm = h((u0 + u1) / 2.0);
            cut.push((u0, u1, pl, hm > SNAP_EPS));
        }
    }
    // A stretch above the roof counts where it rises more than
    // `DRAWN_EPS` above it somewhere (else it lies on it as drawn).
    let mut i = 0;
    while i < cut.len() {
        let mut j = i;
        while j + 1 < cut.len() && cut[j + 1].3 == cut[i].3 {
            j += 1;
        }
        if cut[i].3 {
            let high = cut[i..=j]
                .iter()
                .filter_map(|&(c0, c1, pl, _)| {
                    let pl = pl?;
                    Some((at(c0)[2] - roof_at(pl, c0)[2]).max(at(c1)[2] - roof_at(pl, c1)[2]))
                })
                .fold(0.0f64, f64::max);
            if high <= DRAWN_EPS + SURFACE_EPS {
                for c in &mut cut[i..=j] {
                    c.3 = false;
                }
            }
        }
        i = j + 1;
    }
    if !cut.iter().any(|c| c.3) {
        return as_is();
    }
    let mut out = Vec::new();
    let mut i = 0;
    while i < cut.len() {
        let raised = cut[i].3;
        let mut j = i;
        while j + 1 < cut.len() && cut[j + 1].3 == raised {
            j += 1;
        }
        let (u0, u1) = (cut[i].0, cut[j].1);
        let (s, e) = (at(u0), at(u1));
        if !raised {
            // On the roof: the join's pieces there, each as it named it.
            let r = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let rr = r[0] * r[0] + r[1] * r[1] + r[2] * r[2];
            let u_of = |v: [f64; 3]| {
                ((v[0] - a[0]) * r[0] + (v[1] - a[1]) * r[1] + (v[2] - a[2]) * r[2]) / rr
            };
            if of.is_empty() {
                out.push((
                    tectora_roof::Line {
                        a: s,
                        b: e,
                        ..line.clone()
                    },
                    None,
                    0.0,
                    Vec::new(),
                ));
            }
            for l in of {
                let (p0, p1) = (u_of(l.a), u_of(l.b));
                let (lo, hi) = (p0.min(p1).max(u0), p0.max(p1).min(u1));
                if (hi - lo) * len > tectora_roof::predicates::POINT_EPS {
                    let (x, y) = if p0 <= p1 { (lo, hi) } else { (hi, lo) };
                    out.push((
                        tectora_roof::Line {
                            a: at(x),
                            b: at(y),
                            ..l.clone()
                        },
                        None,
                        0.0,
                        Vec::new(),
                    ));
                }
            }
        } else {
            let (fa, fb) = if left { (s, e) } else { (e, s) };
            let kind = edge_kind(V2::new(g[0], g[1]), fa, fb);
            // The upright face from the line down to the roof, along the
            // breaks between.
            let mut gable = vec![s, e];
            let mut high = 0.0f64;
            let mut over: Vec<Raised> = Vec::new();
            for k in (i..=j).rev() {
                let (c0, c1, pl, _) = cut[k];
                if let Some(pl) = pl {
                    let (r1, r0) = (roof_at(pl, c1), roof_at(pl, c0));
                    high = high.max(at(c1)[2] - r1[2]).max(at(c0)[2] - r0[2]);
                    over.push((at(c0), at(c1), at(c0)[2] - r0[2], at(c1)[2] - r1[2]));
                    for r in [r1, r0] {
                        if gable.last().is_none_or(|x: &[f64; 3]| {
                            (x[0] - r[0]).hypot(x[1] - r[1]).hypot(x[2] - r[2]) > MARKER_EPS
                        }) {
                            gable.push(r);
                        }
                    }
                }
            }
            out.push((
                tectora_roof::Line {
                    kind,
                    a: fa,
                    b: fb,
                    walls: [line.walls[0], None],
                },
                (gable.len() >= 3).then_some(gable),
                high,
                over,
            ));
        }
        i = j + 1;
    }
    out
}

/// Where the faces of a dormer's roof `roof` end on its host plane `host`:
/// in each face, the stretch of the line in which its plane meets the host
/// between the face's sides, where the face stands above the host on one
/// side of it.
fn ends_on_host(roof: &Roof, host: [f64; 3]) -> Vec<([f64; 3], [f64; 3])> {
    roof.faces
        .iter()
        .flat_map(|f| face_ends_on_host(&f.polygon, host))
        .collect()
}

/// Where the face `polygon` of a dormer's roof ends on its host plane
/// `host` ([`ends_on_host`]).
fn face_ends_on_host(polygon: &[[f64; 3]], host: [f64; 3]) -> Vec<([f64; 3], [f64; 3])> {
    let g = |v: &[f64; 3]| v[2] - (host[0] * v[0] + host[1] * v[1] + host[2]);
    let mut out = Vec::new();
    let n = polygon.len();
    crate::work::tick(n);
    let mut at: Vec<[f64; 3]> = Vec::new();
    for i in 0..n {
        let (p, q) = (polygon[i], polygon[(i + 1) % n]);
        let (gp, gq) = (g(&p), g(&q));
        if gp.abs() <= SNAP_EPS {
            at.push(p);
        } else if gq.abs() > SNAP_EPS && (gp > 0.0) != (gq > 0.0) {
            let w = gp / (gp - gq);
            at.push([
                p[0] + (q[0] - p[0]) * w,
                p[1] + (q[1] - p[1]) * w,
                p[2] + (q[2] - p[2]) * w,
            ]);
        }
    }
    if at.len() < 2 || !polygon.iter().any(|v| g(v) > SNAP_EPS) {
        return out;
    }
    // Along the line, in pairs.
    let d = [at[1][0] - at[0][0], at[1][1] - at[0][1]];
    let key = |v: &[f64; 3]| v[0] * d[0] + v[1] * d[1];
    at.sort_by(|x, y| key(x).total_cmp(&key(y)));
    at.dedup_by(|x, y| (x[0] - y[0]).hypot(x[1] - y[1]) <= SNAP_EPS);
    for w in at.chunks(2) {
        if let [x, y] = w {
            out.push((*x, *y));
        }
    }
    out
}

/// The stretch (0 to 1 along `a`) that the line `o` shares with the line
/// `a`: within `DRAWN_EPS` of it in plan and in height at both ends of
/// what they have side by side, longer than `DRAWN_EPS`.
fn shared_stretch(a: ([f64; 3], [f64; 3]), o: ([f64; 3], [f64; 3])) -> Option<(f64, f64)> {
    use tectora_roof::predicates::{DRAWN_EPS, SURFACE_EPS};
    let tol = DRAWN_EPS + SURFACE_EPS;
    let d = [a.1[0] - a.0[0], a.1[1] - a.0[1], a.1[2] - a.0[2]];
    let dd = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    if dd.is_nan() || dd <= 0.0 {
        return None;
    }
    let t = |v: [f64; 3]| {
        ((v[0] - a.0[0]) * d[0] + (v[1] - a.0[1]) * d[1] + (v[2] - a.0[2]) * d[2]) / dd
    };
    let (t0, t1) = (t(o.0), t(o.1));
    let (lo, hi) = (t0.min(t1).max(0.0), t0.max(t1).min(1.0));
    if (hi - lo) * dd.sqrt() <= tol {
        return None;
    }
    // How far the point of `a` at `s` lies from `o`, in plan and in height.
    let e = [o.1[0] - o.0[0], o.1[1] - o.0[1]];
    let ee = e[0] * e[0] + e[1] * e[1];
    let apart = |s: f64| {
        let p = [a.0[0] + d[0] * s, a.0[1] + d[1] * s, a.0[2] + d[2] * s];
        let w = if ee > 0.0 {
            (((p[0] - o.0[0]) * e[0] + (p[1] - o.0[1]) * e[1]) / ee).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = [
            o.0[0] + e[0] * w,
            o.0[1] + e[1] * w,
            o.0[2] + (o.1[2] - o.0[2]) * w,
        ];
        (p[0] - q[0]).hypot(p[1] - q[1]) > tol || (p[2] - q[2]).abs() > tol
    };
    (!apart(lo) && !apart(hi)).then_some((lo, hi))
}

/// Of `lines` (part, line, whether it is a dormer's end line as named
/// over the roof), a dormer's end named an eave and an eave of another
/// part that lie on each other as drawn and face each other are one
/// gutter (MODEL-018: two eaves within `DRAWN_EPS` of each other over more
/// than `DRAWN_EPS`, facing each other, are one gutter; MODEL-020: the end
/// is named before lines are paired). The join pairs the lines it names;
/// an end is named after it, so its pairs are found here, the same way:
/// within `DRAWN_EPS` in space at both ends of the stretch both have, what
/// is left beyond it no more than `DRAWN_EPS` going with it, the gutter the
/// first part's line over that stretch. Facing: the roof of each lies on
/// the other side of the line (read in `pieces` beside its middle).
fn facing_ends_as_gutters(
    lines: Vec<(usize, tectora_roof::Line, bool)>,
    pieces: &[tectora_roof::Piece],
) -> Vec<(usize, tectora_roof::Line)> {
    use tectora_roof::predicates::{DRAWN_EPS, SURFACE_EPS};
    let tol = DRAWN_EPS + SURFACE_EPS;
    let eave = |l: &tectora_roof::Line| l.kind == K::Eave;
    // The dormers' ends named eaves, and those named gutters already (a
    // gutter the end makes over a slot: the eave across it is the same
    // gutter, review own-core-51 MATH-004).
    let ends: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].2 && matches!(lines[i].1.kind, K::Eave | K::Gutter))
        .collect();
    // Where `v` lies along `l` (0 to 1) and whether it is within `tol` of
    // its line in plan and in height, as a slot is asked (MODEL-018;
    // review own-core-51 GAP-MATH-001, decided).
    let along = |l: &tectora_roof::Line, v: [f64; 3]| {
        let d = [l.b[0] - l.a[0], l.b[1] - l.a[1], l.b[2] - l.a[2]];
        let l2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let w = [v[0] - l.a[0], v[1] - l.a[1], v[2] - l.a[2]];
        let t = (w[0] * d[0] + w[1] * d[1] + w[2] * d[2]) / l2;
        let r = [w[0] - t * d[0], w[1] - t * d[1], w[2] - t * d[2]];
        (t, r[0].hypot(r[1]) <= tol && r[2].abs() <= tol)
    };
    let point = |l: &tectora_roof::Line, t: f64| {
        [
            l.a[0] + (l.b[0] - l.a[0]) * t,
            l.a[1] + (l.b[1] - l.a[1]) * t,
            l.a[2] + (l.b[2] - l.a[2]) * t,
        ]
    };
    // The stretch of `x` (0 to 1) that `y` lies on within `tol`, longer
    // than `DRAWN_EPS`, with what is left of `x` beyond it no more than
    // `DRAWN_EPS` going with it.
    let near = |x: &tectora_roof::Line, y: &tectora_roof::Line| -> Option<(f64, f64)> {
        let len = x.length();
        if len.is_nan() || len <= DRAWN_EPS {
            return None;
        }
        let ((s, _), (t, _)) = (along(x, y.a), along(x, y.b));
        let (lo, hi) = (s.min(t).max(0.0), s.max(t).min(1.0));
        if (hi - lo) * len <= DRAWN_EPS || !along(y, point(x, lo)).1 || !along(y, point(x, hi)).1 {
            return None;
        }
        Some((
            if lo * len <= DRAWN_EPS { 0.0 } else { lo },
            if (1.0 - hi) * len <= DRAWN_EPS {
                1.0
            } else {
                hi
            },
        ))
    };
    // The side of `l`, seen along `u` in plan, its part's roof lies on.
    let side = |part: usize, l: &tectora_roof::Line, u: V2| -> Option<bool> {
        let m = point(l, 0.5);
        let off = u.left() * SIDE_PROBE;
        [(true, 1.0), (false, -1.0)]
            .into_iter()
            .find_map(|(left, sign)| {
                crate::work::tick(pieces.len());
                let pt = Point2::new(m[0] + off.x * sign, m[1] + off.y * sign);
                pieces
                    .iter()
                    .any(|pc| pc.part == part && inside_plan(&pc.polygon, pt))
                    .then_some(left)
            })
    };
    let n = lines.len();
    let mut cut: Vec<Vec<(f64, f64)>> = vec![Vec::new(); n];
    let mut gutters: Vec<(usize, tectora_roof::Line)> = Vec::new();
    for &i in &ends {
        for j in 0..n {
            crate::work::tick(1);
            let ((pi, li, _), (pj, lj, ej)) = (&lines[i], &lines[j]);
            // Every pair once; of one part none (MODEL-010: its own).
            if j == i || pi == pj || !eave(lj) || (*ej && j < i) {
                continue;
            }
            let (Some((lo, hi)), Some((blo, bhi))) = (near(li, lj), near(lj, li)) else {
                continue;
            };
            let Some(u) = V2::new(li.b[0] - li.a[0], li.b[1] - li.a[1]).unit() else {
                continue;
            };
            match (side(*pi, li, u), side(*pj, lj, u)) {
                (Some(x), Some(y)) if x != y => {}
                _ => continue,
            }
            cut[j].push((blo, bhi));
            if li.kind == K::Gutter {
                // The end is the gutter already.
                continue;
            }
            cut[i].push((lo, hi));
            let (first, l, (s, t)) = if pi <= pj {
                (*pi, li, (lo, hi))
            } else {
                (*pj, lj, (blo, bhi))
            };
            gutters.push((
                first,
                tectora_roof::Line {
                    kind: K::Gutter,
                    a: point(l, s),
                    b: point(l, t),
                    walls: l.walls,
                },
            ));
        }
    }
    // A gutter never has an eave on it, whatever the order the lines were
    // named in (review own-core-53 MATH-002): an eave within `tol` of a
    // gutter, as above, goes there.
    for j in 0..n {
        let (_, lj, _) = &lines[j];
        if !eave(lj) {
            continue;
        }
        let others = lines
            .iter()
            .enumerate()
            .filter(|(i, (_, l, _))| *i != j && l.kind == K::Gutter)
            .map(|(_, (_, l, _))| l)
            .chain(gutters.iter().map(|(_, l)| l));
        for g in others {
            crate::work::tick(1);
            if let (Some(on), Some(_)) = (near(lj, g), near(g, lj)) {
                cut[j].push(on);
            }
        }
    }
    let mut out = Vec::with_capacity(n + gutters.len());
    for ((part, line, _), mut c) in lines.into_iter().zip(cut) {
        if c.is_empty() {
            out.push((part, line));
            continue;
        }
        c.sort_by(|x, y| x.0.total_cmp(&y.0));
        let len = line.length();
        let mut at = 0.0f64;
        for (lo, hi) in c.into_iter().chain([(1.0, 1.0)]) {
            if (lo - at) * len > tectora_roof::predicates::POINT_EPS {
                out.push((
                    part,
                    tectora_roof::Line {
                        a: point(&line, at),
                        b: point(&line, lo),
                        ..line.clone()
                    },
                ));
            }
            at = at.max(hi);
        }
    }
    out.extend(gutters);
    out
}

/// Another dormer's walls as seen from a raised end: its closed part, its
/// host plane and its part number among the pieces.
type Wall3<'a> = (&'a RoofPart, [f64; 3], usize);

/// The stretches (0 to 1 along `line`, merged and sorted) where `top`, a
/// line in space, stands above `line` by more than `DRAWN_EPS`, within its
/// extent along it.
fn higher_stretch(line: &tectora_roof::Line, top: ([f64; 3], [f64; 3])) -> Option<(f64, f64)> {
    use tectora_roof::predicates::{DRAWN_EPS, SURFACE_EPS};
    let (a, b) = (line.a, line.b);
    let r = V2::new(b[0] - a[0], b[1] - a[1]);
    let rr = r.dot(r);
    if rr.is_nan() || rr <= 0.0 {
        return None;
    }
    let s_of = |v: [f64; 3]| (V2::new(v[0], v[1]) - V2::new(a[0], a[1])).dot(r) / rr;
    let (s0, s1) = (s_of(top.0), s_of(top.1));
    if (s1 - s0).abs() * rr.sqrt() <= MARKER_EPS {
        return None;
    }
    // Height of `top` above `line` at `s`, linear in `s`.
    let h = |s: f64| {
        let w = (s - s0) / (s1 - s0);
        let zt = top.0[2] + (top.1[2] - top.0[2]) * w;
        zt - (a[2] + (b[2] - a[2]) * s)
    };
    let (lo, hi) = (s0.min(s1).max(0.0), s0.max(s1).min(1.0));
    if hi <= lo {
        return None;
    }
    // Above by more than the tolerance somewhere (typed to it, every pose
    // answers alike), and then from where it is `DRAWN_EPS` above.
    if h(lo).max(h(hi)) <= DRAWN_EPS + SURFACE_EPS {
        return None;
    }
    let (hl, hh) = (h(lo) - DRAWN_EPS, h(hi) - DRAWN_EPS);
    match (hl > 0.0, hh > 0.0) {
        (true, true) => Some((lo, hi)),
        (false, false) => None,
        _ => {
            let m = lo + (hi - lo) * (hl / (hl - hh)).clamp(0.0, 1.0);
            if hl > 0.0 {
                Some((lo, m))
            } else {
                Some((m, hi))
            }
        }
    }
}

/// `line` (0 to 1) parted at the stretches `on` (sorted, apart): the
/// pieces between them as `line` is, the stretches named `kind`; a
/// stretch no longer than `DRAWN_EPS` goes with what lies beside it.
fn parted(line: &tectora_roof::Line, on: &[(f64, f64)], kind: K) -> Vec<tectora_roof::Line> {
    use tectora_roof::predicates::{DRAWN_EPS, POINT_EPS, SURFACE_EPS};
    let len = line.length();
    let at = |t: f64| {
        [
            line.a[0] + (line.b[0] - line.a[0]) * t,
            line.a[1] + (line.b[1] - line.a[1]) * t,
            line.a[2] + (line.b[2] - line.a[2]) * t,
        ]
    };
    let mut out = Vec::new();
    let mut from = 0.0f64;
    for &(lo, hi) in on {
        if (hi - lo) * len <= DRAWN_EPS + SURFACE_EPS {
            continue;
        }
        if (lo - from) * len > POINT_EPS {
            out.push(tectora_roof::Line {
                a: at(from),
                b: at(lo),
                ..line.clone()
            });
        }
        out.push(tectora_roof::Line {
            kind,
            a: at(lo),
            b: at(hi),
            ..line.clone()
        });
        from = hi;
    }
    if (1.0 - from) * len > POINT_EPS || out.is_empty() {
        out.push(tectora_roof::Line {
            a: at(from),
            b: at(1.0),
            ..line.clone()
        });
    }
    out
}

/// Stretches merged where they touch or overlap, sorted.
fn merged_stretches(mut s: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    s.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (lo, hi) in s {
        match out.last_mut() {
            Some(last) if lo <= last.1 => last.1 = last.1.max(hi),
            _ => out.push((lo, hi)),
        }
    }
    out
}

/// A raised level end `line` of a dormer (an eave or a shed top, MODEL-020)
/// parted where it lies on the wall of another dormer (`walls`) that
/// stands above it by more than `DRAWN_EPS` (MODEL-018: a lower wall is no
/// wall): there a rear abutment (`WH`) where it is an eave, a front
/// abutment (`WV`) where it is a shed top. The wall: a wall of the other
/// dormer within `DRAWN_EPS` of the end in plan, standing on a host no
/// higher than the end, its top the edges of that dormer's roof as built
/// (`pieces`) along it.
fn on_walls(
    line: &tectora_roof::Line,
    walls: &[Wall3<'_>],
    pieces: &[tectora_roof::Piece],
) -> Vec<tectora_roof::Line> {
    use tectora_roof::predicates::{DRAWN_EPS, SURFACE_EPS};
    let tol = DRAWN_EPS + SURFACE_EPS;
    let (p, q) = (V2::new(line.a[0], line.a[1]), V2::new(line.b[0], line.b[1]));
    let Some(u) = (q - p).unit() else {
        return vec![line.clone()];
    };
    // How far `v` lies from the line through `x` along `d`, in plan.
    let off = |x: V2, d: V2, v: V2| d.cross(v - x).abs();
    let mut on: Vec<(f64, f64)> = Vec::new();
    for (part, host, k) in walls {
        let n = part.edges.len();
        crate::work::tick(n);
        for i in 0..n {
            let (w0, w1) = (part.edges[i].start, part.edges[(i + 1) % n].start);
            let (w0, w1) = (V2::new(w0.x, w0.y), V2::new(w1.x, w1.y));
            let Some(wu) = (w1 - w0).unit() else {
                continue;
            };
            let along = u.cross(wu).abs() <= tectora_roof::predicates::PARALLEL_EPS.sqrt();
            if !along || off(p, u, w0) > tol || off(p, u, w1) > tol {
                continue;
            }
            for pc in pieces.iter().filter(|pc| pc.part == *k) {
                let m = pc.polygon.len();
                crate::work::tick(m);
                for j in 0..m {
                    let (c, e) = (pc.polygon[j], pc.polygon[(j + 1) % m]);
                    let (c2, e2) = (V2::new(c[0], c[1]), V2::new(e[0], e[1]));
                    if off(w0, wu, c2) > SNAP_EPS || off(w0, wu, e2) > SNAP_EPS {
                        continue;
                    }
                    // Where the wall stands from its host below the end.
                    let g = |v: [f64; 3]| v[2] - (host[0] * v[0] + host[1] * v[1] + host[2]) + tol;
                    let (g0, g1) = (g(line.a), g(line.b));
                    let (f0, f1) = match (g0 >= 0.0, g1 >= 0.0) {
                        (true, true) => (0.0, 1.0),
                        (false, false) => continue,
                        (true, false) => (0.0, g0 / (g0 - g1)),
                        (false, true) => (g0 / (g0 - g1), 1.0),
                    };
                    if let Some((lo, hi)) = higher_stretch(line, (c, e)) {
                        let (lo, hi) = (lo.max(f0), hi.min(f1));
                        if hi > lo {
                            on.push((lo, hi));
                        }
                    }
                }
            }
        }
    }
    if on.is_empty() {
        return vec![line.clone()];
    }
    let kind = if line.kind == K::Eave {
        K::WallRear
    } else {
        K::WallFront
    };
    parted(line, &merged_stretches(on), kind)
}

/// Of `lines` (part, line, whether it is a dormer's end line as named over
/// the roof), the verges of other parts against an upright face under a
/// raised end (`faces`: the end's part, the end line, the face) parted
/// where that face stands above them by more than `DRAWN_EPS`: a sloped
/// wall abutment (`WS`) there (MODEL-018: a plane running into an upright
/// face; a lower face is no wall). Against the face: within `DRAWN_EPS` of
/// the end line in plan, at or above the roof the face stands on.
fn against_faces(
    lines: Vec<(usize, tectora_roof::Line, bool)>,
    faces: &[(usize, tectora_roof::Line, Vec<[f64; 3]>)],
) -> Vec<(usize, tectora_roof::Line, bool)> {
    use tectora_roof::predicates::{DRAWN_EPS, SURFACE_EPS};
    if faces.is_empty() {
        return lines;
    }
    let tol = DRAWN_EPS + SURFACE_EPS;
    let mut out = Vec::with_capacity(lines.len());
    for (part, line, end) in lines {
        if end || !matches!(line.kind, K::VergeLeft | K::VergeRight | K::VergeOblique) {
            out.push((part, line, end));
            continue;
        }
        let mut on: Vec<(f64, f64)> = Vec::new();
        for (k, top, face) in faces {
            crate::work::tick(face.len());
            if *k == part {
                continue;
            }
            let (p, q) = (V2::new(top.a[0], top.a[1]), V2::new(top.b[0], top.b[1]));
            let Some(u) = (q - p).unit() else {
                continue;
            };
            let (a, b) = (V2::new(line.a[0], line.a[1]), V2::new(line.b[0], line.b[1]));
            // Along the face: near it at both ends and running with it (a
            // short verge crossing it near the face is not against it).
            let along = (b - a)
                .unit()
                .is_some_and(|w| u.cross(w).abs() <= tectora_roof::predicates::PARALLEL_EPS.sqrt());
            if !along || u.cross(a - p).abs() > tol || u.cross(b - p).abs() > tol {
                continue;
            }
            // The end above the verge: the stretch of the verge (0 to 1)
            // where the end stands more than `DRAWN_EPS` above it.
            let Some((lo, hi)) = higher_stretch(&line, (top.a, top.b)) else {
                continue;
            };
            // Of it, where the verge is no lower than the roof the face
            // stands on (its foot, the face's lower edge).
            let bottom = |t: f64| {
                let v = [
                    line.a[0] + (line.b[0] - line.a[0]) * t,
                    line.a[1] + (line.b[1] - line.a[1]) * t,
                ];
                let s = (V2::new(v[0], v[1]) - p).dot(u);
                // The lower edge: from the end's far point down along the
                // roof back up to its near one.
                face.iter()
                    .skip(1)
                    .zip(face.iter().skip(2).chain(face.first()))
                    .find_map(|(x, y)| {
                        let (sx, sy) = (
                            (V2::new(x[0], x[1]) - p).dot(u),
                            (V2::new(y[0], y[1]) - p).dot(u),
                        );
                        let (l, h) = (sx.min(sy), sx.max(sy));
                        (s >= l - tol && s <= h + tol && h > l)
                            .then(|| x[2] + (y[2] - x[2]) * ((s - sx) / (sy - sx)).clamp(0.0, 1.0))
                    })
            };
            let z = |t: f64| line.a[2] + (line.b[2] - line.a[2]) * t;
            let m = (lo + hi) / 2.0;
            if bottom(m).is_some_and(|zb| z(m) >= zb - tol) {
                on.push((lo, hi));
            }
        }
        if on.is_empty() {
            out.push((part, line, end));
        } else {
            for l in parted(&line, &merged_stretches(on), K::WallValley) {
                out.push((part, l, end));
            }
        }
    }
    out
}

/// The part of the plane polygon `poly` below the plane `z = p[0] x +
/// p[1] y + p[2]` by more than `SURFACE_EPS`: the polygon cut where its
/// own plane passes through that one, which is a straight line across it.
fn below_plane(poly: &[[f64; 3]], p: [f64; 3]) -> Vec<[f64; 3]> {
    let h = |q: &[f64; 3]| {
        (p[0] * q[0] + p[1] * q[1] + p[2]) - q[2] - tectora_roof::predicates::SURFACE_EPS
    };
    let n = poly.len();
    crate::work::tick(n);
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (ha, hb) = (h(&a), h(&b));
        if ha > 0.0 {
            out.push(a);
        }
        if (ha > 0.0) != (hb > 0.0) {
            let t = ha / (ha - hb);
            out.push([
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]);
        }
    }
    out
}

/// The plane `z = a x + b y + c` of the plane polygon `poly` (by Newell's
/// normal); none for an upright one.
fn plane_of(poly: &[[f64; 3]]) -> Option<[f64; 3]> {
    let n = poly.len();
    let mut m = [0.0f64; 3];
    for i in 0..n {
        let (u, v) = (poly[i], poly[(i + 1) % n]);
        m[0] += (u[1] - v[1]) * (u[2] + v[2]);
        m[1] += (u[2] - v[2]) * (u[0] + v[0]);
        m[2] += (u[0] - v[0]) * (u[1] + v[1]);
    }
    let len = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
    if n < 3 || m[2].abs() <= 1e-9 * len.max(f64::MIN_POSITIVE) {
        return None;
    }
    let (a, b) = (-m[0] / m[2], -m[1] / m[2]);
    let c = poly.iter().map(|q| q[2] - a * q[0] - b * q[1]).sum::<f64>() / n as f64;
    Some([a, b, c])
}

/// The plan of what of the face piece `poly` lies under one of the pieces
/// `over` (below its plane by more than `SURFACE_EPS`, within its plan).
fn hidden_under(poly: &[[f64; 3]], over: &[&[[f64; 3]]]) -> geo::MultiPolygon<f64> {
    let m = boxed3(poly);
    let mut out = geo::MultiPolygon::new(Vec::new());
    for g in over {
        crate::work::tick(g.len());
        let b = boxed3(g);
        if b[0] > m[2] || m[0] > b[2] || b[1] > m[3] || m[1] > b[3] {
            continue;
        }
        let Some(plane) = plane_of(g) else { continue };
        let under = below_plane(poly, plane);
        if under.len() < 3 {
            continue;
        }
        let part = geo::BooleanOps::intersection(
            &plan_overlay(std::iter::once(under.as_slice()), std::iter::empty()),
            &plan_overlay(std::iter::once(*g), std::iter::empty()),
        );
        out = geo::BooleanOps::union(&out, &part);
    }
    out
}

/// The middle of a polygon's corners, in plan.
fn centroid(polygon: &[[f64; 3]]) -> Point2 {
    let n = polygon.len().max(1) as f64;
    Point2::new(
        polygon.iter().map(|p| p[0]).sum::<f64>() / n,
        polygon.iter().map(|p| p[1]).sum::<f64>() / n,
    )
}

/// The plan of the polygons as one area.
fn plan_union<'a>(polygons: impl Iterator<Item = &'a [[f64; 3]]>) -> geo::MultiPolygon<f64> {
    let mut all = geo::MultiPolygon::<f64>::new(Vec::new());
    for poly in polygons {
        let pts: Vec<Point2> = poly.iter().map(|p| Point2::new(p[0], p[1])).collect();
        if pts.len() < 3 || signed_area(&pts).abs() <= OUTLINE_EPS {
            continue;
        }
        let one = geo::MultiPolygon::new(vec![crate::check::to_geo(&pts)]);
        all = geo::BooleanOps::union(&all, &one);
    }
    all
}

/// An outline the boolean operations gave, with every corner put back on
/// the corner of `near` it rounds (they work on a grid) and the corners
/// on a straight side left out; counter-clockwise.
fn clean_ring(ring: &geo::LineString<f64>, near: &[Point2]) -> Vec<Point2> {
    let mut pts: Vec<Point2> = ring
        .0
        .iter()
        .map(|c| {
            let q = Point2::new(c.x, c.y);
            near.iter()
                .copied()
                .filter(|p| p.distance(q) <= BORDER_EPS)
                .min_by(|a, b| a.distance(q).total_cmp(&b.distance(q)))
                .unwrap_or(q)
        })
        .collect();
    if pts.len() > 1 && pts.first().map(|p| (p.x, p.y)) == pts.last().map(|p| (p.x, p.y)) {
        pts.pop();
    }
    pts.dedup_by(|a, b| a.distance(*b) <= OUTLINE_EPS);
    while pts.len() > 1 && pts[0].distance(pts[pts.len() - 1]) <= OUTLINE_EPS {
        pts.pop();
    }
    // Corners on a straight side.
    let mut i = 0;
    while pts.len() > 3 && i < pts.len() {
        let n = pts.len();
        let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
        let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if cross.abs() <= OUTLINE_EPS * a.distance(c).max(1.0) {
            pts.remove(i);
        } else {
            i += 1;
        }
    }
    if signed_area(&pts) < 0.0 {
        pts.reverse();
    }
    pts
}

/// How close two corners of the pieces of one face are one corner, m.
const CORNER_EPS: f64 = 1e-7;

/// The pieces of one face as outlines: the sides two pieces share drop
/// out (a side of one piece that another's corner splits is split first),
/// and what is left is walked round, every outline counter-clockwise with
/// the face on its left, keeping to the piece it came from at a corner
/// where two outlines touch (`MODEL-011`: pieces that touch in a point
/// are two faces). Each outline is lifted into the face's plane. Pieces
/// round a hole (another building standing through the face) stay as they
/// are, since a face has one outline.
fn merged(pieces: &[&tectora_roof::Piece]) -> Vec<Outline> {
    let single = |p: &tectora_roof::Piece| Outline {
        polygon: p.polygon.clone(),
        area: p.area,
    };
    let as_they_are = || pieces.iter().map(|p| single(p)).collect::<Vec<_>>();
    if pieces.len() < 2 {
        return as_they_are();
    }
    // The plane of the largest piece.
    let Some(plane) = pieces
        .iter()
        .max_by(|a, b| a.area.total_cmp(&b.area))
        .and_then(|p| piece_plane(&p.polygon))
    else {
        return as_they_are();
    };
    // Every corner once.
    let mut corners: Vec<Point2> = Vec::new();
    let mut corner = |q: Point2| {
        corners
            .iter()
            .position(|c| c.distance(q) <= CORNER_EPS)
            .unwrap_or_else(|| {
                corners.push(q);
                corners.len() - 1
            })
    };
    let rings: Vec<Vec<usize>> = pieces
        .iter()
        .map(|p| {
            let mut r: Vec<usize> = p
                .polygon
                .iter()
                .map(|q| corner(Point2::new(q[0], q[1])))
                .collect();
            r.dedup();
            if r.len() > 1 && r.first() == r.last() {
                r.pop();
            }
            r
        })
        .collect();
    // Every side, split at the corners on it.
    let mut sides: Vec<(usize, usize)> = Vec::new();
    for r in rings.iter().filter(|r| r.len() >= 3) {
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            let (pa, pb) = (corners[a], corners[b]);
            let len = pa.distance(pb);
            if len <= CORNER_EPS {
                continue;
            }
            let dir = Point2::new((pb.x - pa.x) / len, (pb.y - pa.y) / len);
            let mut on: Vec<(f64, usize)> = (0..corners.len())
                .filter(|&c| c != a && c != b)
                .filter_map(|c| {
                    let q = corners[c];
                    let t = (q.x - pa.x) * dir.x + (q.y - pa.y) * dir.y;
                    let off = ((q.x - pa.x) * dir.y - (q.y - pa.y) * dir.x).abs();
                    (t > CORNER_EPS && t < len - CORNER_EPS && off <= CORNER_EPS).then_some((t, c))
                })
                .collect();
            on.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut from = a;
            for (_, c) in on {
                sides.push((from, c));
                from = c;
            }
            sides.push((from, b));
        }
    }
    // A side two pieces share runs both ways and is no outline.
    let mut count: std::collections::BTreeMap<(usize, usize), i64> =
        std::collections::BTreeMap::new();
    for &(a, b) in &sides {
        *count.entry((a, b)).or_default() += 1;
    }
    let mut left: Vec<(usize, usize)> = Vec::new();
    for (&(a, b), &n) in &count {
        let back = count.get(&(b, a)).copied().unwrap_or(0);
        for _ in 0..(n - back).max(0) {
            left.push((a, b));
        }
    }
    // Walk the outlines: at a corner with more than one way on, the one
    // that turns furthest left keeps the face on the left tight.
    let mut used = vec![false; left.len()];
    let mut loops: Vec<Vec<usize>> = Vec::new();
    for start in 0..left.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut ring = vec![left[start].0];
        let (mut from, mut at) = left[start];
        let mut closed = false;
        for _ in 0..=left.len() {
            if at == ring[0] {
                closed = true;
                break;
            }
            ring.push(at);
            let (pf, pa) = (corners[from], corners[at]);
            let turn = |&i: &usize| {
                let pn = corners[left[i].1];
                let (dx, dy) = (pa.x - pf.x, pa.y - pf.y);
                let (ex, ey) = (pn.x - pa.x, pn.y - pa.y);
                (dx * ey - dy * ex).atan2(dx * ex + dy * ey)
            };
            let Some(next) = (0..left.len())
                .filter(|&i| !used[i] && left[i].0 == at)
                .max_by(|x, y| turn(x).total_cmp(&turn(y)))
            else {
                break;
            };
            used[next] = true;
            (from, at) = left[next];
        }
        if !closed {
            return as_they_are();
        }
        loops.push(ring);
    }
    let mut out = Vec::new();
    let mut taken = vec![false; pieces.len()];
    for ring in &loops {
        let mut pts: Vec<Point2> = ring.iter().map(|&i| corners[i]).collect();
        if signed_area(&pts) < 0.0 {
            // A hole: the face has no one outline.
            return as_they_are();
        }
        // Corners on a straight side.
        let mut i = 0;
        while pts.len() > 3 && i < pts.len() {
            let n = pts.len();
            let (a, b, c) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if cross.abs() <= CORNER_EPS * a.distance(c) {
                pts.remove(i);
            } else {
                i += 1;
            }
        }
        let lifted: Vec<[f64; 3]> = pts
            .iter()
            .map(|p| [p.x, p.y, plane[0] * p.x + plane[1] * p.y + plane[2]])
            .collect();
        let mine: Vec<usize> = (0..pieces.len())
            .filter(|&i| !taken[i] && inside_plan(&lifted, centroid(&pieces[i].polygon)))
            .collect();
        if lifted.len() < 3 || mine.is_empty() {
            continue;
        }
        for &i in &mine {
            taken[i] = true;
        }
        out.push(Outline {
            polygon: lifted,
            area: mine.iter().map(|&i| pieces[i].area).sum(),
        });
    }
    // A piece no outline took stays as it is.
    out.extend(
        pieces
            .iter()
            .zip(&taken)
            .filter(|(_, t)| !**t)
            .map(|(p, _)| single(p)),
    );
    out
}

/// What of the buildings' roof (parts below `parts`) `before` has and
/// `after` no longer has, in plan: the outline a dormer added between the
/// two takes away.
fn plan_lost(
    before: &tectora_roof::Joined,
    after: &tectora_roof::Joined,
    parts: usize,
) -> Vec<Vec<Point2>> {
    let of = |j: &tectora_roof::Joined| {
        plan_union(
            j.pieces
                .iter()
                .filter(|p| p.part < parts)
                .map(|p| p.polygon.as_slice()),
        )
    };
    let corners: Vec<Point2> = before
        .pieces
        .iter()
        .chain(&after.pieces)
        .flat_map(|p| p.polygon.iter().map(|q| Point2::new(q[0], q[1])))
        .collect();
    lost_outlines(&of(before), &of(after), &corners)
}

/// The plan of the polygons `of` less that of the polygons `less`, in one
/// overlay.
fn plan_overlay<'a>(
    of: impl Iterator<Item = &'a [[f64; 3]]>,
    less: impl Iterator<Item = &'a [[f64; 3]]>,
) -> geo::MultiPolygon<f64> {
    let polygons = |list: &mut dyn Iterator<Item = &'a [[f64; 3]]>| {
        geo::MultiPolygon::new(
            list.filter_map(|poly| {
                let mut pts: Vec<Point2> = poly.iter().map(|p| Point2::new(p[0], p[1])).collect();
                let a = signed_area(&pts);
                if pts.len() < 3 || a.abs() <= OUTLINE_EPS {
                    return None;
                }
                if a < 0.0 {
                    pts.reverse();
                }
                Some(crate::check::to_geo(&pts))
            })
            .collect(),
        )
    };
    let (mut of, mut less) = (of, less);
    geo::BooleanOps::boolean_op_with_fill_rule(
        &polygons(&mut of),
        &polygons(&mut less),
        geo::OpType::Difference,
        geo::algorithm::bool_ops::FillRule::NonZero,
    )
}

/// The polygons of `groups` in plan with their corners made common: a
/// corner within `CORNER_EPS` of an earlier corner becomes that corner,
/// and a corner within `CORNER_EPS` of a side of another polygon is put
/// into that side, so that pieces that share a side up to rounding share
/// it exactly and their union has no slit along it.
fn seamless<const N: usize>(groups: [Vec<&[[f64; 3]]>; N]) -> [Vec<Vec<[f64; 3]>>; N] {
    // Every corner once, found by the square of side `CELL` it lies in.
    const CELL: f64 = 1e-6;
    let mut corners: Vec<V2> = Vec::new();
    let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> =
        std::collections::HashMap::new();
    let cell = |p: V2| ((p.x / CELL).floor() as i64, (p.y / CELL).floor() as i64);
    let mut common = |p: V2| -> usize {
        let (cx, cy) = cell(p);
        for dx in -1..=1 {
            for dy in -1..=1 {
                if let Some(found) = grid.get(&(cx + dx, cy + dy)).and_then(|list| {
                    crate::work::tick(list.len() + 1);
                    list.iter()
                        .copied()
                        .find(|&k| (corners[k] - p).dot(corners[k] - p) <= CORNER_EPS * CORNER_EPS)
                }) {
                    return found;
                }
            }
        }
        corners.push(p);
        grid.entry((cx, cy)).or_default().push(corners.len() - 1);
        corners.len() - 1
    };
    let rings: [Vec<Vec<usize>>; N] = groups.map(|group| {
        group
            .iter()
            .map(|poly| {
                let mut ring: Vec<usize> =
                    poly.iter().map(|q| common(V2::new(q[0], q[1]))).collect();
                ring.dedup();
                while ring.len() > 1 && ring.first() == ring.last() {
                    ring.pop();
                }
                ring
            })
            .collect()
    });
    // The corners by `x`, to find those near a side.
    let mut by_x: Vec<usize> = (0..corners.len()).collect();
    by_x.sort_by(|&a, &b| corners[a].x.total_cmp(&corners[b].x));
    let xs: Vec<f64> = by_x.iter().map(|&k| corners[k].x).collect();
    rings.map(|group| {
        group
            .iter()
            .map(|ring| {
                let mut out: Vec<[f64; 3]> = Vec::with_capacity(ring.len());
                for i in 0..ring.len() {
                    let (ka, kb) = (ring[i], ring[(i + 1) % ring.len()]);
                    let (a, b) = (corners[ka], corners[kb]);
                    out.push([a.x, a.y, 0.0]);
                    let side = b - a;
                    let len2 = side.dot(side);
                    if len2 <= CORNER_EPS * CORNER_EPS {
                        continue;
                    }
                    let lo = xs.partition_point(|&x| x < a.x.min(b.x) - CORNER_EPS);
                    let hi = xs.partition_point(|&x| x <= a.x.max(b.x) + CORNER_EPS);
                    crate::work::tick(hi.saturating_sub(lo) + 1);
                    let mut on: Vec<(f64, usize)> = by_x[lo..hi]
                        .iter()
                        .copied()
                        .filter(|&k| k != ka && k != kb)
                        .filter_map(|k| {
                            let p = corners[k];
                            let t = (p - a).dot(side) / len2;
                            let off = side.cross(p - a).abs() / len2.sqrt();
                            (t > 0.0 && t < 1.0 && off <= CORNER_EPS).then_some((t, k))
                        })
                        .collect();
                    on.sort_by(|x, y| x.0.total_cmp(&y.0));
                    out.extend(on.iter().map(|&(_, k)| [corners[k].x, corners[k].y, 0.0]));
                }
                out
            })
            .collect()
    })
}

/// How far beyond what a dormer cut a piece of the roof is still asked
/// for the plan it took, m.
const LOST_NEAR: f64 = 1e-6;

/// The box of a polygon in plan: lowest and highest `x` and `y`.
fn boxed3(poly: &[[f64; 3]]) -> [f64; 4] {
    poly.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |m, q| {
            [
                m[0].min(q[0]),
                m[1].min(q[1]),
                m[2].max(q[0]),
                m[3].max(q[1]),
            ]
        },
    )
}

/// What of `before` lies outside `after`, as outlines with their corners
/// put back on `corners`.
fn lost_outlines(
    before: &geo::MultiPolygon<f64>,
    after: &geo::MultiPolygon<f64>,
    corners: &[Point2],
) -> Vec<Vec<Point2>> {
    outlines_of(&geo::BooleanOps::difference(before, after), corners)
}

/// The outlines of `lost` with their corners put back on `corners`.
fn outlines_of(lost: &geo::MultiPolygon<f64>, corners: &[Point2]) -> Vec<Vec<Point2>> {
    // An outline has no hole: a plan round a hole (a dormer over an
    // earlier one, MATH-005) is cut through each hole into pieces without.
    // A cut upright through a hole's corners' middle in x opens that hole
    // into a notch of both halves, so each half has fewer holes than the
    // plan cut: as many cuts as holes, so the cutting ends.
    // A hole of no more plan than the join's area tolerance (a slit where
    // two buildings' lines meet, MATH-001 of own-core-40) is no hole: it
    // is dropped before cutting, as the outlines are filtered at the end.
    let solid = |p: geo::Polygon<f64>| -> geo::Polygon<f64> {
        let (outer, holes) = p.into_inner();
        let holes = holes
            .into_iter()
            .filter(|r| geo::Area::unsigned_area(&geo::Polygon::new(r.clone(), vec![])) > JOIN_EPS)
            .collect();
        geo::Polygon::new(outer, holes)
    };
    let mut whole: Vec<geo::Polygon<f64>> = Vec::new();
    let mut todo: Vec<geo::Polygon<f64>> = lost.0.iter().cloned().map(solid).collect();
    while let Some(p) = todo.pop() {
        crate::work::tick(p.exterior().0.len() + p.interiors().len() + 1);
        let holes = p.interiors().len();
        let hole = p.interiors().first().map(|r| {
            let n = r.0.len().max(1) as f64;
            r.0.iter().map(|c| c.x).sum::<f64>() / n
        });
        let Some(cut) = hole else {
            whole.push(p);
            continue;
        };
        let Some(rect) = geo::BoundingRect::bounding_rect(&p) else {
            continue;
        };
        let (lo, hi) = (rect.min(), rect.max());
        let side = |a: f64, b: f64| {
            geo::Polygon::new(
                geo::LineString::from(vec![
                    (a, lo.y - 1.0),
                    (b, lo.y - 1.0),
                    (b, hi.y + 1.0),
                    (a, hi.y + 1.0),
                ]),
                vec![],
            )
        };
        for half in [side(lo.x - 1.0, cut), side(cut, hi.x + 1.0)] {
            for q in geo::BooleanOps::intersection(&p, &half).0 {
                let q = solid(q);
                if q.interiors().len() >= holes {
                    // The cut did not open its hole: no half of a hole
                    // with area does that (none of 200,000 thin holes
                    // tried, and no job found that reaches here). Should
                    // one, the outline is taken round its holes rather
                    // than the roof refused or the cutting left without an
                    // end: the footprint, a figure the job reports, then
                    // counts the plan of those holes too.
                    whole.push(geo::Polygon::new(q.exterior().clone(), vec![]));
                    continue;
                }
                todo.push(q);
            }
        }
    }
    whole
        .iter()
        .filter(|p| geo::Area::unsigned_area(*p) > JOIN_EPS)
        .map(|p| clean_ring(p.exterior(), corners))
        .filter(|r| r.len() >= 3)
        .collect()
}

/// The upright `upright` (a gable of a building alone, in a vertical
/// plane) as it stands under the roof `faces` of its building: stretch by
/// stretch along its line, from its foot up to the highest edge of those
/// faces over the line. One polygon per run of stretches with roof over
/// them.
fn upright_under(upright: &[[f64; 3]], faces: &[&[[f64; 3]]]) -> Vec<Vec<[f64; 3]>> {
    let plan = |p: &[f64; 3]| V2::new(p[0], p[1]);
    // The line: its two corners furthest apart in plan.
    let mut ends = None;
    let mut far = 0.0;
    for a in upright {
        for b in upright {
            let d = (plan(b) - plan(a)).len();
            if d > far {
                far = d;
                ends = Some((plan(a), plan(b)));
            }
        }
    }
    let Some((a, b)) = ends.filter(|_| far > UPRIGHT_EPS) else {
        return Vec::new();
    };
    let u = (b - a) * (1.0 / far);
    let into = u.left();
    let line = into.dot(a);
    let on = |p: &[f64; 3]| (into.dot(plan(p)) - line).abs() <= UPRIGHT_EPS;
    if !upright.iter().all(on) {
        return Vec::new();
    }
    let along = |p: &[f64; 3]| u.dot(plan(p));
    let from = upright.iter().map(along).fold(f64::INFINITY, f64::min);
    let to = upright.iter().map(along).fold(f64::NEG_INFINITY, f64::max);
    let foot = upright.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    // The faces' edges over the line, as `(s, z)` pairs along it.
    let mut edges: Vec<[(f64, f64); 2]> = Vec::new();
    for f in faces {
        for i in 0..f.len() {
            let (p, q) = (&f[i], &f[(i + 1) % f.len()]);
            let (sp, sq) = (along(p), along(q));
            if on(p) && on(q) && (sp - sq).abs() > UPRIGHT_EPS {
                edges.push(if sp < sq {
                    [(sp, p[2]), (sq, q[2])]
                } else {
                    [(sq, q[2]), (sp, p[2])]
                });
            }
        }
    }
    let mut cuts: Vec<f64> = edges
        .iter()
        .flat_map(|e| [e[0].0, e[1].0])
        .chain([from, to])
        .filter(|s| *s >= from - UPRIGHT_EPS && *s <= to + UPRIGHT_EPS)
        .map(|s| s.clamp(from, to))
        .collect();
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|x, y| (*x - *y).abs() <= UPRIGHT_EPS);
    let height =
        |e: &[(f64, f64); 2], x: f64| e[0].1 + (e[1].1 - e[0].1) * (x - e[0].0) / (e[1].0 - e[0].0);
    let at = |s: f64, z: f64| {
        let p = u * s + into * line;
        [p.x, p.y, z]
    };
    let mut out = Vec::new();
    // The top of the current run, left to right.
    let mut run: Vec<(f64, f64)> = Vec::new();
    let close = |run: &mut Vec<(f64, f64)>, out: &mut Vec<Vec<[f64; 3]>>| {
        if let (Some(&(s0, _)), Some(&(s1, _))) = (run.first(), run.last()) {
            let mut poly = vec![at(s0, foot), at(s1, foot)];
            poly.extend(run.iter().rev().map(|&(s, z)| at(s, z)));
            let same = |p: &[f64; 3], q: &[f64; 3]| {
                (p[0] - q[0]).hypot(p[1] - q[1]).hypot(p[2] - q[2]) <= UPRIGHT_EPS
            };
            poly.dedup_by(|p, q| same(p, q));
            if poly.len() > 1 && same(&poly[0], &poly[poly.len() - 1]) {
                poly.pop();
            }
            if poly.len() >= 3 {
                out.push(poly);
            }
        }
        run.clear();
    };
    for pair in cuts.windows(2) {
        let (s, t) = (pair[0], pair[1]);
        let mid = (s + t) / 2.0;
        let top = edges
            .iter()
            .filter(|e| e[0].0 <= mid && e[1].0 >= mid)
            .max_by(|x, y| height(x, mid).total_cmp(&height(y, mid)));
        match top.filter(|e| height(e, mid) > foot + UPRIGHT_EPS) {
            Some(e) => {
                let (hs, ht) = (height(e, s).max(foot), height(e, t).max(foot));
                if run.last().is_none_or(|&(ls, lz)| {
                    (ls - s).abs() > UPRIGHT_EPS || (lz - hs).abs() > UPRIGHT_EPS
                }) {
                    run.push((s, hs));
                }
                run.push((t, ht));
            }
            None => close(&mut run, &mut out),
        }
    }
    close(&mut run, &mut out);
    out
}

/// What of `project` the own core does not cover, if anything
/// (MODEL-015).
pub fn covers(project: &Project) -> Result<(), OwnError> {
    let not = |what| Err(OwnError::NotCovered(what));
    if project.flat_roof {
        return not("a flat roof");
    }
    if project.parts.is_empty() {
        return not("no building");
    }
    Ok(())
}

/// The roof of a project the own core covers ([`covers`]).
pub fn generate_project(project: &Project) -> Result<Vec<RoofGeometry>, OwnError> {
    covers(project)?;
    // A tower's shaft is cut out like a chimney, and a tower with a
    // problem of its own is no input for the roof (MODEL-019).
    if project.towers.is_empty() {
        return generate_without_towers(project);
    }
    let mut p = crate::calc::with_tower_shafts(project).into_owned();
    p.towers.clear();
    generate_without_towers(&p)
}

/// [`generate_project`] of a project whose towers' shafts are already
/// among its chimneys ([`crate::calc::with_tower_shafts`], as the
/// calculation pipeline hands it on): the towers are dropped and nothing
/// is added, so no shaft is cut twice.
pub(crate) fn generate_shafted(project: &Project) -> Result<Vec<RoofGeometry>, OwnError> {
    covers(project)?;
    if project.towers.is_empty() {
        return generate_without_towers(project);
    }
    let mut p = project.clone();
    p.towers.clear();
    generate_without_towers(&p)
}

/// The roof of a project without towers (their shafts, if any, among its
/// chimneys). Every step of the kernel is counted in the work bound of
/// the running calculation (`INP-004`, [`crate::work::charge`]): a job
/// over it stops there as it does on the port's path.
fn generate_without_towers(project: &Project) -> Result<Vec<RoofGeometry>, OwnError> {
    tectora_roof::work::metered(crate::work::charge, || generate_metered(project))
}

/// [`generate_without_towers`] inside the work bound.
fn generate_metered(project: &Project) -> Result<Vec<RoofGeometry>, OwnError> {
    if project.validate().is_err() {
        return Err(OwnError::NotCovered("a project that is not valid"));
    }
    let plain = project.dormers.is_empty()
        && project.chimneys.is_empty()
        && project.windows.is_empty()
        && project.roof_openings.is_empty();
    if project.parts.len() == 1
        && plain
        && let Some(mut geo) = generate_part(&project.parts[0])?
    {
        whole_and_drawn(&mut geo);
        return Ok(vec![geo]);
    }
    // Under a wall that leans outward two planes lie over each other;
    // the join and the objects take one roof over every point.
    // A gable that leans from its eave line has nothing of its own
    // building under it, but the join takes a building's solid from its
    // wall outline: beside another building it is not followed yet.
    let from_eave = |edges: &[EdgeDef]| edges.iter().any(|e| e.pitch_deg > 90.0 + GABLE_EPS);
    if project.parts.len() > 1
        && (project.parts.iter().any(|p| from_eave(&p.edges))
            || project.dormers.iter().any(|d| from_eave(&d.edges)))
    {
        return Err(OwnError::NotCovered(
            "a gable leaning outward from its eave line on a roof with several buildings",
        ));
    }
    // The join follows it where every other building, dormer, chimney
    // and opening stands clear of the leaning face (MODEL-023); a roof
    // window is not placed there yet.
    if (project.parts.iter().any(|p| leans(&p.edges)) && !project.windows.is_empty())
        || project.dormers.iter().any(|d| leans(&d.edges))
    {
        return Err(OwnError::NotCovered(
            "a wall leaning outward on a roof with roof windows, or on a dormer",
        ));
    }
    generate_joined(project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::DEFAULT_MATERIAL;

    /// MODEL-025: pieces of one line whose ends the join leaves under a
    /// micrometre apart are one line. The pieces are those of a left verge
    /// a 5000-case property run found: a piece 1.4 mm long from
    /// (2.649, 6, 6.030347) and one 0.33 m long from (2.648, 6, 6.029347),
    /// both falling 0.99931 m per metre in x; the first ends 0.49 µm from
    /// where the second starts (Δx = Δz = 3.4e-7). By hand the line is
    /// one, from (2.649, 6, 6.030347) to (2.416339, 6, 5.797845), 0.328920
    /// m long (√(0.232661² + 0.232502²)). Before, ends were one only within
    /// `POINT_EPS`, so the verge stayed two lines.
    #[test]
    fn pieces_of_a_line_a_micrometre_apart_are_one_line() {
        let verge = |a: [f64; 3], b: [f64; 3]| RoofLine {
            kind: LineKind::Verge,
            a,
            b,
            side: Some(crate::result::VergeSide::Left),
        };
        let lines = vec![
            verge(
                [2.649, 6.0, 6.030346896951439],
                [2.6479996555115672, 6.0, 6.029347241677382],
            ),
            verge(
                [2.6480000000000006, 6.0, 6.02934689695144],
                [2.4163387537239864, 6.0, 5.797845259952961],
            ),
        ];
        let whole = whole_roof_lines(lines);
        assert_eq!(whole.len(), 1, "{whole:?}");
        let l = &whole[0];
        let (lo, hi) = if l.a[0] < l.b[0] {
            (l.a, l.b)
        } else {
            (l.b, l.a)
        };
        assert!((hi[0] - 2.649).abs() < 1e-9 && (lo[0] - 2.4163387537239864).abs() < 1e-9);
        assert!((l.length() - 0.232661f64.hypot(0.232502)).abs() < 1e-5);
    }

    /// MODEL-025: a piece shorter than a micrometre lies on every line
    /// through its end, so it joins one line and never two lines that
    /// meet at an angle. Eaves (0,0,0)–(1,0,0) and (1,0,0)–(1,1,0) meet at
    /// a right angle; a piece 0.71 µm long from (1,0,0) to
    /// (1 + 5e-7, 5e-7, 0) lies within 5e-7 of both. By hand: two lines,
    /// the piece taken by one of them; neither runs from (0,0,0) to
    /// (1,1,0) and they are 2 m long in all to within a micrometre (the
    /// piece joined to the first eave makes it 1.0000005 m).
    /// Before (a seeded job, 2026-12-19) such a piece joined two pieces
    /// of an eave at an angle into one line 0.40 m short.
    #[test]
    fn a_piece_shorter_than_a_micrometre_joins_no_two_lines_at_an_angle() {
        let eave = |a: [f64; 3], b: [f64; 3]| RoofLine::new(LineKind::Eave, a, b);
        let lines = vec![
            eave([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
            eave([1.0, 0.0, 0.0], [1.0, 1.0, 0.0]),
            eave([1.0, 0.0, 0.0], [1.0 + 5e-7, 5e-7, 0.0]),
        ];
        let whole = whole_roof_lines(lines);
        assert_eq!(whole.len(), 2, "{whole:?}");
        let total: f64 = whole.iter().map(RoofLine::length).sum();
        assert!((total - 2.0).abs() < 1e-6, "{whole:?}");
        for l in &whole {
            let at = |p: [f64; 3], q: [f64; 3]| (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-6;
            let (o, c) = ([0.0, 0.0, 0.0], [1.0, 1.0, 0.0]);
            assert!(
                !(at(l.a, o) && at(l.b, c) || at(l.a, c) && at(l.b, o)),
                "{whole:?}"
            );
        }
    }

    /// MODEL-025 (review own-core-43 MATH-005): a set of pieces is
    /// measured along its longest piece. Eaves (1,0,0)-(1,5e-7,0), a piece
    /// 0.5 µm long square to the line, then (0,0,0)-(1,0,0) and
    /// (1,0,0)-(2,0,0): by hand one line from (0,0,0) to (2,0,0), 2 m (the
    /// short piece lies within 0.5 µm of it). Measured along the first
    /// piece every end of the two others lies at 0 on it, and the line was
    /// MODEL-018, MODEL-012 (review own-core-51 MATH-001 follow-up; the
    /// harness job 28353, a verge of 6.3 mm crossing a raised end near its
    /// upright face was `WS` in one pose and a verge in another): a verge is
    /// against the upright face under a raised end only where it runs along
    /// it. The face under the end (0, 0, 6)-(1, 0, 6) stands down to z = 5.
    /// A verge from (0.498, -0.002, 5.5) to (0.502, 0.002, 5.504), 6.9 mm
    /// long and within 2 mm of the face at both ends but crossing it at 45
    /// degrees in plan, stays a verge; the same verge along the face, from
    /// (0.4, 0.001, 5.5) to (0.6, 0.001, 5.6), 1 mm from it and 0.4 to 0.5 m
    /// below its top, is a wall abutment over all of its 0.2236 m.
    #[test]
    fn a_verge_crossing_a_raised_ends_face_is_not_against_it() {
        use tectora_roof::LineKind as K;
        let line = |kind: K, a: [f64; 3], b: [f64; 3]| tectora_roof::Line {
            kind,
            a,
            b,
            walls: [None, None],
        };
        let end = line(K::Eave, [0.0, 0.0, 6.0], [1.0, 0.0, 6.0]);
        let face = vec![
            [0.0, 0.0, 6.0],
            [1.0, 0.0, 6.0],
            [1.0, 0.0, 5.0],
            [0.0, 0.0, 5.0],
        ];
        let faces = [(1, end, face)];
        let across = line(K::VergeLeft, [0.498, -0.002, 5.5], [0.502, 0.002, 5.504]);
        let got = against_faces(vec![(2, across.clone(), false)], &faces);
        assert!(got.len() == 1 && got[0].1 == across, "{got:?}");
        let along = line(K::VergeLeft, [0.4, 0.001, 5.5], [0.6, 0.001, 5.6]);
        let got = against_faces(vec![(2, along.clone(), false)], &faces);
        assert!(
            got.len() == 1
                && got[0].1.kind == K::WallValley
                && (got[0].1.length() - along.length()).abs() < 1e-9,
            "{got:?}"
        );
    }

    /// that piece, 0.5 µm.
    #[test]
    fn a_line_is_measured_along_its_longest_piece() {
        let eave = |a: [f64; 3], b: [f64; 3]| RoofLine::new(LineKind::Eave, a, b);
        let lines = vec![
            eave([1.0, 0.0, 0.0], [1.0, 5e-7, 0.0]),
            eave([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
            eave([1.0, 0.0, 0.0], [2.0, 0.0, 0.0]),
        ];
        let whole = whole_roof_lines(lines);
        assert_eq!(whole.len(), 1, "{whole:?}");
        assert!((whole[0].length() - 2.0).abs() < 1e-9, "{whole:?}");
    }

    /// MODEL-025 (review own-core-43 MATH-007, seed 560): pieces of one
    /// line whose ends the join leaves micrometres apart are one line,
    /// within `PIECE_EPS`. Eaves (0,0,0)-(1,0,0) and (1.000002, 0.000002,
    /// 0)-(2, 0.000002, 0), their ends 2.8 µm apart and the second 2 µm off
    /// the first one's line: by hand one line from (0,0,0) to (2, 2e-6, 0),
    /// 2 m to a micrometre. Ends 1.26 µm apart were two lines in some poses.
    #[test]
    fn pieces_of_a_line_micrometres_apart_are_one_line() {
        let eave = |a: [f64; 3], b: [f64; 3]| RoofLine::new(LineKind::Eave, a, b);
        let lines = vec![
            eave([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
            eave([1.000002, 0.000002, 0.0], [2.0, 0.000002, 0.0]),
        ];
        let whole = whole_roof_lines(lines);
        assert_eq!(whole.len(), 1, "{whole:?}");
        assert!((whole[0].length() - 2.0).abs() < 1e-6, "{whole:?}");
    }

    /// MODEL-025 (review own-core-43 mutant O07): a piece that lies over
    /// another rather than going on from its end is not joined to it.
    /// Eaves (0,0,0)-(1,0,0) and (0,0,0)-(0.5,0,0): two lines, 1 m and
    /// 0.5 m (the second is a double the join left, not a piece of the
    /// first), not one line of 1 m.
    #[test]
    fn a_piece_lying_over_another_is_not_joined_to_it() {
        let eave = |a: [f64; 3], b: [f64; 3]| RoofLine::new(LineKind::Eave, a, b);
        let lines = vec![
            eave([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
            eave([0.0, 0.0, 0.0], [0.5, 0.0, 0.0]),
        ];
        let whole = whole_roof_lines(lines);
        assert_eq!(whole.len(), 2, "{whole:?}");
        let total: f64 = whole.iter().map(RoofLine::length).sum();
        assert!((total - 1.5).abs() < 1e-12, "{whole:?}");
    }

    /// MODEL-025 (review own-core-45 MATH-002, the harness job 12886): a
    /// piece that overlaps another and goes on past its end is one line
    /// with it, from the one's far end to the other's. Eaves
    /// (0,0,0)-(1,0,0) and (0.9995,0.000007,0)-(1.003,0.000007,0), 7 µm
    /// beside its line and overlapping it by 0.5 mm: one line from x = 0
    /// to 1.003, 1.003 m long (by hand: the union of [0, 1] and
    /// [0.9995, 1.003]); not a line of 1 m and one of 3.5 mm, which the
    /// stub rule would then drop. The same with the pieces the other way
    /// round and in the other order.
    #[test]
    fn a_piece_overlapping_another_past_its_end_is_one_line_with_it() {
        let eave = |a: [f64; 3], b: [f64; 3]| RoofLine::new(LineKind::Eave, a, b);
        let long = ([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        let short = ([0.9995, 0.000_007, 0.0], [1.003, 0.000_007, 0.0]);
        for lines in [
            vec![eave(long.0, long.1), eave(short.0, short.1)],
            vec![eave(short.1, short.0), eave(long.1, long.0)],
        ] {
            let whole = whole_roof_lines(lines);
            assert_eq!(whole.len(), 1, "{whole:?}");
            assert!((whole[0].length() - 1.003).abs() < 1e-9, "{whole:?}");
        }
    }

    /// MATH-005, MODEL-025: a plan with many holes is cut into outlines
    /// without any, however many there are. A strip 201 × 1 m with 100
    /// holes 1 × 0.5 m in a row (one in every other metre) has
    /// 201 − 100 · 0.5 = 151 m² of plan: its outlines cover that and no
    /// more, in at least 101 pieces (one between each two holes). Before, a plan was cut no more than 64 deep and an outline
    /// with holes left was taken whole, holes filled.
    #[test]
    fn a_plan_with_a_hundred_holes_is_cut_into_outlines_without_holes() {
        let ring = |pts: Vec<(f64, f64)>| geo::LineString::from(pts);
        let holes: Vec<geo::LineString<f64>> = (0..100)
            .map(|k| {
                let x = 2.0 * k as f64 + 0.5;
                ring(vec![(x, 0.25), (x, 0.75), (x + 1.0, 0.75), (x + 1.0, 0.25)])
            })
            .collect();
        let plan = geo::Polygon::new(
            ring(vec![(0.0, 0.0), (201.0, 0.0), (201.0, 1.0), (0.0, 1.0)]),
            holes,
        );
        // Its corners, as the footprints give them to put corners back on.
        let corners: Vec<Point2> = std::iter::once(plan.exterior())
            .chain(plan.interiors())
            .flat_map(|r| r.0.iter().map(|c| Point2::new(c.x, c.y)))
            .collect();
        let outlines = outlines_of(&geo::MultiPolygon::new(vec![plan]), &corners);
        let area: f64 = outlines.iter().map(|r| signed_area(r).abs()).sum();
        // To the grid the plan overlay rounds its cuts to (AREA_EPS of it).
        let tol = tectora_roof::predicates::AREA_EPS * 151.0;
        assert!((area - 151.0).abs() <= tol, "{area}");
        assert!(outlines.len() >= 101, "{}", outlines.len());
    }

    /// MATH-001 (own-core-40), MODEL-025: a hole without area (three
    /// corners on one line, or off it by rounding: a slit where two
    /// buildings' lines meet) is no hole: the plan is the square
    /// 4 × 4 = 16 m² it was, less at most the slit's 2e-9 m², and is not
    /// refused. Before, the cut through the slit left it in one half and
    /// the plan was refused by name.
    #[test]
    fn a_hole_without_area_is_no_hole_of_the_footprint() {
        let ring = |pts: Vec<(f64, f64)>| geo::LineString::from(pts);
        for slit in [
            vec![(1.0, 1.0), (3.0, 3.0), (2.5, 2.5)],
            vec![(1.0, 2.0), (3.0, 2.0), (1.5, 2.0)],
            // On y = x - 0.998 to 1e-8, on either side of it.
            vec![(1.8225, 0.8245), (2.2472, 1.2492), (2.187, 1.18900001)],
            vec![(1.8225, 0.8245), (2.2472, 1.2492), (2.187, 1.18899999)],
            vec![(1.8225, 0.8245), (2.187, 1.18900001), (2.2472, 1.2492)],
        ] {
            let plan = geo::Polygon::new(
                ring(vec![(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]),
                vec![ring(slit.clone())],
            );
            let corners: Vec<Point2> = std::iter::once(plan.exterior())
                .chain(plan.interiors())
                .flat_map(|r| r.0.iter().map(|c| Point2::new(c.x, c.y)))
                .collect();
            let outlines = outlines_of(&geo::MultiPolygon::new(vec![plan]), &corners);
            let area: f64 = outlines.iter().map(|r| signed_area(r).abs()).sum();
            assert!((area - 16.0).abs() <= 1e-9, "{slit:?}: {area}");
        }
    }

    fn part(overhangs: &[f64]) -> RoofPart {
        RoofPart {
            height: None,
            name: "A".into(),
            edges: overhangs
                .iter()
                .enumerate()
                .map(|(i, &overhang)| EdgeDef {
                    start: Point2::new(i as f64, (i * i) as f64),
                    pitch_deg: 30.0,
                    eave_height: 3.0,
                    overhang,
                    half_hip: None,
                    breaks: Vec::new(),
                    priority: 0,
                    direction_rad: None,
                    clad: false,
                    source: None,
                    material: DEFAULT_MATERIAL,
                })
                .collect(),
        }
    }

    /// MODEL-024: a lead wall in `without_overhang` names every wall of
    /// its group, as edges of the part, turned for a part drawn the other
    /// way round; a wall of the group given no overhang is not named.
    #[test]
    fn left_out_names_every_wall_of_the_group_of_a_lead() {
        // Kernel walls 1, 2 and 4 are one wall to the kernel, lead 1.
        let roof = Roof {
            lead: vec![0, 1, 1, 3, 1, 5],
            without_overhang: vec![1],
            ..Roof::default()
        };
        let p = part(&[0.5, 0.5, 0.3, 0.5, 0.0, 0.5]);
        let w = left_out(&p, false, &roof).expect("walls are named");
        assert_eq!(w.kind, WarningKind::OverhangLeftOut);
        assert_eq!(w.edges, vec![1, 2]);
        assert_eq!(w.value, 0.5);
        // Turned round, kernel wall k is edge 5 - k: walls 1, 2, 4 are
        // edges 4, 3, 1; edge 1 has no overhang here.
        let p = part(&[0.5, 0.0, 0.5, 0.25, 0.4, 0.5]);
        let w = left_out(&p, true, &roof).expect("walls are named");
        assert_eq!(w.edges, vec![3, 4]);
        assert_eq!(w.value, 0.4);
        // Nothing left out, or only walls without an overhang: no notice.
        assert!(left_out(&p, true, &Roof::default()).is_none());
        let p = part(&[0.5, 0.0, 0.0, 0.5, 0.0, 0.5]);
        assert!(left_out(&p, false, &roof).is_none());
        // A lead out of range names nothing and does not panic.
        let stray = Roof {
            without_overhang: vec![9],
            ..Roof::default()
        };
        assert!(left_out(&p, false, &stray).is_none());
    }
}
