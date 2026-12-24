//! The kernel's walls and profiles from a building's edges, and a
//! kernel roof back as a [`RoofGeometry`] with its line codes.

use tectora_roof::{Knot, LineKind as K, Profile, Roof, RoofError, V2, Wall};

use crate::check::{RoofWarning, UNDER_ANOTHER_ROOF, WarningKind};
use crate::geom::{Point2, signed_area};
use crate::model::{EdgeDef, RoofPart};
use crate::result::{LineKind, RoofFace, RoofGeometry, RoofLine, VergeSide};

use super::dormer::piece_plane;
use super::one_plane::one_face_per_plane;
use super::part::clad_gables;
use super::{GABLE_EPS, Gap, MARKER_EPS, OwnError};

/// A wall that says its direction and is no longer than this is drawn as
/// a point: points are typed to the centimetre, so the mark and the corner
/// it belongs to can lie 7 mm apart (MODEL-021). The model's check of
/// walls on each other and the sweep fallback keep their 5 mm
/// (`model::MARKER_SNAP`) until a rule decides the shipping path.
const MARKER_LEN: f64 = 1e-2;

fn slope(pitch_deg: f64) -> Result<f64, OwnError> {
    if !pitch_deg.is_finite() || pitch_deg <= 0.0 {
        return Err(OwnError::NotCovered(Gap::PitchNotPositive));
    }
    if pitch_deg >= 180.0 {
        return Err(OwnError::NotCovered(Gap::PitchHalfTurn));
    }
    if (pitch_deg - 90.0).abs() <= GABLE_EPS {
        return Ok(0.0);
    }
    // Over 90° the wall leans outward and its line comes back out
    // (MODEL-023).
    Ok(1.0 / pitch_deg.to_radians().tan())
}

