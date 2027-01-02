//! The calculation helpers of the roof definition as one operation: a
//! request (`tool` and its values) in, new values for some walls out. The
//! editor's calculation dialog (Tauri commands `roof_helper*`, through
//! `commands.rs`) and the MCP tool `roof_helper` both call [`run`], so a
//! colleague and an AI client get the same roof from the same values
//! (review ARCH-004: the editor used to carry a TypeScript copy of
//! `calc.rs`, `round.rs` and the glue below).

use serde::{Deserialize, Serialize};

use super::calc::{self as hc, BuildUpEave, ParallelField, ParallelState, Target, Triangle};
use super::probe::roof_corner_points_kinded;
use super::round::{
    Arc, ArcInput, ArcMode, MAX_ROUND_SEGMENTS, arc_for, min_radius, opposite_wall, span_between,
};
use super::{EdgePatch, Patches, apply_patches, combine};
use crate::geom::Point2;
use crate::model::{EdgeDef, Project};
use crate::result::LineKind;

/// The neighbour a hip or valley is measured against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Neighbour {
    #[default]
    Next,
    Prev,
}

/// What the two lengths of a hip or valley are measured along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HipBy {
    #[default]
    Rafters,
    Eaves,
}

/// One value typed into the 2 Parallele dialog.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParallelStep {
    pub field: ParallelField,
    pub value: f64,
}

fn yes() -> bool {
    true
}

/// A helper and its values; the wall it works on is given beside it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tool", rename_all = "snake_case")]
pub enum HelperRequest {
    /// Pitch from two of width, rafter and ridge height.
    Triangle {
        #[serde(default)]
        width: Option<f64>,
        #[serde(default)]
        rafter: Option<f64>,
        #[serde(default)]
        ridge: Option<f64>,
        #[serde(default)]
        width_includes_overhang: bool,
    },
    /// The typed values of the 2 Parallele dialog, applied in order.
    Parallel {
        target: Target,
        #[serde(default)]
        steps: Vec<ParallelStep>,
        #[serde(default = "yes")]
        width_includes_overhang: bool,
    },
    /// The plane must reach a point in space.
    Point { target: Target, point: [f64; 3] },
    /// Parallel walls take this wall's plane; `walls` default to all of
    /// them, and only the `mates` of [`context`] may be named.
    Merge {
        target: Target,
        #[serde(default)]
        walls: Option<Vec<usize>>,
    },
    /// Pitches from a hip or valley length and two rafters or eave pieces.
    Hip {
        #[serde(default)]
        neighbour: Neighbour,
        #[serde(default)]
        by: HipBy,
        hip: f64,
        first: f64,
        second: f64,
    },
    BuildUp {
        thickness: f64,
        #[serde(default)]
        eave: BuildUpEave,
    },
    /// An arc over this wall and the one facing it, from the wall's own eave
    /// height and overhang unless the dialog gives others.
    RoundRoof {
        #[serde(default)]
        eave_height: Option<f64>,
        #[serde(default)]
        overhang: Option<f64>,
        #[serde(default)]
        segments: u32,
        #[serde(default)]
        mode: ArcMode,
        #[serde(default)]
        value: f64,
    },
}

/// What a helper worked out.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct HelperOut {
    /// New values by wall, as the helper gives them (also those that equal
    /// the wall's value now). Empty when `refused` is set.
    #[serde(skip_serializing_if = "Patches::is_empty")]
    pub patches: Patches,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub triangle: Option<Triangle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opposite_edge: Option<usize>,
    /// The 2 Parallele dialog after the steps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<ParallelState>,
    /// Rafter lengths of side A and B of `state`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rafters: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arc: Option<Arc>,
    /// Why the values were not taken although they were worked out (an eave
    /// below the eave of a neighbouring gable, a triangle whose three
    /// measures disagree).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
    /// Why no wall takes the arc, which the dialog draws all the same
    /// ([`run`] refuses it).
    #[serde(skip)]
    pub too_flat: Option<String>,
}

