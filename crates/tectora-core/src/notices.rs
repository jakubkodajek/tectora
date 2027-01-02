//! Input notices: values a roofer typed that are allowed but unlikely (a
//! lost decimal comma, "5" for 0,5 m of overhang), and half-hips or pitch
//! breaks at or above their roof's ridge, which the calculation leaves
//! without effect. The editor marks the field and lists them in the Results
//! panel (reviews UX-009, UX-003); the MCP server gives the same list
//! (`calc`, `get_project`: `input_notices`), so an AI client is told what a
//! user is told. Also the defaults the wall bar gives a new half-hip and a
//! new pitch break.
//!
//! The editor's `app/src/lib/plausible.ts` computes the same for live
//! typing; `tests/edit_parity.rs` checks both give the same answers.
//! [no source: thresholds are a few times what TERRAN's roofs have.]

use serde::Serialize;

use crate::edit::dormers::{DormerKind, faults_on, parse_dormer};
use crate::edit::facts::{above_roof, facts_on, plan_area};
use crate::edit::openings::opening_box;
use crate::edit::position::{bare_roof, inside};
use crate::edit::transform::{ItemKind, ItemRef};
use crate::geom::Point2;
use crate::model::{
    Chimney, Dormer, EdgeDef, MAX_CHIMNEY_ABOVE_ROOF, MAX_DORMER_TURN_DEG, Project,
    STEEP_PITCH_DEG, UNUSUAL_OBJECT_SHARE, UNUSUAL_OBJECT_SIDE, UNUSUAL_PITCH_DEG,
};
use crate::result::RoofGeometry;

/// Above this an overhang is unusual, m (overhangs stay well under 1,5 m).
pub const UNUSUAL_OVERHANG: f64 = 3.0;
/// Above this an eave or building height is unusual, m.
pub const UNUSUAL_HEIGHT: f64 = 30.0;
/// Above this a wall length is unusual, m.
pub const UNUSUAL_LENGTH: f64 = 200.0;
/// A wall with this many pitch breaks is a curve drawn in short planes (a
/// round roof): its lowest one is steep and nothing was typed for it.
const CURVE_BREAKS: usize = 4;
/// Tolerance for "at the ridge", m (1 cm).
pub const AT_RIDGE: f64 = 0.01;

/// One notice (see the module).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InputNotice {
    /// `unusual_overhang`, `unusual_height` (an eave height),
    /// `unusual_pitch` (the steepest plane of a wall, `value` in degrees),
    /// `steep_pitch` (an eave without a break, percent typed as degrees),
    /// `unusual_size` (a building's shorter side under 1 m or its longer one
    /// over 200 m),
    /// `unusual_length`, `unusual_building_height`, `half_hip_above_ridge`,
    /// `break_above_ridge`, `unusual_line_length` (a hand-drawn line),
    /// `direction_change_stored` (the first such wall of a building), or
    /// one of an object on the roof ([`object_notices`]):
    /// `unusual_object_size`, `chimney_below_roof`, `dormer_below_roof`,
    /// `dormer_direction`, `object_on_taller_building`, `unusual_pitch`.
    pub kind: &'static str,
    /// The building; absent for a hand-drawn line and an object, but the one
    /// under the object for `object_on_taller_building`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<usize>,
    /// The hand-drawn line (`unusual_line_length`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    /// The dormer, chimney, roof window or roof opening.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object: Option<ItemRef>,
    /// The wall; absent for a building height or size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edge: Option<usize>,
    /// The pitch break's index (`break_above_ridge`, `unusual_pitch`).
    #[serde(rename = "break", skip_serializing_if = "Option::is_none")]
    pub brk: Option<usize>,
    /// The value typed (`unusual_*`), the ridge height (`*_above_ridge`), the
    /// area of roof an object takes, m² (`unusual_object_size`), how far it
    /// lies under the roof, m (`*_below_roof`), the number of such walls
    /// (`direction_change_stored`), how far a dormer's front is
    /// turned off the fall line, degrees (`dormer_direction`), or how far the
    /// building under an object stays below the eave of the one it lies on, m.
    pub value: f64,
}

/// As the editor's `isGable`: a wall entered as a gable (90°).
fn gable(e: &EdgeDef) -> bool {
    e.is_gable()
}

fn marker(e: &EdgeDef) -> bool {
    e.direction_rad.is_some()
}

fn unusual(v: f64, limit: f64) -> bool {
    v.is_finite() && v > limit
}

