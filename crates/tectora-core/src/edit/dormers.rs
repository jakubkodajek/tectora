//! DACAD's dormer types (Gaubenarten) as parameter sets over the engine's
//! dormer: an open wall chain of a zero-length cheek, the front wall and a
//! second zero-length cheek, as DACAD stores it (cases C29-C31, C39, C76).

use std::f64::consts::{FRAC_PI_2, TAU};

use serde::{Deserialize, Serialize};

use super::round::{ArcInput, ArcMode, MAX_ROUND_SEGMENTS, arc_for};
use super::{plain_edge, round_to};
use crate::geom::Point2;
use crate::model::{Dormer, EdgeDef, HalfHip, RoofPart};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DormerKind {
    Gable,
    Pointed,
    Hip,
    HalfHip,
    Shed,
    Trapezoid,
    Round,
    /// Any other chain, kept as it is.
    General,
}

/// The kinds that can be placed.
pub const DORMER_KINDS: [DormerKind; 7] = [
    DormerKind::Gable,
    DormerKind::Pointed,
    DormerKind::Hip,
    DormerKind::HalfHip,
    DormerKind::Shed,
    DormerKind::Trapezoid,
    DormerKind::Round,
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DormerParams {
    pub kind: DormerKind,
    /// Left corner of the front, seen from outside.
    pub start: Point2,
    pub width: f64,
    /// Direction of the front wall, radians (the roof rises to its left).
    pub angle: f64,
    pub eave_height: f64,
    /// Pitch of the cheek planes (gable, hip, half-hip, trapezoid).
    pub pitch_deg: f64,
    /// Pitch of the front plane (hip, shed, trapezoid).
    pub front_pitch_deg: f64,
    /// Overhang of the front (DACAD's dialog: front overhang in the section).
    pub overhang: f64,
    /// Overhang of the cheeks (DACAD's dialog: side overhang in the front
    /// view, the dormer roof's width = width + 2 × side overhang).
    pub side_overhang: f64,
    /// Krüppelwalm: height above the eave and pitch of the clipped front.
    pub half_hip_height: f64,
    pub half_hip_pitch_deg: f64,
    /// Rundgaube: polygon segments per cheek; 0 = DACAD's count.
    pub segments: u32,
    /// Roof material of all the dormer's walls.
    pub material: u8,
}

/// The front pitch a shed or trapezoid dormer starts with where its roof can
/// carry it ([`default_front_pitch`]), degrees.
const USUAL_FRONT_PITCH: f64 = 15.0;

/// Whether a dormer of `kind` has a front pitch of its own.
pub fn has_front_pitch(kind: DormerKind) -> bool {
    matches!(kind, DormerKind::Shed | DormerKind::Trapezoid)
}

/// The values the editor fills in when a dormer is placed.
pub fn default_params(
    kind: DormerKind,
    start: Point2,
    angle: f64,
    eave_height: f64,
) -> DormerParams {
    DormerParams {
        kind,
        start,
        width: 2.0,
        angle,
        eave_height,
        pitch_deg: 45.0,
        front_pitch_deg: if has_front_pitch(kind) {
            USUAL_FRONT_PITCH
        } else {
            45.0
        },
        overhang: 0.0,
        side_overhang: 0.0,
        half_hip_height: 0.6,
        half_hip_pitch_deg: 60.0,
        segments: 0,
        material: crate::model::DEFAULT_MATERIAL,
    }
}

/// The section value a dormer placed without an eave height is solved
/// for, when its kind has one: a pointed dormer's eave lies on the roof
/// (DACAD: Spitzgaube; the editor's dormer dialog places it so). `None`:
/// the eave lies 1 m above the roof at the front.
pub fn default_target(kind: DormerKind) -> Option<SectionTarget> {
    match kind {
        DormerKind::Pointed => Some(SectionTarget::WallHeight(0.0)),
        _ => None,
    }
}

const GABLE_PITCH: f64 = 90.0;

pub fn build_dormer(p: &DormerParams) -> Dormer {
    let (sin, cos) = p.angle.sin_cos();
    let end = Point2::new(
        round_to(p.start.x + cos * p.width, 3),
        round_to(p.start.y + sin * p.width, 3),
    );
    let sloped = p.kind != DormerKind::Shed;
    let front_sloped = matches!(
        p.kind,
        DormerKind::Hip | DormerKind::Shed | DormerKind::Trapezoid
    );
    let base = |start: Point2, pitch: f64, overhang: f64| {
        let mut e = plain_edge(start, pitch, p.eave_height, overhang);
        e.material = p.material;
        e
    };
    // A Rundgaube is a gable dormer whose cheeks follow the Runddach arc
    // (DACAD.HLP); DACAD's default arc is assumed.
    let arc = (p.kind == DormerKind::Round)
        .then(|| {
            arc_for(&ArcInput {
                span: p.width,
                overhang: p.side_overhang,
                eave_height: p.eave_height,
                // A count above the cap (an older file, the editor before the
                // cap) keeps the dormer round with the most segments allowed,
                // instead of turning it into another kind (MATH-018).
                segments: p.segments.min(MAX_ROUND_SEGMENTS),
                mode: ArcMode::Default,
                value: 0.0,
            })
        })
        .flatten();
    let cheek = |dir: f64, start: Point2| {
        let pitch = match &arc {
            Some(a) => a.pitch_deg,
            None if sloped => p.pitch_deg,
            None => GABLE_PITCH,
        };
        let mut e = base(start, pitch, p.side_overhang);
        e.direction_rad = Some(dir.rem_euclid(TAU));
        if let Some(a) = &arc {
            e.breaks = a.breaks.clone();
        }
        e
    };
    let front_pitch = if !front_sloped {
        GABLE_PITCH
    } else if p.kind == DormerKind::Hip {
        p.pitch_deg
    } else {
        p.front_pitch_deg
    };
    let mut front = base(p.start, front_pitch, p.overhang);
    if p.kind == DormerKind::HalfHip {
        front.half_hip = Some(HalfHip {
            height: round_to(p.eave_height + p.half_hip_height, 3),
            pitch_deg: p.half_hip_pitch_deg,
        });
    }
    Dormer {
        edges: vec![
            cheek(p.angle - FRAC_PI_2, p.start),
            front,
            cheek(p.angle + FRAC_PI_2, end),
        ],
        end,
        host_wall: None,
    }
}

fn is_gable(e: &EdgeDef) -> bool {
    (e.pitch_deg - 90.0).abs() <= 0.001
}

/// Reads a dormer back as parameters; any other chain is `General`.
pub fn parse_dormer(d: &Dormer) -> DormerParams {
    let f = d.edges.get(1);
    let start = f.or(d.edges.first()).map_or(d.end, |e| e.start);
    let angle = (d.end.y - start.y).atan2(d.end.x - start.x);
    let mut p = DormerParams {
        width: start.distance(d.end),
        overhang: f.map_or(0.0, |f| f.overhang),
        side_overhang: d.edges.first().or(f).map_or(0.0, |e| e.overhang),
        material: f.map_or(crate::model::DEFAULT_MATERIAL, |f| f.material),
        ..default_params(
            DormerKind::General,
            start,
            angle,
            f.or(d.edges.first()).map_or(0.0, |e| e.eave_height),
        )
    };
    let [a, f, b] = d.edges.as_slice() else {
        return p;
    };
    if a.direction_rad.is_none() || b.direction_rad.is_none() || f.direction_rad.is_some() {
        return p;
    }
    let cheeks_gable = is_gable(a) && is_gable(b);
    let cheeks_sloped = !is_gable(a) && !is_gable(b) && (a.pitch_deg - b.pitch_deg).abs() < 1e-6;
    if cheeks_gable && !is_gable(f) {
        p.kind = DormerKind::Shed;
        p.front_pitch_deg = f.pitch_deg;
        return p;
    }
    if !cheeks_sloped {
        return p;
    }
    p.pitch_deg = a.pitch_deg;
    if is_gable(f) && !a.breaks.is_empty() {
        p.kind = DormerKind::Round;
        p.segments = a.breaks.len() as u32 + 1;
    } else if is_gable(f) {
        if let Some(h) = &f.half_hip {
            p.kind = DormerKind::HalfHip;
            p.half_hip_height = round_to(h.height - f.eave_height, 3);
            p.half_hip_pitch_deg = h.pitch_deg;
        } else {
            p.kind = DormerKind::Gable;
        }
    } else if (f.pitch_deg - a.pitch_deg).abs() < 1e-6 {
        p.kind = DormerKind::Hip;
    } else {
        p.kind = DormerKind::Trapezoid;
        p.front_pitch_deg = f.pitch_deg;
    }
    p
}

/// The direction a new dormer like `p` gets when none is given (`INP-007`), for
/// the editor and MCP alike: down the slope of the roof face under its start,
/// on `geos`, the roof of the buildings `parts` without dormers
/// ([`host_roof`]). Where the middle of the front then lies on another face
/// (its start stands by a hip or a valley), the direction of the first face that
/// suits the middle of its own front, else the one between them that suits best.
/// Where that middle lies on no face, past a verge or an eave, the front stays
/// straight and the dormer is judged so.
/// Along the nearest eave wall ([`nearest_wall_angle`]) on a level roof, and for
/// a start off the roof whatever lies under the front then. It is never turned to
/// bring the front onto the roof.
pub fn default_angle(
    (parts, geos): (&[RoofPart], &[crate::result::RoofGeometry]),
    p: &DormerParams,
) -> f64 {
    use crate::model::MAX_DORMER_TURN_DEG;
    let nearest = nearest_wall_angle(parts, p.start);
    if super::probe::host_plane_at(geos, p.start).is_none() {
        return nearest;
    }
    let with = |angle: f64| DormerParams { angle, ..p.clone() };
    // Of the dormer as it is stored, its corners rounded.
    let turn = |angle: f64| {
        let stored = parse_dormer(&build_dormer(&with(angle)));
        turn_in(geos, &stored).map(|(turn, _)| turn)
    };
    let straight = down_the_slope(parts, geos, p.start);
    if turn(straight.unwrap_or(nearest)).is_none() {
        return straight.unwrap_or(nearest);
    }
    let mut tried: Vec<f64> = Vec::new();
    for first in [straight, Some(nearest)] {
        let Some(first) = first else { continue };
        let middle = down_the_slope(parts, geos, front_middle(&with(first)));
        tried.extend([Some(first), middle].into_iter().flatten());
    }
    let suits = |a: &&f64| turn(**a).is_some_and(|t| t <= MAX_DORMER_TURN_DEG);
    if let Some(a) = tried.iter().find(suits) {
        return *a;
    }
    let first = tried.first().copied().unwrap_or(nearest);
    (0..72)
        .map(|k| first + f64::to_radians(5.0 * f64::from(k)))
        .filter_map(|a| Some((a, turn(a)?)))
        .filter(|(_, t)| *t <= MAX_DORMER_TURN_DEG)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(first, |(a, _)| a.sin().atan2(a.cos()))
}

/// The direction of a front that looks straight down the roof under `at`, the
/// wall's own where a wall of `parts` runs that way; `None` off the roof and
/// on a level one.
fn down_the_slope(
    parts: &[RoofPart],
    geos: &[crate::result::RoofGeometry],
    at: Point2,
) -> Option<f64> {
    let (_, g) = super::probe::host_plane_at(geos, at)?;
    if g[0].hypot(g[1]) <= LEVEL_TAN {
        return None;
    }
    let angle = (-g[0]).atan2(g[1]);
    let walls = parts.iter().flat_map(|part| {
        let es = &part.edges;
        (0..es.len()).map(|i| (es[i].start, es[(i + 1) % es.len()].start))
    });
    let along = walls
        .filter(|(a, b)| a.distance(*b) > 1e-6)
        .map(|(a, b)| (b.y - a.y).atan2(b.x - a.x))
        .find(|a| (a - angle).sin().abs() < 1e-3 && (a - angle).cos() > 0.0);
    Some(along.unwrap_or(angle))
}

/// The middle of the front of `p`.
fn front_middle(p: &DormerParams) -> Point2 {
    let (sin, cos) = p.angle.sin_cos();
    Point2::new(
        p.start.x + cos * p.width / 2.0,
        p.start.y + sin * p.width / 2.0,
    )
}

/// The host wall the dormer `now` has that an edit made of `was`: the record
/// `was` has, moved and turned as its front was, as `edit::transform` moves it
/// with the dormer. So a dormer put on another slope names the wall of that
/// slope where the roof is the same there, and none otherwise: it then stands
/// on the face under its front (`MODEL-020`).
pub fn host_wall_after(was: &Dormer, now: &Dormer) -> Option<[Point2; 2]> {
    let wall = was.host_wall?;
    let (a, b) = (parse_dormer(was), parse_dormer(now));
    if a.start == b.start && (a.angle - b.angle).abs() < 1e-9 {
        return Some(wall);
    }
    let (sin, cos) = (b.angle - a.angle).sin_cos();
    Some(wall.map(|p| {
        let (x, y) = (p.x - a.start.x, p.y - a.start.y);
        Point2::new(
            round_to(b.start.x + x * cos - y * sin, 3) + 0.0,
            round_to(b.start.y + x * sin + y * cos, 3) + 0.0,
        )
    }))
}

/// Direction of the outline wall nearest to `p`.
pub fn nearest_wall_angle(parts: &[RoofPart], p: Point2) -> f64 {
    let mut best = (f64::INFINITY, 0.0);
    for part in parts {
        let es = &part.edges;
        for (i, e) in es.iter().enumerate() {
            let b = es[(i + 1) % es.len()].start;
            let (dx, dy) = (b.x - e.start.x, b.y - e.start.y);
            let l2 = dx * dx + dy * dy;
            if l2 < 1e-12 || is_gable(e) {
                continue;
            }
            let t = (((p.x - e.start.x) * dx + (p.y - e.start.y) * dy) / l2).clamp(0.0, 1.0);
            let d = (e.start.x + t * dx - p.x).hypot(e.start.y + t * dy - p.y);
            if d < best.0 {
                best = (d, dy.atan2(dx));
            }
        }
    }
    best.1
}

/// The roof a dormer stands on, at the middle of its front: height and
/// rise per metre along the dormer's axis (into the roof, to the left of
/// the front), as DACAD's dormer dialog shows it (host pitch, e.g. 38°).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HostSlope {
    pub height: f64,
    pub tan: f64,
}