/// The message for an eave below a neighbouring gable's.
pub const EAVE_BELOW_GABLE: &str = "the eave would end up below the eave of a neighbouring gable";

/// The code of a triangle whose rafter length is not the one its width and
/// ridge height give.
pub const RAFTER_DISAGREES: &str = "rafter_disagrees";

/// By how much three measures of one triangle may disagree, m: they are typed
/// to the centimetre.
pub const TRIANGLE_AGREES: f64 = 0.01 + 1e-9;

/// What the dialog needs to know about the wall before anything is typed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HelperContext {
    /// The wall facing this one across the part.
    pub opposite: Option<usize>,
    /// Distance to it, m (0 without one).
    pub span: f64,
    /// Where the two planes meet: plan width from this wall, and height
    /// (none where one of the two is a gable).
    pub current: Option<Meeting>,
    /// One of the two walls has pitch breaks (2 Parallele is not available).
    pub breaks: bool,
    /// Other walls parallel to this one and facing the same way.
    pub mates: Vec<usize>,
    /// End points of the roof lines other than eaves, highest first; only
    /// when asked for (it calculates the roof).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub roof_points: Option<Vec<RoofPoint>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Meeting {
    pub w: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct RoofPoint {
    pub p: [f64; 3],
    pub kind: LineKind,
}

/// [`HelperContext`] of wall `edge`; `roof_points` are those of the
/// calculated roof of `project` (asked for by the point-in-space tool).
pub fn context(
    project: &Project,
    part: usize,
    edge: usize,
    with_points: bool,
) -> Result<HelperContext, String> {
    let es = wall_list(project, part, edge)?;
    let opposite = opposite_wall(es, edge);
    let span = opposite.map_or(0.0, |o| span_between(es, edge, o));
    let current =
        opposite.and_then(|o| meeting(&es[edge], &es[o], span).map(|(w, h)| Meeting { w, h }));
    let breaks = opposite.is_some_and(|o| !es[edge].breaks.is_empty() || !es[o].breaks.is_empty());
    let roof_points = with_points.then(|| {
        let geos = crate::calc::generate_project(project);
        roof_corner_points_kinded(&geos)
            .into_iter()
            .map(|(p, kind)| RoofPoint { p, kind })
            .collect()
    });
    Ok(HelperContext {
        opposite,
        span,
        current,
        breaks,
        mates: mates(es, edge),
        roof_points,
    })
}

/// A wall with an upright pitch break at its eave has no slope to go on with.
const UPRIGHT: &str = "the roof of this wall is upright at its eave (a pitch break of 90°)";

/// Whether wall `e` is a gable without a sloped plane of its own.
fn no_plane(e: &EdgeDef) -> bool {
    e.is_gable() && e.breaks.is_empty()
}

/// [`hc::meeting`] of two walls whose planes meet in one line: none for a
/// gable, where the tangent of its 90 degrees gave a height of 1e17 m, for an
/// upright pitch break and for two level planes (OBJ-07).
fn meeting(a: &EdgeDef, b: &EdgeDef, span: f64) -> Option<(f64, f64)> {
    let level = |e: &EdgeDef| (hc::roof_height(e, span) - hc::roof_height(e, 0.0)).abs() <= 1e-9;
    if no_plane(a) || no_plane(b) || level(a) && level(b) {
        return None;
    }
    hc::meeting(a, b, span).filter(|(_, h)| h.abs() <= crate::model::MAX_COORD)
}

/// The walls that may take the plane of wall `edge`: parallel to it, facing
/// the same way and no gables; none for a gable, which has no plane.
fn mates(es: &[EdgeDef], edge: usize) -> Vec<usize> {
    if no_plane(&es[edge]) {
        return Vec::new();
    }
    let mut out = hc::same_way(es, edge);
    out.retain(|&k| k != edge);
    out
}