/// The steepest roof plane of `e` over [`UNUSUAL_PITCH_DEG`] (`INP-007`): its
/// pitch and the pitch break it is, if one. An upright piece is a wall, but
/// a half-hip of 90 degrees does nothing; a curve's planes are no typed
/// pitches.
fn steep(e: &EdgeDef) -> Option<(f64, Option<usize>)> {
    if e.breaks.len() >= CURVE_BREAKS {
        return None;
    }
    let first = if gable(e) {
        e.half_hip.as_ref().map(|h| h.pitch_deg)
    } else {
        Some(e.pitch_deg)
    };
    // The breaks of a plain gable do nothing.
    let breaks = if first.is_some() { &e.breaks[..] } else { &[] };
    let breaks = (breaks.iter().enumerate()).map(|(i, b)| (b.pitch_deg, Some(i)));
    (first.map(|p| (p, None)).into_iter().chain(breaks))
        .filter(|(p, brk)| {
            let half_hip = brk.is_none() && gable(e);
            unusual(*p, UNUSUAL_PITCH_DEG)
                && (half_hip || (p - 90.0).abs() > 90.0 - crate::model::GABLE_PITCH_DEG)
        })
        .reduce(|a, b| if b.0 > a.0 { b } else { a })
}

/// Every wall value that is unusually large, in wall order: overhang, eave
/// height, pitch, wall length (as the editor's `unusualValues`).
pub fn unusual_values(project: &Project) -> Vec<InputNotice> {
    let mut out = Vec::new();
    for (pi, p) in project.parts.iter().enumerate() {
        let n = p.edges.len();
        for (ei, e) in p.edges.iter().enumerate() {
            // A direction change has a plane of its own (MODEL-021): what it
            // does not share with the wall after it is told.
            let next = &p.edges[(ei + 1) % n];
            let news = |same: bool| !marker(e) || !same;
            let at = |kind, value| InputNotice {
                kind,
                part: Some(pi),
                line: None,
                object: None,
                edge: Some(ei),
                brk: None,
                value,
            };
            if unusual(e.overhang, UNUSUAL_OVERHANG) && news(e.overhang == next.overhang) {
                out.push(at("unusual_overhang", e.overhang));
            }
            if unusual(e.eave_height, UNUSUAL_HEIGHT) && news(e.eave_height == next.eave_height) {
                out.push(at("unusual_height", e.eave_height));
            }
            if !news(e.pitch_deg == next.pitch_deg) {
                continue;
            }
            if let Some((v, brk)) = steep(e) {
                out.push(InputNotice {
                    brk,
                    ..at("unusual_pitch", v)
                });
            } else if e.breaks.is_empty()
                && !gable(e)
                && (STEEP_PITCH_DEG..=UNUSUAL_PITCH_DEG).contains(&e.pitch_deg)
            {
                out.push(at("steep_pitch", e.pitch_deg));
            }
            let len = e.start.distance(next.start);
            if unusual(len, UNUSUAL_LENGTH) {
                out.push(at("unusual_length", len));
            }
        }
    }
    out
}

/// Under this the shorter side of a building is unusual, m: metres typed as
/// centimetres.
pub const UNUSUAL_SIDE: f64 = 1.0;

/// The two sides of a building: its extents along and across the wall whose
/// direction makes the shorter one least; none without a wall.
fn sides(outline: &[Point2]) -> Option<(f64, f64)> {
    let n = outline.len();
    let extent = |x: f64, y: f64| {
        let (lo, hi) = (outline.iter().map(|p| p.x * x + p.y * y))
            .fold((f64::MAX, f64::MIN), |r, v| (r.0.min(v), r.1.max(v)));
        hi - lo
    };
    (0..n)
        .filter_map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let len = a.distance(b);
            (len > crate::model::MIN_WALL_LENGTH).then(|| {
                let (x, y) = ((b.x - a.x) / len, (b.y - a.y) / len);
                let (u, v) = (extent(x, y), extent(-y, x));
                (u.min(v), u.max(v))
            })
        })
        .reduce(|a, b| if b.0 < a.0 { b } else { a })
}

/// The buildings whose shorter side is under [`UNUSUAL_SIDE`], or whose longer
/// one is over [`UNUSUAL_LENGTH`] though none of its walls is (that wall has
/// its own notice): metres typed as centimetres or millimetres.
pub fn unusual_sizes(project: &Project) -> Vec<InputNotice> {
    let size = |outline: Vec<Point2>| {
        let (short, long) = sides(&outline)?;
        let n = outline.len();
        let wall = (0..n).any(|i| {
            let len = outline[i].distance(outline[(i + 1) % n]);
            unusual(len, UNUSUAL_LENGTH)
        });
        if short < UNUSUAL_SIDE {
            Some(short)
        } else {
            (unusual(long, UNUSUAL_LENGTH) && !wall).then_some(long)
        }
    };
    (project.parts.iter().enumerate())
        .filter_map(|(i, p)| {
            Some(InputNotice {
                kind: "unusual_size",
                part: Some(i),
                line: None,
                object: None,
                edge: None,
                brk: None,
                value: size(p.outline())?,
            })
        })
        .collect()
}

/// Every hand-drawn line whose length is unusually large (over
/// [`UNUSUAL_LENGTH`], as a wall), in line order: the length typed in, else
/// the measured one (toolbar check C5: a typed 100 000 m, a lost decimal
/// comma, went into the totals without a word). The line stays as it is
/// and the roof is calculated; this only tells.
pub fn unusual_lines(project: &Project) -> Vec<InputNotice> {
    (project.manual_lines.iter().enumerate())
        .filter(|(_, l)| unusual(l.length(), UNUSUAL_LENGTH))
        .map(|(i, l)| InputNotice {
            kind: "unusual_line_length",
            part: None,
            line: Some(i),
            object: None,
            edge: None,
            brk: None,
            value: l.length(),
        })
        .collect()
}

