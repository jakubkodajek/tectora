//! Where an object sits on its roof face: its distance from the eave edge
//! and from the sides of the face, as a roofer measures it on the roof
//! (Jakub, 2026-11-10: "every element on the roof needs a dimension from
//! the eave edge and from the side"), and moving it to given distances.
//! The editor shows these as dimension lines and fields for the selected
//! dormer, chimney, roof window or opening; the MCP tool `place_item`
//! takes the same values.
//!
//! [no source: Tectora's own definition, DACAD's dialogs only offer plan
//! positions.] Measured on the roof face the object stands on, in the calculated roof
//! without dormers, chimneys, openings and windows (so a hole an object cuts
//! does not change its own reference):
//!
//! - The face's frame: `up` is the plan direction the face rises in,
//!   `along` the level direction along its eave (to the right when looking
//!   up the slope from the eave, as a roof window's width runs:
//!   [`crate::planar::window_outline`]).
//! - From the eave: from the lowest edge of the face (the eave line at the
//!   overhang, or a pitch break below a mansard face) up to the lowest point
//!   of the object, measured along the slope; the plan distance is given too.
//! - From the left and right side: level, along the eave, from the edge of
//!   the face (a verge, a hip, a valley, the end of a joined roof) to the
//!   object's outline, at the height of the object's lowest point.
//!
//! The face an object stands on is the one under its middle; a roof window's is
//! the one that holds its foot, as the calculation takes it off (`MODEL-019`,
//! [`crate::planar::window_face`]), also where most of it reaches past a ridge,
//! a hip or a pitch break.
//!
//! The object's outline: a dormer's walls in plan (front and cheeks), a
//! chimney's or opening's corners, a roof window's outline in the face.

use serde::Serialize;

use super::transform::{ItemKind, ItemRef, follow_roof};
use crate::geom::Point2;
use crate::model::Project;
use crate::planar::{plan, slope, to_geo, window_face, window_outline};
use crate::result::RoofGeometry;

/// An object's place on its roof face (see the module). Lengths in m.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Placement {
    /// The part and face (index into the part's calculated faces of the
    /// bare roof) the object stands on, and the wall the face belongs to.
    pub part: usize,
    pub edge: usize,
    /// Pitch of the face, degrees; for a chimney or opening on a dormer's own
    /// roof that roof's, as it is cut out of it. The distances stay those on
    /// the building's face.
    pub pitch_deg: f64,
    /// Chimneys and roof openings: it stands on a dormer's own roof, whose
    /// `pitch_deg` it has; `edge` and the distances are those of the
    /// building's wall under the dormer.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub on_dormer: bool,
    /// From the lowest edge of the face to the object's lowest point, along
    /// the slope, and the same in plan.
    pub from_eave: f64,
    pub from_eave_plan: f64,
    /// From the left and right edge of the face, level along the eave, at
    /// the height of the object's lowest point.
    pub from_left: f64,
    pub from_right: f64,
    /// The dimension lines in plan, for drawing: eave edge to the object
    /// (at the middle of the object's width), left edge to the object,
    /// object to the right edge.
    pub eave_line: [Point2; 2],
    pub left_line: [Point2; 2],
    pub right_line: [Point2; 2],
    /// Chimneys and roof openings: the area the calculated roof loses to
    /// the object, m², summed over every face it cuts (a chimney on the
    /// ridge cuts two faces of their own pitch; audit r22 MATH-2103).
    /// `None` for other objects and where the calculation cannot say.
    #[serde(rename = "deducted_m2", skip_serializing_if = "Option::is_none")]
    pub deducted_area: Option<f64>,
}

/// The roof every object is measured on: the project without dormers,
/// chimneys, openings and windows. A roof the core cannot calculate gives
/// none (no placement), not a crash.
pub fn bare_roof(project: &Project) -> Vec<RoofGeometry> {
    let mut rest = project.clone();
    rest.dormers.clear();
    roof_with_dormers(&rest)
}

/// The roof as built, with the dormers and without the chimneys, openings and
/// windows: what a chimney's height is measured from (`INP-007`). None where
/// the core cannot calculate it.
pub(crate) fn roof_with_dormers(project: &Project) -> Vec<RoofGeometry> {
    let mut rest = project.clone();
    rest.chimneys.clear();
    rest.roof_openings.clear();
    rest.windows.clear();
    rest.manual_lines.clear();
    rest.manual_faces.clear();
    if rest.parts.is_empty() {
        return Vec::new();
    }
    super::judging::roof_or_none(&rest)
}

fn dot(a: Point2, b: Point2) -> f64 {
    a.x * b.x + a.y * b.y
}

pub(crate) fn inside(poly: &[Point2], p: Point2) -> bool {
    let mut c = false;
    let n = poly.len();
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            c = !c;
        }
        j = i;
    }
    c
}

/// The plan outline of an object, `None` for a kind without a place on a
/// face or an index that does not exist.
pub(crate) fn outline(
    project: &Project,
    bare: &[RoofGeometry],
    it: ItemRef,
) -> Option<Vec<Point2>> {
    let pts = match it.kind {
        ItemKind::Dormer => {
            let d = project.dormers.get(it.index)?;
            let mut v: Vec<Point2> = d.edges.iter().map(|e| e.start).collect();
            v.push(d.end);
            v
        }
        ItemKind::Chimney => project.chimneys.get(it.index)?.corners.clone(),
        ItemKind::RoofOpening => project.roof_openings.get(it.index)?.corners.clone(),
        ItemKind::Window => window_outline(bare, project.windows.get(it.index)?),
        ItemKind::ManualLine | ItemKind::ManualFace | ItemKind::Tower => return None,
    };
    let finite = pts.iter().all(|p| p.x.is_finite() && p.y.is_finite());
    (pts.len() >= 2 && finite).then_some(pts)
}