/// The side section of DACAD's dormer dialog (Gaubeneingabe): what follows
/// from the dormer's parameters and the roof under it. Lengths are measured
/// at the walls, without overhangs. `None` where the dormer does not meet
/// the roof behind it (its top is as steep as the roof or steeper).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DormerSection {
    pub host_pitch_deg: f64,
    /// Front wall height above the roof at the middle of the front.
    pub wall_height: f64,
    /// Ridge height above ground; `None` for a shed dormer.
    pub ridge_height: Option<f64>,
    /// Horizontal distance from the front to where the dormer's ridge (or
    /// shed roof) runs into the roof.
    pub depth: Option<f64>,
    /// Height of that point above the roof at the front.
    pub top_height: Option<f64>,
    /// Ridge length from its front end to the roof; `None` for a shed dormer.
    pub ridge_length: Option<f64>,
    /// Slope length of the dormer roof: a shed dormer's roof from the front
    /// to the roof, the other kinds' cheek from eave to ridge.
    pub roof_length: Option<f64>,
    /// Slope length of the roof from the front to the dormer's top.
    pub host_length: Option<f64>,
    /// Trapezoid dormer: width of its shed roof where it meets the roof
    /// (0 when the cheeks close in a ridge first).
    pub back_width: Option<f64>,
}

/// Which section value the eave height is solved for.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectionTarget {
    WallHeight(f64),
    Depth(f64),
    RidgeLength(f64),
}

/// Smallest difference of slopes for which a dormer's top still meets the
/// roof [no source: editor choice, ~0.06°].
const MIN_TAN: f64 = 1e-3;

fn tan_deg(d: f64) -> f64 {
    d.to_radians().tan()
}

/// Rise and slope length of a wall's profile (pitch, then its breaks) over
/// a horizontal run from the wall. As the roof has it, a break at the eave, or
/// stored up to `DRAWN_EPS` below it, gives its pitch from the eave up
/// (`MODEL-006`, `INP-002`).
fn profile(e: &EdgeDef, run: f64) -> (f64, f64) {
    let (mut z, mut x, mut len, mut pitch) = (e.eave_height, 0.0, 0.0, e.pitch_deg);
    let lowest = z - crate::own::DRAWN_EPS - crate::own::LEVEL_SLACK;
    let mut breaks: Vec<_> = e.breaks.iter().filter(|b| b.height >= lowest).collect();
    breaks.sort_by(|a, b| a.height.total_cmp(&b.height));
    for b in breaks {
        let t = tan_deg(pitch);
        if t <= 0.0 {
            break;
        }
        let height = b.height.max(z);
        let dx = (height - z) / t;
        if x + dx >= run {
            break;
        }
        len += dx / pitch.to_radians().cos();
        x += dx;
        z = height;
        pitch = b.pitch_deg;
    }
    let rest = run - x;
    (
        z + rest * tan_deg(pitch) - e.eave_height,
        len + rest / pitch.to_radians().cos(),
    )
}

/// The cheek wall a ridge dormer's profile starts from (its eave lies
/// `side_overhang` outside it, as on any wall).
fn cheek(p: &DormerParams) -> Option<EdgeDef> {
    if p.kind == DormerKind::Shed || p.kind == DormerKind::General {
        return None;
    }
    build_dormer(p).edges.into_iter().next()
}

/// Height of the dormer's wall top above its eave: the eave is at the
/// overhang's edge, the wall that overhang further in (DACAD eave height,
/// engine check `section_depth_matches_the_calculated_dormer`). A shed
/// dormer's front wall carries its roof; the other kinds' cheek walls do.
fn wall_rise(p: &DormerParams) -> f64 {
    match cheek(p) {
        Some(c) => profile(&c, p.side_overhang).0,
        None => p.overhang * tan_deg(p.front_pitch_deg),
    }
}

/// Ridge rise above the dormer eave and the cheek's slope length from the
/// wall to the ridge.
fn ridge_rise(p: &DormerParams) -> Option<(f64, f64)> {
    let c = cheek(p)?;
    let (rise, len) = profile(&c, p.width / 2.0 + p.side_overhang);
    Some((rise, len - profile(&c, p.side_overhang).1))
}

/// How far behind the front wall the ridge starts; a gable front's ridge
/// runs out over its verge overhang (negative).
fn ridge_start(p: &DormerParams, rise: f64) -> f64 {
    let ov = p.overhang;
    let start = match p.kind {
        DormerKind::Hip => rise / tan_deg(p.pitch_deg) - ov,
        DormerKind::Trapezoid => rise / tan_deg(p.front_pitch_deg) - ov,
        DormerKind::HalfHip => (rise - p.half_hip_height) / tan_deg(p.half_hip_pitch_deg) - ov,
        _ => -ov,
    };
    start.max(-ov)
}

/// Smallest slope difference between a shed dormer and its roof the depth
/// is taken from: below it 1 mm of eave moves the meeting line by more than
/// 10 cm [no source: editor choice, MATH-003].
const MIN_SHED_TAN: f64 = 1e-2;

/// Where a sloped front plane (shed, trapezoid) runs into the roof: the
/// depth behind the front wall and the plane's rise above the eave there.
/// `None` when the plane is as steep as the roof or the front wall's top
/// is under the roof.
fn front_plane_top(p: &DormerParams, host: HostSlope) -> Option<(f64, f64)> {
    let tf = tan_deg(p.front_pitch_deg);
    let wall = p.eave_height + p.overhang * tf - host.height;
    let k = host.tan - tf;
    let d = (k > MIN_SHED_TAN && wall >= -1e-6).then(|| wall.max(0.0) / k)?;
    Some((d, (d + p.overhang) * tf))
}

/// A trapezoid dormer whose shed roof runs into the roof before its cheeks
/// meet: (depth, rise of the shed roof's top above the eave). Otherwise
/// the cheeks close in a ridge and it is calculated like a hip dormer.
fn trapezoid_top(p: &DormerParams, host: HostSlope) -> Option<(f64, f64)> {
    if p.kind != DormerKind::Trapezoid {
        return None;
    }
    let (ridge, _) = ridge_rise(p)?;
    front_plane_top(p, host).filter(|&(_, rise)| rise < ridge)
}

/// Width of a trapezoid dormer's shed roof where it meets the roof, between
/// the lines along which the cheeks cut it: the eave width (width + 2 ×
/// side overhang) less the cheeks' run up to the shed roof's top.
fn back_width(p: &DormerParams, rise: f64) -> f64 {
    p.width + 2.0 * p.side_overhang - 2.0 * rise / tan_deg(p.pitch_deg)
}

/// DACAD's dormer dialog section for a dormer on `host` (closed form; the
/// shed case is checked against the dialog's own numbers in the tests).
pub fn section(p: &DormerParams, host: HostSlope) -> DormerSection {
    let wall = p.eave_height + wall_rise(p) - host.height;
    let host_cos = host.tan.atan().cos();
    let mut s = DormerSection {
        host_pitch_deg: host.tan.atan().to_degrees(),
        wall_height: wall,
        ridge_height: None,
        depth: None,
        top_height: None,
        ridge_length: None,
        roof_length: None,
        host_length: None,
        back_width: None,
    };
    let depth = if p.kind == DormerKind::Shed {
        let d = front_plane_top(p, host).map(|(d, _)| d);
        s.roof_length = d.map(|d| d / p.front_pitch_deg.to_radians().cos());
        d
    } else if let Some((d, rise)) = trapezoid_top(p, host) {
        s.roof_length = Some(d / p.front_pitch_deg.to_radians().cos());
        s.back_width = Some(back_width(p, rise));
        Some(d)
    } else if let Some((rise, cheek)) = ridge_rise(p) {
        let top = p.eave_height + rise - host.height;
        s.ridge_height = Some(p.eave_height + rise);
        s.roof_length = Some(cheek);
        let d = (host.tan > MIN_TAN && top >= 0.0).then(|| top / host.tan);
        s.ridge_length = d.map(|d| (d - ridge_start(p, rise)).max(0.0));
        if p.kind == DormerKind::Trapezoid && d.is_some() {
            s.back_width = Some(0.0);
        }
        d
    } else {
        None
    };
    let finite = |v: Option<f64>| v.filter(|v| v.is_finite());
    s.depth = finite(depth);
    s.ridge_length = finite(s.ridge_length);
    s.roof_length = finite(s.roof_length);
    s.back_width = finite(s.back_width);
    s.top_height = s.depth.map(|d| d * host.tan);
    s.host_length = s.depth.map(|d| d / host_cos);
    s
}

fn pitches_ok(p: &DormerParams) -> bool {
    let ok = |v: f64| v > 0.0 && v < 90.0;
    let pitches = match p.kind {
        DormerKind::Shed => ok(p.front_pitch_deg),
        DormerKind::Trapezoid => ok(p.pitch_deg) && ok(p.front_pitch_deg),
        DormerKind::HalfHip => ok(p.pitch_deg) && ok(p.half_hip_pitch_deg),
        _ => ok(p.pitch_deg) || p.kind == DormerKind::Round,
    };
    let len = |v: f64| v.is_finite() && v >= 0.0;
    pitches && p.width > 0.0 && p.width.is_finite() && len(p.overhang) && len(p.side_overhang)
}

/// Lowest front wall a dormer may have above the roof under its front,
/// m: a pointed dormer's eave (on the roof, rounded to mm) passes.
const WALL_HEIGHT_EPS: f64 = 1e-3;

/// How far the rounding of its corners to millimetres moves a dormer in
/// plan, m: on a steep roof that is as many times more in height.
pub(super) const PLAN_ROUNDING: f64 = 1e-3;

/// Slopes below this have no fall line a front could face [no source:
/// editor choice, ~0.06°].
const LEVEL_TAN: f64 = 1e-3;

/// One rule a dormer breaks: the refusal's code, by how much it is broken
/// (in the rule's own unit, to tell a worse state from a better one) and
/// the English reason.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fault {
    pub(crate) code: &'static str,
    pub(crate) by: f64,
    /// By how much more it may read once its object was moved: corners and
    /// heights are rounded to millimetres.
    pub(crate) give: f64,
    pub(crate) why: String,
}