/// The buildings stored with walls that say a direction (`MODEL-021`), each at
/// the first of them: no write makes one any more (`INP-007`). As the editor's
/// `storedDirectionChanges`.
pub fn stored_direction_changes(project: &Project) -> Vec<InputNotice> {
    (project.parts.iter().enumerate())
        .filter_map(|(i, p)| {
            let edge = p.edges.iter().position(marker)?;
            Some(InputNotice {
                kind: "direction_change_stored",
                part: Some(i),
                line: None,
                object: None,
                edge: Some(edge),
                brk: None,
                value: p.edges.iter().filter(|e| marker(e)).count() as f64,
            })
        })
        .collect()
}

/// [`unusual_values`], [`unusual_sizes`], [`unusual_lines`] and
/// [`stored_direction_changes`]: the notices that need no calculated roof.
pub fn unusual_input(project: &Project) -> Vec<InputNotice> {
    let mut out = unusual_values(project);
    out.extend(unusual_sizes(project));
    out.extend(unusual_lines(project));
    out.extend(stored_direction_changes(project));
    out
}

/// The highest point of each part's calculated roof, `None` without one
/// (as the editor's `ridgeOf`).
pub fn ridges(geos: &[RoofGeometry]) -> Vec<Option<f64>> {
    geos.iter()
        .map(|g| {
            if g.error.is_some() || g.faces.is_empty() {
                return None;
            }
            let h = crate::quantities::part_quantities(g).ridge_height;
            (h.is_finite() && h > 0.0).then_some(h)
        })
        .collect()
}

fn above_ridge(height: f64, ridge: f64) -> bool {
    height.is_finite() && height >= ridge - AT_RIDGE
}

/// Half-hips and pitch breaks at or above their roof's ridge, in wall
/// order, given each part's ridge ([`ridges`]).
pub fn above_ridge_issues(project: &Project, ridges: &[Option<f64>]) -> Vec<InputNotice> {
    let mut out = Vec::new();
    for (pi, p) in project.parts.iter().enumerate() {
        let Some(ridge) = ridges.get(pi).copied().flatten() else {
            continue;
        };
        for (ei, e) in p.edges.iter().enumerate() {
            if marker(e) {
                continue;
            }
            let g = gable(e);
            if g && e
                .half_hip
                .as_ref()
                .is_some_and(|h| above_ridge(h.height, ridge))
            {
                out.push(InputNotice {
                    kind: "half_hip_above_ridge",
                    part: Some(pi),
                    line: None,
                    object: None,
                    edge: Some(ei),
                    brk: None,
                    value: ridge,
                });
            }
            if !g || e.half_hip.is_some() {
                for (bi, b) in e.breaks.iter().enumerate() {
                    if above_ridge(b.height, ridge) {
                        out.push(InputNotice {
                            kind: "break_above_ridge",
                            part: Some(pi),
                            line: None,
                            object: None,
                            edge: Some(ei),
                            brk: Some(bi),
                            value: ridge,
                        });
                    }
                }
            }
        }
    }
    out
}

/// The steepest roof plane a dormer was given, degrees: its gables stand
/// upright, and a round dormer's cheeks start steep by its arc.
fn dormer_pitch(d: &Dormer) -> Option<f64> {
    if parse_dormer(d).kind == DormerKind::Round {
        return None;
    }
    let sloped = d.edges.iter().filter(|e| !gable(e)).map(|e| e.pitch_deg);
    let hips = (d.edges.iter()).filter_map(|e| e.half_hip.as_ref().map(|h| h.pitch_deg));
    sloped.chain(hips).filter(|p| *p < 90.0).reduce(f64::max)
}

/// The lower building `at` stands in the walls of, when the roof of the taller
/// building `host` goes over it: its index and by how much its highest point
/// stays under the host's lowest eave, m. A wing whose ridge is above that
/// eave meets the host's roof, and nothing says which one was meant.
fn building_below(project: &Project, host: usize, at: Point2) -> Option<(usize, f64)> {
    let eaves = (project.parts.get(host)?.edges.iter()).filter(|e| !gable(e));
    let eave = eaves.map(|e| e.eave_height).reduce(f64::min)?;
    for (i, p) in project.parts.iter().enumerate() {
        crate::work::tick(p.edges.len());
        let outline: Vec<Point2> = p.edges.iter().map(|e| e.start).collect();
        if i == host || !inside(&outline, at) {
            continue;
        }
        // Covered by the host it has no faces in the joined roof.
        let alone = Project {
            parts: vec![p.clone()],
            ..Project::new("")
        };
        let top = ridges(&bare_roof(&alone)).first().copied().flatten()?;
        if top < eave {
            return Some((i, eave - top));
        }
    }
    None
}