/// The face the object stands on: the face of the bare roof holding a
/// point just inside the object's lowest corner, else the one holding its
/// centre. Returns (geometry, face).
fn host_face(bare: &[RoofGeometry], pts: &[Point2]) -> Option<(usize, usize)> {
    let n = pts.len() as f64;
    let c = Point2::new(
        pts.iter().map(|p| p.x).sum::<f64>() / n,
        pts.iter().map(|p| p.y).sum::<f64>() / n,
    );
    let plan = |f: &crate::result::RoofFace| -> Vec<Point2> {
        f.polygon.iter().map(|q| Point2::new(q[0], q[1])).collect()
    };
    // The centre first: an object across a ridge or a hip belongs to the
    // face most of it stands on.
    let find = |p: Point2| {
        bare.iter().enumerate().find_map(|(g, geo)| {
            geo.faces
                .iter()
                .position(|f| f.polygon.len() >= 3 && slope(f).1 > 0.0 && inside(&plan(f), p))
                .map(|k| (g, k))
        })
    };
    find(c).or_else(|| {
        pts.iter().find_map(|&p| {
            // Slightly towards the centre, off a line.
            find(Point2::new(
                p.x + (c.x - p.x) * 1e-3,
                p.y + (c.y - p.y) * 1e-3,
            ))
        })
    })
}

/// The tangent of the face's pitch as entered, else as measured from its
/// points.
fn exact_tan(face: &crate::result::RoofFace, measured: f64) -> f64 {
    let t = face.pitch_deg.to_radians().tan();
    if face.pitch_deg > 0.0 && face.pitch_deg < 90.0 && (t - measured).abs() < 1e-3 * (1.0 + t) {
        t
    } else {
        measured
    }
}

/// Where the line `v = level` (in the frame) crosses the polygon: the level
/// stretches inside it, as `(lo, hi)` along the eave.
fn chord(poly: &[Point2], up: Point2, along: Point2, level: f64) -> Vec<(f64, f64)> {
    let n = poly.len();
    let mut xs: Vec<f64> = Vec::new();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let (va, vb) = (dot(a, up), dot(b, up));
        if (va > level) != (vb > level) {
            let t = (level - va) / (vb - va);
            xs.push(dot(a, along) + t * (dot(b, along) - dot(a, along)));
        }
    }
    xs.sort_by(f64::total_cmp);
    xs.chunks_exact(2).map(|w| (w[0], w[1])).collect()
}

/// Where object `it` sits on its roof face (see the module), measured on
/// `bare` ([`bare_roof`] of the project). `None` when the object does not
/// exist or stands on no sloped face.
pub fn placement_in(project: &Project, bare: &[RoofGeometry], it: ItemRef) -> Option<Placement> {
    locate(project, bare, it).map(|(p, _)| p)
}

/// [`placement_in`] with the index of the host face in its part's faces.
pub(crate) fn locate(
    project: &Project,
    bare: &[RoofGeometry],
    it: ItemRef,
) -> Option<(Placement, usize)> {
    let pts = outline(project, bare, it)?;
    let window = project.windows.get(it.index);
    let of_window = window.filter(|_| it.kind == ItemKind::Window);
    let foot = of_window.and_then(|w| window_face(bare, w));
    let (g, k) = foot.or_else(|| host_face(bare, &pts))?;
    let face = bare.get(g)?.faces.get(k)?;
    let (up, measured) = slope(face);
    if measured <= 0.0 || !measured.is_finite() {
        return None;
    }
    // The pitch as entered, not as measured from the points.
    let tan = exact_tan(face, measured);
    let along = Point2::new(up.y, -up.x);
    let poly: Vec<Point2> = face
        .polygon
        .iter()
        .map(|q| Point2::new(q[0], q[1]))
        .collect();
    let v = |p: Point2| dot(p, up);
    let u = |p: Point2| dot(p, along);
    let eave_v = poly.iter().map(|&p| v(p)).fold(f64::INFINITY, f64::min);
    let top_v = poly.iter().map(|&p| v(p)).fold(f64::NEG_INFINITY, f64::max);
    let low = pts.iter().map(|&p| v(p)).fold(f64::INFINITY, f64::min);
    let (u0, u1) = pts
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &p| {
            (a.min(u(p)), b.max(u(p)))
        });
    let from_eave_plan = low - eave_v;
    let cos = 1.0 / (1.0 + tan * tan).sqrt();
    // The face's width at the object's lowest point; just inside the face
    // where that point lies on (or beyond) its lowest or highest edge.
    let eps = 1e-6;
    let level = low.clamp(eave_v + eps, top_v - eps);
    let mid = (u0 + u1) / 2.0;
    let spans = chord(&poly, up, along, level);
    let (lo, hi) = spans
        .iter()
        .copied()
        .min_by(|a, b| {
            let d = |s: (f64, f64)| {
                if (s.0..=s.1).contains(&mid) {
                    0.0
                } else {
                    (s.0 - mid).abs().min((s.1 - mid).abs())
                }
            };
            d(*a).total_cmp(&d(*b))
        })
        .unwrap_or((u0, u1));
    let at = |uu: f64, vv: f64| Point2::new(along.x * uu + up.x * vv, along.y * uu + up.y * vv);
    let p = Placement {
        part: g,
        edge: face.edge,
        pitch_deg: shown_pitch(tan.atan().to_degrees()),
        on_dormer: false,
        from_eave: from_eave_plan / cos,
        from_eave_plan,
        from_left: u0 - lo,
        from_right: hi - u1,
        eave_line: [at(mid, eave_v), at(mid, low)],
        left_line: [at(lo, low), at(u0, low)],
        right_line: [at(u1, low), at(hi, low)],
        deducted_area: None,
    };
    let ok = [p.from_eave, p.from_left, p.from_right, p.pitch_deg]
        .iter()
        .all(|x| x.is_finite());
    ok.then_some((p, k))
}