/// Why wall `k` cannot take the plane of wall `edge`, with the walls that can
/// (`mates`).
fn no_mate(es: &[EdgeDef], edge: usize, k: usize, mates: &[usize]) -> String {
    let (_, u, _) = hc::wall_frame(es, edge);
    let (_, v, _) = hc::wall_frame(es, k);
    let why = if es[k].is_gable() {
        "it is a gable"
    } else if u.x * v.x + u.y * v.y < -1.0 + 1e-6 {
        "it faces the other way"
    } else {
        "it is not parallel to it"
    };
    let can = if mates.is_empty() {
        format!("no other wall can be merged with wall {edge}")
    } else {
        let list: Vec<String> = mates.iter().map(usize::to_string).collect();
        format!(
            "walls that can be merged with it, only: {}",
            list.join(", ")
        )
    };
    format!("wall {k} cannot take the plane of wall {edge}: {why}; {can}")
}

/// The refusal of a helper that needs the roof plane of wall `k`.
fn gable_has_no_plane(k: usize) -> String {
    format!(
        "wall {k} is a gable, and a gable has no roof plane; use this tool on eave walls, or give the wall a pitch below 90 degrees first"
    )
}

/// Why [`arc_for`] gives no arc for `a`: the value that is wrong and what it
/// may be for this span.
fn arc_refusal(a: &ArcInput) -> String {
    if a.segments > MAX_ROUND_SEGMENTS {
        let half = arc_for(&ArcInput { segments: 0, ..*a }).map_or(90.0, |arc| half_deg(&arc));
        return format!(
            "`segments` must be 0 to {MAX_ROUND_SEGMENTS} on each side of the ridge (0 chooses them), not {}; this arc takes at most {}",
            a.segments,
            most_segments(half)
        );
    }
    let c = min_radius(a.span, a.overhang);
    let max = crate::model::MAX_COORD;
    if !(c > 0.0 && c <= max) {
        return format!(
            "`overhang` {} is out of range: half the distance of the two walls ({:.3} m) plus the overhang must be above 0 m",
            a.overhang,
            a.span / 2.0
        );
    }
    if !(a.eave_height.is_finite() && a.eave_height.abs() <= max) {
        return format!("`eave_height` must be a finite number within ±{max} m");
    }
    // Rounded so that the limits named are themselves taken.
    let least = |v: f64| (v * 1000.0 - 1e-7).ceil() / 1000.0;
    let most = |v: f64| (v * 1000.0 + 1e-7).floor() / 1000.0;
    let given = if a.value == 0.0 {
        "it is missing or 0".to_string()
    } else {
        format!("not {}", a.value)
    };
    // The flattest arc whose top piece a wall still takes ([`least_arc`]).
    let flat = least_arc(a.segments);
    if flat > 90.0 {
        return too_many_segments(a.segments, 90.0);
    }
    let half = flat.to_radians();
    let why = format!(
        "a flatter arc has a roof plane under {} degrees",
        crate::model::MIN_PITCH_DEG
    );
    let range = match a.mode {
        ArcMode::Default => return "no arc fits these two walls".into(),
        ArcMode::Radius => format!(
            "the radius of the arc, at least {} m (half the distance of the two walls plus the overhang) and at most {} m ({why})",
            least(c),
            most((c / half.sin()).min(max))
        ),
        ArcMode::Ridge => format!(
            "the height of the ridge above ground, above {} m (the eave): at least {} m ({why}) and at most {} m",
            a.eave_height,
            least(a.eave_height + c * (half / 2.0).tan()),
            most(a.eave_height + c)
        ),
        ArcMode::Length => format!(
            "the length of the whole arc from eave to eave, more than {} m: at least {} m ({why}) and at most {} m",
            super::round_to(2.0 * c, 3),
            least(2.0 * c * half / half.sin()),
            most(std::f64::consts::PI * c)
        ),
    };
    format!("`value` must be {range} for this span; {given}")
}

/// Degrees on each side of the ridge that an arc of `segments` pieces a side
/// (0: chosen by the arc, one piece where it is this flat) needs, so that its
/// top piece, which leans by half of what it turns, has a pitch a wall takes.
fn least_arc(segments: u32) -> f64 {
    2.0 * crate::model::MIN_PITCH_DEG * f64::from(segments.max(1))
}