/// The dormer's roof face the middle of `outline` lies on, where all of the
/// outline is on a dormer's roof (seen from above on the calculated roof).
fn on_a_dormer<'a>(
    built: &'a [RoofGeometry],
    outline: &[Point2],
) -> Option<&'a crate::result::RoofFace> {
    if outline.len() < 3
        || !built
            .iter()
            .flat_map(|g| &g.faces)
            .any(|f| f.edge == usize::MAX)
    {
        return None;
    }
    let n = outline.len() as f64;
    let mid = Point2::new(
        outline.iter().map(|p| p.x).sum::<f64>() / n,
        outline.iter().map(|p| p.y).sum::<f64>() / n,
    );
    crate::work::tick(built.iter().map(|g| g.faces.len()).sum::<usize>() * (outline.len() + 1));
    let its =
        |p: Point2| crate::edit::probe::top_face_at(built, p).filter(|f| f.edge == usize::MAX);
    let inner = |p: &Point2| Point2::new(p.x + (mid.x - p.x) * 1e-3, p.y + (mid.y - p.y) * 1e-3);
    let face = its(mid)?;
    outline
        .iter()
        .all(|p| its(inner(p)).is_some())
        .then_some(face)
}

/// The notices of the dormers, chimneys, roof windows and openings
/// (`INP-007`), on the roof of the walls alone (`bare`,
/// `edit::position::bare_roof`) and, for a chimney's height and what lies on a dormer, on the
/// calculated one with its dormers (`built`), in the order dormers, chimneys, windows,
/// openings:
/// - `unusual_object_size`: a window, chimney or opening that takes more
///   than half of the face it lies on (a dormer's own too), or a window or chimney with a side
///   over 3 m (6 m typed for 0.6), with the area it takes, m²;
/// - `chimney_below_roof`: its top is not above the roof under its whole
///   plan, with how far it is buried, m;
/// - `chimney_too_high`: its top stands more than 20 m above the roof under
///   it (typed while the roof was not calculated, or read from a file), with
///   how far, m;
/// - `dormer_below_roof`: the roof rises over its front wall (a wall edit
///   raised it), with how far, m;
/// - `dormer_direction`: its front looks across or up the slope, not down it
///   (its wall was made a gable), with how far it is turned, degrees;
/// - `object_on_taller_building`: a window or opening stands within the walls
///   of a lower building `part` that another one's roof goes over, so it is
///   cut out of the roof above, `value` m between the lower one's
///   highest point and the taller one's eave;
/// - `unusual_pitch`: a dormer's plane over 75°.
pub fn object_notices(
    project: &Project,
    bare: &[RoofGeometry],
    built: &[RoofGeometry],
) -> Vec<InputNotice> {
    let mut out = Vec::new();
    let mut add_on = |kind, part, item, index, value: f64| {
        if value.is_finite() {
            out.push(InputNotice {
                kind,
                part,
                line: None,
                object: Some(ItemRef { kind: item, index }),
                edge: None,
                brk: None,
                value,
            });
        }
    };
    macro_rules! add {
        ($kind:expr, $item:expr, $i:expr, $v:expr) => {
            add_on($kind, None, $item, $i, $v)
        };
    }
    for (i, d) in project.dormers.iter().enumerate() {
        if let Some(p) = dormer_pitch(d).filter(|p| *p > UNUSUAL_PITCH_DEG) {
            add!("unusual_pitch", ItemKind::Dormer, i, p);
        }
        let params = parse_dormer(d);
        if project.flat_roof || params.kind == DormerKind::General {
            continue;
        }
        crate::work::tick(bare.iter().map(|g| g.faces.len()).sum());
        for f in faults_on((&project.parts, bare), &params) {
            match f.code {
                "dormer_below_roof" => add!("dormer_below_roof", ItemKind::Dormer, i, f.by),
                "dormer_direction" => {
                    let turn = f.by + MAX_DORMER_TURN_DEG;
                    add!("dormer_direction", ItemKind::Dormer, i, turn);
                }
                _ => {}
            }
        }
    }
    // Only what is placed is asked for its face.
    let asked = Project {
        dormers: Vec::new(),
        ..project.clone()
    };
    let facts = facts_on(&asked, bare, built);
    // The area an object takes of the face it lies on, a dormer's own where it
    // is all on one, where that or a side is unusual.
    let unusual = |fact: &crate::edit::facts::ObjectFacts, outline: &[Point2], side: f64| {
        let (took, face) = match on_a_dormer(built, outline) {
            Some(f) => {
                let slope = f.pitch_deg.to_radians().cos().max(1e-9);
                let plan: Vec<Point2> = (f.polygon.iter())
                    .map(|q| Point2::new(q[0], q[1]))
                    .collect();
                // A window's size is that on its face.
                let took = match fact.plan_area {
                    Some(plan) if fact.outline.is_empty() => plan / slope,
                    _ => fact.slope_area?,
                };
                (took, plan_area(&plan) / slope)
            }
            None => (
                fact.slope_area?,
                bare.get(fact.part)?.faces.get(fact.face)?.area,
            ),
        };
        (side > UNUSUAL_OBJECT_SIDE || took > face * UNUSUAL_OBJECT_SHARE).then_some(took)
    };
    // On a flat roof nothing has a place on a slope; its face is level.
    let unusual_flat = |corners: &[Point2], side: f64| {
        let n = corners.len().max(1) as f64;
        let mid = Point2::new(
            corners.iter().map(|p| p.x).sum::<f64>() / n,
            corners.iter().map(|p| p.y).sum::<f64>() / n,
        );
        let took = plan_area(corners);
        let holds = |f: &&crate::result::RoofFace| {
            crate::work::tick(f.polygon.len());
            let plan: Vec<Point2> = (f.polygon.iter())
                .map(|q| Point2::new(q[0], q[1]))
                .collect();
            inside(&plan, mid)
        };
        let face = bare.iter().flat_map(|g| &g.faces).find(holds)?.area;
        (side > UNUSUAL_OBJECT_SIDE || took > face * UNUSUAL_OBJECT_SHARE).then_some(took)
    };
    let unusual_box = |fact: Option<&crate::edit::facts::ObjectFacts>, c: &Chimney, side: f64| {
        if project.flat_roof {
            unusual_flat(&c.corners, side)
        } else {
            unusual(fact?, &c.corners, side)
        }
    };
    let side = |c: &Chimney| opening_box(&c.corners).map_or(0.0, |b| b.width.max(b.depth));
    for (i, c) in project.chimneys.iter().enumerate() {
        let fact = facts.chimneys.get(i).and_then(Option::as_ref);
        if let Some(took) = unusual_box(fact, c, side(c)) {
            add!("unusual_object_size", ItemKind::Chimney, i, took);
        }
        match above_roof(built, &c.corners, c.height).map(|a| a.upper) {
            Some(above) if above <= 0.0 => {
                add!("chimney_below_roof", ItemKind::Chimney, i, -above);
            }
            Some(above) if above > MAX_CHIMNEY_ABOVE_ROOF => {
                add!("chimney_too_high", ItemKind::Chimney, i, above);
            }
            _ => {}
        }
    }
    let mut on_taller = |item, i, fact: Option<&crate::edit::facts::ObjectFacts>, at| {
        if project.parts.len() > 1
            && let Some((low, by)) = fact.and_then(|f| building_below(project, f.part, at))
        {
            add_on("object_on_taller_building", Some(low), item, i, by);
        }
    };
    for (i, w) in project.windows.iter().enumerate() {
        on_taller(
            ItemKind::Window,
            i,
            facts.windows.get(i).and_then(Option::as_ref),
            Point2::new(w.x, w.y),
        );
    }
    for (i, c) in project.roof_openings.iter().enumerate() {
        let n = c.corners.len().max(1) as f64;
        let mid = Point2::new(
            c.corners.iter().map(|p| p.x).sum::<f64>() / n,
            c.corners.iter().map(|p| p.y).sum::<f64>() / n,
        );
        let fact = facts.roof_openings.get(i).and_then(Option::as_ref);
        on_taller(ItemKind::RoofOpening, i, fact, mid);
    }
    for (i, w) in project.windows.iter().enumerate() {
        let fact = facts.windows.get(i).and_then(Option::as_ref);
        let side = w.width.max(w.height);
        let took = if project.flat_roof {
            unusual_flat(&crate::planar::window_outline(bare, w), side)
        } else {
            fact.and_then(|f| unusual(f, &f.outline, side))
        };
        if let Some(took) = took {
            add!("unusual_object_size", ItemKind::Window, i, took);
        }
    }
    // A large opening alone is no slip: an atrium.
    for (i, c) in project.roof_openings.iter().enumerate() {
        let fact = facts.roof_openings.get(i).and_then(Option::as_ref);
        if let Some(took) = unusual_box(fact, c, 0.0) {
            add!("unusual_object_size", ItemKind::RoofOpening, i, took);
        }
    }
    out
}