/// [`placement_in`] on the project's own bare roof. An object that does not
/// exist has none, answered before the roof is calculated (audit
/// 2026-11-24 HUNT-2001).
pub fn placement(project: &Project, it: ItemRef) -> Option<Placement> {
    if check_item(project, it).is_err() {
        return None;
    }
    let mut p = placement_in(project, &bare_roof(project), it)?;
    if matches!(it.kind, ItemKind::Chimney | ItemKind::RoofOpening) {
        let geos =
            crate::model::guarded(|| crate::calc::generate_project(project)).unwrap_or_default();
        p.deducted_area = deduction_of(project, &geos, it);
        let cutouts = match it.kind {
            ItemKind::Chimney => &project.chimneys,
            _ => &project.roof_openings,
        };
        stand_on_dormer(&mut p, &geos, cutouts.get(it.index));
    }
    Some(p)
}

/// A pitch without the noise of the calculation: 45, not 44.99999999999999.
fn shown_pitch(deg: f64) -> f64 {
    (deg * 1e9).round() / 1e9
}

/// Gives the placement of chimney or opening `c` the pitch of the dormer's roof
/// it stands on in the calculated roofs `geos`, and says so, where it does.
fn stand_on_dormer(p: &mut Placement, geos: &[RoofGeometry], c: Option<&crate::model::Chimney>) {
    if let Some(f) = c.and_then(|c| super::facts::dormer_face(geos, &c.corners)) {
        p.pitch_deg = shown_pitch(f.pitch_deg);
        p.on_dormer = true;
    }
}

/// [`Placement::deducted_area`] of chimney or opening `it` on the
/// project's calculated roofs `geos`.
fn deduction_of(project: &Project, geos: &[RoofGeometry], it: ItemRef) -> Option<f64> {
    let k = match it.kind {
        ItemKind::Chimney => it.index,
        ItemKind::RoofOpening => project.chimneys.len() + it.index,
        _ => return None,
    };
    crate::export::cutout_deductions(project, geos)
        .get(k)
        .copied()
        .flatten()
}

/// Whether `it` is an object [`place`] can move: a dormer, chimney, roof
/// window or opening that exists. Checked before any roof is calculated, so
/// a wrong kind or index answers at once even on a job too complex to
/// calculate (audit 2026-11-24 HUNT-2001).
pub fn check_item(project: &Project, it: ItemRef) -> Result<(), String> {
    let n = match it.kind {
        ItemKind::Dormer => project.dormers.len(),
        ItemKind::Chimney => project.chimneys.len(),
        ItemKind::RoofOpening => project.roof_openings.len(),
        ItemKind::Window => project.windows.len(),
        ItemKind::ManualLine | ItemKind::ManualFace | ItemKind::Tower => {
            return Err(
                "only dormers, chimneys, roof windows and openings are placed on a face".into(),
            );
        }
    };
    if it.index >= n {
        let kind = match it.kind {
            ItemKind::Dormer => "dormer",
            ItemKind::Chimney => "chimney",
            ItemKind::RoofOpening => "roof opening",
            _ => "roof window",
        };
        return Err(format!(
            "{kind} {} does not exist (the job has {n})",
            it.index
        ));
    }
    Ok(())
}

/// The checks of [`place`] that need no roof: the object exists and each
/// distance given is a number in range, only one side given. A caller that
/// bounds the calculation runs it first, so a refused argument answers at
/// once.
pub fn check_place(
    project: &Project,
    it: ItemRef,
    from_eave: Option<f64>,
    from_left: Option<f64>,
    from_right: Option<f64>,
) -> Result<(), String> {
    if from_left.is_some() && from_right.is_some() {
        return Err("give from_left or from_right, not both".into());
    }
    for (name, v) in [
        ("from_eave", from_eave),
        ("from_left", from_left),
        ("from_right", from_right),
    ] {
        if let Some(v) = v
            && (!v.is_finite() || !(0.0..=MAX_DISTANCE).contains(&v))
        {
            return Err(format!(
                "{name} {v:.3} is out of range (0 to {MAX_DISTANCE} m from the edge of its roof face)"
            ));
        }
    }
    check_item(project, it)
}

/// The placement of every dormer, chimney, roof opening and window, in
/// that order of kinds and by index (`None` where an object stands on no
/// face), on one bare roof: for the calculation result.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Placements {
    pub dormers: Vec<Option<Placement>>,
    pub chimneys: Vec<Option<Placement>>,
    pub roof_openings: Vec<Option<Placement>>,
    pub windows: Vec<Option<Placement>>,
}

pub fn placements(project: &Project) -> Placements {
    placements_with(project, None)
}