/// Every rule dormer `p` breaks, the one a refusal names first (see
/// [`check_params`]). `host`: the roof under its front; `turn`: how far the
/// front is turned off its fall line and the direction that is not
/// ([`turn_in`]). Each is left out where it is not known.
pub(crate) fn faults(
    p: &DormerParams,
    host: Option<HostSlope>,
    turn: Option<(f64, f64)>,
) -> Vec<Fault> {
    use crate::model::{
        GABLE_PITCH_DEG, MAX_DORMER_OVERHANG, MAX_DORMER_TURN_DEG, MIN_DORMER_WIDTH, MIN_PITCH_DEG,
    };
    let mut out = Vec::new();
    let give = match host {
        Some(h) => FAULT_ROUNDING + PLAN_ROUNDING * h.tan.abs(),
        None => FAULT_ROUNDING,
    };
    // The ends of a front, each moved by the rounding, turn it by this.
    let turned = (2.0 * PLAN_ROUNDING / p.width.max(PLAN_ROUNDING)).to_degrees();
    let mut add = |code, by: f64, why| {
        let give = if code == "dormer_direction" {
            turned
        } else {
            give
        };
        out.push(Fault {
            code,
            by,
            give,
            why,
        });
    };
    // From `GABLE_PITCH_DEG` the plane is a gable, as for a wall
    // (`edit::check_eave_pitch`), and the calculation leaves the dormer out.
    let ok = |v: f64| (MIN_PITCH_DEG..GABLE_PITCH_DEG).contains(&v);
    let used: &[(&str, f64)] = match p.kind {
        DormerKind::Shed => &[("front_pitch_deg", p.front_pitch_deg)],
        DormerKind::Trapezoid => &[
            ("pitch_deg", p.pitch_deg),
            ("front_pitch_deg", p.front_pitch_deg),
        ],
        DormerKind::HalfHip => &[
            ("pitch_deg", p.pitch_deg),
            ("half_hip_pitch_deg", p.half_hip_pitch_deg),
        ],
        DormerKind::Round | DormerKind::General => &[],
        DormerKind::Gable | DormerKind::Pointed | DormerKind::Hip => &[("pitch_deg", p.pitch_deg)],
    };
    if let Some((name, v)) = used.iter().find(|(_, v)| !ok(*v)) {
        add(
            "dormer_pitch",
            (MIN_PITCH_DEG - v).max(v - GABLE_PITCH_DEG),
            format!(
                "{name} {v} must be at least {MIN_PITCH_DEG} and below {GABLE_PITCH_DEG} degrees: the calculation leaves out a dormer with a flatter or an upright plane"
            ),
        );
    }
    // A round dormer's cheeks get their pitches and breaks from its arc:
    // with many segments on a small width the flattest is under 2° or two
    // breaks fall on one height, and the calculation leaves the cheek out
    // (HUNT-103).
    if p.kind == DormerKind::Round
        && let Some((code, _)) = build_dormer(p)
            .edges
            .iter()
            .find_map(|e| e.problems().next())
    {
        add(
            "dormer_segments",
            f64::from(p.segments),
            format!(
                "segments {}: too many for a round dormer {} m wide, its cheeks would be left out ({code}); give fewer segments (0 takes the usual count)",
                p.segments, p.width
            ),
        );
    }
    // A front of the least width that was turned reads up to 1.42 mm less.
    if p.width < MIN_DORMER_WIDTH - 1.5 * PLAN_ROUNDING {
        add(
            "dormer_width",
            MIN_DORMER_WIDTH - p.width,
            format!(
                "width {} is no dormer: at least {MIN_DORMER_WIDTH} m; check m against cm or mm",
                round_to(p.width, 3)
            ),
        );
    }
    let overhang = p.overhang.max(p.side_overhang);
    if overhang > MAX_DORMER_OVERHANG {
        let name = if p.overhang >= p.side_overhang {
            "front_overhang"
        } else {
            "side_overhang"
        };
        add(
            "dormer_overhang",
            overhang - MAX_DORMER_OVERHANG,
            format!(
                "{name} {overhang} is more than {MAX_DORMER_OVERHANG} m; check the decimal point (0.5, not 50)"
            ),
        );
    }
    if p.kind == DormerKind::HalfHip
        && let Some((rise, _)) = ridge_rise(p)
        && rise.is_finite()
        && !(p.half_hip_height > 0.0 && p.half_hip_height < rise)
    {
        add(
            "dormer_half_hip",
            (p.half_hip_height - rise).max(-p.half_hip_height),
            format!(
                "half_hip_height {} must be more than 0 and less than the {rise:.3} m the dormer's ridge stands above its eave: a half-hip at or above the ridge changes nothing",
                p.half_hip_height
            ),
        );
    }
    if let Some(host) = host {
        let wall = section(p, host).wall_height;
        let rounded = WALL_HEIGHT_EPS + PLAN_ROUNDING * host.tan.abs();
        if wall.is_finite() && wall < -rounded {
            let lowest = round_to(p.eave_height - wall, 3);
            add(
                "dormer_below_roof",
                -wall,
                format!(
                    "the dormer's eave_height {} lies below the roof under its front (its front wall would be {:.3} m high; wall_height must be 0 or more): give eave_height {lowest} or more",
                    p.eave_height, wall
                ),
            );
        }
    }
    if let Some((turn, _)) = turn.filter(|t| t.0 > MAX_DORMER_TURN_DEG + turned) {
        let shown = past(turn, MAX_DORMER_TURN_DEG, 1);
        add(
            "dormer_direction",
            turn - MAX_DORMER_TURN_DEG,
            format!(
                "the dormer's front is turned {shown} degrees off the fall line of the roof under it (at most {MAX_DORMER_TURN_DEG}): it must look down the slope"
            ),
        );
    }
    out
}

/// Why a dormer cannot be saved as typed, for every place that sets one
/// (MCP `add_dormer` / `update_dormer`, the editor's dormer bar and
/// dialog):
/// - `dormer_pitch`: a pitch the dormer uses is below a wall's 2°
///   ([`crate::model::MIN_PITCH_DEG`]) or, from
///   [`crate::model::GABLE_PITCH_DEG`], a gable's; the calculation leaves such
///   a dormer out (MATH-003);
/// - `dormer_segments`: a round dormer's cheeks would be left out;
/// - `dormer_width`, `dormer_overhang`, `dormer_half_hip`: a front narrower
///   than 10 cm, an overhang over 3 m, a half-hip that is not below the
///   dormer's ridge (`INP-007`);
/// - `dormer_below_roof`: its eave lies below the roof under its front
///   (front wall height < 0 on `host`); the building's roof then fails
///   (MATH-001), the same rule as `wall_height` 0 or more. An edit judges the
///   two corners of the front too ([`faults_on`]).
///
/// `host` is the roof under the front ([`host_slope_in`]); without one only
/// the dormer's own values are checked. [`check_edit`] is the check of an
/// edit, which also judges where the front faces.
pub fn check_params(
    p: &DormerParams,
    host: Option<HostSlope>,
) -> Result<(), (&'static str, String)> {
    match faults(p, host, None).into_iter().next() {
        Some(f) => Err((f.code, f.why)),
        None => Ok(()),
    }
}

/// The faults of `p` on the calculated roof `geos` of `parts` without dormers, with
/// `dormer_direction`; how high it stands is asked of the calculation
/// ([`too_high`]). Where a dormer of no standard kind faces is not judged: its
/// front has several walls.
pub(crate) fn faults_on(
    (parts, geos): (&[RoofPart], &[crate::result::RoofGeometry]),
    p: &DormerParams,
) -> Vec<Fault> {
    let mut out = faults(p, host_slope_in(geos, p), turn_in(geos, p));
    if let Some(corner) = corner_below_roof((parts, geos), p) {
        match out.iter_mut().find(|f| f.code == corner.code) {
            Some(middle) if middle.by >= corner.by => {}
            Some(middle) => *middle = corner,
            // After the direction: a front turned too far is told that.
            None => out.push(corner),
        }
    }
    out
}

/// How far inside a front its corner is asked again, along it and behind it, m:
/// more than the rounding of the corner to millimetres.
const CORNER_HAIR: f64 = 1.5 * PLAN_ROUNDING;

/// How far behind the middle of its front the roof a dormer stands on is read, m,
/// as in [`host_slope_in`].
const INSIDE: f64 = 0.01;

/// The fault `dormer_below_roof` of the front corner of `p` that lies deepest
/// under the roof `geos`, by the same tolerance as the middle of the front
/// ([`faults`], `INP-007`). Every roof over the corner counts, of any wall of any
/// building, where it is higher than the plane the middle stands on, but
/// - the dormer's own wall's, another stretch of its profile too: the uphill
///   corner of a front turned there is none under another roof;
/// - an overhang that stays above the dormer and the roof it stands on
///   ([`FrontRoofs::hangs`]), as that of a taller house beside it;
/// - one at most [`MAX_UNDER_FACET`] over it, of another facet of the same curved
///   wall.
///
/// Not of a dormer of no standard kind, whose front has several walls.
fn corner_below_roof(
    (parts, geos): (&[RoofPart], &[crate::result::RoofGeometry]),
    p: &DormerParams,
) -> Option<Fault> {
    if p.kind == DormerKind::General {
        return None;
    }
    let (sin, cos) = p.angle.sin_cos();
    let top = p.eave_height + wall_rise(p);
    let mid = front_middle(p);
    let behind = Point2::new(mid.x - sin * INSIDE, mid.y + cos * INSIDE);
    // Its plane and its wall of one face, where two meet under the middle.
    let host = roof_at(geos, behind)?;
    let own_wall = host.wall;
    let [a, b] = host.slope;
    let own = [a, b, host.z - a * behind.x - b * behind.y];
    let depth = |along: f64, inwards: f64| {
        let corner = Point2::new(p.start.x + cos * along, p.start.y + sin * along);
        let beside = Point2::new(
            corner.x + (cos * inwards - sin) * CORNER_HAIR,
            corner.y + (sin * inwards + cos) * CORNER_HAIR,
        );
        let roofs = FrontRoofs::of(geos, (corner, mid), (own_wall, own), top);
        let judged = |at: Point2| {
            let over = roofs.at(at);
            let hidden = (over.iter().map(|&k| &roofs.faces[k]))
                .filter(|f| f.wall == own_wall)
                .map(|f| f.z(at))
                .fold(f64::NEG_INFINITY, f64::max);
            let outside = |part: usize| {
                let b = parts.get(part).map(RoofPart::outline);
                b.is_none_or(|b| !super::position::inside(&b, beside))
            };
            (over.iter())
                .map(|&k| (k, &roofs.faces[k]))
                .filter(|(_, f)| f.wall != own_wall && f.z(at) > hidden)
                .filter(|(k, f)| !roofs.hangs(*k, &over, at, outside(f.wall.0)))
                .map(|(_, f)| (f.z(at), f.steep(), f.wall))
                .max_by(|a, b| a.0.total_cmp(&b.0))
        };
        // Rounded to millimetres, the corner may lie on the wall of a higher
        // building the front ends at or a hair past it: then the roof on the
        // front's side counts.
        let (at, (z, steep, wall)) = [corner, beside]
            .into_iter()
            .find_map(|at| Some((at, judged(at)?)))?;
        let rounded = WALL_HEIGHT_EPS + PLAN_ROUNDING * steep;
        let below = z - top;
        if below <= MAX_UNDER_FACET && same_arc(parts, own_wall, wall) {
            return None;
        }
        (below.is_finite() && below > rounded && z - roofs.own_z(at) > rounded)
            .then_some((below, steep))
    };
    let (below, steep) = [depth(0.0, 1.0), depth(p.width, -1.0)]
        .into_iter()
        .flatten()
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(Fault {
        code: "dormer_below_roof",
        by: below,
        give: FAULT_ROUNDING + PLAN_ROUNDING * steep,
        why: format!(
            "the dormer's eave_height {} is too low at a corner of its front: the front corner lies under another roof (its front wall would be {:.3} m high there): move the dormer away from that roof; there it needs an eave_height of {} or more",
            p.eave_height,
            -below,
            round_to(p.eave_height + below, 3)
        ),
    })
}