/// All notices of a calculated project: the unusual wall values, an
/// unusual building height (the wall bar's mark), the half-hips and
/// breaks above the ridge, the unusually long hand-drawn lines and those of
/// the objects on the roof ([`object_notices`]).
pub fn input_notices(project: &Project, geos: &[RoofGeometry]) -> Vec<InputNotice> {
    let mut out = unusual_values(project);
    for (pi, p) in project.parts.iter().enumerate() {
        if let Some(h) = p.height.filter(|&h| unusual(h, UNUSUAL_HEIGHT)) {
            out.push(InputNotice {
                kind: "unusual_building_height",
                part: Some(pi),
                line: None,
                object: None,
                edge: None,
                brk: None,
                value: h,
            });
        }
    }
    out.extend(unusual_sizes(project));
    out.extend(above_ridge_issues(project, &ridges(geos)));
    out.extend(unusual_lines(project));
    out.extend(stored_direction_changes(project));
    let objects = !(project.dormers.is_empty()
        && project.chimneys.is_empty()
        && project.windows.is_empty()
        && project.roof_openings.is_empty());
    if objects && geos.iter().any(|g| !g.faces.is_empty()) {
        // A calculation of its own: inside the caller's bound, or its own.
        let found = crate::work::calculate(|| object_notices(project, &bare_roof(project), geos));
        out.extend(found.unwrap_or_default());
    }
    out
}