/// [`placements`] with the project's own calculated roofs where the caller
/// has them (`calc::generate_project`), for the deductions.
pub fn placements_with(project: &Project, geos: Option<&[RoofGeometry]>) -> Placements {
    let any = !project.dormers.is_empty()
        || !project.chimneys.is_empty()
        || !project.roof_openings.is_empty()
        || !project.windows.is_empty();
    if !any {
        return Placements::default();
    }
    placements_of(project, &bare_roof(project), geos)
}

/// [`placements_with`] on a given bare roof ([`bare_roof`] of the project).
pub(crate) fn placements_of(
    project: &Project,
    bare: &[RoofGeometry],
    geos: Option<&[RoofGeometry]>,
) -> Placements {
    let mut out = placements_bare(project, bare);
    with_deductions(project, &mut out, geos);
    out
}

/// [`placements`] on a given bare roof ([`bare_roof`] of the project), so a
/// caller that also wants [`super::facts::facts_on`] calculates it once.
pub fn placements_on(project: &Project, bare: &[RoofGeometry]) -> Placements {
    let mut out = placements_bare(project, bare);
    with_deductions(project, &mut out, None);
    out
}

/// The placements on `bare` alone, without the deductions.
fn placements_bare(project: &Project, bare: &[RoofGeometry]) -> Placements {
    let all = |kind: ItemKind, n: usize| -> Vec<Option<Placement>> {
        (0..n)
            .map(|index| placement_in(project, bare, ItemRef { kind, index }))
            .collect()
    };
    Placements {
        dormers: all(ItemKind::Dormer, project.dormers.len()),
        chimneys: all(ItemKind::Chimney, project.chimneys.len()),
        roof_openings: all(ItemKind::RoofOpening, project.roof_openings.len()),
        windows: all(ItemKind::Window, project.windows.len()),
    }
}

/// Fills [`Placement::deducted_area`] of the chimneys and openings of `out`
/// from `geos` (the project's calculated roofs; calculated here when
/// `None`).
fn with_deductions(project: &Project, out: &mut Placements, geos: Option<&[RoofGeometry]>) {
    if out
        .chimneys
        .iter()
        .chain(&out.roof_openings)
        .any(Option::is_some)
    {
        let own;
        let geos = match geos {
            Some(g) => g,
            None => {
                own = crate::model::guarded(|| crate::calc::generate_project(project))
                    .unwrap_or_default();
                &own
            }
        };
        let cut = crate::export::cutout_deductions(project, geos);
        let nc = project.chimneys.len();
        for (i, p) in out.chimneys.iter_mut().enumerate() {
            if let Some(p) = p {
                p.deducted_area = cut.get(i).copied().flatten();
                stand_on_dormer(p, geos, project.chimneys.get(i));
            }
        }
        for (i, p) in out.roof_openings.iter_mut().enumerate() {
            if let Some(p) = p {
                p.deducted_area = cut.get(nc + i).copied().flatten();
                stand_on_dormer(p, geos, project.roof_openings.get(i));
            }
        }
    }
}

/// Largest distance [`place`] accepts, m (beyond any roof face). A typing
/// error (cm for m) below it is refused because the object would leave its
/// face, which [`place`] checks after every step.
pub const MAX_DISTANCE: f64 = 500.0;

/// How far past `face` the middle of roof window `index` lies in plan, 0 on it;
/// `None` where it does not exist.
fn middle_past(
    project: &Project,
    bare: &[RoofGeometry],
    face: &crate::result::RoofFace,
    index: usize,
) -> Option<f64> {
    use geo::{Distance, Euclidean};
    let o = window_outline(bare, project.windows.get(index)?);
    let mid = geo::Point::new((o[0].x + o[2].x) / 2.0, (o[0].y + o[2].y) / 2.0);
    Some(Euclidean.distance(&mid, &to_geo(&plan(face))))
}

/// The distance nearest to `to` that `fits`, in steps from `from`, which does:
/// to the millimetre, on the side of `from`.
fn nearest_that_fits(from: f64, to: f64, mut fits: impl FnMut(f64) -> bool) -> f64 {
    let (mut good, mut bad) = (from, to);
    // 500 m ([`MAX_DISTANCE`]) halved so often is under a hundredth of a millimetre.
    for _ in 0..27 {
        let at = (good + bad) / 2.0;
        if fits(at) {
            good = at;
        } else {
            bad = at;
        }
    }
    let mm = good * 1000.0;
    let named = if to > from { mm.floor() } else { mm.ceil() };
    named / 1000.0
}

/// How far inside its face an object asked for at the very edge is put, m,
/// tried in this order. With a corner exactly on a hip or valley the
/// neighbouring face holds it as well, and the calculation may take it for an
/// object of that one. All below the millimetre a distance must be reached to.
const EDGE_NUDGES: [f64; 4] = [0.0, 2.5e-4, 5e-4, 9.9e-4];
/// A move shorter than this, m, is none.
const NO_MOVE: f64 = 1e-9;

/// What to do about side distance `want` that put the object past its face:
/// `at` is where it was at the same height.
fn side_advice(at: &Placement, want: f64) -> &'static str {
    let object = at.left_line[1].distance(at.right_line[0]);
    let face = at.from_left + object + at.from_right;
    if want + object / 2.0 < face / 2.0 {
        // Past a slanting side: its middle is over the hip.
        "give a larger distance"
    } else if want > 0.0 {
        "give a smaller distance"
    } else {
        "the face is too narrow for it at this height, put it lower or make it smaller"
    }
}