/// How deep a front corner may lie under another facet of the curved wall the
/// dormer stands on, m: the curve is drawn in straight pieces, and a front across
/// their seams crosses no valley anyone sees (`INP-007`, R2A-06, L-2).
const MAX_UNDER_FACET: f64 = 0.05;

/// Whether the walls `a` and `b` (building and number) are of one arc of a
/// building ([`super::arcs::arc_run`]).
fn same_arc(parts: &[RoofPart], a: (usize, usize), b: (usize, usize)) -> bool {
    let Some(part) = parts.get(a.0).filter(|_| a.0 == b.0) else {
        return false;
    };
    let n = part.edges.len();
    if a.1 >= n || b.1 >= n {
        return false;
    }
    let run = |wall: usize| {
        crate::work::tick(n);
        super::arcs::arc_run(part, wall)
    };
    let holds = |r: &super::arcs::ArcRun, wall: usize| (wall + n - r.start) % n < r.walls;
    // Corners stored to millimetres can end the run of a wall in the middle of
    // its arc, where that of another one goes through: any run with both will do.
    [a.1, b.1].into_iter().filter_map(run).any(|found| {
        (0..found.walls)
            .filter_map(|k| run((found.start + k) % n))
            .any(|r| holds(&r, a.1) && holds(&r, b.1))
    })
}

/// The calculated roof at a plan point: its height and slope there, and the
/// building and wall its face belongs to.
struct RoofAt {
    z: f64,
    /// Its gradient (dz/dx, dz/dy).
    slope: [f64; 2],
    wall: (usize, usize),
}

/// The highest roof of `geos` at `at`, `None` off the roof.
fn roof_at(geos: &[crate::result::RoofGeometry], at: Point2) -> Option<RoofAt> {
    (geos.iter().enumerate())
        .filter_map(|(part, g)| {
            let face = super::probe::top_face_at(std::slice::from_ref(g), at)?;
            let [a, b, c] = crate::check::plane_of(&face.polygon)?;
            Some(RoofAt {
                z: a * at.x + b * at.y + c,
                slope: [a, b],
                wall: (part, face.edge),
            })
        })
        .max_by(|a, b| a.z.total_cmp(&b.z))
}

/// A calculated face near the front of a dormer: its building and wall, its plane
/// `z = a x + b y + c` and its plan.
struct FrontFace {
    wall: (usize, usize),
    plane: [f64; 3],
    plan: Vec<Point2>,
}

impl FrontFace {
    fn z(&self, q: Point2) -> f64 {
        self.plane[0] * q.x + self.plane[1] * q.y + self.plane[2]
    }

    fn steep(&self) -> f64 {
        self.plane[0].hypot(self.plane[1])
    }

    fn holds(&self, q: Point2) -> bool {
        super::position::inside(&self.plan, q)
    }
}

/// The roofs over one half of a front, from its corner to its middle.
struct FrontRoofs {
    faces: Vec<FrontFace>,
    corner: Point2,
    mid: Point2,
    /// The wall whose roof the dormer stands on, and that roof's plane.
    own_wall: (usize, usize),
    own: [f64; 3],
    /// The height of its front wall's top, along the whole front.
    top: f64,
}

impl FrontRoofs {
    fn of(
        geos: &[crate::result::RoofGeometry],
        (corner, mid): (Point2, Point2),
        (own_wall, own): ((usize, usize), [f64; 3]),
        top: f64,
    ) -> Self {
        let reach = |q: f64, a: f64, b: f64| {
            (a.min(b) - 2.0 * CORNER_HAIR..=a.max(b) + 2.0 * CORNER_HAIR).contains(&q)
        };
        // Its box meets that of the front.
        let near = |plan: &[Point2]| {
            let spans = |of: fn(&Point2) -> f64| {
                let (lo, hi) = plan
                    .iter()
                    .map(of)
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
                        (lo.min(v), hi.max(v))
                    });
                let (a, b) = (of(&corner), of(&mid));
                reach(lo, a, b) || reach(hi, a, b) || lo < a && a < hi
            };
            spans(|q| q.x) && spans(|q| q.y)
        };
        let mut faces = Vec::new();
        for (part, g) in geos.iter().enumerate() {
            crate::work::tick(g.faces.len());
            for f in g.faces.iter().filter(|f| f.edge != usize::MAX) {
                let plan = crate::planar::plan(f);
                let Some(plane) = near(&plan)
                    .then(|| crate::check::plane_of(&f.polygon))
                    .flatten()
                else {
                    continue;
                };
                let wall = (part, f.edge);
                faces.push(FrontFace { wall, plane, plan });
            }
        }
        FrontRoofs {
            faces,
            corner,
            mid,
            own_wall,
            own,
            top,
        }
    }

    /// The height of the dormer's own plane, drawn on to a plan point.
    fn own_z(&self, q: Point2) -> f64 {
        self.own[0] * q.x + self.own[1] * q.y + self.own[2]
    }

    /// What may lie between a roof `steep` that ends at `q` and the dormer's own
    /// plane where the two meet: a hair where that has its roof there. Where it has
    /// none, past its eave by the inner corner of two, the front may pass as far
    /// beside the roof as it may stand ([`super::onroof::MIN_WIDTH`]).
    fn meets_within(&self, q: Point2, steep: f64) -> f64 {
        let on_own = (self.faces.iter()).any(|f| f.wall == self.own_wall && f.holds(q));
        let by = if on_own {
            2.0 * CORNER_HAIR * steep
        } else {
            super::onroof::MIN_WIDTH * (steep + self.own[0].hypot(self.own[1]))
        };
        WALL_HEIGHT_EPS + by
    }

    /// The faces over a plan point.
    fn at(&self, q: Point2) -> Vec<usize> {
        (0..self.faces.len())
            .filter(|&k| self.faces[k].holds(q))
            .collect()
    }

    /// Whether the face `k`, one of `over` at `at` by the corner, is an overhang
    /// that hangs in the air there: followed along the front to its middle it
    /// stays above the dormer's front wall and the roof the dormer stands on. An
    /// overhang is what has another roof under it or lies `outside` the walls of
    /// its building; a front that runs into a taller building lies under no such.
    fn hangs(&self, k: usize, over: &[usize], at: Point2, outside: bool) -> bool {
        let z = self.faces[k].z(at);
        let lower = |j: &usize| z - self.faces[*j].z(at) > self.step(k, *j);
        (outside || over.iter().any(lower)) && !self.comes_down(k)
    }

    /// More than two faces that meet differ within a hair of their common line, m.
    fn step(&self, a: usize, b: usize) -> f64 {
        WALL_HEIGHT_EPS + 2.0 * CORNER_HAIR * (self.faces[a].steep() + self.faces[b].steep())
    }

    /// Whether the roof over the corner, from the face `k` on, comes down to the top
    /// of the dormer's front wall or onto the dormer's own plane on the way to the
    /// middle: over other faces it meets without a step too.
    fn comes_down(&self, k: usize) -> bool {
        let half = self.corner.distance(self.mid).max(CORNER_HAIR);
        let hair = CORNER_HAIR / half;
        let along = |t: f64| {
            let (dx, dy) = (self.mid.x - self.corner.x, self.mid.y - self.corner.y);
            Point2::new(self.corner.x + dx * t, self.corner.y + dy * t)
        };
        let (mut k, mut t) = (k, 0.0);
        let mut passed = vec![false; self.faces.len()];
        loop {
            passed[k] = true;
            t = self.end_of(k, t, hair, along);
            let (face, q) = (&self.faces[k], along((t + hair).min(1.0)));
            // A plane is lowest at one end of its way, and where it starts it is over
            // the front wall or no corner lies under it.
            let on_wall = WALL_HEIGHT_EPS + 2.0 * CORNER_HAIR * face.steep();
            if face.z(q) - self.top <= on_wall
                || face.z(q) - self.own_z(q) <= self.meets_within(q, face.steep())
            {
                return true;
            }
            if t >= 1.0 {
                // The own plane is that of a point a little behind the middle.
                let own_steep = self.own[0].hypot(self.own[1]);
                let behind = WALL_HEIGHT_EPS + INSIDE * (face.steep() + own_steep);
                return face.z(q) - self.own_z(q) <= behind;
            }
            crate::work::tick(self.faces.len());
            let meets = |j: &usize| {
                let f = &self.faces[*j];
                !passed[*j] && f.holds(q) && (f.z(q) - face.z(q)).abs() <= self.step(k, *j)
            };
            let next: Vec<usize> = (0..self.faces.len()).filter(meets).collect();
            if next.iter().any(|&j| self.faces[j].wall == self.own_wall) {
                return true;
            }
            match next.first() {
                Some(&j) => k = j,
                None => return false,
            }
        }
    }

    /// Where on the front, as a share of the way `along` it, the face `k` ends
    /// after `from`.
    fn end_of(&self, k: usize, from: f64, hair: f64, along: impl Fn(f64) -> Point2) -> f64 {
        // The corner may stand on its very edge.
        if !self.faces[k].holds(along((from + hair).min(1.0))) {
            return from;
        }
        let plan = &self.faces[k].plan;
        let (a, b) = (self.corner, self.mid);
        let side = |q: Point2| (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x);
        let share = |q: Point2| {
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            ((q.x - a.x) * dx + (q.y - a.y) * dy) / (dx * dx + dy * dy)
        };
        let mut cuts: Vec<f64> = (0..plan.len())
            .filter_map(|i| {
                let (p, q) = (plan[i], plan[(i + 1) % plan.len()]);
                let (u, v) = (side(p), side(q));
                ((u > 0.0) != (v > 0.0)).then(|| {
                    let w = u / (u - v);
                    share(Point2::new(p.x + w * (q.x - p.x), p.y + w * (q.y - p.y)))
                })
            })
            .filter(|t| *t > from && *t < 1.0)
            .collect();
        cuts.sort_by(f64::total_cmp);
        (cuts.into_iter())
            .find(|t| !self.faces[k].holds(along((t + hair).min(1.0))))
            .unwrap_or(1.0)
    }
}

/// The fault `dormer_too_high` of a dormer that stands `above` its building's
/// roof ([`judged_above`]).
pub(crate) fn too_high(above: Option<f64>) -> Option<Fault> {
    use crate::model::MAX_DORMER_ABOVE_ROOF;
    let above = above.filter(|a| *a > MAX_DORMER_ABOVE_ROOF + WALL_HEIGHT_EPS)?;
    let shown = past(above, MAX_DORMER_ABOVE_ROOF, 2);
    Some(Fault {
        code: "dormer_too_high",
        by: above - MAX_DORMER_ABOVE_ROOF,
        give: FAULT_ROUNDING,
        why: format!(
            "the dormer's top stands {shown} m above the highest point of its building's roof (at most {MAX_DORMER_ABOVE_ROOF} m): lower eave_height or its pitch"
        ),
    })
}

/// How far the top of each dormer of `project` stands above the highest point
/// of its building's roof, m: the height the calculation builds it to and
/// warns of (`dormer_above_roof`, `MODEL-020`), each taken alone. `None` for
/// one at most 5 cm above it and for one the calculation leaves out. It
/// calculates the roof with the dormers.
pub fn above_building(project: &crate::Project) -> Vec<Option<f64>> {
    above_on(project, &project.dormers)
}

/// [`above_building`] of `dormers` on the buildings of `walls`.
fn above_on(walls: &crate::Project, dormers: &[Dormer]) -> Vec<Option<f64>> {
    if dormers.is_empty() || walls.flat_roof {
        return vec![None; dormers.len()];
    }
    above_in(&with_dormers(walls, dormers), dormers.len())
}

/// The calculated roof of the buildings of `walls` with `dormers` and nothing
/// else on it.
fn with_dormers(walls: &crate::Project, dormers: &[Dormer]) -> Vec<crate::result::RoofGeometry> {
    let mut p = crate::calc::without_objects(walls);
    p.towers.clear();
    p.dormers = dormers.to_vec();
    super::judging::roof_or_none(&p)
}