/// Degrees `arc` turns on each side of the ridge.
fn half_deg(arc: &Arc) -> f64 {
    (arc.length / (2.0 * arc.radius)).to_degrees()
}

/// The most pieces a side that [`least_arc`] allows an arc of `half` degrees.
fn most_segments(half: f64) -> f64 {
    (half / least_arc(1) + 1e-9).floor().max(1.0)
}

fn too_many_segments(segments: u32, half: f64) -> String {
    let most = most_segments(half);
    format!(
        "`segments` must be at most {most} on each side of the ridge for this arc (0 chooses them), not {segments}: with more, its top roof plane has a pitch under {} degrees",
        crate::model::MIN_PITCH_DEG
    )
}

/// Why `arc` is no roof though it can be drawn: its top piece is flatter than a
/// wall may be. An arc that takes one piece a side is refused for its `value`,
/// one that is only cut too fine for its `segments`.
fn arc_too_flat(a: &ArcInput, arc: &Arc) -> Option<String> {
    let top = arc.breaks.last().map_or(arc.pitch_deg, |b| b.pitch_deg);
    if top >= crate::model::MIN_PITCH_DEG {
        return None;
    }
    let half = half_deg(arc);
    Some(if half < least_arc(1) {
        arc_refusal(a)
    } else {
        too_many_segments(arc.segments, half)
    })
}

fn wall_list(project: &Project, part: usize, edge: usize) -> Result<&[EdgeDef], String> {
    let es = &project
        .parts
        .get(part)
        .ok_or_else(|| {
            format!(
                "part {part} does not exist (the design has {} parts)",
                project.parts.len()
            )
        })?
        .edges;
    if edge >= es.len() {
        return Err(format!(
            "edge {edge} does not exist (the part has {} edges)",
            es.len()
        ));
    }
    Ok(es)
}