fn round2(v: f64) -> f64 {
    crate::edit::round_to(v, 2)
}

/// The height a new half-hip starts at: halfway between the wall's eave
/// and the ridge, so ticking it changes the roof; without a ridge 2,5 m
/// above the eave (the wall bar's default).
pub fn half_hip_default(eave_height: f64, ridge: Option<f64>) -> f64 {
    match ridge {
        Some(r) if r > eave_height + 0.1 => round2((eave_height + r) / 2.0),
        _ => round2(eave_height + 2.5),
    }
}

/// The height a new pitch break starts at: 1,5 m above `top` (the highest
/// break so far, else the eave), but below the ridge when that would lie at
/// or above it.
pub fn break_default(top: f64, ridge: Option<f64>) -> f64 {
    let h = top + 1.5;
    match ridge {
        Some(r) if r > top + 0.1 && h >= r - AT_RIDGE => round2((top + r) / 2.0),
        _ => round2(h),
    }
}

/// Pitch of a new pitch break: the pitch below it less 20°, kept within
/// 5..85° (the wall bar's default).
pub fn break_default_pitch(below: f64) -> f64 {
    (below - 20.0).clamp(5.0, 85.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gable_job() -> Project {
        crate::examples::find("gable").unwrap().project()
    }

    #[test]
    fn a_lost_decimal_comma_in_an_overhang_is_a_notice() {
        let mut p = gable_job();
        p.parts[0].edges[0].overhang = 5.0;
        let n = unusual_values(&p);
        assert_eq!(n.len(), 1);
        assert_eq!(
            (n[0].kind, n[0].edge, n[0].value),
            ("unusual_overhang", Some(0), 5.0)
        );
        p.parts[0].edges[0].overhang = 3.0;
        assert!(
            unusual_values(&p).is_empty(),
            "3 m is the limit, not above it"
        );
    }

    /// Toolbar check C5: a hand-drawn line typed 100 000 m long (a lost
    /// decimal comma) is a notice naming the line, as a wall over 200 m
    /// is, and so is one drawn over 200 m; the roof is still calculated.
    #[test]
    fn an_unusually_long_hand_drawn_line_is_a_notice() {
        let mut p = gable_job();
        let line = |length: Option<f64>, to: f64| crate::model::ManualLine {
            a: [0.0, 0.0, 3.0],
            b: [to, 0.0, 3.0],
            code: "G".into(),
            length,
            label: String::new(),
            material: 1,
        };
        p.manual_lines = vec![
            line(Some(3.5), 4.0),
            line(Some(100_000.0), 4.0),
            line(None, 250.0),
            line(Some(200.0), 4.0),
        ];
        let geos = crate::calc::generate_project(&p);
        assert!(
            geos.iter()
                .all(|g| g.error.is_none() && !g.faces.is_empty())
        );
        let n: Vec<_> = input_notices(&p, &geos)
            .into_iter()
            .filter(|n| n.kind == "unusual_line_length")
            .collect();
        assert_eq!(
            n.iter().map(|n| (n.line, n.value)).collect::<Vec<_>>(),
            [(Some(1), 100_000.0), (Some(2), 250.0)]
        );
        assert!(n.iter().all(|n| n.part.is_none() && n.edge.is_none()));
        let v = serde_json::to_value(&n[0]).unwrap();
        assert_eq!(
            v,
            serde_json::json!({ "kind": "unusual_line_length", "line": 1, "value": 100000.0 })
        );
        assert_eq!(unusual_input(&p).len(), 2);
    }

    /// `INP-007`: 35 typed as 85 is told, once for a wall, also in a
    /// half-hip or a pitch break; a gable, an upright piece and a curve
    /// drawn in planes are not.
    #[test]
    fn a_steep_pitch_is_a_notice() {
        let steep = |f: &dyn Fn(&mut EdgeDef)| {
            let mut p = gable_job();
            f(&mut p.parts[0].edges[0]);
            unusual_values(&p)
                .iter()
                .map(|n| (n.kind, n.edge, n.brk, n.value))
                .collect::<Vec<_>>()
        };
        let brk = |height, pitch_deg| crate::model::PitchBreak { height, pitch_deg };
        let said = |brk, v| vec![("unusual_pitch", Some(0), brk, v)];
        assert_eq!(steep(&|e| e.pitch_deg = 50.0), []);
        assert_eq!(steep(&|e| e.pitch_deg = 85.0), said(None, 85.0));
        assert_eq!(steep(&|e| e.pitch_deg = 90.0), []);
        let half_hip = |e: &mut EdgeDef| {
            e.pitch_deg = 90.0;
            e.half_hip = Some(crate::model::HalfHip {
                height: 4.0,
                pitch_deg: 80.0,
            });
        };
        assert_eq!(steep(&half_hip), said(None, 80.0));
        assert_eq!(
            steep(&|e| e.breaks = vec![brk(4.0, 90.0), brk(5.0, 78.0)]),
            said(Some(1), 78.0)
        );
        assert_eq!(
            steep(&|e| {
                e.pitch_deg = 84.0;
                e.breaks = (1..5)
                    .map(|i| brk(3.0 + i as f64, 84.0 - 15.0 * i as f64))
                    .collect();
            }),
            []
        );
    }

    /// WALL-10: a half-hip of 90 degrees leaves the gable as it is.
    #[test]
    fn an_upright_half_hip_is_a_notice() {
        let mut p = gable_job();
        p.parts[0].edges[0].pitch_deg = 90.0;
        for pitch_deg in [90.0, 89.9995, 91.0] {
            p.parts[0].edges[0].half_hip = Some(crate::model::HalfHip {
                height: 4.0,
                pitch_deg,
            });
            let n = unusual_values(&p);
            let said: Vec<_> = n.iter().map(|n| (n.kind, n.edge, n.value)).collect();
            assert_eq!(said, [("unusual_pitch", Some(0), pitch_deg)]);
        }
    }

    /// A direction change has a plane of its own: a value it does not share
    /// with the wall after it is told.
    #[test]
    fn an_unusual_direction_change_is_a_notice() {
        let mut p = gable_job();
        let es = &mut p.parts[0].edges;
        es[0].pitch_deg = 85.0;
        es[0].overhang = 5.0;
        // Stored with one: no tool makes it (`INP-007`).
        es.insert(
            0,
            EdgeDef {
                direction_rad: Some(5.5),
                ..es[0].clone()
            },
        );
        // That it is one is told beside its values, once.
        let stored = |p: &Project| {
            let all = input_notices(p, &[]);
            let one = all.iter().filter(|n| n.kind == "direction_change_stored");
            one.count()
        };
        assert_eq!(stored(&p), 1);
        let said = |p: &Project| -> Vec<_> {
            (unusual_values(p).iter())
                .map(|n| (n.kind, n.edge, n.value))
                .collect()
        };
        let wall = [
            ("unusual_overhang", Some(1), 5.0),
            ("unusual_pitch", Some(1), 85.0),
        ];
        assert_eq!(said(&p), wall, "the wall's own values, once");
        p.parts[0].edges[0].pitch_deg = 80.0;
        p.parts[0].edges[0].overhang = 4.0;
        let mut both = vec![
            ("unusual_overhang", Some(0), 4.0),
            ("unusual_pitch", Some(0), 80.0),
        ];
        both.extend(wall);
        assert_eq!(said(&p), both);
        assert_eq!(stored(&p), 1);
    }

    /// `INP-007` (owner decision 2026-12-29): one notice for each building
    /// stored with walls that say a direction, at the first of them, also
    /// where the roof is too complex to calculate; not for a dormer's cheeks.
    #[test]
    fn a_stored_direction_change_is_told() {
        use crate::edit::dormers::{DormerKind, build_dormer, default_params};
        let said = |p: &Project| {
            let of = |all: Vec<InputNotice>| {
                (all.iter())
                    .filter(|n| n.kind == "direction_change_stored")
                    .map(|n| (n.part, n.edge))
                    .collect::<Vec<_>>()
            };
            let geos = crate::calc::generate_project(p);
            let calculated = of(input_notices(p, &geos));
            assert_eq!(of(unusual_input(p)), calculated, "without a roof");
            calculated
        };
        let mut p = gable_job();
        let front = default_params(DormerKind::Gable, Point2::new(4.0, 1.0), 0.0, 5.0);
        p.dormers.push(build_dormer(&front));
        let mut east = p.parts[0].clone();
        for e in &mut east.edges {
            e.start.x += 40.0;
        }
        p.parts.push(east);
        assert_eq!(said(&p), []);
        let store = |p: &mut Project, part: usize, i: usize| {
            let es = &mut p.parts[part].edges;
            let mut wall = es[i].clone();
            wall.direction_rad = Some(1.0);
            es.insert(i, wall);
        };
        store(&mut p, 1, 2);
        assert_eq!(said(&p), [(Some(1), Some(2))]);
        store(&mut p, 0, 3);
        store(&mut p, 0, 1);
        assert_eq!(said(&p), [(Some(0), Some(1)), (Some(1), Some(2))]);
    }

    /// 70 % typed as 70 degrees: told on an eave without a break; the steep
    /// lower slope of a mansard is meant.
    #[test]
    fn a_pitch_that_may_be_percent_is_a_notice() {
        let kinds = |pitch: f64, mansard: bool| {
            let mut p = gable_job();
            let e = &mut p.parts[0].edges[0];
            e.pitch_deg = pitch;
            if mansard {
                e.breaks = vec![crate::model::PitchBreak {
                    height: 5.0,
                    pitch_deg: 30.0,
                }];
            }
            let n = unusual_values(&p);
            n.iter().map(|n| n.kind).collect::<Vec<_>>()
        };
        assert_eq!(kinds(59.5, false), [""; 0]);
        assert_eq!(kinds(60.0, false), ["steep_pitch"]);
        assert_eq!(kinds(75.0, false), ["steep_pitch"]);
        assert_eq!(kinds(70.0, false), ["steep_pitch"]);
        assert_eq!(kinds(75.5, false), ["unusual_pitch"], "one of the two");
        assert_eq!(kinds(70.0, true), [""; 0]);
    }

    /// SEQ-13, SEQ-14: a house of 12 x 10 cm and one of hundreds of metres.
    #[test]
    fn a_building_far_too_small_or_large_is_a_notice() {
        let sizes = |pts: &[(f64, f64)]| {
            let mut p = Project::new("s");
            let wall =
                |&(x, y): &(f64, f64)| crate::edit::plain_edge(Point2::new(x, y), 35.0, 3.0, 0.5);
            let edges = pts.iter().map(wall).collect();
            p.parts.push(crate::model::RoofPart::new("A", edges));
            let n = unusual_sizes(&p);
            n.iter().map(|n| (n.part, n.value)).collect::<Vec<_>>()
        };
        let rect = |a: f64, b: f64| [(0.0, 0.0), (a, 0.0), (a, b), (0.0, b)];
        assert_eq!(sizes(&rect(0.12, 0.1)), [(Some(0), 0.1)]);
        assert_eq!(sizes(&rect(5.0, 0.8)), [(Some(0), 0.8)]);
        assert_eq!(sizes(&rect(5.0, 1.0)), []);
        // A wall of its own over 200 m has its notice already.
        assert_eq!(sizes(&rect(300.0, 20.0)), []);
        let long = [
            (0.0, 0.0),
            (150.0, 0.0),
            (300.0, 0.0),
            (300.0, 20.0),
            (150.0, 20.0),
            (0.0, 20.0),
        ];
        assert_eq!(sizes(&long), [(Some(0), 300.0)]);
        // Turned by 45 degrees it is as small.
        let d = 0.5f64.sqrt();
        let turned = [
            (0.0, 0.0),
            (6.0, 6.0),
            (6.0 - d / 2.0, 6.0 + d / 2.0),
            (-d / 2.0, d / 2.0),
        ];
        assert!((sizes(&turned)[0].1 - 0.5 * 2f64.sqrt() * d).abs() < 1e-9);
    }

    #[test]
    fn a_break_above_the_ridge_is_a_notice_and_one_below_is_not() {
        let mut p = gable_job();
        let geos = crate::calc::generate_project(&p);
        let ridge = ridges(&geos)[0].expect("ridge");
        p.parts[0].edges[0].breaks = vec![crate::model::PitchBreak {
            height: ridge + 0.5,
            pitch_deg: 20.0,
        }];
        let n = above_ridge_issues(&p, &[Some(ridge)]);
        assert_eq!(n.len(), 1);
        assert_eq!((n[0].kind, n[0].brk), ("break_above_ridge", Some(0)));
        p.parts[0].edges[0].breaks[0].height = ridge - 1.0;
        assert!(above_ridge_issues(&p, &[Some(ridge)]).is_empty());
    }

    #[test]
    fn an_unusual_building_height_is_a_notice_of_the_part() {
        let mut p = gable_job();
        p.parts[0].height = Some(45.0);
        let geos = crate::calc::generate_project(&p);
        let n = input_notices(&p, &geos);
        assert!(
            n.iter()
                .any(|x| x.kind == "unusual_building_height" && x.edge.is_none()),
            "{n:?}"
        );
    }

    #[test]
    fn the_defaults_stay_below_the_ridge() {
        assert_eq!(half_hip_default(3.0, Some(7.0)), 5.0);
        assert_eq!(half_hip_default(3.0, None), 5.5);
        assert_eq!(break_default(3.0, Some(10.0)), 4.5);
        assert_eq!(break_default(3.0, Some(4.0)), 3.5);
        assert_eq!(break_default_pitch(40.0), 20.0);
        assert_eq!(break_default_pitch(20.0), 5.0);
    }
    /// Audit r23 TEST-2206 (mutant F4): a break on a plain gable (no
    /// half-hip) does nothing, so it is no notice even above the ridge.
    #[test]
    fn a_break_on_a_plain_gable_is_no_notice() {
        let mut p = gable_job();
        let geos = crate::calc::generate_project(&p);
        let ridge = ridges(&geos)[0].expect("ridge");
        let g = (p.parts[0].edges.iter())
            .position(|e| gable(e) && e.half_hip.is_none() && !marker(e))
            .expect("a gable wall");
        p.parts[0].edges[g].breaks = vec![crate::model::PitchBreak {
            height: ridge + 0.5,
            pitch_deg: 20.0,
        }];
        assert!(above_ridge_issues(&p, &[Some(ridge)]).is_empty());
    }
}