/// The height [`too_high`] judges each of `dormers` on the buildings of
/// `walls` by: [`above_building`], and for one the calculation leaves out where
/// its building lies the height it is calculated with near the origin, or by
/// its own values ([`top_above`]): how high a dormer stands is no matter of
/// where the building was drawn. `None` as in [`above_building`], and for one
/// of no standard kind the calculation leaves out there too.
pub(crate) fn judged_above(walls: &crate::Project, dormers: &[Dormer]) -> Vec<Option<f64>> {
    built_and_judged(walls, dormers).1
}

/// [`above_on`] and [`judged_above`] of the one dormer `d`.
fn heights_of(walls: &crate::Project, d: &Dormer) -> (Option<f64>, Option<f64>) {
    let (built, judged) = built_and_judged(walls, std::slice::from_ref(d));
    let one = |v: Vec<Option<f64>>| v.first().copied().flatten();
    (one(built), one(judged))
}

/// [`above_on`] and [`judged_above`].
fn built_and_judged(
    walls: &crate::Project,
    dormers: &[Dormer],
) -> (Vec<Option<f64>>, Vec<Option<f64>>) {
    let n = dormers.len();
    if n == 0 || walls.flat_roof {
        return (vec![None; n], vec![None; n]);
    }
    let geos = with_dormers(walls, dormers);
    let built = above_in(&geos, n);
    let mut judged = built.clone();
    let left = left_out(&geos, n);
    let Some(first) = left.first().and_then(|&k| dormers[k].edges.first()) else {
        return (built, judged);
    };
    // Whole metres, so that the corners keep their digits.
    let by = Point2::new(-first.start.x.round(), -first.start.y.round());
    let mut near = crate::calc::without_objects(walls);
    for e in near.parts.iter_mut().flat_map(|p| &mut p.edges) {
        shift(&mut e.start, by);
    }
    let mut moved: Vec<Dormer> = left.iter().map(|&k| dormers[k].clone()).collect();
    for d in &mut moved {
        (d.edges.iter_mut().map(|e| &mut e.start))
            .chain([&mut d.end])
            .chain(d.host_wall.iter_mut().flatten())
            .for_each(|p| shift(p, by));
    }
    let geos = with_dormers(&near, &moved);
    let again = above_in(&geos, moved.len());
    let still = left_out(&geos, moved.len());
    let bare = if still.is_empty() {
        Vec::new()
    } else {
        host_roof(&near)
    };
    for (i, &k) in left.iter().enumerate() {
        judged[k] = if still.contains(&i) {
            top_above(&bare, &parse_dormer(&moved[i]))
        } else {
            again[i]
        };
    }
    (built, judged)
}

fn shift(p: &mut Point2, by: Point2) {
    p.x += by.x;
    p.y += by.y;
}

/// Those of the `count` dormers the calculated roof `geos` was made without
/// though they stand on a building: named by it, or all where a building has
/// no roof.
fn left_out(geos: &[crate::result::RoofGeometry], count: usize) -> Vec<usize> {
    if geos.is_empty() || geos.iter().any(|g| g.error.is_some()) {
        return (0..count).collect();
    }
    let mut out: Vec<usize> = (geos.iter().flat_map(|g| &g.warnings))
        .filter(|w| w.kind == crate::check::WarningKind::DormerNotCalculated)
        .filter_map(|w| w.dormer.filter(|d| *d < count))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// How far the top of the dormer `p` stands above the highest point of the
/// building under its front on the roof `bare` without dormers, m, from its own
/// values: its ridge, or its front plane where that meets the roof's plane
/// (`MODEL-020`), at the latest over the far edge of the roof. `None` off the
/// roof and for a dormer of no standard kind.
fn top_above(bare: &[crate::result::RoofGeometry], p: &DormerParams) -> Option<f64> {
    if p.kind == DormerKind::General {
        return None;
    }
    let (g, host) = (bare.iter())
        .filter_map(|g| Some((g, host_slope_in(std::slice::from_ref(g), p)?)))
        .max_by(|a, b| a.1.height.total_cmp(&b.1.height))?;
    let ridge = ridge_rise(p).map(|(rise, _)| rise);
    let front = || {
        let tf = tan_deg(p.front_pitch_deg);
        let wall = (p.eave_height + p.overhang * tf - host.height).max(0.0);
        let meets = Some(host.tan - tf).filter(|k| *k > 0.0).map(|k| wall / k);
        let run = meets.unwrap_or(f64::INFINITY).min(far_edge(g, p)?);
        Some((run + p.overhang) * tf)
    };
    let rise = match p.kind {
        DormerKind::Shed => front()?,
        DormerKind::Trapezoid => ridge?.min(front()?),
        _ => ridge?,
    };
    let top = (g.faces.iter().flat_map(|f| &f.polygon))
        .map(|q| q[2])
        .reduce(f64::max)?;
    Some(p.eave_height + rise - top).filter(|v| v.is_finite())
}

/// How far behind the front of `p`, over its width, the roof `g` ends, m.
fn far_edge(g: &crate::result::RoofGeometry, p: &DormerParams) -> Option<f64> {
    let (sin, cos) = p.angle.sin_cos();
    // Along the front and behind it, from its start.
    let at = |q: &[f64; 3]| {
        let (x, y) = (q[0] - p.start.x, q[1] - p.start.y);
        (x * cos + y * sin, y * cos - x * sin)
    };
    let (lo, hi) = (-p.side_overhang, p.width + p.side_overhang);
    let mut far: Option<f64> = None;
    for f in &g.faces {
        let n = f.polygon.len();
        crate::work::tick(n);
        for i in 0..n {
            let ((u0, v0), (u1, v1)) = (at(&f.polygon[i]), at(&f.polygon[(i + 1) % n]));
            let on = |u: f64| {
                let t = (u - u0) / (u1 - u0);
                (0.0..=1.0).contains(&t).then_some(v0 + t * (v1 - v0))
            };
            let corner = (lo..=hi).contains(&u0).then_some(v0);
            for v in [corner, on(lo), on(hi)].into_iter().flatten() {
                far = Some(far.map_or(v, |w| w.max(v)));
            }
        }
    }
    far.filter(|v| *v > 0.0)
}

/// [`above_building`] read from the calculated roof `geos` of a job with
/// `count` dormers.
pub fn above_in(geos: &[crate::result::RoofGeometry], count: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; count];
    for w in geos.iter().flat_map(|g| &g.warnings) {
        if w.kind == crate::check::WarningKind::DormerAboveRoof
            && let Some(at) = w.dormer.and_then(|d| out.get_mut(d))
        {
            *at = Some(w.value);
        }
    }
    out
}

/// [`check_params`] of an edit that made dormer `was` (`None`: a new one)
/// into `d`, of the parameters `p`, on the buildings of `walls`, whose roof
/// without dormers is `geos` ([`host_roof`]); with the direction of its front
/// (`dormer_direction`) and its height (`dormer_too_high`). A rule the dormer
/// broke already refuses only an edit that breaks it further, so one a wall
/// edit left under the roof keeps its material, its kind and its width
/// editable (`INP-007`). It calculates the roof with the dormer and gives how
/// far its top stands above the building ([`above_building`]).
pub fn check_edit(
    (walls, geos): (&crate::Project, &[crate::result::RoofGeometry]),
    was: Option<&Dormer>,
    (d, p): (&Dormer, &DormerParams),
) -> Result<Option<f64>, (&'static str, String)> {
    let mut found = faults_on((&walls.parts, geos), p);
    let (above, judged) = heights_of(walls, d);
    found.extend(too_high(judged));
    if found.is_empty() {
        return Ok(above);
    }
    let mut had = Vec::new();
    if let Some(w) = was {
        had = faults_on((&walls.parts, geos), &parse_dormer(w));
        if found.iter().any(|f| f.code == "dormer_too_high") {
            had.extend(too_high(heights_of(walls, w).1));
        }
    }
    match found.into_iter().find(|f| !excused(f, &had)) {
        // The direction to give, of the tools that take one.
        Some(f) if f.code == "dormer_direction" => {
            let down = turn_in(geos, p).map_or(p.angle, |(_, down)| down);
            let down = round_to(down.to_degrees().rem_euclid(360.0), 1) % 360.0 + 0.0;
            Err((
                f.code,
                format!("{}, straight down it with angle_deg {down}", f.why),
            ))
        }
        Some(f) => Err((f.code, f.why)),
        None => Ok(above),
    }
}

/// `value` as a refusal shows it, with `digits` decimals and as many more as it
/// takes to read past its bound `most`: never "2.00 m (at most 2 m)".
pub(crate) fn past(value: f64, most: f64, digits: usize) -> String {
    (digits..9)
        .map(|n| format!("{value:.n$}"))
        .find(|s| s.parse().is_ok_and(|v: f64| v > most))
        .unwrap_or_else(|| value.to_string())
}

/// By how much more a fault may read after its dormer or chimney was moved: a
/// height rounded to millimetres before and after, m ([`Fault::give`]).
pub(super) const FAULT_ROUNDING: f64 = 2e-3;

/// Whether one of `had` is the fault `f` and no better.
pub(crate) fn excused(f: &Fault, had: &[Fault]) -> bool {
    had.iter()
        .any(|h| h.code == f.code && f.by <= h.by + f.give)
}