/// Works the request out for wall `edge` of part `part`, without changing
/// anything. Values that give no solution are an `Err` with the reason; a
/// parallel result the roof definition refuses (an eave below a neighbouring
/// gable) and a triangle whose three measures disagree come back with `refused` set instead, so the dialog can still show
/// the state it reached.
pub fn preview(
    project: &Project,
    part: usize,
    edge: usize,
    req: &HelperRequest,
) -> Result<HelperOut, String> {
    let es = wall_list(project, part, edge)?;
    let e = &es[edge];
    let single = |patch: EdgePatch| Patches::from([(edge, patch)]);
    let mut out = HelperOut::default();
    let patches: Patches = match req {
        HelperRequest::Triangle {
            width,
            rafter,
            ridge,
            width_includes_overhang,
        } => {
            let t = hc::triangle(e, *width, *rafter, *ridge, *width_includes_overhang)
                .ok_or("give two of width, rafter and ridge that make a triangle")?;
            out.triangle = Some(t);
            // All three given: they must agree, or a mistyped one would be
            // dropped without a word (UI-04).
            let agrees = |r: f64| (r - t.rafter).abs() <= TRIANGLE_AGREES;
            match rafter {
                Some(r) if width.is_some() && ridge.is_some() && !agrees(*r) => {
                    out.refused = Some(format!(
                        "{RAFTER_DISAGREES}: the width and the ridge height give a rafter of {:.2} m, not {r:.2} m; correct one of the three or leave it out",
                        t.rafter
                    ));
                    Patches::new()
                }
                _ => single(hc::triangle_patch(e, t.pitch_deg)),
            }
        }
        HelperRequest::Parallel {
            target,
            steps,
            width_includes_overhang,
        } => {
            let opp = opposite_wall(es, edge).ok_or("this wall has no facing wall")?;
            if !e.breaks.is_empty() || !es[opp].breaks.is_empty() {
                return Err("not available on walls with pitch breaks".into());
            }
            if let Some(&k) = [edge, opp].iter().find(|&&k| no_plane(&es[k])) {
                return Err(gable_has_no_plane(k));
            }
            let span = span_between(es, edge, opp);
            let (w, h) = meeting(e, &es[opp], span).ok_or("the two planes do not meet")?;
            let mut st = hc::parallel_start(e, &es[opp], span, w, h);
            for (k, s) in steps.iter().enumerate() {
                st = hc::parallel_edit(&st, s.field, s.value, *target, *width_includes_overhang)
                    .ok_or_else(|| format!("step {k}: no solution for this value"))?;
            }
            out.opposite_edge = Some(opp);
            out.rafters = Some([
                hc::parallel_rafter(&st, true),
                hc::parallel_rafter(&st, false),
            ]);
            let patches = if *target == Target::Position {
                combine([
                    &hc::move_wall(es, edge, st.shift_a),
                    &hc::move_wall(es, opp, st.shift_b),
                ])
            } else {
                let (pa, pb) = hc::parallel_patches(&st, *target);
                if *target == Target::Eave
                    && (hc::eave_below_gable(es, edge, pa.eave_height.unwrap_or(0.0))
                        || hc::eave_below_gable(es, opp, pb.eave_height.unwrap_or(0.0)))
                {
                    out.refused = Some(EAVE_BELOW_GABLE.into());
                    Patches::new()
                } else {
                    Patches::from([(edge, pa), (opp, pb)])
                }
            };
            out.state = Some(st);
            patches
        }
        HelperRequest::Point { target, point: q } => {
            if !q.iter().all(|v| v.is_finite()) {
                return Err("the point must be finite".into());
            }
            let d = hc::inward(es, edge, Point2::new(q[0], q[1]));
            if *target == Target::Position {
                let sh = hc::shift_for(e, d, q[2]).ok_or("no wall position reaches that point")?;
                hc::move_wall(es, edge, sh)
            } else {
                single(
                    hc::solve(e, d, q[2], *target)
                        .ok_or("no plane of this wall reaches that point")?,
                )
            }
        }
        HelperRequest::Merge { target, walls } => {
            let can = mates(es, edge);
            let walls: Vec<usize> = walls.clone().unwrap_or_else(|| can.clone());
            if let Some(k) = walls.iter().find(|&&k| k >= es.len()) {
                return Err(format!("wall {k} does not exist"));
            }
            if no_plane(e) {
                return Err(gable_has_no_plane(edge));
            }
            // Any other wall would be turned to this pitch and moved, or its
            // eave lifted, without lying in the plane (OBJ-04).
            if let Some(&k) = walls.iter().find(|&&k| k != edge && !can.contains(&k)) {
                return Err(no_mate(es, edge, k, &can));
            }
            match target {
                Target::Pitch => return Err("merge solves for eave, overhang or position".into()),
                _ if hc::upright_at_eave(e) => return Err(UPRIGHT.into()),
                Target::Position => {
                    hc::merge_by_moving(es, edge, &walls).ok_or("this wall has no slope")?
                }
                // The overhang is a height divided by the slope.
                Target::Overhang if e.pitch_deg.to_radians().tan().abs() < 1e-9 => {
                    return Err("this wall has no slope".into());
                }
                t => hc::merge_onto(es, edge, &walls, *t),
            }
        }
        HelperRequest::Hip {
            neighbour,
            by,
            hip,
            first,
            second,
        } => {
            let n = es.len();
            let other = match neighbour {
                Neighbour::Prev => (edge + n - 1) % n,
                Neighbour::Next => (edge + 1) % n,
            };
            let f = if *by == HipBy::Eaves {
                hc::hip_pitches_from_eaves
            } else {
                hc::hip_pitches
            };
            f(es, edge, other, *hip, *first, *second).ok_or(
                "no pitches fit these lengths (both walls need a slope and the same eave height)",
            )?
        }
        HelperRequest::BuildUp { .. } if !e.is_gable() && hc::upright_at_eave(e) => {
            return Err(UPRIGHT.into());
        }
        HelperRequest::BuildUp { thickness, eave } => {
            single(hc::build_up(e, *thickness, *eave).ok_or("not possible on this wall")?)
        }
        HelperRequest::RoundRoof {
            eave_height,
            overhang,
            segments,
            mode,
            value,
        } => {
            let opp = opposite_wall(es, edge).ok_or("this wall has no facing wall")?;
            let eave = eave_height.unwrap_or(e.eave_height);
            let over = overhang.unwrap_or(e.overhang);
            let input = ArcInput {
                span: span_between(es, edge, opp),
                overhang: over,
                eave_height: eave,
                segments: *segments,
                mode: *mode,
                value: *value,
            };
            let arc = arc_for(&input).ok_or_else(|| arc_refusal(&input))?;
            out.too_flat = arc_too_flat(&input, &arc);
            let patch = round_patch(&arc, eave, over);
            out.opposite_edge = Some(opp);
            let patches = Patches::from([(edge, patch.clone()), (opp, patch)]);
            out.arc = Some(arc);
            patches
        }
    };
    out.patches = patches;
    Ok(out)
}