/// A wall's profile above its eave line (MODEL-004 to MODEL-007).
pub(super) fn profile(e: &EdgeDef) -> Result<Profile, OwnError> {
    let mut knots = Vec::new();
    let first = slope(e.pitch_deg)?;
    // A gable may lean outward from its eave line; with a half-hip or a
    // pitch break above the lean it is refused (MODEL-023).
    if first < 0.0 && (e.half_hip.is_some() || !e.breaks.is_empty()) {
        return Err(OwnError::NotCovered(Gap::LeansPast));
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
    let profile = Profile::new(knots).ok_or(OwnError::NotCovered(Gap::ProfileNotFinite))?;
    // Above a plane a wall leans out no further than it has come in.
    if first >= 0.0 && !profile.stays_behind() {
        return Err(OwnError::NotCovered(Gap::LeansPast));
    }
    Ok(profile)
}

/// Whether one of `edges` leans outward above a plane: there two planes
/// lie over each other. A gable that leans from its eave line has no
/// plane under it.
pub(super) fn leans(edges: &[EdgeDef]) -> bool {
    edges.iter().any(|e| {
        e.half_hip.as_ref().is_some_and(|h| outward(h.pitch_deg))
            || e.breaks.iter().any(|b| outward(b.pitch_deg))
    })
}

/// A pitch over 90 degrees leans outward (MODEL-023).
fn outward(pitch_deg: f64) -> bool {
    pitch_deg > 90.0 + GABLE_EPS
}

/// Whether the wall `e` leans outward anywhere: from its eave line, or
/// above a plane ([`leans`]).
pub(super) fn leans_anywhere(e: &EdgeDef) -> bool {
    outward(e.pitch_deg) || leans(std::slice::from_ref(e))
}

/// The corners of `part` the kernel takes, wall by wall.
///
/// A wall that says which way it runs and is drawn shorter than walls
/// are drawn apart is a wall without length at its start: the wall
/// after it starts there (MODEL-021). Each is judged by its length as
/// drawn, and after several in a row the next wall starts where the
/// first of them does, wherever the outline begins.
pub(super) fn outline(part: &RoofPart) -> Vec<Point2> {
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

/// One building as the kernel takes it: its walls, counter-clockwise, and
/// whether the part was drawn clockwise (wall `k` is then edge `n-1-k`).
pub(super) fn kernel_walls(part: &RoofPart) -> Result<(Vec<Wall>, bool), OwnError> {
    let n = part.edges.len();
    if n < 3 {
        return Err(OwnError::Roof(RoofError::Input("fewer than three walls")));
    }
    let outline = outline(part);
    // A wall without length is a marker of the port's input and means
    // nothing in the model.
    if (0..n).any(|i| {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let len = (a.x - b.x).hypot(a.y - b.y);
        // One of exactly no length that says which way it runs is a plane
        // from a point (MODEL-021).
        len <= MARKER_EPS && (len > 0.0 || part.edges[i].direction_rad.is_none())
    }) {
        return Err(OwnError::NotCovered(Gap::WallWithoutLength));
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

pub(super) fn kernel_roof(walls: &[Wall]) -> Result<Roof, OwnError> {
    tectora_roof::roof(walls).map_err(|e| match e {
        RoofError::NotCovered(what) => OwnError::NotCovered(Gap::Kernel(what)),
        e => OwnError::Roof(e),
    })
}

/// The roof of the building `part` from its kernel walls ([`kernel_walls`]),
/// faces side by side in one plane and of one material as one (MODEL-011).
pub(super) fn building_roof(
    part: &RoofPart,
    walls: &[Wall],
    reversed: bool,
) -> Result<Roof, OwnError> {
    let mut roof = kernel_roof(walls)?;
    let n = part.edges.len();
    let material = |k: usize| part.edges[if reversed { n - 1 - k } else { k }].material;
    one_face_per_plane(&mut roof, |a, b| material(a) == material(b));
    Ok(roof)
}

/// A kernel line as a result line with DACAD's code (MODEL-010). Left and
/// right are seen from outside the eave and do not depend on the way round
/// the part was drawn.
pub(super) fn line_out(l: &tectora_roof::Line) -> RoofLine {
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
pub(super) fn left_out(part: &RoofPart, reversed: bool, roof: &Roof) -> Option<RoofWarning> {
    overhang_notice(part, reversed, roof, &roof.without_overhang)
}

/// The notice naming the walls of `part` whose plane is missing over or under
/// another roof (MODEL-024, [`Roof::layer_left_out`]), as [`left_out`] names
/// its walls, by the code [`UNDER_ANOTHER_ROOF`].
pub(super) fn layer_left_out(part: &RoofPart, reversed: bool, roof: &Roof) -> Option<RoofWarning> {
    overhang_notice(part, reversed, roof, &roof.layer_left_out).map(|w| RoofWarning {
        code: Some(UNDER_ANOTHER_ROOF.to_string()),
        ..w
    })
}

fn overhang_notice(
    part: &RoofPart,
    reversed: bool,
    roof: &Roof,
    leads: &[usize],
) -> Option<RoofWarning> {
    let n = part.edges.len();
    let mut edges: Vec<usize> = leads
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
pub(super) fn wall_under(roof: &Roof, walls: &[Wall], lead: usize, polygon: &[[f64; 3]]) -> usize {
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

/// Where a face stands among its building's faces (`GEO-011`): its dormer
/// (none first), its wall as drawn, its stretch of the wall's profile from
/// the eave up, then where it starts along the wall (whole millimetres, so
/// that rounding decides nothing) and its lowest point.
#[derive(Debug, Clone, Copy)]
pub(super) struct Place {
    dormer: Option<usize>,
    wall: usize,
    segment: usize,
    along: i64,
    low: f64,
}

impl Place {
    /// The place of the face `polygon` in stretch `segment` of the wall `w`,
    /// which is wall `wall` as drawn (`reversed`: from its other end).
    pub(super) fn of(
        dormer: Option<usize>,
        wall: usize,
        segment: usize,
        (w, reversed): (Option<&Wall>, bool),
        polygon: &[[f64; 3]],
    ) -> Self {
        let along = w.map_or(0.0, |w| {
            let (a, b) = if reversed { (w.b, w.a) } else { (w.a, w.b) };
            let d = b - a;
            let u = d * (1.0 / d.len().max(MARKER_EPS));
            polygon
                .iter()
                .map(|v| u.dot(V2::new(v[0], v[1]) - a))
                .fold(f64::INFINITY, f64::min)
        });
        Place {
            dormer,
            wall,
            segment,
            // Of a number no wall reaches the cast takes the nearest end.
            along: (along * 1e3).round() as i64,
            low: polygon.iter().map(|v| v[2]).fold(f64::INFINITY, f64::min),
        }
    }

    pub(super) fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        (self.dormer, self.wall, self.segment, self.along)
            .cmp(&(o.dormer, o.wall, o.segment, o.along))
            .then(self.low.total_cmp(&o.low))
    }
}

/// A building's walls (and whether they were turned) and its roof alone,
/// as `generate_part` found them where the join must take the roof on.
pub(super) type Alone = ((Vec<Wall>, bool), Roof);

/// What [`generate_part`] makes of a building.
// Taken apart where it is returned to, one for a roof: its size is no cost.
#[allow(clippy::large_enum_variant)]
pub(super) enum PartRoof {
    /// Its roof.
    Done(RoofGeometry),
    /// Two of its planes are one plane as drawn, which only the join of
    /// the building with itself settles (MODEL-017: what lies under an
    /// overhang that close is not built): what the join goes on with.
    ToJoin(Alone),
}

/// The roof of one building standing alone, without objects, or what the
/// join needs to find it.
pub(super) fn generate_part(part: &RoofPart) -> Result<PartRoof, OwnError> {
    let n = part.edges.len();
    let (walls, reversed) = kernel_walls(part)?;
    let edge_of = |k: usize| if reversed { n - 1 - k } else { k };
    let roof = building_roof(part, &walls, reversed)?;
    if planes_one_as_drawn(&roof) {
        return Ok(PartRoof::ToJoin(((walls, reversed), roof)));
    }
    let mut geo = RoofGeometry::default();
    let mut placed = Vec::with_capacity(roof.faces.len());
    for f in &roof.faces {
        let k = wall_under(&roof, &walls, f.wall, &f.polygon);
        let edge = edge_of(k);
        let wall = (walls.get(k), reversed);
        placed.push((
            Place::of(None, edge, f.segment, wall, &f.polygon),
            RoofFace {
                edge,
                pitch_deg: (1.0 / f.slope).atan().to_degrees(),
                polygon: f.polygon.clone(),
                area: f.area,
                deducted: 0.0,
                material: part.edges[edge].material,
            },
        ));
    }
    placed.sort_by(|a, b| a.0.cmp(&b.0));
    geo.faces = placed.into_iter().map(|(_, f)| f).collect();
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
    geo.warnings.extend(layer_left_out(part, reversed, &roof));
    Ok(PartRoof::Done(geo))
}