/// How far the front of `p` is turned off the fall line of the roof under
/// it, degrees: 0 looks straight down the slope, 180 up it; and the direction
/// that looks straight down, radians. The roof is read
/// at the middle of the front and 1 cm before and behind it, and the front
/// has to suit one of the faces there: one that stands on a ridge or a
/// valley belongs to the face it looks down. `None` off the roof, 0 on a
/// level one.
pub(crate) fn turn_in(
    geos: &[crate::result::RoofGeometry],
    p: &DormerParams,
) -> Option<(f64, f64)> {
    if p.kind == DormerKind::General {
        return None;
    }
    let (sin, cos) = p.angle.sin_cos();
    let axis = (-sin, cos);
    let mid = front_middle(p);
    [0.01, 0.0, -0.01]
        .into_iter()
        .filter_map(|d| {
            let at = Point2::new(mid.x + axis.0 * d, mid.y + axis.1 * d);
            let (_, g) = super::probe::host_plane_at(geos, at)?;
            let steep = g[0].hypot(g[1]);
            if steep <= LEVEL_TAN {
                return Some((0.0, p.angle));
            }
            let along = (g[0] * axis.0 + g[1] * axis.1) / steep;
            Some((
                along.clamp(-1.0, 1.0).acos().to_degrees(),
                (-g[0]).atan2(g[1]),
            ))
        })
        .filter(|(t, _)| t.is_finite())
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// The eave height a new dormer `p` gets when none is given (MCP
/// `add_dormer`): 1 m above the roof under the middle of its front, where
/// its front wall is measured, so a wide or turned front is not refused for
/// a height its caller never gave (OBJ-14). Off the roof 1 m above 3 m.
pub fn default_eave(geos: &[crate::result::RoofGeometry], p: &DormerParams) -> f64 {
    round_to(host_slope_in(geos, p).map_or(3.0, |h| h.height) + 1.0, 2)
}

/// Lets the new dormer `p`, whose eave is [`default_eave`], down by what it is
/// too high ([`too_high`]), as far as its front wall allows: a usual dormer on
/// the ridge is 2 m high there, the most it may be, and nobody gave its height
/// (`INP-007`, R3-OBJ-02). A shed or trapezoid one that is higher by more than
/// the rounding of its defaults is so by its front pitch and stays as it is,
/// to be refused. `walls` and `geos` as in [`check_edit`]; it calculates the
/// roof with the dormer.
pub fn fit_default_eave(
    (walls, geos): (&crate::Project, &[crate::result::RoofGeometry]),
    p: &mut DormerParams,
) {
    /// Heights to the centimetre, and a front a centimetre past the ridge of a
    /// roof of 60 degrees, m [no source: editor choice].
    const ROUNDING: f64 = 0.03;
    let Some(host) = host_slope_in(geos, p) else {
        return;
    };
    let Some(fault) = too_high(heights_of(walls, &build_dormer(p)).1) else {
        return;
    };
    let down = (fault.by * 1000.0 - 1e-6).ceil() / 1000.0;
    let mut most = section(p, host).wall_height;
    if has_front_pitch(p.kind) {
        most = most.min(ROUNDING);
    }
    if down <= most {
        p.eave_height = round_to(p.eave_height - down, 3);
    }
}

/// The eave height of the dormer `p` on `geos`, the roof without dormers, where
/// its kind has a place of its own for it ([`default_target`]): what a dormer
/// made pointed gets in the editor and over MCP. `None` for the other kinds and
/// off the roof.
pub fn kind_eave(geos: &[crate::result::RoofGeometry], p: &DormerParams) -> Option<f64> {
    let target = default_target(p.kind)?;
    let solved = solve(p, host_slope_in(geos, p)?, Some(target), None);
    solved.ok().map(|q| q.eave_height)
}

/// The front pitch a shed or trapezoid dormer `p` gets when none is given
/// (`INP-007`, OBJ-14), for the editor and MCP alike: the usual 15 degrees
/// where the dormer, taken alone, is then flatter than the roof under its
/// front and not too high ([`too_high`]); else half the pitch of that roof (at
/// most 7.5), halved again down to 2 degrees until it is. Where no pitch does
/// it, half the roof's: the dormer is refused for what else is wrong with it.
/// `settle` gives the dormer what follows from its pitch (an eave solved for a
/// wall height), `None` where nothing does. `walls` and `geos` as in
/// [`check_edit`]; it calculates the roof once for each pitch tried.
pub fn default_front_pitch(
    (walls, geos): (&crate::Project, &[crate::result::RoofGeometry]),
    p: &DormerParams,
    settle: impl Fn(&DormerParams) -> Option<DormerParams>,
) -> f64 {
    let Some(host) = host_slope_in(geos, p).filter(|_| has_front_pitch(p.kind)) else {
        return USUAL_FRONT_PITCH;
    };
    let lowest = crate::model::MIN_PITCH_DEG;
    let flatter = |deg: f64| host.tan - tan_deg(deg) > MIN_SHED_TAN;
    // A trapezoid's cheeks close it, and on a level roof nothing is flatter.
    let must_meet = p.kind == DormerKind::Shed && flatter(lowest);
    let suits = |deg: f64| {
        let tried = DormerParams {
            front_pitch_deg: deg,
            ..p.clone()
        };
        (!must_meet || flatter(deg))
            && settle(&tried)
                .is_some_and(|d| too_high(heights_of(walls, &build_dormer(&d)).1).is_none())
    };
    if suits(USUAL_FRONT_PITCH) {
        return USUAL_FRONT_PITCH;
    }
    let steep = host.tan.atan().to_degrees().min(USUAL_FRONT_PITCH);
    let half = round_to(steep / 2.0, 1).max(lowest);
    let mut deg = half;
    while !suits(deg) {
        if deg <= lowest {
            return half;
        }
        deg = round_to(deg / 2.0, 1).max(lowest);
    }
    deg
}

/// The front pitch a dormer made the kind of `p` gets when none is given: the
/// one it had, `had` (a trapezoid made a shed dormer), where the dormer is not
/// too high with it, else [`default_front_pitch`], whose arguments the others
/// are (`INP-007`, for the editor and MCP alike).
pub fn front_pitch_of_kind(
    (walls, geos): (&crate::Project, &[crate::result::RoofGeometry]),
    p: &DormerParams,
    had: Option<f64>,
    settle: impl Fn(&DormerParams) -> Option<DormerParams>,
) -> f64 {
    let suits = |deg: &f64| {
        let tried = DormerParams {
            front_pitch_deg: *deg,
            ..p.clone()
        };
        settle(&tried).is_some_and(|d| too_high(heights_of(walls, &build_dormer(&d)).1).is_none())
    };
    had.filter(suits)
        .unwrap_or_else(|| default_front_pitch((walls, geos), p, settle))
}

/// The eave of the dormer `was` once it has the shape of `p` (its kind, its
/// pitches, its overhangs), both with the eave it has: the front wall keeps its
/// height and the eave, at the edge of the overhang, follows (`INP-007`). A
/// dormer made pointed has its eave on the roof ([`kind_eave`]), and one whose
/// eave lies there keeps it there.
fn eave_keeping_wall(
    geos: &[crate::result::RoofGeometry],
    was: &DormerParams,
    p: &DormerParams,
) -> f64 {
    if let Some(eave) = kind_eave(geos, p) {
        return eave;
    }
    if was.kind == DormerKind::General || !pitches_ok(was) || !pitches_ok(p) {
        return p.eave_height;
    }
    let (from, to) = (wall_rise(was), wall_rise(p));
    if (from - to).abs() < 1e-9 {
        return p.eave_height;
    }
    let on_roof = host_slope_in(geos, was)
        .filter(|h| (was.eave_height + from - h.height).abs() < 1.5 * WALL_HEIGHT_EPS)
        .map(|h| h.height);
    let eave = round_to(on_roof.unwrap_or(p.eave_height + from) - to, 3);
    if eave.is_finite() {
        eave
    } else {
        p.eave_height
    }
}

/// The dormer `was` given the shape of `p`, whose eave is still its own: what
/// follows from a new kind or pitch that is not given with it, for MCP
/// `update_dormer`, the editor's bar and its dormer window alike (`INP-007`).
/// The eave follows the front wall ([`eave_keeping_wall`]); one made a shed or
/// trapezoid dormer gets its front pitch ([`front_pitch_of_kind`]) unless
/// `front_given`. `walls` and `geos` as in [`check_edit`].
pub fn reshaped(
    (walls, geos): (&crate::Project, &[crate::result::RoofGeometry]),
    was: &DormerParams,
    p: &DormerParams,
    front_given: bool,
) -> DormerParams {
    let settle = |d: &DormerParams| {
        let eave_height = eave_keeping_wall(geos, was, d);
        DormerParams {
            eave_height,
            ..d.clone()
        }
    };
    let mut q = p.clone();
    if has_front_pitch(q.kind) && q.kind != was.kind && !front_given {
        let had = has_front_pitch(was.kind).then_some(was.front_pitch_deg);
        q.front_pitch_deg = front_pitch_of_kind((walls, geos), &q, had, |d| Some(settle(d)));
    }
    settle(&q)
}

/// Sets the half-hip a dormer just made `HalfHip` starts with below its
/// ridge: the usual 0.6 m stands above the ridge of a narrow or flat one.
pub fn fit_half_hip(p: &mut DormerParams) {
    if p.kind == DormerKind::HalfHip
        && let Some((rise, _)) = ridge_rise(p)
        && rise.is_finite()
        && p.half_hip_height >= rise
    {
        p.half_hip_height = round_to(rise * 0.6, 3);
    }
}

const BAD_PARAMS: &str = "the dormer's pitches must be between 0 and 90 degrees, its width positive and its overhangs 0 or more";

/// The eave height that gives the dormer `target` on `host`.
pub fn eave_for(p: &DormerParams, host: HostSlope, target: SectionTarget) -> Result<f64, String> {
    let positive = |v: f64, name: &str| {
        if v.is_finite() && v > 0.0 {
            Ok(v)
        } else {
            Err(format!("{name} must be a positive number"))
        }
    };
    if !pitches_ok(p) {
        return Err(BAD_PARAMS.into());
    }
    let eave = match target {
        SectionTarget::WallHeight(h) => {
            if !h.is_finite() || h < 0.0 {
                return Err("wall_height must be 0 or more".into());
            }
            host.height + h - wall_rise(p)
        }
        SectionTarget::Depth(d) | SectionTarget::RidgeLength(d) => {
            let d = positive(
                d,
                if matches!(target, SectionTarget::Depth(_)) {
                    "depth"
                } else {
                    "ridge_length"
                },
            )?;
            let tf = tan_deg(p.front_pitch_deg);
            if p.kind == DormerKind::Shed {
                if matches!(target, SectionTarget::RidgeLength(_)) {
                    return Err("a shed dormer has no ridge; give depth".into());
                }
                let k = host.tan - tf;
                if k <= MIN_SHED_TAN {
                    return Err("the dormer roof is as steep as the roof or steeper, so its depth follows from nothing; make it flatter".into());
                }
                host.height + d * k - wall_rise(p)
            } else {
                let (rise, _) = ridge_rise(p).ok_or("this dormer has no ridge")?;
                if host.tan <= MIN_TAN {
                    return Err(
                        "the roof under the dormer is flat, so its depth follows from nothing"
                            .into(),
                    );
                }
                // A trapezoid dormer whose shed roof reaches the roof first.
                let shed_top = (d + p.overhang) * tf;
                if p.kind == DormerKind::Trapezoid
                    && matches!(target, SectionTarget::Depth(_))
                    && host.tan - tf > MIN_SHED_TAN
                    && shed_top < rise
                {
                    host.height + d * host.tan - shed_top
                } else {
                    let depth = match target {
                        SectionTarget::RidgeLength(l) => l + ridge_start(p, rise),
                        _ => d,
                    };
                    host.height + depth * host.tan - rise
                }
            }
        }
    };
    if !eave.is_finite() {
        return Err("the dormer's pitches give no eave height for this; check them".into());
    }
    if eave + wall_rise(p) < host.height - 1e-9 {
        return Err(
            "the dormer's front wall would end below the roof; give a longer depth or ridge".into(),
        );
    }
    Ok(round_to(eave, 3))
}

/// The cheek pitch that gives a trapezoid dormer on `host` the back width
/// `width` (DACAD's trapezoid dialog derives the cheek pitch from its
/// widths). The shed roof's top does not depend on the cheeks, so the pitch
/// follows in closed form; the result is rounded to 0.01°.
pub fn pitch_for_back_width(p: &DormerParams, host: HostSlope, width: f64) -> Result<f64, String> {
    if p.kind != DormerKind::Trapezoid {
        return Err("only a trapezoid dormer has a back width".into());
    }
    let eave_width = p.width + 2.0 * p.side_overhang;
    if !width.is_finite() || width <= 0.0 || width >= eave_width {
        return Err(format!(
            "back_width must be more than 0 and less than the dormer roof's width {eave_width:.3} m"
        ));
    }
    let mut q = p.clone();
    q.pitch_deg = 45.0;
    if !pitches_ok(&q) {
        return Err(BAD_PARAMS.into());
    }
    let (_, rise) = front_plane_top(&q, host).ok_or(
        "the dormer roof does not run into the roof (it is as steep as the roof or under it), so it has no back width",
    )?;
    if rise <= 1e-6 {
        return Err("the dormer has no front wall above the roof, so it has no back width".into());
    }
    let pitch = (2.0 * rise / (eave_width - width)).atan().to_degrees();
    let pitch = round_to(pitch, 2);
    if !(pitch > 0.0 && pitch < 90.0) {
        return Err(
            "this back width needs cheeks steeper than 90 degrees; give a wider one".into(),
        );
    }
    Ok(pitch)
}

/// The dormer with `target` (solved for its eave height) and a trapezoid's
/// `back_width` (solved for its cheek pitch) on `host`. A trapezoid's wall
/// height depends on the cheek pitch through the side overhang, so the two
/// are solved in turn until the rounded values settle.
pub fn solve(
    p: &DormerParams,
    host: HostSlope,
    target: Option<SectionTarget>,
    back_width: Option<f64>,
) -> Result<DormerParams, String> {
    let mut q = p.clone();
    for _ in 0..20 {
        let before = (q.eave_height, q.pitch_deg);
        if let Some(t) = target {
            q.eave_height = eave_for(&q, host, t)?;
        }
        if let Some(b) = back_width {
            q.pitch_deg = pitch_for_back_width(&q, host, b)?;
        }
        if target.is_none() || back_width.is_none() || before == (q.eave_height, q.pitch_deg) {
            break;
        }
    }
    Ok(q)
}

/// The roof under dormer `index` at the middle of its front (DACAD's
/// dialog reads the host pitch from that roof face).
pub fn host_slope(project: &crate::Project, index: usize) -> Option<HostSlope> {
    let p = parse_dormer(project.dormers.get(index)?);
    host_slope_in(&host_roof(project), &p)
}

/// The calculated roof without its dormers: what every dormer stands on.
pub fn host_roof(project: &crate::Project) -> Vec<crate::result::RoofGeometry> {
    let mut rest = project.clone();
    rest.dormers.clear();
    // A roof the core cannot calculate gives no host, not a crash.
    super::judging::roof_or_none(&rest)
}

/// [`host_slope`] on a calculated roof that leaves the dormer out.
pub fn host_slope_in(geos: &[crate::result::RoofGeometry], p: &DormerParams) -> Option<HostSlope> {
    let (sin, cos) = p.angle.sin_cos();
    let mid = front_middle(p);
    let axis = (-sin, cos);
    // Just inside the front, so a front standing on a ridge or a valley
    // takes the face the dormer stands on.
    let probe = Point2::new(mid.x + axis.0 * 0.01, mid.y + axis.1 * 0.01);
    let (z, g) = super::probe::host_plane_at(geos, probe)?;
    let tan = g[0] * axis.0 + g[1] * axis.1;
    let height = z - (g[0] * axis.0 + g[1] * axis.1) * 0.01;
    (height.is_finite() && tan.is_finite()).then_some(HostSlope { height, tan })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TEST-010: a point next to a gable end takes the direction of the
    /// nearest eave wall, never the gable's (which would turn it by 90 deg).
    #[test]
    fn a_dormer_near_a_gable_takes_the_eave_wall_angle() {
        let w = |x: f64, y: f64, pitch: f64| plain_edge(Point2::new(x, y), pitch, 3.0, 0.0);
        let part = RoofPart {
            height: None,
            drawn_to: 0.0,
            name: "A".into(),
            edges: vec![
                w(0.0, 0.0, 38.0),
                w(10.0, 0.0, 90.0),
                w(10.0, 8.0, 38.0),
                w(0.0, 8.0, 90.0),
            ],
        };
        let parts = [part];
        // 0.3 m from the gable end at x = 10, 3 m from the front eave
        // (y = 0, direction +x: angle 0); the gable runs along +y.
        let a = nearest_wall_angle(&parts, Point2::new(9.7, 3.0));
        assert!(a.abs() < 1e-9, "{a}");
        // Same at the other gable (x = 0, 0.3 m away), near the back eave
        // (y = 8, direction -x: angle pi).
        let a = nearest_wall_angle(&parts, Point2::new(0.3, 6.0));
        assert!((a.abs() - std::f64::consts::PI).abs() < 1e-9, "{a}");
    }

    #[test]
    fn every_kind_reads_back_as_itself() {
        for kind in DORMER_KINDS {
            let mut p = default_params(kind, Point2::new(3.0, 0.5), 0.0, 4.2);
            p.width = 2.4;
            let d = build_dormer(&p);
            assert_eq!(d.edges.len(), 3);
            let back = parse_dormer(&d);
            // A pointed dormer is a gable dormer with other numbers.
            let want = if kind == DormerKind::Pointed {
                DormerKind::Gable
            } else {
                kind
            };
            assert_eq!(back.kind, want, "{kind:?}");
            assert!((back.width - 2.4).abs() < 1e-9);
        }
    }

    #[test]
    fn round_dormer_cheeks_carry_the_arc() {
        let mut p = default_params(DormerKind::Round, Point2::new(0.0, 0.0), 0.0, 4.0);
        p.width = 2.0;
        let d = build_dormer(&p);
        assert!(!d.edges[0].breaks.is_empty());
        assert_eq!(d.edges[0].breaks, d.edges[2].breaks);
        assert!(is_gable(&d.edges[1]));
    }

    #[test]
    fn a_round_dormer_with_too_many_segments_stays_round() {
        // MATH-018: 40 segments (the editor before its cap) used to rebuild as
        // a gable dormer with 45° cheeks on any MCP update_dormer.
        let mut p = default_params(DormerKind::Round, Point2::new(0.0, 0.0), 0.0, 4.0);
        p.width = 2.0;
        p.segments = 40;
        let d = build_dormer(&p);
        assert_eq!(parse_dormer(&d).kind, DormerKind::Round);
        assert_eq!(d.edges[0].breaks.len() + 1, MAX_ROUND_SEGMENTS as usize);
    }

    /// MODEL-R1-02: a break at the eave, or up to 5 mm below it in an older job,
    /// gives the cheek its pitch from the eave up (`MODEL-006`, `INP-002`).
    #[test]
    fn a_break_at_the_eave_is_read_from_the_eave_up() {
        let eave = 4.2;
        let wall = |pitch_deg: f64, height: Option<f64>| {
            let mut e = plain_edge(Point2::new(0.0, 0.0), pitch_deg, eave, 0.3);
            e.breaks = (height.into_iter())
                .map(|height| crate::model::PitchBreak {
                    height,
                    pitch_deg: 50.0,
                })
                .collect();
            e
        };
        let steep = profile(&wall(50.0, None), 1.5);
        for below in [0.0, 1e-9, 0.003, 0.005] {
            let read = profile(&wall(30.0, Some(eave - below)), 1.5);
            assert!(near(read.0, steep.0, 1e-9), "{below}: {read:?} {steep:?}");
            assert!(near(read.1, steep.1, 1e-9), "{below}: {read:?} {steep:?}");
        }
        // One farther below is no break of a roof there is.
        let flat = profile(&wall(30.0, None), 1.5);
        assert_eq!(profile(&wall(30.0, Some(eave - 0.006)), 1.5), flat);
        // And one above the eave counts from its height on.
        let (rise, _) = profile(&wall(30.0, Some(eave + 0.5)), 1.5);
        let by_hand = 0.5 + (1.5 - 0.5 / tan_deg(30.0)) * tan_deg(50.0);
        assert!(near(rise, by_hand, 1e-9), "{rise} {by_hand}");
    }

    fn near(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn shed_section_matches_the_dormer_dialog() {
        // DACAD's dormer dialog (shed, screenshot 2026-11-10): roof 38°,
        // dormer 22°, front wall 1.400 m -> depth 3.711, top 2.899, dormer
        // roof 4.002, roof slope 4.709.
        let mut p = default_params(DormerKind::Shed, Point2::new(0.0, 0.0), 0.0, 4.4);
        p.front_pitch_deg = 22.0;
        let host = HostSlope {
            height: 3.0,
            tan: tan_deg(38.0),
        };
        let s = section(&p, host);
        assert!(near(s.wall_height, 1.4, 1e-9));
        assert!(near(s.host_pitch_deg, 38.0, 1e-9));
        assert!(near(s.depth.unwrap(), 3.711, 5e-4), "{s:?}");
        assert!(near(s.top_height.unwrap(), 2.899, 5e-4));
        assert!(near(s.roof_length.unwrap(), 4.002, 5e-4));
        assert!(near(s.host_length.unwrap(), 4.709, 5e-4));
        assert_eq!(s.ridge_length, None);
        // And back: the depth gives the wall height.
        let e = eave_for(&p, host, SectionTarget::Depth(s.depth.unwrap())).unwrap();
        assert!(near(e, 4.4, 1e-3));
        assert_eq!(
            eave_for(&p, host, SectionTarget::WallHeight(1.4)).unwrap(),
            4.4
        );
    }

    #[test]
    fn a_dormer_steeper_than_its_roof_has_no_depth() {
        let mut p = default_params(DormerKind::Shed, Point2::new(0.0, 0.0), 0.0, 4.0);
        p.front_pitch_deg = 40.0;
        let host = HostSlope {
            height: 3.0,
            tan: tan_deg(38.0),
        };
        assert_eq!(section(&p, host).depth, None);
        assert!(eave_for(&p, host, SectionTarget::Depth(2.0)).is_err());
        let flat = HostSlope {
            height: 3.0,
            tan: 0.0,
        };
        let g = default_params(DormerKind::Gable, Point2::new(0.0, 0.0), 0.0, 4.0);
        assert_eq!(section(&g, flat).depth, None);
        assert!(eave_for(&g, flat, SectionTarget::RidgeLength(2.0)).is_err());
        assert!(eave_for(&g, host, SectionTarget::WallHeight(-0.5)).is_err());
        assert!(eave_for(&g, host, SectionTarget::Depth(f64::NAN)).is_err());
    }

    #[test]
    fn degenerate_pitches_give_an_error_not_an_endless_eave() {
        // MATH-001: half-hip pitch 0 made the eave infinite, saved as null.
        let host = HostSlope {
            height: 3.0,
            tan: tan_deg(40.0),
        };
        let mut p = default_params(DormerKind::HalfHip, Point2::new(0.0, 0.0), 0.0, 4.0);
        p.half_hip_pitch_deg = 0.0;
        assert!(eave_for(&p, host, SectionTarget::RidgeLength(1.0)).is_err());
        p.kind = DormerKind::Hip;
        p.pitch_deg = 0.0;
        assert!(eave_for(&p, host, SectionTarget::RidgeLength(1.0)).is_err());
        let s = section(&p, host);
        assert!(
            [s.depth, s.ridge_length, s.roof_length]
                .iter()
                .flatten()
                .all(|v| v.is_finite())
        );
        // MATH-006: a shed with no front wall still meets the roof at its front.
        let mut shed = default_params(DormerKind::Shed, Point2::new(0.0, 0.0), 0.0, 4.0);
        shed.eave_height = eave_for(&shed, host, SectionTarget::WallHeight(0.0)).unwrap();
        assert!(section(&shed, host).depth.is_some());
    }

    #[test]
    fn ridge_lengths_follow_the_front() {
        // Gable 2 m wide, 45°: ridge 1 m above the eave; roof 40°.
        let host = HostSlope {
            height: 3.0,
            tan: tan_deg(40.0),
        };
        let mut p = default_params(DormerKind::Gable, Point2::new(0.0, 0.0), 0.0, 4.0);
        let s = section(&p, host);
        let d = 2.0 / tan_deg(40.0);
        assert!(near(s.ridge_height.unwrap(), 5.0, 1e-9));
        assert!(near(s.depth.unwrap(), d, 1e-9));
        assert!(near(s.ridge_length.unwrap(), d, 1e-9));
        assert!(near(s.roof_length.unwrap(), 2f64.sqrt(), 1e-9));
        // A hip front starts the ridge half the width behind it.
        p.kind = DormerKind::Hip;
        assert!(near(section(&p, host).ridge_length.unwrap(), d - 1.0, 1e-9));
        // Ridge length back to the eave.
        let e = eave_for(&p, host, SectionTarget::RidgeLength(d - 1.0)).unwrap();
        assert!(near(e, 4.0, 1e-3));
    }

    #[test]
    fn a_trapezoid_dormer_has_a_back_width_and_gives_its_cheek_pitch() {
        // 2 m wide, side overhang 0.2, front 15° with 0.3 overhang, cheeks
        // 45°, front wall 1.2 m on a 40° roof: the shed roof meets the roof
        // at d = 1.2 / (tan 40° − tan 15°) before the cheeks close.
        let host = HostSlope {
            height: 3.0,
            tan: tan_deg(40.0),
        };
        let mut p = default_params(DormerKind::Trapezoid, Point2::new(0.0, 0.0), 0.0, 0.0);
        p.overhang = 0.3;
        p.side_overhang = 0.2;
        p.eave_height = eave_for(&p, host, SectionTarget::WallHeight(1.0)).unwrap();
        let s = section(&p, host);
        let front_wall = p.eave_height + 0.3 * tan_deg(15.0) - host.height;
        let d = front_wall / (tan_deg(40.0) - tan_deg(15.0));
        let rise = (d + 0.3) * tan_deg(15.0);
        assert!(near(s.depth.unwrap(), d, 1e-9), "{s:?}");
        assert!(near(s.back_width.unwrap(), 2.4 - 2.0 * rise, 1e-9));
        assert_eq!(s.ridge_height, None);
        assert!(near(
            s.roof_length.unwrap(),
            d / 15f64.to_radians().cos(),
            1e-9
        ));
        // The depth gives the eave back.
        let e = eave_for(&p, host, SectionTarget::Depth(d)).unwrap();
        assert!(near(e, p.eave_height, 1e-3));
        // A back width gives the cheek pitch that makes it.
        let pitch = pitch_for_back_width(&p, host, 1.0).unwrap();
        p.pitch_deg = pitch;
        assert!(near(section(&p, host).back_width.unwrap(), 1.0, 1e-3));
        assert!(near(
            pitch_for_back_width(&p, host, s.back_width.unwrap()).unwrap(),
            45.0,
            1e-2
        ));
        for bad in [0.0, -1.0, 2.4, 3.0, f64::NAN] {
            assert!(pitch_for_back_width(&p, host, bad).is_err(), "{bad}");
        }
        // Wall height and back width together, with a side overhang that
        // ties the wall to the cheek pitch.
        let q = solve(&p, host, Some(SectionTarget::WallHeight(1.1)), Some(0.8)).unwrap();
        let qs = section(&q, host);
        assert!(near(qs.wall_height, 1.1, 2e-3), "{qs:?}");
        assert!(near(qs.back_width.unwrap(), 0.8, 2e-3), "{qs:?}");
        let mut shed = p.clone();
        shed.kind = DormerKind::Shed;
        assert!(pitch_for_back_width(&shed, host, 1.0).is_err());
        p.overhang = -0.1;
        assert!(eave_for(&p, host, SectionTarget::WallHeight(1.0)).is_err());
    }

    #[test]
    fn front_and_side_overhangs_go_to_their_walls_and_read_back() {
        for kind in DORMER_KINDS {
            let mut p = default_params(kind, Point2::new(3.0, 0.5), 0.0, 4.2);
            p.overhang = 0.5;
            p.side_overhang = 0.25;
            let d = build_dormer(&p);
            assert_eq!(d.edges[1].overhang, 0.5, "{kind:?}");
            assert_eq!(d.edges[0].overhang, 0.25, "{kind:?}");
            assert_eq!(d.edges[2].overhang, 0.25, "{kind:?}");
            let back = parse_dormer(&d);
            assert_eq!((back.overhang, back.side_overhang), (0.5, 0.25), "{kind:?}");
        }
    }

    /// The dormer's faces in the calculated roof, as plan points.
    fn dormer_points(p: &crate::Project) -> Vec<[f64; 3]> {
        crate::calc::generate_project(p)
            .iter()
            .flat_map(|g| &g.faces)
            .filter(|f| f.edge == usize::MAX)
            .flat_map(|f| f.polygon.iter().copied())
            .collect()
    }

    #[test]
    fn section_depth_matches_the_calculated_dormer() {
        // A 12 × 8 house, eave 3 m, 38° on the long walls, gables on the
        // short ones; a dormer on the front slope, no overhangs.
        let mut house = crate::Project::new("t");
        let w = |x: f64, y: f64, pitch: f64| plain_edge(Point2::new(x, y), pitch, 3.0, 0.0);
        house.parts.push(RoofPart {
            height: None,
            drawn_to: 0.0,
            name: "A".into(),
            edges: vec![
                w(0.0, 0.0, 38.0),
                w(12.0, 0.0, 90.0),
                w(12.0, 8.0, 38.0),
                w(0.0, 8.0, 90.0),
            ],
        });
        // Front and side overhangs apart and together; the trapezoid both
        // with a shed top (15°) and closing in a ridge (30°).
        let overhangs = [(0.0, 0.0), (0.3, 0.3), (0.5, 0.2), (0.1, 0.4)];
        let mut cases = Vec::new();
        for k in DORMER_KINDS {
            let fronts: &[f64] = if k == DormerKind::Trapezoid {
                &[15.0, 30.0]
            } else {
                &[15.0]
            };
            for &f in fronts {
                cases.extend(overhangs.iter().map(|&o| (k, f, o)));
            }
        }
        for (kind, front, (ov, side)) in cases {
            let ov = (ov, side);
            let mut p = default_params(kind, Point2::new(5.0, 1.0), 0.0, 3.0);
            p.width = 2.0;
            p.overhang = ov.0;
            p.side_overhang = ov.1;
            p.front_pitch_deg = front;
            let mut project = house.clone();
            project.dormers.push(build_dormer(&p));
            let host = host_slope(&project, 0).expect("host");
            assert!(near(host.tan, tan_deg(38.0), 1e-6), "{kind:?} {host:?}");
            assert!(near(host.height, 3.0 + tan_deg(38.0), 1e-6));
            p.eave_height = eave_for(&p, host, SectionTarget::WallHeight(0.9)).unwrap();
            if kind == DormerKind::Pointed {
                p.eave_height = round_to(host.height - wall_rise(&p), 3);
            }
            project.dormers[0] = build_dormer(&p);
            let s = section(&p, host);
            let pts = dormer_points(&project);
            assert!(!pts.is_empty(), "{kind:?}");
            // Deepest dormer point behind the front (y = 1).
            let deep = pts.iter().map(|q| q[1] - 1.0).fold(f64::MIN, f64::max);
            assert!(
                near(deep, s.depth.unwrap(), 2e-2),
                "{kind:?} {front}° ov {ov:?}: engine {deep} vs {s:?}"
            );
            if let Some(r) = s.ridge_height {
                let top = pts.iter().map(|q| q[2]).fold(f64::MIN, f64::max);
                assert!(near(top, r, 2e-2), "{kind:?} ov {ov:?}: ridge {top} vs {r}");
            }
            if let Some(want) = s.back_width {
                // The dormer's width at its deepest points.
                let xs: Vec<f64> = pts
                    .iter()
                    .filter(|q| q[1] - 1.0 > deep - 1e-3)
                    .map(|q| q[0])
                    .collect();
                let span = xs.iter().fold(f64::MIN, |a, &b| a.max(b))
                    - xs.iter().fold(f64::MAX, |a, &b| a.min(b));
                assert!(
                    near(span, want, 2e-2),
                    "{kind:?} {front}° ov {ov:?}: back width {span} vs {want}"
                );
            }
            assert_eq!(
                s.back_width.is_some(),
                kind == DormerKind::Trapezoid,
                "{kind:?}"
            );
            if let Some(want) = s.ridge_length.filter(|_| kind != DormerKind::Round) {
                // The ridge lines over the dormer at its ridge height.
                let ridge: f64 = crate::calc::generate_project(&project)
                    .iter()
                    .flat_map(|g| &g.lines)
                    .filter(|l| l.kind == crate::result::LineKind::Ridge)
                    .filter(|l| {
                        near(l.a[2], s.ridge_height.unwrap(), 1e-2) && near(l.b[2], l.a[2], 1e-6)
                    })
                    .filter(|l| (5.0..=7.0).contains(&l.a[0]))
                    .map(|l| (l.a[0] - l.b[0]).hypot(l.a[1] - l.b[1]))
                    .sum();
                assert!(
                    near(ridge, want, 2e-2),
                    "{kind:?} {front}° ov {ov:?}: ridge length {ridge} vs {want}"
                );
            }
        }
    }
}

#[cfg(test)]
mod default_direction {
    use super::*;
    use crate::Project;

    /// A building with the corners `at`, turned by `turn` degrees, each wall
    /// with its pitch.
    fn roof(at: &[(f64, f64, f64)], turn: f64) -> Project {
        let (sin, cos) = turn.to_radians().sin_cos();
        let walls = at.iter().map(|&(x, y, pitch)| {
            let q = Point2::new(
                round_to(x * cos - y * sin, 3),
                round_to(x * sin + y * cos, 3),
            );
            crate::edit::plain_edge(q, pitch, 3.0, 0.5)
        });
        let mut p = Project::new("House");
        p.parts.push(RoofPart::new("House", walls.collect()));
        p
    }

    /// R2-OBJ-01: over the whole roof the default direction is within the 45
    /// degrees of the rule, wherever the middle of the front lies then, and
    /// on the open face it is the direction of the wall whose face it is.
    #[test]
    fn suits_every_place_of_a_roof() {
        use crate::model::MAX_DORMER_TURN_DEG;
        let rect = |a, b, c, d| vec![(0., 0., a), (12., 0., b), (12., 8., c), (0., 8., d)];
        let l = |p: [f64; 6]| {
            let at = [
                (0., 0.),
                (12., 0.),
                (12., 6.),
                (6., 6.),
                (6., 12.),
                (0., 12.),
            ];
            at.iter().zip(p).map(|(&(x, y), p)| (x, y, p)).collect()
        };
        let shapes: Vec<Vec<(f64, f64, f64)>> = vec![
            rect(40., 90., 40., 90.),
            rect(20., 90., 60., 90.),
            rect(45., 45., 45., 45.),
            rect(20., 60., 20., 60.),
            rect(60., 20., 35., 50.),
            l([40.; 6]),
            l([30., 45., 35., 50., 25., 40.]),
        ];
        let (mut on, mut bad) = (0, Vec::new());
        for (k, shape) in shapes.iter().enumerate() {
            for turn in [0.0, 33.0, 137.0] {
                let p = roof(shape, turn);
                let geos = host_roof(&p);
                let (sin, cos) = f64::to_radians(turn).sin_cos();
                for (i, j) in (0..51).flat_map(|i| (0..51).map(move |j| (i, j))) {
                    let (x, y) = (-0.4 + 0.25 * f64::from(i), -0.4 + 0.25 * f64::from(j));
                    let start = Point2::new(x * cos - y * sin, x * sin + y * cos);
                    for width in [0.6, 1.2, 3.0] {
                        let mut d = default_params(DormerKind::Gable, start, 0.0, 6.0);
                        d.width = width;
                        d.angle = default_angle((&p.parts, &geos), &d);
                        // Off the roof nothing is said of a direction.
                        let start_on = super::super::probe::host_plane_at(&geos, start).is_some();
                        let Some((by, _)) =
                            turn_in(&geos, &parse_dormer(&build_dormer(&d))).filter(|_| start_on)
                        else {
                            continue;
                        };
                        on += 1;
                        if by > MAX_DORMER_TURN_DEG {
                            bad.push((k, turn, x, y, width, by));
                        }
                    }
                }
            }
        }
        assert!(on > 50_000, "{on}");
        assert!(
            bad.is_empty(),
            "{} of {on}: {:?}",
            bad.len(),
            &bad[..bad.len().min(12)]
        );
        let p = roof(&shapes[1], 0.0);
        let d = default_params(DormerKind::Gable, Point2::new(3.0, 5.0), 0.0, 6.0);
        // 5 m up, nearer to the steep side's wall, on the shallow one's face.
        let shallow = default_angle((&p.parts, &host_roof(&p)), &d);
        assert_eq!(shallow, 0.0);
    }
}

#[cfg(test)]
mod closed_form {
    use super::*;

    /// MATH-003: how high a dormer the calculation leaves out stands, from its
    /// own values, is what the calculation gives one it builds: every kind,
    /// a shed roof that meets the house's and one that runs to the far eave.
    #[test]
    fn a_dormers_top_by_its_values_is_the_calculated_one() {
        let walls = [
            (0.0, 0.0, 40.0),
            (10.0, 0.0, 90.0),
            (10.0, 8.0, 40.0),
            (0.0, 8.0, 90.0),
        ]
        .map(|(x, y, pitch)| plain_edge(Point2::new(x, y), pitch, 3.0, 0.5));
        let mut p = crate::Project::new("House");
        p.parts.push(RoofPart::new("House", walls.to_vec()));
        let geos = host_roof(&p);
        let mut compared = 0;
        for kind in [
            DormerKind::Gable,
            DormerKind::Hip,
            DormerKind::HalfHip,
            DormerKind::Shed,
            DormerKind::Trapezoid,
            DormerKind::Round,
        ] {
            for eave in [6.0, 7.5, 9.0, 11.0] {
                for width in [1.0, 2.0, 3.0] {
                    for front in [5.0, 15.0, 30.0] {
                        let mut d = default_params(kind, Point2::new(3.0, 1.0), 0.0, eave);
                        (d.width, d.front_pitch_deg) = (width, front);
                        fit_half_hip(&mut d);
                        let Some(built) = heights_of(&p, &build_dormer(&d)).0 else {
                            continue;
                        };
                        let own = top_above(&geos, &d).unwrap();
                        compared += 1;
                        let at = format!("{kind:?} {eave} {width} {front}");
                        assert!((own - built).abs() < 0.02, "{at}: {own} for {built}");
                    }
                }
            }
        }
        assert!(compared > 100, "{compared}");
    }
}