/// [`preview`] for callers that take nothing short of a result (MCP): a
/// refused parallel result is an error, and so is an arc with a roof plane no
/// wall takes, which the dialog still draws.
pub fn run(
    project: &Project,
    part: usize,
    edge: usize,
    req: &HelperRequest,
) -> Result<HelperOut, String> {
    let out = preview(project, part, edge, req)?;
    match out.refused.clone().or_else(|| out.too_flat.clone()) {
        Some(why) => Err(why),
        None => Ok(out),
    }
}

/// The values the round-roof helper gives a wall: the arc's pitch and
/// breaks, the given eave height and overhang, and no half-hip.
pub fn round_patch(arc: &Arc, eave_height: f64, overhang: f64) -> EdgePatch {
    EdgePatch {
        pitch_deg: Some(arc.pitch_deg),
        eave_height: Some(eave_height),
        overhang: Some(overhang),
        breaks: Some(arc.breaks.clone()),
        half_hip: Some(None),
        ..EdgePatch::default()
    }
}

/// Applies `patches` to part `part`. A building without a height of its own
/// keeps the one it shows when an eave height changes (`freeze_height`).
/// Returns the patches that changed something.
pub fn apply_to_part(project: &mut Project, part: usize, patches: &Patches) -> Patches {
    let Some(p) = project.parts.get_mut(part) else {
        return Patches::new();
    };
    if patches.values().any(|q| q.eave_height.is_some()) {
        p.freeze_height();
    }
    apply_patches(&mut p.edges, patches)
}

/// The patches without the fields that would not change the walls.
pub fn changes_of(edges: &[EdgeDef], patches: &Patches) -> Patches {
    patches
        .iter()
        .filter_map(|(&k, patch)| {
            let c = patch.changes(edges.get(k)?);
            (!c.is_empty()).then_some((k, c))
        })
        .collect()
}

/// Refuses helper values no wall bar field takes (a hip helper's 90°
/// pitch, a build-up of 57 km of overhang): `applied` are the patches
/// [`apply_to_part`] made on `project`, `before` the part's walls before
/// (ARCH-003). Used by the dialog's OK ([`apply`]) and MCP `roof_helper`.
pub fn check_applied(
    before: &[EdgeDef],
    project: &Project,
    part: usize,
    applied: &Patches,
) -> Result<(), String> {
    let Some(p) = project.parts.get(part) else {
        return Ok(());
    };
    super::check_wall_values(before, &p.edges, applied.keys().copied())
        .map_err(|m| format!("the helper gives values a wall does not take ({m}); check the lengths typed (m against cm or mm)"))
}