/// Moves object `it` so that it sits `from_eave` (along the slope) above
/// the lowest edge of its face and `from_left` or `from_right` from the
/// side, on the face it stands on now. A value left out keeps the
/// object's position along that direction: the distance from the eave, or
/// the place along the eave (on a hip or valley face, whose sides slant,
/// the side distances then change). It must stay on the same face
/// with its middle on it, or as far past it as a window's already lies, and
/// with each value given reached (to the millimetre: one put at the very edge of
/// a face lies a hair inside it, [`EDGE_NUDGES`]), else nothing changes and
/// an error says why. The object keeps its height above the roof (a dormer's eave
/// and a chimney's top follow the roof, [`follow_roof`]); a dormer takes
/// what lies on its own roof along ([`super::carry`]). Returns whether it
/// moved.
pub fn place(
    project: &mut Project,
    it: ItemRef,
    from_eave: Option<f64>,
    from_left: Option<f64>,
    from_right: Option<f64>,
) -> Result<bool, String> {
    place_and_carry(project, it, from_eave, from_left, from_right).map(|(moved, _)| moved)
}

/// [`place`], with the objects a dormer took along.
pub fn place_and_carry(
    project: &mut Project,
    it: ItemRef,
    from_eave: Option<f64>,
    from_left: Option<f64>,
    from_right: Option<f64>,
) -> Result<(bool, Vec<ItemRef>), String> {
    // Everything that needs no roof first (HUNT-2001).
    check_place(project, it, from_eave, from_left, from_right)?;
    let bare = bare_roof(project);
    let before = project.clone();
    let Some((now, k)) = locate(project, &bare, it) else {
        return Err("the object stands on no roof face, so it has no distances to set".into());
    };
    let face = &bare[now.part].faces[k];
    let (up, measured) = slope(face);
    let tan = exact_tan(face, measured);
    let along = Point2::new(up.y, -up.x);
    let cos = 1.0 / (1.0 + tan * tan).sqrt();
    // Up the slope first: on a hip face the width depends on the height.
    let dv = from_eave.map_or(0.0, |e| (e - now.from_eave) * cos);
    let mut moved = false;
    if dv.abs() > NO_MOVE {
        shift(project, &bare, it, Point2::new(up.x * dv, up.y * dv));
        moved = true;
    }
    // Every step must leave the object on the face it started on: past a
    // ridge, hip or pitch break the distances belong to another face, so the
    // field would show another number than the one typed, and a side step
    // measured there but applied along this face put objects off the roof
    // (review MATH-002). Then nothing changes and the call says why.
    let leave = |project: &mut Project, what: &str, advice: &str| {
        *project = before.clone();
        Err(format!(
            "the object would leave its roof face ({what}); {advice}"
        ))
    };
    // A window stands on the face of its foot, and its middle goes no farther
    // past that face than it lies.
    let past = |project: &Project| match it.kind {
        ItemKind::Window => middle_past(project, &bare, face, it.index).unwrap_or(0.0),
        _ => 0.0,
    };
    let most = past(&before) + 1e-6;
    let on_face = |project: &Project| -> Option<Placement> {
        locate(project, &bare, it)
            .and_then(|(p, k2)| (k2 == k && p.part == now.part).then_some(p))
            .filter(|_| past(project) <= most)
    };
    // What to say of a distance from the eave that takes it off its face; of a
    // window with the farthest one that does not.
    let eave_advice = || -> String {
        let to = from_eave.unwrap_or(0.0);
        let (ItemKind::Window, Some(w)) = (it.kind, before.windows.get(it.index)) else {
            return if to > 0.0 {
                "give a smaller distance".into()
            } else {
                "give a larger distance".into()
            };
        };
        let mut trial = before.clone();
        let named = nearest_that_fits(now.from_eave, to, |e| {
            let dv = (e - now.from_eave) * cos;
            trial.windows[it.index].x = w.x + up.x * dv;
            trial.windows[it.index].y = w.y + up.y * dv;
            on_face(&trial).is_some_and(|p| (p.from_eave - e).abs() <= 1e-3)
        });
        if to > now.from_eave {
            format!("give a smaller distance, at most {named:.3} m")
        } else {
            format!("give a larger distance, at least {named:.3} m")
        }
    };
    let mut side = "";
    if from_left.is_some() || from_right.is_some() {
        let Some(again) = on_face(project) else {
            return leave(project, "from the eave", &eave_advice());
        };
        // `inwards`: the way from the side it is measured from.
        let (du, want, inwards) = match (from_left, from_right) {
            (Some(l), _) => (l - again.from_left, l, 1.0),
            (_, Some(r)) => (again.from_right - r, r, -1.0),
            _ => (0.0, 0.0, 0.0),
        };
        side = side_advice(&again, want);
        // Where an earlier call for the same distance put it, it stays.
        let there = |nudge: f64| {
            (nudge == 0.0 || want + nudge < 1e-3) && (du + inwards * nudge).abs() <= NO_MOVE
        };
        if !EDGE_NUDGES.into_iter().any(there) {
            let from = project.clone();
            moved = true;
            // Beside a valley the window at the very edge may keep its face
            // and still be measured elsewhere (OBJ-05).
            let reached = |p: &Placement| {
                let got = if from_left.is_some() {
                    p.from_left
                } else {
                    p.from_right
                };
                (got - want).abs() <= 1e-3
            };
            let mut level_at = None;
            for nudge in EDGE_NUDGES {
                if nudge > 0.0 && want + nudge >= 1e-3 {
                    break;
                }
                let d = du + inwards * nudge;
                project.clone_from(&from);
                shift(project, &bare, it, Point2::new(along.x * d, along.y * d));
                // A window whose corner the neighbour holds is turned to its
                // slope: then a level step has changed its lowest point.
                let level = |p: &Placement| (p.from_eave - again.from_eave).abs() <= 1e-3;
                let Some(p) = on_face(project).filter(level) else {
                    continue;
                };
                if reached(&p) {
                    level_at = None;
                    break;
                }
                level_at.get_or_insert_with(|| project.clone());
            }
            // None reached it: what keeps the face says why.
            if let Some(p) = level_at {
                *project = p;
            }
        }
    }
    let Some(done) = on_face(project) else {
        return if from_left.is_some() || from_right.is_some() {
            leave(project, "from the side", side)
        } else {
            leave(project, "from the eave", &eave_advice())
        };
    };
    // Each value given is where the object now is (1 mm): a hip face, whose
    // width changes with the height, cannot reach every pair.
    let off = |want: Option<f64>, got: f64| want.is_some_and(|w| (w - got).abs() > 1e-3);
    if off(from_eave, done.from_eave)
        || off(from_left, done.from_left)
        || off(from_right, done.from_right)
    {
        return leave(
            project,
            "the distances do not fit on it",
            "give other distances",
        );
    }
    // A side step must keep the object inside both sides of the face.
    if (from_left.is_some() || from_right.is_some())
        && (done.from_left < -1e-3 || done.from_right < -1e-3)
    {
        return leave(project, "past the other side", side);
    }
    let mut carried = Vec::new();
    if it.kind == ItemKind::Dormer {
        carried = super::carry::carry(&before, project, &[(it.index, it.index)], &[]);
    }
    Ok((moved, carried))
}