/// Works the request out and applies it (the MCP tool with `apply`, the
/// dialog's OK). `Err` when it has no solution or gives the same values.
pub fn apply(
    project: &mut Project,
    part: usize,
    edge: usize,
    req: &HelperRequest,
) -> Result<HelperOut, String> {
    let out = run(project, part, edge, req)?;
    let before = project
        .parts
        .get(part)
        .map(|p| p.edges.clone())
        .unwrap_or_default();
    let applied = apply_to_part(project, part, &out.patches);
    if applied.is_empty() {
        return Err("the walls already have these values".into());
    }
    check_applied(&before, project, part, &applied)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::plain_edge;
    use crate::model::RoofPart;

    /// 10 × 8 gable roof, eave 3.0, overhang 0.5, pitch 40° (DACAD's cases).
    fn gable() -> Project {
        let wall = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, 3.0, 0.5);
        let mut p = Project::new("helper");
        p.parts.push(RoofPart {
            name: "A".into(),
            height: None,
            drawn_to: 0.0,
            edges: vec![
                wall(0.0, 0.0, 40.0),
                wall(10.0, 0.0, 90.0),
                wall(10.0, 8.0, 40.0),
                wall(0.0, 8.0, 90.0),
            ],
        });
        p
    }

    fn parallel(target: Target, field: ParallelField, value: f64) -> HelperRequest {
        HelperRequest::Parallel {
            target,
            steps: vec![ParallelStep { field, value }],
            width_includes_overhang: true,
        }
    }

    #[test]
    fn the_request_reads_as_the_dialog_and_mcp_send_it() {
        let r: HelperRequest = serde_json::from_value(serde_json::json!({
            "tool": "parallel", "target": "eave",
            "steps": [{ "field": "width_a", "value": 4.0 }],
        }))
        .unwrap();
        assert_eq!(r, parallel(Target::Eave, ParallelField::WidthA, 4.0));
        let r: HelperRequest =
            serde_json::from_value(serde_json::json!({ "tool": "build_up", "thickness": 0.2 }))
                .unwrap();
        assert_eq!(
            r,
            HelperRequest::BuildUp {
                thickness: 0.2,
                eave: BuildUpEave::Normal
            }
        );
        assert!(
            serde_json::from_value::<HelperRequest>(serde_json::json!({ "tool": "nope" })).is_err()
        );
    }

    #[test]
    fn a_triangle_gives_the_pitch_and_its_patch() {
        let p = gable();
        let req = HelperRequest::Triangle {
            width: Some(4.0),
            rafter: None,
            ridge: Some(6.0),
            width_includes_overhang: false,
        };
        let out = preview(&p, 0, 0, &req).unwrap();
        let pitch = out.patches[&0].pitch_deg.unwrap();
        assert!((pitch - 33.6901).abs() < 1e-4, "{pitch}");
        assert_eq!(out.triangle.unwrap().pitch_deg, pitch);
        // Not enough values: a reason, not a panic.
        let none = HelperRequest::Triangle {
            width: Some(4.0),
            rafter: None,
            ridge: None,
            width_includes_overhang: false,
        };
        assert!(preview(&p, 0, 0, &none).is_err());
    }

    #[test]
    fn three_measures_of_a_triangle_must_agree() {
        // 4 m plus the overhang and the ridge at 9 m: the rafter follows.
        let p = gable();
        let ask = |rafter: Option<f64>| HelperRequest::Triangle {
            width: Some(4.0),
            rafter,
            ridge: Some(9.0),
            width_includes_overhang: true,
        };
        let rise = 9.0 - p.parts[0].edges[0].eave_height;
        let rafter = 4f64.hypot(rise);
        let two = preview(&p, 0, 0, &ask(None)).unwrap();
        // Typed to the centimetre it agrees and changes nothing.
        let typed = (rafter * 100.0).round() / 100.0;
        assert_eq!(preview(&p, 0, 0, &ask(Some(typed))).unwrap(), two);
        // Another one is refused by name, and the one that fits is given.
        let out = preview(&p, 0, 0, &ask(Some(5.0))).unwrap();
        assert!(out.patches.is_empty());
        assert!((out.triangle.unwrap().rafter - rafter).abs() < 1e-9);
        let why = out.refused.unwrap();
        assert!(why.starts_with(RAFTER_DISAGREES), "{why}");
        assert!(why.contains(&format!("{rafter:.2} m, not 5.00 m")), "{why}");
        assert_eq!(run(&p, 0, 0, &ask(Some(5.0))).unwrap_err(), why);
        assert!(run(&p, 0, 0, &ask(Some(f64::NAN))).is_err());
    }

    #[test]
    fn an_eave_below_the_gables_is_worked_out_but_refused() {
        // DACAD case Eb: the dialog still shows the state, MCP gets an error.
        let p = gable();
        let req = parallel(Target::Eave, ParallelField::WidthA, 4.0);
        let out = preview(&p, 0, 0, &req).unwrap();
        assert_eq!(out.refused.as_deref(), Some(EAVE_BELOW_GABLE));
        assert!(out.patches.is_empty() && out.state.is_some() && out.rafters.is_some());
        assert_eq!(run(&p, 0, 0, &req).unwrap_err(), EAVE_BELOW_GABLE);
    }

    #[test]
    fn a_parallel_step_without_solution_names_the_step() {
        let p = gable();
        let req = parallel(Target::Pitch, ParallelField::WidthA, 99.0);
        assert!(preview(&p, 0, 0, &req).unwrap_err().contains("step 0"));
    }

    #[test]
    fn the_context_names_the_facing_wall_and_the_walls_that_join() {
        let p = gable();
        let c = context(&p, 0, 0, false).unwrap();
        assert_eq!(c.opposite, Some(2));
        assert!((c.span - 8.0).abs() < 1e-9);
        assert!(c.current.is_some() && !c.breaks && c.mates.is_empty() && c.roof_points.is_none());
        let c = context(&p, 0, 0, true).unwrap();
        let pts = c.roof_points.unwrap();
        assert!(!pts.is_empty());
        assert!(
            pts.windows(2).all(|w| w[0].p[2] >= w[1].p[2]),
            "highest first"
        );
        assert!(pts.iter().all(|q| q.kind != LineKind::Eave));
    }

    #[test]
    fn bad_indices_are_refused_not_indexed() {
        let p = gable();
        assert!(context(&p, 3, 0, false).is_err());
        assert!(context(&p, 0, 4, false).is_err());
        let merge = |walls| HelperRequest::Merge {
            target: Target::Eave,
            walls: Some(walls),
        };
        assert!(
            preview(&p, 0, 0, &merge(vec![2, 99]))
                .unwrap_err()
                .contains("99")
        );
        assert!(
            preview(&p, 0, 0, &merge(vec![2]))
                .unwrap_err()
                .contains("wall 2")
        );
    }

    #[test]
    fn applying_sets_the_walls_and_keeps_the_building_height() {
        let mut p = gable();
        let req = HelperRequest::BuildUp {
            thickness: 0.2,
            eave: BuildUpEave::Normal,
        };
        let before = p.parts[0].building_height();
        apply(&mut p, 0, 0, &req).unwrap();
        let e = &p.parts[0].edges[0];
        assert!((e.eave_height - 3.1532).abs() < 1e-4 && (e.overhang - 0.6286).abs() < 1e-4);
        assert_eq!(p.parts[0].height, before, "an eave edit freezes the height");
        // The same values again change nothing: no result.
        let mut q = p.clone();
        assert!(
            apply(&mut q, 0, 0, &req).is_ok(),
            "a second build-up adds again"
        );
        let same = HelperRequest::Triangle {
            width: Some(4.0),
            rafter: None,
            ridge: Some(6.0),
            width_includes_overhang: false,
        };
        let mut r = gable();
        r.parts[0].edges[0].pitch_deg = 33.6901;
        assert!(apply(&mut r, 0, 0, &same).is_err());
    }

    #[test]
    fn the_round_roof_takes_the_dialogs_eave_and_overhang() {
        let p = gable();
        let req = HelperRequest::RoundRoof {
            eave_height: Some(3.5),
            overhang: Some(0.25),
            segments: 0,
            mode: ArcMode::Default,
            value: 0.0,
        };
        let out = preview(&p, 0, 0, &req).unwrap();
        assert_eq!(out.opposite_edge, Some(2));
        let (a, b) = (&out.patches[&0], &out.patches[&2]);
        assert_eq!(a, b);
        assert_eq!((a.eave_height, a.overhang), (Some(3.5), Some(0.25)));
        assert_eq!(a.half_hip, Some(None));
        assert_eq!(
            a.breaks.as_ref().map(Vec::len),
            Some(out.arc.unwrap().breaks.len())
        );
    }
}