/// Moves an object by `d` in plan without rounding (the distances are
/// exact), its heights following the roof.
fn shift(project: &mut Project, bare: &[RoofGeometry], it: ItemRef, d: Point2) {
    let mv = |p: &mut Point2| {
        p.x += d.x;
        p.y += d.y;
    };
    let mut from_to = None;
    match it.kind {
        ItemKind::Dormer => {
            if let Some(dm) = project.dormers.get_mut(it.index) {
                let a = dm.edges.first().map_or(dm.end, |e| e.start);
                let from = Point2::new((a.x + dm.end.x) / 2.0, (a.y + dm.end.y) / 2.0);
                dm.edges.iter_mut().for_each(|e| mv(&mut e.start));
                mv(&mut dm.end);
                if let Some(w) = dm.host_wall.as_mut() {
                    w.iter_mut().for_each(mv);
                }
                from_to = Some((from, Point2::new(from.x + d.x, from.y + d.y)));
            }
        }
        ItemKind::Chimney | ItemKind::RoofOpening => {
            let list = if it.kind == ItemKind::Chimney {
                &mut project.chimneys
            } else {
                &mut project.roof_openings
            };
            if let Some(c) = list.get_mut(it.index) {
                let n = c.corners.len().max(1) as f64;
                let from = Point2::new(
                    c.corners.iter().map(|p| p.x).sum::<f64>() / n,
                    c.corners.iter().map(|p| p.y).sum::<f64>() / n,
                );
                c.corners.iter_mut().for_each(mv);
                from_to = Some((from, Point2::new(from.x + d.x, from.y + d.y)));
            }
        }
        ItemKind::Window => {
            if let Some(w) = project.windows.get_mut(it.index) {
                w.x += d.x;
                w.y += d.y;
            }
        }
        ItemKind::ManualLine | ItemKind::ManualFace | ItemKind::Tower => {}
    }
    if let Some((from, to)) = from_to {
        follow_roof(project, &[(it, from, to)], |p| {
            super::probe::host_height_at(bare, p)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::examples;
    use crate::model::{Chimney, RoofWindow};

    /// Audit r22 MATH-2103: a 1 × 1 m chimney centred on the ridge of a
    /// gable roof 10 × 8 m with a 30° front and a 50° back (ridge at
    /// y = 8·tan 50° / (tan 30° + tan 50°) = 5.389) takes 0.5 / cos 30° +
    /// 0.5 / cos 50° = 1.355 m² off the roof, not 1 / cos of one face's
    /// pitch; the placement says so for the editor and MCP.
    #[test]
    fn a_chimney_on_a_ridge_of_two_pitches_deducts_from_both_faces() {
        let edge = |x: f64, y: f64, pitch: f64| {
            super::super::plain_edge(Point2::new(x, y), pitch, 3.0, 0.0)
        };
        let mut p = Project::new("Mixed");
        p.parts.push(crate::model::RoofPart::new(
            "House",
            vec![
                edge(0.0, 0.0, 30.0),
                edge(10.0, 0.0, 90.0),
                edge(10.0, 8.0, 50.0),
                edge(0.0, 8.0, 90.0),
            ],
        ));
        let ridge =
            8.0 * 50f64.to_radians().tan() / (30f64.to_radians().tan() + 50f64.to_radians().tan());
        let (lo, hi) = (ridge - 0.5, ridge + 0.5);
        p.chimneys.push(Chimney {
            corners: vec![
                Point2::new(4.5, lo),
                Point2::new(5.5, lo),
                Point2::new(5.5, hi),
                Point2::new(4.5, hi),
            ],
            height: 8.0,
        });
        let want = 0.5 / 30f64.to_radians().cos() + 0.5 / 50f64.to_radians().cos();
        let it = ItemRef {
            kind: ItemKind::Chimney,
            index: 0,
        };
        let got = placement(&p, it)
            .and_then(|pl| pl.deducted_area)
            .expect("a deduction");
        assert!((got - want).abs() < 2e-3, "{got} vs {want}");
        let all = placements(&p);
        let listed = all.chimneys[0].as_ref().and_then(|pl| pl.deducted_area);
        assert!(
            listed.is_some_and(|a| (a - want).abs() < 2e-3),
            "{listed:?}"
        );
        // Windows and dormers carry none.
        p.windows.push(RoofWindow {
            x: 2.0,
            y: 1.0,
            width: 0.78,
            height: 1.18,
        });
        let w = placement(
            &p,
            ItemRef {
                kind: ItemKind::Window,
                index: 0,
            },
        );
        assert!(w.is_some_and(|w| w.deducted_area.is_none()));
    }

    /// A gable roof 10 m along x, 8 m deep, gables at x = 0 and x = 10,
    /// eaves along y = 0 and y = 8 with `ov` overhang.
    fn gable(ov: f64, pitch: f64) -> Project {
        let mut p = examples::find("gable").unwrap().project();
        p.dormers.clear();
        p.chimneys.clear();
        p.windows.clear();
        p.roof_openings.clear();
        let pts = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)];
        let mut e = p.parts[0].edges[0].clone();
        e.breaks.clear();
        e.half_hip = None;
        p.parts[0].edges = pts
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| {
                let mut w = e.clone();
                w.start = Point2::new(x, y);
                w.overhang = ov;
                w.pitch_deg = if i % 2 == 1 { 90.0 } else { pitch };
                w
            })
            .collect();
        p
    }

    /// 0.01 mm.
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-5, "{a} vs {b}");
    }

    #[test]
    fn a_window_is_measured_from_the_eave_along_the_slope_and_from_the_verges() {
        // Closed form: the front face rises in +y from the eave at
        // y = -0.5; the verges stand 0.5 m out at x = -0.5 and 10.5.
        let mut p = gable(0.5, 40.0);
        p.windows.push(RoofWindow {
            x: 2.0,
            y: 1.5,
            width: 1.0,
            height: 1.4,
        });
        let it = ItemRef {
            kind: ItemKind::Window,
            index: 0,
        };
        let pl = placement(&p, it).unwrap();
        near(pl.pitch_deg, 40.0);
        near(pl.from_eave_plan, 2.0);
        near(pl.from_eave, 2.0 / 40f64.to_radians().cos());
        // Verge overhangs: DACAD gives a gable's verge the gable wall's
        // overhang (0.5 m here).
        near(pl.from_left, 2.5);
        near(pl.from_right, 10.5 - 3.0);
        // Moved to 1.2 m from the eave (along the slope) and 0.8 m from the
        // right verge.
        assert!(place(&mut p, it, Some(1.2), None, Some(0.8)).unwrap());
        let pl = placement(&p, it).unwrap();
        near(pl.from_eave, 1.2);
        near(pl.from_right, 0.8);
        near(p.windows[0].y, -0.5 + 1.2 * 40f64.to_radians().cos());
        near(p.windows[0].x, 10.5 - 0.8 - 1.0);
        // The same values again keep it where it is.
        let at = p.windows[0].clone();
        place(&mut p, it, Some(1.2), None, Some(0.8)).unwrap();
        near(p.windows[0].x, at.x);
        near(p.windows[0].y, at.y);
    }

    #[test]
    fn a_chimney_on_the_back_face_is_measured_on_that_face_and_keeps_its_height_above_it() {
        let mut p = gable(0.0, 45.0);
        // Back face: rises towards -y from the eave at y = 8.
        p.chimneys.push(Chimney {
            corners: vec![
                Point2::new(4.0, 6.0),
                Point2::new(4.6, 6.0),
                Point2::new(4.6, 6.6),
                Point2::new(4.0, 6.6),
            ],
            height: 9.0,
        });
        let it = ItemRef {
            kind: ItemKind::Chimney,
            index: 0,
        };
        let pl = placement(&p, it).unwrap();
        // Lowest point: y = 6.6, 1.4 m in plan from the eave at y = 8.
        near(pl.from_eave_plan, 1.4);
        near(pl.from_eave, 1.4 * 2f64.sqrt());
        // Looking up the back face, left is +x.
        near(pl.from_left, 10.0 - 4.6);
        near(pl.from_right, 4.0);
        assert!(
            place(
                &mut p,
                it,
                Some(1.4 * 2f64.sqrt() + 0.5 * 2f64.sqrt()),
                None,
                None
            )
            .unwrap()
        );
        // 0.5 m further up the slope in plan, 0.5 m higher on a 45° roof.
        near(p.chimneys[0].corners[0].y, 5.5);
        near(p.chimneys[0].height, 9.5);
    }

    #[test]
    fn a_hip_face_is_measured_to_the_hips_at_the_objects_height() {
        let mut p = examples::find("hip").unwrap().project();
        p.dormers.clear();
        p.chimneys.clear();
        p.windows.clear();
        p.roof_openings.clear();
        let bare = bare_roof(&p);
        // A window on the first wall's face, 1 m up from its eave in plan.
        let e = &p.parts[0].edges;
        let (a, b) = (e[0].start, e[1].start);
        let len = a.distance(b);
        let dir = Point2::new((b.x - a.x) / len, (b.y - a.y) / len);
        let inward = Point2::new(-dir.y, dir.x);
        let mid = Point2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        p.windows.push(RoofWindow {
            x: mid.x + inward.x * 1.0,
            y: mid.y + inward.y * 1.0,
            width: 1.0,
            height: 1.0,
        });
        let it = ItemRef {
            kind: ItemKind::Window,
            index: 0,
        };
        let pl = placement_in(&p, &bare, it).unwrap();
        // At its height the face is narrower than at the eave: the window
        // is closer to a hip than the plain distance along the eave.
        let ov = e[0].overhang;
        near(pl.from_eave_plan, 1.0 + ov);
        let pitch = e[0].pitch_deg.to_radians();
        let hip_pitch = e[1].pitch_deg.to_radians();
        // Each hip moves in by (rise / tan of the neighbouring pitch).
        let rise = (1.0 + ov) * pitch.tan();
        let half = len / 2.0 + e[1].overhang - rise / hip_pitch.tan();
        near(pl.from_left, half);
        near(pl.from_right, half - 1.0);
    }

    #[test]
    fn objects_off_the_roof_or_unknown_have_no_placement_and_are_refused() {
        let mut p = gable(0.5, 40.0);
        p.windows.push(RoofWindow {
            x: 30.0,
            y: 30.0,
            width: 1.0,
            height: 1.0,
        });
        let it = ItemRef {
            kind: ItemKind::Window,
            index: 0,
        };
        assert!(placement(&p, it).is_none());
        assert!(place(&mut p, it, Some(1.0), None, None).is_err());
        let gone = ItemRef {
            kind: ItemKind::Window,
            index: 7,
        };
        assert!(place(&mut p, gone, Some(1.0), None, None).is_err());
        p.windows[0].x = 2.0;
        p.windows[0].y = 2.0;
        let before = p.clone();
        for bad in [f64::NAN, f64::INFINITY, 1e9] {
            assert!(place(&mut p, it, Some(bad), None, None).is_err());
        }
        assert!(place(&mut p, it, None, Some(1.0), Some(1.0)).is_err());
        assert_eq!(p, before);
    }

    /// Audit 2026-11-24 HUNT-2001: a wrong kind or index, or a distance out
    /// of range, is refused before the roof is calculated: not one step of
    /// the work bound is used, so the answer comes at once even on a job
    /// too complex to calculate.
    #[test]
    fn an_object_that_does_not_exist_is_refused_before_the_roof_is_calculated() {
        let mut p = gable(0.5, 40.0);
        // A second building 20 m away: the join of two roofs counts work.
        let mut far = p.parts[0].clone();
        far.edges.iter_mut().for_each(|e| e.start.x += 20.0);
        p.parts.push(far);
        p.windows.push(RoofWindow {
            x: 2.0,
            y: 2.0,
            width: 1.0,
            height: 1.0,
        });
        let before = p.clone();
        let gone = |kind, index| ItemRef { kind, index };
        for it in [
            gone(ItemKind::Window, 1),
            gone(ItemKind::Dormer, 0),
            gone(ItemKind::Chimney, 3),
            gone(ItemKind::RoofOpening, 0),
            gone(ItemKind::ManualFace, 0),
            gone(ItemKind::ManualLine, 0),
        ] {
            let (r, used) = crate::work::bounded_by(1, || placement(&p, it));
            assert_eq!((r, used), (Ok(None), 0), "{it:?}");
            let (r, used) = crate::work::bounded_by(1, || place(&mut p, it, Some(1.0), None, None));
            assert!(r.unwrap().is_err(), "{it:?}");
            assert_eq!(used, 0, "{it:?}");
            assert!(check_item(&p, it).is_err());
        }
        let it = gone(ItemKind::Window, 0);
        for (e, l, r) in [
            (Some(f64::NAN), None, None),
            (Some(1e9), None, None),
            (None, Some(1.0), Some(1.0)),
        ] {
            let (res, used) = crate::work::bounded_by(1, || place(&mut p, it, e, l, r));
            assert!(res.unwrap().is_err());
            assert_eq!(used, 0);
        }
        assert_eq!(p, before);
        // The window that exists is measured (the roof is calculated).
        assert!(check_item(&p, it).is_ok());
        let (r, used) = crate::work::bounded_by(u64::MAX / 2, || placement(&p, it));
        assert!(r.unwrap().is_some());
        assert!(used > 0);
    }

    #[test]
    fn a_distance_past_the_ridge_or_the_verge_is_refused_and_changes_nothing() {
        // Gable 10 x 8 m, 0.5 m overhang, 40°: 5.874 m from eave to ridge,
        // the face 11 m wide (review MATH-002).
        let mut p = gable(0.5, 40.0);
        p.windows.push(RoofWindow {
            x: 2.0,
            y: 2.0,
            width: 1.0,
            height: 1.0,
        });
        let it = ItemRef {
            kind: ItemKind::Window,
            index: 0,
        };
        let before = p.clone();
        for (eave, left, right) in [
            (Some(5.5), None, None),      // over the ridge onto the back face
            (Some(150.0), None, None),    // cm typed for m
            (None, Some(-1.0), None),     // beyond the verge
            (None, Some(10.5), None),     // off the other verge
            (Some(5.5), Some(3.0), None), // the side step after leaving
            (None, None, Some(-0.2)),     // negative from the right
        ] {
            assert!(
                place(&mut p, it, eave, left, right).is_err(),
                "{eave:?} {left:?} {right:?}"
            );
            assert_eq!(p, before, "{eave:?} {left:?} {right:?}");
        }
        assert_eq!(place(&mut p, it, Some(2.0), None, Some(0.5)), Ok(true));
        let pl = placement(&p, it).unwrap();
        near(pl.from_eave, 2.0);
        near(pl.from_right, 0.5);
        near(pl.from_left, 9.5);
    }
}
