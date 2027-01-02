//! The bodies of the desktop app's calculation commands (`calc`,
//! `calc_breakdown`, `take_snapshot` in `app/src-tauri/src/lib.rs`), shared
//! with the browser preview's bridge (`examples/ui_bridge.rs`) so the end-to-end
//! tests run the code the shipped app runs, and tested here: the app crate
//! needs WebKitGTK and is not built in the Linux CI container (TEST-008).
//!
//! Errors carry the stable code the UI translates (`app/src/lib/errors.ts`).

use serde::Serialize;
use serde_json::Value;

use crate::edit::follow::WallMap;
use crate::edit::onroof::Misplaced;
use crate::{Project, snapshot};

/// Why a command refused: the code of [`Project::check_input`]
/// (`too_many`: more parts, walls or objects than the limits allow;
/// `out_of_range`: a number of the project is out of range), `too_complex`
/// (the calculation needs more work than [`crate::work::limit`]) or
/// `internal` (the roof kernel failed), with the English detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommandError {
    pub code: &'static str,
    pub detail: String,
}

impl CommandError {
    fn input(e: crate::model::InputError) -> Self {
        Self {
            code: e.code,
            detail: e.message,
        }
    }
    fn out_of_range(detail: String) -> Self {
        Self {
            code: "out_of_range",
            detail,
        }
    }
    fn internal(detail: String) -> Self {
        Self {
            code: "internal",
            detail,
        }
    }
    fn refusal(r: crate::work::Refusal) -> Self {
        match r {
            crate::work::Refusal::TooComplex => Self {
                code: crate::work::CODE,
                detail: crate::work::TOO_COMPLEX.into(),
            },
            crate::work::Refusal::Failed(d) => Self::internal(d),
        }
    }
}

/// Runs a calculation of the whole job as every command does: bounded in
/// work ([`crate::work`], `too_complex`) and with a panic as `internal`.
fn calculating<T>(f: impl FnOnce() -> T) -> Result<T, CommandError> {
    crate::work::calculate(f).map_err(CommandError::refusal)
}

/// The roofs of every part (`calc::generate_project`) with the guards
/// of [`calc`], for a caller that formats them itself (the CLI).
pub fn generate(project: &Project) -> Result<Vec<crate::result::RoofGeometry>, CommandError> {
    check_input(project)?;
    calculating(|| crate::calc::generate_project(project))
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

/// Roof geometry and quantities for every part, plus totals, what kept
/// parts from being calculated, and the stored result's status. Out-of-range
/// input and a kernel panic are errors, never a crash.
pub fn calc(project: &Project) -> Result<Value, CommandError> {
    check_input(project)?;
    // One calculation for the report and the stored result's status.
    let (mut v, status) = calculating(|| {
        let geos = crate::calc::generate_project(project);
        (
            crate::report::calc_of(project, &geos),
            snapshot::status_of(&geos, project),
        )
    })?;
    v["stored_result"] = serde_json::to_value(status).unwrap_or(Value::Null);
    Ok(v)
}

/// How every face area and line length was calculated, step by step, with
/// the same guards as [`calc`].
pub fn calc_breakdown(project: &Project) -> Result<Value, CommandError> {
    check_input(project)?;
    let b = calculating(|| crate::breakdown::breakdown(project))?;
    Ok(serde_json::to_value(b).unwrap_or(Value::Null))
}

/// The current result, to store as the job's result.
pub fn take_snapshot(project: &Project) -> Result<snapshot::ResultSnapshot, CommandError> {
    check_input(project)?;
    calculating(|| snapshot::take_checked(project))?.map_err(no_figures)
}

/// Why a job's figures cannot be stored or exported (`DATA-006`), with its
/// code.
fn no_figures(e: snapshot::Refused) -> CommandError {
    match e {
        snapshot::Refused::OutOfRange(d) => CommandError::out_of_range(d),
        snapshot::Refused::Internal(d) => CommandError::internal(d),
        snapshot::Refused::NotCalculated(detail) => CommandError {
            code: "not_calculated",
            detail,
        },
        snapshot::Refused::NoBuilding => CommandError {
            code: "no_building",
            detail: snapshot::Refused::NoBuilding.to_string(),
        },
        snapshot::Refused::TooComplex => CommandError::refusal(crate::work::Refusal::TooComplex),
        snapshot::Refused::CutExceedsFace(detail) => CommandError {
            code: "cut_exceeds_face",
            detail,
        },
        e @ snapshot::Refused::TooLarge(_) => CommandError {
            code: "figures_too_large",
            detail: e.to_string(),
        },
    }
}

/// The roof windows that do not fit their roof face (`edit::check_windows`),
/// `null` when all fit, with the same guards as [`calc`].
pub fn check_windows(project: &Project) -> Result<Value, CommandError> {
    check_input(project)?;
    let bad = calculating(|| crate::edit::check_windows(project).err())?;
    Ok(serde_json::to_value(bad).unwrap_or(Value::Null))
}

/// [`check_windows`] of the edit from `before` to `after`
/// (`edit::check_new_oversize_windows`): a window the job held too large
/// stands in the way of no other one.
pub fn check_window_edit(before: &Project, after: &Project) -> Result<Value, CommandError> {
    check_input(before)?;
    check_input(after)?;
    let bad = calculating(|| crate::edit::check_new_oversize_windows(Some(before), after).err())?;
    Ok(serde_json::to_value(bad).unwrap_or(Value::Null))
}

/// The first window, chimney or roof opening that the edit from `before`
/// to `after` puts off the roof, or the first object it puts in the place of
/// another one (with `over`, the other; `INP-005`): `edit::onroof::misplaced`,
/// `null` when none, with the same guards as [`calc`]. The editor asks before
/// it stores a placed, moved, copied, turned or typed object, and while one
/// is dragged, to draw it as refused.
pub fn object_off_roof(before: &Project, after: &Project) -> Result<Value, CommandError> {
    check_input(before)?;
    check_input(after)?;
    let off = calculating(|| crate::edit::onroof::misplaced(Some(before), after))?;
    Ok(serde_json::to_value(off).unwrap_or(Value::Null))
}

/// The first dormer, chimney or opening the edit from `before` to `after`
/// gives a value no roof has (`edit::values::bad_value`, `INP-007`), as
/// `{kind, index, code, why}`, `null` when none, with the same guards as
/// [`calc`]. The editor asks before it stores a moved, turned, copied or
/// typed object, and while one is dragged, as with [`object_off_roof`].
pub fn object_bad_value(before: &Project, after: &Project) -> Result<Value, CommandError> {
    check_input(before)?;
    check_input(after)?;
    let bad = calculating(|| crate::edit::values::bad_value(&[before], after))?;
    Ok(serde_json::to_value(bad).unwrap_or(Value::Null))
}

/// The roof under dormer `index` (`edit::dormers::host_slope`): height and
/// slope at the middle of its front, `null` off the roof, with the same
/// guards as [`calc`]. The editor's dormer dialog derives its section from it.
pub fn dormer_host(project: &Project, index: usize) -> Result<Value, CommandError> {
    check_input(project)?;
    let host = calculating(|| crate::edit::dormers::host_slope(project, index))?;
    Ok(serde_json::to_value(host).unwrap_or(Value::Null))
}

/// The roof check of `project` for the app ([`crate::roofcheck`]): the
/// calculation, the recorded evidence and the job's `attachments`. The app
/// reads no drawing, so the drawing items answer `cannot_check` /
/// `drawing_not_read_here`. Calculated with the guards of [`calc`]: a job
/// too complex or out of range is a `not_calculated` item, never an error;
/// a panic in the check is one too.
pub fn roof_check(project: &Project, attachments: &[crate::store::Attachment]) -> Value {
    roof_check_listed(project, Some(attachments))
}

/// [`roof_check`] with the job's files as listed, `None` when they could
/// not be listed (`Store::try_attachments` failed, ERR-003).
pub fn roof_check_listed(
    project: &Project,
    attachments: Option<&[crate::store::Attachment]>,
) -> Value {
    use crate::roofcheck::{SheetLines, run_listed};
    const HERE: &str = "drawing_not_read_here";
    let roofs = generate(project);
    let sheets: Vec<_> = crate::roofcheck::drawing::registered_roof_plans(project)
        .into_iter()
        .map(|(i, fit)| (i, fit, SheetLines::Unavailable(HERE)))
        .collect();
    let answer = crate::model::guarded(|| run_listed(project, &roofs, attachments, &sheets, HERE))
        .or_else(|detail| {
            let failed = Err(CommandError::internal(detail));
            crate::model::guarded(|| run_listed(project, &failed, attachments, &[], HERE))
        });
    match answer {
        Ok(a) => serde_json::to_value(a).unwrap_or(Value::Null),
        Err(detail) => serde_json::json!({
            "status": "cannot_check",
            "counts": { "ok": 0, "warning": 0, "cannot_check": 1, "unsure": 0 },
            "checked": { "calculation": false, "evidence": false, "sheets": [] },
            "design_digest": snapshot::input_digest(project),
            "items": [{ "code": "not_calculated", "group": "calc", "status": "cannot_check",
                        "reason": "not_calculated", "detail": detail }],
            "truncated": false,
        }),
    }
}

/// Whether dormer `index` of `project` can be saved as it is
/// (`edit::dormers::check_edit` on the roof under its front): `Ok` or the
/// code `dormer_pitch` / `dormer_segments` / `dormer_width` /
/// `dormer_overhang` / `dormer_half_hip` / `dormer_below_roof` /
/// `dormer_direction` / `dormer_too_high` / `dormer_in_tower`, or what the save of the edit would refuse
/// (`objects_overlap`, `object_off_roof`, …), with the English reason. The
/// editor's dormer bar and dialog ask it before they store a value, as MCP
/// `add_dormer` / `update_dormer` do (MATH-001, MATH-003).
pub fn check_dormer(project: &Project, index: usize) -> Result<(), CommandError> {
    check_dormer_edit(None, project, index)
}

/// [`check_dormer`] for an edit of the job `before`: a dormer whose overlap
/// with a tower's shaft the job already had, and the edit does not make
/// bigger, is not refused (audit r23 HUNT-2202, owner decision 2).
pub fn check_dormer_edit(
    before: Option<&Project>,
    project: &Project,
    index: usize,
) -> Result<(), CommandError> {
    check_input(project)?;
    if let Some(b) = before {
        check_input(b)?;
    }
    let Some(d) = project.dormers.get(index) else {
        return Err(CommandError::out_of_range(format!(
            "dormer {index} does not exist"
        )));
    };
    let params = crate::edit::dormers::parse_dormer(d);
    // One it was already is judged by what the edit does to it (`INP-007`).
    let was = before.and_then(|b| b.dormers.get(index));
    // A whole-job calculation, bounded as in `dormer_host` (ARCH-106).
    calculating(|| {
        let geos = crate::edit::dormers::host_roof(project);
        crate::edit::dormers::check_edit((project, &geos), was, (d, &params))
    })?
    .map_err(|(code, detail)| CommandError { code, detail })?;
    // A dormer running into a tower's shaft is refused (Jakub, 2026-11-30,
    // audit r22 UX-2102), as the save and MCP writes refuse it.
    if let Some((tower, area)) =
        calculating(|| crate::edit::onroof::dormer_into_shaft(before, project, index))?
    {
        return Err(CommandError {
            code: "dormer_in_tower",
            detail: format!(
                "the dormer would run {area:.2} m² into the shaft of tower {tower}; move it or make it narrower"
            ),
        });
    }
    // Then the whole edit as its save judges it, with the objects the dormer
    // carries (`INP-005`): nothing is stored that cannot be saved.
    // A new dormer is judged against the job without it, so an overlap the
    // job has elsewhere is not found in its place.
    let without = before.is_none().then(|| {
        let mut p = project.clone();
        p.dormers.remove(index);
        p
    });
    check_write(before.or(without.as_ref()), project).map_err(|e| {
        // The object rules name themselves in the reason.
        let named = [
            "objects_overlap",
            "object_off_roof",
            "tower_over_object",
            "dormer_below_roof",
            "dormer_direction",
            "dormer_too_high",
            "dormer_overhang",
            "dormer_width",
            "dormer_half_hip",
            "dormer_pitch",
            "dormer_segments",
        ];
        let code = named.into_iter().find(|c| e.detail.starts_with(c));
        CommandError {
            code: code.unwrap_or(e.code),
            ..e
        }
    })
}

/// Where object `it` sits on its roof face (`edit::position::placement`),
/// `None` when it does not exist or stands on no face, with the same guards
/// as [`calc`]: the editor's dormer dialog asks it on every change, so a job
/// too complex to calculate answers `too_complex` instead of keeping a
/// thread busy for minutes (audit 2026-11-24 HUNT-2001). An object that
/// does not exist answers at once, before the roof is calculated.
pub fn item_placement(
    project: &Project,
    it: crate::edit::transform::ItemRef,
) -> Result<Option<crate::edit::position::Placement>, CommandError> {
    check_input(project)?;
    if crate::edit::position::check_item(project, it).is_err() {
        return Ok(None);
    }
    calculating(|| crate::edit::position::placement(project, it))
}

/// The editor's distance fields (`edit::position::place`, MCP `place_item`):
/// `project` with object `it` moved to the distances given, `refused` with
/// the reason, with the guards of [`calc`] (HUNT-2001). The arguments are
/// checked before the roof is calculated; the project is changed only when
/// the move succeeds.
pub fn place_item(
    project: &Project,
    it: crate::edit::transform::ItemRef,
    from_eave: Option<f64>,
    from_left: Option<f64>,
    from_right: Option<f64>,
) -> Result<Project, CommandError> {
    check_input(project)?;
    crate::edit::position::check_place(project, it, from_eave, from_left, from_right)
        .map_err(refused)?;
    let mut moved = project.clone();
    calculating(|| crate::edit::position::place(&mut moved, it, from_eave, from_left, from_right))?
        .map_err(refused)?;
    Ok(moved)
}

/// Completes the editor's edit from `before` to `project` that moved, turned
/// or copied dormer `from` (`to` its number after): what lies on its own roof
/// goes with it (`edit::carry::carry`, as in the MCP tools). `{project,
/// carried}`, `carried` the objects moved or made, by their numbers after.
pub fn carry_dormer(
    before: &Project,
    project: &Project,
    from: usize,
    to: usize,
) -> Result<Value, CommandError> {
    check_input(before)?;
    check_input(project)?;
    if from >= before.dormers.len() || to >= project.dormers.len() {
        return Err(CommandError::out_of_range(format!(
            "dormer {from} or {to} does not exist"
        )));
    }
    let mut next = project.clone();
    let carried = calculating(|| crate::edit::carry::carry(before, &mut next, &[(from, to)], &[]))?;
    Ok(serde_json::json!({ "project": next, "carried": carried }))
}

/// A request the edit operation refused or found no solution for: the UI
/// shows its own message, `detail` is the English reason.
fn refused(detail: String) -> CommandError {
    CommandError {
        code: "refused",
        detail,
    }
}

/// What the calculation dialog shows of a helper: the new values by wall
/// (only the fields that differ from the walls now), whether the values give
/// the walls' current state, and the intermediate figures.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HelperPreview {
    pub patches: crate::edit::Patches,
    /// The helper found values and they equal what the walls have now.
    pub unchanged: bool,
    #[serde(flatten)]
    pub out: crate::edit::helper::HelperOut,
}

/// What the calculation dialog needs to know about a wall
/// (`edit::helper::context`), with the same guards as [`calc`].
pub fn roof_helper_context(
    project: &Project,
    part: usize,
    edge: usize,
    with_points: bool,
) -> Result<Value, CommandError> {
    check_input(project)?;
    let c = calculating(|| crate::edit::helper::context(project, part, edge, with_points))?
        .map_err(refused)?;
    Ok(serde_json::to_value(c).unwrap_or(Value::Null))
}

/// The helper's result for the dialog's live figures
/// (`edit::helper::preview`); nothing is changed. A request without a
/// solution is `refused` with the reason.
pub fn roof_helper_preview(
    project: &Project,
    part: usize,
    edge: usize,
    req: &crate::edit::helper::HelperRequest,
) -> Result<Value, CommandError> {
    check_input(project)?;
    let r = calculating(|| {
        let mut out = crate::edit::helper::preview(project, part, edge, req)?;
        let raw = std::mem::take(&mut out.patches);
        let patches = project
            .parts
            .get(part)
            .map(|p| crate::edit::helper::changes_of(&p.edges, &raw))
            .unwrap_or_default();
        let unchanged = !raw.is_empty() && patches.is_empty();
        Ok::<_, String>(HelperPreview {
            patches,
            unchanged,
            out,
        })
    })?
    .map_err(refused)?;
    Ok(serde_json::to_value(r).unwrap_or(Value::Null))
}

/// The dialog's OK: the project with the helper's values applied
/// (`edit::helper::apply`, as MCP `roof_helper` with `apply`). The result is
/// checked against the input limits before it goes back.
pub fn roof_helper_apply(
    project: &Project,
    part: usize,
    edge: usize,
    req: &crate::edit::helper::HelperRequest,
) -> Result<Project, CommandError> {
    check_input(project)?;
    let mut next = project.clone();
    crate::model::guarded(|| crate::edit::helper::apply(&mut next, part, edge, req))
        .map_err(CommandError::internal)?
        .map_err(refused)?;
    check_input(&next)?;
    Ok(next)
}

/// The round-roof dialog's figures for the values typed in
/// (`edit::round::arc_for`): the arc (`null` when the value is out of range
/// for the span), DACAD's
/// default arc for the same span, overhang and eave height (what a new mode
/// starts from), and the smallest radius.
pub fn round_arc(input: &crate::edit::round::ArcInput) -> Result<Value, CommandError> {
    use crate::edit::round::{ArcInput, ArcMode, arc_for, min_radius};
    let bounded = |v: f64| v.is_finite() && v.abs() <= crate::model::MAX_COORD;
    if !(bounded(input.span) && bounded(input.overhang) && bounded(input.eave_height)) {
        return Err(CommandError::out_of_range(
            "span, overhang or eave height out of range".into(),
        ));
    }
    let (arc, default) = crate::model::guarded(|| {
        let default = ArcInput {
            segments: 0,
            mode: ArcMode::Default,
            value: 0.0,
            ..*input
        };
        (arc_for(input), arc_for(&default))
    })
    .map_err(CommandError::internal)?;
    Ok(serde_json::json!({
        "arc": arc,
        "default_arc": default,
        "min_radius": min_radius(input.span, input.overhang),
    }))
}

/// An editor operation on shapes alone (no roof to calculate): what the
/// object bar and the plan tools ask the core for. The same functions back
/// the MCP tools `update_opening`, `set_openings` and the face area in
/// `get_project`.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum GeometryRequest {
    /// The corners of a chimney or roof opening stretched and turned so that
    /// their box becomes `to` (`edit::openings::reshape_opening`).
    ReshapeOpening {
        corners: Vec<crate::geom::Point2>,
        to: crate::edit::openings::OpeningBox,
    },
    /// A rectangular chimney from a corner, size and rotation
    /// (`edit::probe::chimney_from_rect`).
    ChimneyFromRect {
        x: f64,
        y: f64,
        width: f64,
        depth: f64,
        rotation_deg: f64,
        height: f64,
    },
    /// The sloped area of a hand-drawn face (`ManualFace::area`).
    FaceArea { face: crate::model::ManualFace },
    /// Whether a new hand-drawn face may be added (`edit::check_manual_face`):
    /// `{ "refused": null }`, or the reason's code (`face_corners`,
    /// `pitch_range`, `face_crosses`), which the editor localizes. With the
    /// `project` the face is drawn in, its corners are laid first, `clicked`
    /// as for `face_corners`, and returned as `points`.
    CheckFace {
        face: crate::model::ManualFace,
        #[serde(default)]
        project: Option<Box<Project>>,
        #[serde(default)]
        clicked: Vec<Option<crate::geom::Point2>>,
    },
    /// Which walls of a footprint being drawn cross or run back over an
    /// earlier one (`model::draft_faults`): `{walls: [{wall, code}]}`.
    CheckDraft { points: Vec<crate::geom::Point2> },
    /// Where the ends of a hand-drawn line or the corners of a hand-drawn
    /// face clicked at `points` lie
    /// (`edit::probe::line_end_at`, as MCP `set_manual` takes an end given
    /// as `[x, y]`): `{ends: [[x, y, z]]}`. A job too complex to calculate
    /// has no roof to lie on: height 0. `clicked`: where the pointer was for
    /// each point the plan's grid moved (`edit::probe::clicked_line_end`),
    /// null for a point placed without the grid. Two points are the ends of
    /// one line (`edit::probe::line_ends_at`), of code `code` where it is known.
    LineEnds {
        project: Box<Project>,
        points: Vec<crate::geom::Point2>,
        #[serde(default)]
        clicked: Vec<Option<crate::geom::Point2>>,
        #[serde(default)]
        code: String,
    },
    /// The corners of a hand-drawn face drawn at `points`, `clicked` as for
    /// `line_ends`, once it is closed (`edit::probe::face_corners_at`, as MCP
    /// `set_manual` lays a face): `{points}`. As drawn where the job is too
    /// complex to calculate.
    FaceCorners {
        project: Box<Project>,
        points: Vec<crate::geom::Point2>,
        #[serde(default)]
        clicked: Vec<Option<crate::geom::Point2>>,
    },
    /// The eave of the dormer `params` where its kind puts it
    /// (`edit::dormers::kind_eave`, as MCP `update_dormer` gives a dormer made
    /// that kind): `{eave_height}`, null where the eave stays as it is.
    DormerKindEave {
        project: Box<Project>,
        params: crate::edit::dormers::DormerParams,
    },
    /// Where a hand-drawn line of `project` lies once it is given the code
    /// `code` (`edit::probe::ends_for_code`): `{ends: [a, b]}`, null where it
    /// stays as it is.
    EndsForCode {
        project: Box<Project>,
        line: crate::model::ManualLine,
        code: String,
    },
    /// The corners of a regular polygon (`edit::transform::regular_polygon`).
    RegularPolygon {
        centre: crate::geom::Point2,
        sides: usize,
        side: f64,
        #[serde(default)]
        rotation_deg: f64,
    },
    /// Corner `vertex` of a part dropped onto its neighbour merges into it
    /// (`edit::corners::merge_dropped_corner`): `{part, merged}`.
    MergeDroppedCorner {
        part: crate::model::RoofPart,
        vertex: usize,
    },
    /// A drawn footprint without repeated corners
    /// (`edit::corners::without_repeats`): `{points}`.
    WithoutRepeats { points: Vec<crate::geom::Point2> },
    /// Wall `edge` of a part set to `length` m with the outline's angles
    /// kept (`edit::corners::set_wall_length`): `{part}`; `refused` for a
    /// wall that does not exist or is a direction change.
    SetWallLength {
        part: crate::model::RoofPart,
        edge: usize,
        length: f64,
    },
    /// The centre of a part's wall outline, the default pivot
    /// (`edit::transform::part_centre`).
    PartCentre { part: crate::model::RoofPart },
    /// The arc wall `edge` belongs to (`edit::arcs::arc_run`): `{run}`,
    /// `null` when it is no part of one.
    ArcRun {
        part: crate::model::RoofPart,
        edge: usize,
    },
    /// The rise that gives tier `tier` of `tower` the pitch `pitch_deg`
    /// (`edit::towers::rise_for_pitch`, the tower dialog's pitch column,
    /// MCP `set_tower` a tier's `pitch_deg`): `{rise}`; `refused` with
    /// `tower_tier_pitch` when no rise gives it.
    TowerTierRise {
        tower: crate::tower::Tower,
        tier: usize,
        pitch_deg: f64,
    },
    /// What deleting part `part` would remove ([`towers_removed_by`]):
    /// `{towers_removed, removed, objects_by_plan, stays}`.
    TowersRemovedBy { project: Box<Project>, part: usize },
    /// What deleting dormer `dormer` would remove ([`removed_with_dormer`]):
    /// `{removed}`.
    RemovedWithDormer {
        project: Box<Project>,
        dormer: usize,
    },
    /// The front pitch the shed or trapezoid dormer `params` gets on `project`
    /// when none is typed ([`dormer_front_pitch`]): `{front_pitch_deg}`. `had`:
    /// the one it had as the other of the two kinds, kept where it can be.
    DormerFrontPitch {
        project: Box<Project>,
        params: crate::edit::dormers::DormerParams,
        #[serde(default)]
        had: Option<f64>,
        #[serde(default)]
        wall_height: Option<f64>,
    },
    /// The dormer `was` given the shape of `params` (kind, pitches, overhangs),
    /// whose eave is still its own (`edit::dormers::reshaped`, as MCP
    /// `update_dormer`): `{eave_height, front_pitch_deg}`. `front_given`: the
    /// front pitch of `params` was typed.
    DormerShape {
        project: Box<Project>,
        was: crate::edit::dormers::DormerParams,
        params: crate::edit::dormers::DormerParams,
        #[serde(default)]
        front_given: bool,
    },
    /// The top a chimney with `corners` gets on `project` when none is given
    /// (`edit::facts::default_top`, as MCP `add_object`): `{height}`, or null
    /// off the roof.
    ChimneyTop {
        project: Box<Project>,
        corners: Vec<crate::geom::Point2>,
    },
    /// The direction the new dormer `params` gets on `project` when none is
    /// given (`edit::dormers::default_angle`, as MCP `add_dormer`): `{angle}`,
    /// radians.
    DormerAngle {
        project: Box<Project>,
        params: crate::edit::dormers::DormerParams,
    },
    /// The host wall of dormer `now`, which an edit made of `was`
    /// (`edit::dormers::host_wall_after`, as MCP `update_dormer`): `{host_wall}`.
    HostWallAfter {
        was: crate::model::Dormer,
        now: crate::model::Dormer,
    },
    /// The hand-drawn lines the edit from `before` to `project` took the roof
    /// away from ([`crate::check::lines_off_roof`]): `{lines}`; none where one
    /// of the two is too complex to calculate.
    LinesOffRoof {
        before: Box<Project>,
        project: Box<Project>,
    },
    /// `part` moved so that the lowest x and y of its corners land on
    /// those of `old` (`edit::transform::put_in_place_of`): where the
    /// editor's "Replace the selected building" and MCP `add_shape_part`
    /// with `replace_part` put the new roof (review ARCH-002): `{part}`.
    PutInPlaceOf {
        part: crate::model::RoofPart,
        old: crate::model::RoofPart,
    },
}

/// Answers a [`GeometryRequest`]: `{corners}`, a chimney `{corners, height}`
/// or `{area}`. Sizes and coordinates are checked first; a request the
/// operation cannot do is `refused` with its reason.
pub fn item_geometry(req: &GeometryRequest) -> Result<Value, CommandError> {
    use crate::model::{MAX_COORD, MAX_PART_WALLS};
    let in_range = |v: f64| v.is_finite() && v.abs() <= MAX_COORD;
    let points_ok = |pts: &[crate::geom::Point2]| {
        pts.len() <= MAX_PART_WALLS && pts.iter().all(|p| in_range(p.x) && in_range(p.y))
    };
    let bad = || {
        CommandError::out_of_range("a coordinate or the number of corners is out of range".into())
    };
    // The corners of a face drawn in `project` at `points`, laid on its roof.
    let laid_corners = |project: &Project,
                        points: &[crate::geom::Point2],
                        clicked: &[Option<crate::geom::Point2>]| {
        let paired = clicked.is_empty() || clicked.len() == points.len();
        let pressed: Vec<_> = clicked.iter().flatten().copied().collect();
        if !points_ok(points) || !points_ok(&pressed) || !paired {
            return Err(bad());
        }
        check_input(project)?;
        let laid = crate::work::calculate(|| {
            let geos = crate::calc::generate_project(project);
            crate::edit::probe::face_corners_at(&geos, points, clicked)
        });
        match laid {
            Err(crate::work::Refusal::TooComplex) => Ok(points.to_vec()),
            laid => laid.map_err(CommandError::refusal),
        }
    };
    match req {
        GeometryRequest::ReshapeOpening { corners, to } => {
            if !points_ok(corners) {
                return Err(bad());
            }
            let c = crate::edit::openings::reshape_opening(corners, to).map_err(refused)?;
            Ok(serde_json::json!({ "corners": c }))
        }
        GeometryRequest::ChimneyFromRect {
            x,
            y,
            width,
            depth,
            rotation_deg,
            height,
        } => {
            if ![x, y, width, depth, rotation_deg, height]
                .into_iter()
                .all(|v| in_range(*v))
            {
                return Err(bad());
            }
            let c = crate::edit::probe::chimney_from_rect(
                *x,
                *y,
                *width,
                *depth,
                *rotation_deg,
                *height,
            );
            Ok(serde_json::to_value(c).unwrap_or(Value::Null))
        }
        GeometryRequest::RegularPolygon {
            centre,
            sides,
            side,
            rotation_deg,
        } => {
            if !points_ok(&[*centre]) || !in_range(*side) || !in_range(*rotation_deg) {
                return Err(bad());
            }
            if !(3..=crate::edit::transform::MAX_POLYGON_SIDES).contains(sides) {
                return Err(refused(format!(
                    "a regular polygon has 3 to {} sides",
                    crate::edit::transform::MAX_POLYGON_SIDES
                )));
            }
            let pts =
                crate::edit::transform::regular_polygon(*centre, *sides, *side, *rotation_deg);
            Ok(serde_json::json!({ "corners": pts }))
        }
        GeometryRequest::MergeDroppedCorner { part, vertex } => {
            let pts = part.outline();
            if !points_ok(&pts) {
                return Err(bad());
            }
            let mut part = part.clone();
            let merged = crate::edit::corners::merge_dropped_corner(&mut part.edges, *vertex);
            Ok(serde_json::json!({ "part": part, "merged": merged }))
        }
        GeometryRequest::SetWallLength { part, edge, length } => {
            let pts = part.outline();
            if !points_ok(&pts) || !in_range(*length) {
                return Err(bad());
            }
            let mut part = part.clone();
            if !crate::edit::corners::set_wall_length(&mut part.edges, *edge, *length) {
                return Err(refused(
                    "the wall does not exist, is a direction change or the length is not positive"
                        .into(),
                ));
            }
            if !points_ok(&part.outline()) {
                return Err(bad());
            }
            Ok(serde_json::json!({ "part": part }))
        }
        GeometryRequest::WithoutRepeats { points } => {
            if !points_ok(points) {
                return Err(bad());
            }
            Ok(serde_json::json!({ "points": crate::edit::corners::without_repeats(points) }))
        }
        GeometryRequest::TowerTierRise {
            tower,
            tier,
            pitch_deg,
        } => {
            let top = tower.tiers.get(*tier).map(|t| t.top_width);
            let (Some(bottom), Some(top)) =
                (crate::edit::towers::tier_bottom_width(tower, *tier), top)
            else {
                return Err(refused(format!(
                    "tier {tier} does not exist ({})",
                    crate::edit::towers::TOWER_TIER_PITCH
                )));
            };
            if ![bottom, top, *pitch_deg].into_iter().all(in_range) {
                return Err(bad());
            }
            let rise =
                crate::edit::towers::rise_for_pitch(bottom, top, *pitch_deg).map_err(refused)?;
            Ok(serde_json::json!({ "rise": rise }))
        }
        GeometryRequest::CheckDraft { points } => {
            if !points_ok(points) {
                return Err(bad());
            }
            let walls: Vec<Value> = crate::model::draft_faults(points)
                .into_iter()
                .map(|(wall, code)| serde_json::json!({ "wall": wall, "code": code }))
                .collect();
            Ok(serde_json::json!({ "walls": walls }))
        }
        GeometryRequest::LineEnds {
            project,
            points,
            clicked,
            code,
        } => {
            let paired = clicked.is_empty() || clicked.len() == points.len();
            let pressed: Vec<_> = clicked.iter().flatten().copied().collect();
            if !points_ok(points) || !points_ok(&pressed) || !paired {
                return Err(bad());
            }
            check_input(project)?;
            let geos = match crate::work::calculate(|| crate::calc::generate_project(project)) {
                Ok(geos) => geos,
                Err(crate::work::Refusal::TooComplex) => Vec::new(),
                Err(r) => return Err(CommandError::refusal(r)),
            };
            // The two ends of one line (`edit::probe::line_ends_at`).
            if let &[a, b] = &points[..]
                && (!geos.is_empty() || project.parts.is_empty())
            {
                let lines = crate::edit::probe::calculated_lines(project, &geos);
                let clicked = [0, 1].map(|i| clicked.get(i).copied().flatten());
                let ends = crate::edit::probe::line_ends_at(&geos, &lines, [a, b], clicked, code);
                return Ok(serde_json::json!({ "ends": ends }));
            }
            let ends: Vec<[f64; 3]> = points
                .iter()
                .enumerate()
                .map(|(i, &p)| match clicked.get(i).copied().flatten() {
                    Some(c) => crate::edit::probe::clicked_line_end(&geos, c, p),
                    None => crate::edit::probe::line_end_at(&geos, p),
                })
                .collect();
            Ok(serde_json::json!({ "ends": ends }))
        }
        GeometryRequest::FaceCorners {
            project,
            points,
            clicked,
        } => {
            let points = laid_corners(project, points, clicked)?;
            Ok(serde_json::json!({ "points": points }))
        }
        GeometryRequest::DormerKindEave { project, params } => {
            let mut with = project.clone();
            with.dormers = vec![crate::edit::dormers::build_dormer(params)];
            check_input(&with)?;
            let eave = crate::work::calculate(|| {
                let geos = crate::edit::dormers::host_roof(project);
                crate::edit::dormers::kind_eave(&geos, params)
            });
            match eave {
                Ok(eave) => Ok(serde_json::json!({ "eave_height": eave })),
                Err(crate::work::Refusal::TooComplex) => {
                    Ok(serde_json::json!({ "eave_height": null }))
                }
                Err(r) => Err(CommandError::refusal(r)),
            }
        }
        GeometryRequest::EndsForCode {
            project,
            line,
            code,
        } => {
            if !line.a.iter().chain(&line.b).all(|v| in_range(*v)) {
                return Err(bad());
            }
            check_input(project)?;
            let ends = crate::work::calculate(|| {
                let geos = crate::calc::generate_project(project);
                let lines = crate::edit::probe::calculated_lines(project, &geos);
                crate::edit::probe::ends_for_code(&geos, &lines, line, code)
            });
            match ends {
                Ok(ends) => Ok(serde_json::json!({ "ends": ends })),
                Err(crate::work::Refusal::TooComplex) => Ok(serde_json::json!({ "ends": null })),
                Err(r) => Err(CommandError::refusal(r)),
            }
        }
        GeometryRequest::TowersRemovedBy { project, part } => towers_removed_by(project, *part),
        GeometryRequest::LinesOffRoof { before, project } => {
            check_input(before)?;
            check_input(project)?;
            let lines = crate::work::calculate(|| {
                let roof = crate::calc::generate_project;
                let (was, is) = (roof(before), roof(project));
                crate::check::lines_off_roof(before, &was, project, &is)
            });
            match lines {
                Ok(lines) => Ok(serde_json::json!({ "lines": lines })),
                Err(crate::work::Refusal::TooComplex) => Ok(serde_json::json!({ "lines": [] })),
                Err(crate::work::Refusal::Failed(d)) => Err(CommandError::internal(d)),
            }
        }
        GeometryRequest::RemovedWithDormer { project, dormer } => {
            removed_with_dormer(project, *dormer)
        }
        GeometryRequest::DormerFrontPitch {
            project,
            params,
            had,
            wall_height,
        } => dormer_front_pitch(project, params, *had, *wall_height),
        GeometryRequest::DormerShape {
            project,
            was,
            params,
            front_given,
        } => {
            use crate::edit::dormers::{build_dormer, host_roof, reshaped};
            let mut with = project.clone();
            with.dormers = vec![build_dormer(was), build_dormer(params)];
            check_input(&with)?;
            let d = match crate::work::calculate(|| {
                reshaped((project, &host_roof(project)), was, params, *front_given)
            }) {
                Ok(d) => d,
                Err(crate::work::Refusal::TooComplex) => params.clone(),
                Err(crate::work::Refusal::Failed(d)) => return Err(CommandError::internal(d)),
            };
            Ok(serde_json::json!({
                "eave_height": d.eave_height,
                "front_pitch_deg": d.front_pitch_deg,
            }))
        }
        GeometryRequest::ChimneyTop { project, corners } => {
            if !points_ok(corners) {
                return Err(bad());
            }
            check_input(project)?;
            let height = match crate::work::calculate(|| {
                let geos = crate::calc::generate_project(project);
                crate::edit::facts::default_top(&geos, corners)
            }) {
                Ok(h) => h,
                Err(crate::work::Refusal::TooComplex) => None,
                Err(crate::work::Refusal::Failed(d)) => return Err(CommandError::internal(d)),
            };
            Ok(serde_json::json!({ "height": height }))
        }
        GeometryRequest::DormerAngle { project, params } => {
            use crate::edit::dormers::{
                build_dormer, default_angle, host_roof, nearest_wall_angle,
            };
            let mut with = project.clone();
            with.dormers = vec![build_dormer(params)];
            check_input(&with)?;
            let angle = match crate::work::calculate(|| {
                default_angle((&project.parts, &host_roof(project)), params)
            }) {
                Ok(a) => a,
                Err(crate::work::Refusal::TooComplex) => {
                    nearest_wall_angle(&project.parts, params.start)
                }
                Err(crate::work::Refusal::Failed(d)) => return Err(CommandError::internal(d)),
            };
            Ok(serde_json::json!({ "angle": angle }))
        }
        GeometryRequest::HostWallAfter { was, now } => {
            let mut p = Project::new("");
            p.dormers = vec![was.clone(), now.clone()];
            check_input(&p)?;
            let wall = crate::edit::dormers::host_wall_after(was, now);
            Ok(serde_json::json!({ "host_wall": wall }))
        }
        GeometryRequest::PutInPlaceOf { part, old } => {
            if !points_ok(&part.outline()) || !points_ok(&old.outline()) {
                return Err(bad());
            }
            let mut part = part.clone();
            crate::edit::transform::put_in_place_of(&mut part, old);
            if !points_ok(&part.outline()) {
                return Err(bad());
            }
            Ok(serde_json::json!({ "part": part }))
        }
        GeometryRequest::ArcRun { part, edge } => {
            let pts = part.outline();
            if !points_ok(&pts) {
                return Err(bad());
            }
            // With the sharp corner a rounded corner replaced, so the editor
            // offers "Remove the rounding" and "Change the radius" for it
            // (audit r3 UX-004).
            let (run, corner) = crate::model::guarded(|| {
                let run = crate::edit::arcs::arc_run(part, *edge);
                let corner = run
                    .as_ref()
                    .and_then(|r| crate::edit::arcs::rounded_corner(part, r));
                (run, corner)
            })
            .map_err(CommandError::internal)?;
            // A rounded corner's radius, the "Change the radius" dialog's
            // start: its corners lie on the circle (`round_corner`), so the
            // circle through its first, middle and last corner.
            let radius = match (&run, corner) {
                (Some(r), Some(_)) if !pts.is_empty() => {
                    let n = pts.len();
                    let (a, b, c) = (
                        pts[r.start % n],
                        pts[(r.start + r.walls / 2) % n],
                        pts[(r.start + r.walls) % n],
                    );
                    let area2 = ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x)).abs();
                    let v = a.distance(b) * b.distance(c) * c.distance(a) / (2.0 * area2);
                    (v.is_finite() && v > 0.0 && v <= crate::model::MAX_COORD)
                        .then(|| crate::edit::round_to(v, 3))
                }
                _ => None,
            };
            Ok(serde_json::json!({ "run": run, "corner": corner, "radius": radius }))
        }
        GeometryRequest::PartCentre { part } => {
            let pts = part.outline();
            if !points_ok(&pts) {
                return Err(bad());
            }
            Ok(serde_json::json!({ "centre": crate::edit::transform::part_centre(part) }))
        }
        GeometryRequest::FaceArea { face } => {
            if !points_ok(&face.points) || !face.pitch_deg.is_finite() {
                return Err(bad());
            }
            Ok(serde_json::json!({ "area": crate::quantities::settled_area(face.area()) }))
        }
        GeometryRequest::CheckFace {
            face,
            project,
            clicked,
        } => {
            if !points_ok(&face.points) || !face.pitch_deg.is_finite() {
                return Err(bad());
            }
            let refused = |face: &crate::model::ManualFace| {
                crate::edit::check_manual_face(face)
                    .err()
                    .map(|(code, _)| code)
            };
            let Some(project) = project else {
                return Ok(serde_json::json!({ "refused": refused(face) }));
            };
            let mut laid = face.clone();
            laid.points = laid_corners(project, &face.points, clicked)?;
            Ok(serde_json::json!({ "refused": refused(&laid), "points": laid.points }))
        }
    }
}

/// The part's move, rotation, mirror or copies, with everything lying on it
/// (`edit::transform::transform_part`, the MCP tool `transform_part`): the
/// project afterwards and the indices of the moved or new parts. The result
/// is checked against the input limits (copies add parts and objects).
pub fn transform_part(
    project: &Project,
    part: usize,
    map: crate::edit::transform::PlanMap,
    copies: u32,
) -> Result<Value, CommandError> {
    use crate::edit::transform::{MAX_COPIES, transform_part_judged};
    check_input(project)?;
    if part >= project.parts.len() {
        return Err(refused(format!("part {part} does not exist")));
    }
    if copies > MAX_COPIES {
        return Err(refused(format!("at most {MAX_COPIES} copies")));
    }
    // With objects in the job the edit calculates the roof (which objects
    // lie on the building, a mirror's window directions): inside the work
    // bound (review ARCH-001). On a job too complex to calculate a move or
    // turn takes the objects by the plan and says so; a mirror is refused,
    // as it cannot turn a window over without its face.
    let (next, parts, by_plan) = match crate::work::calculate(|| {
        let mut next = project.clone();
        let bare = if objects_of(project) == 0 {
            Vec::new()
        } else {
            crate::edit::position::bare_roof(project)
        };
        let (parts, by_plan) = transform_part_judged(&mut next, part, map, copies, &bare);
        (next, parts, by_plan)
    }) {
        Ok(done) => done,
        Err(crate::work::Refusal::TooComplex) if !map.flips() => {
            let mut next = project.clone();
            let (parts, by_plan) =
                crate::model::guarded(|| transform_part_judged(&mut next, part, map, copies, &[]))
                    .map_err(CommandError::internal)?;
            (next, parts, by_plan)
        }
        Err(r) => return Err(CommandError::refusal(r)),
    };
    // Copies over the towers' limits are refused as set_tower refuses them.
    crate::edit::towers::check_tower_counts(&next).map_err(refused)?;
    check_input(&next)?;
    // The save's own rule (audit r24 ERR-2301): a building moved, turned or
    // copied with its tower onto another building's chimney, window,
    // opening or dormer is refused here with the save's answer, before
    // the editor takes the job over and every later save fails. A job too
    // complex to calculate skips it, as the save does.
    check_write(Some(project), &next)?;
    Ok(serde_json::json!({
        "project": next,
        "parts": parts,
        "objects_by_plan": by_plan,
    }))
}

/// What deleting buildings `parts` removes with them
/// (`edit::transform::removal_judged`), calculated inside the work
/// bound (review ARCH-001, ERR-002). On a job too complex to calculate the
/// objects are judged by the plan alone (a window by its corner, any other
/// object by its centre, within the eave outline of a deleted building and
/// of no other), so a building can always be deleted; the flag is true
/// whenever the plan decided because the roof could not be calculated,
/// whatever the reason (review fix80 "To check"). A part that does not exist is
/// `refused` before anything is calculated.
fn removal(
    project: &Project,
    parts: &[usize],
) -> Result<(crate::edit::transform::Removal, bool), CommandError> {
    use crate::edit::transform::removal_judged;
    if let Some(p) = parts.iter().find(|&&p| p >= project.parts.len()) {
        return Err(refused(format!("part {p} does not exist")));
    }
    match crate::work::calculate(|| {
        let bare = if objects_of(project) == 0 {
            Vec::new()
        } else {
            crate::edit::position::bare_roof(project)
        };
        removal_judged(project, parts, &bare)
    }) {
        Ok(r) => r.map_err(refused),
        Err(crate::work::Refusal::TooComplex) => {
            crate::model::guarded(|| removal_judged(project, parts, &[]))
                .map_err(CommandError::internal)?
                .map_err(refused)
        }
        Err(crate::work::Refusal::Failed(d)) => Err(CommandError::internal(d)),
    }
}

/// The dormers, chimneys, roof windows and roof openings of the job: the
/// objects a building's edit judges by the roof.
fn objects_of(project: &Project) -> usize {
    project.dormers.len()
        + project.chimneys.len()
        + project.windows.len()
        + project.roof_openings.len()
}

/// Wall `edge` of part `part` moved parallel by `dist` m outward, its
/// neighbours stretched to meet it (`edit::transform::shift_wall`); `refused`
/// with its reason and code where there is no corner to move.
pub fn offset_wall(
    project: &Project,
    part: usize,
    edge: usize,
    dist: f64,
) -> Result<Project, CommandError> {
    check_input(project)?;
    if !dist.is_finite() || dist.abs() > crate::model::MAX_COORD {
        return Err(CommandError::out_of_range(
            "the distance is out of range".into(),
        ));
    }
    let mut next = project.clone();
    crate::model::guarded(|| match next.parts.get_mut(part) {
        Some(p) => crate::edit::transform::shift_wall(p, edge, dist),
        None => Err(format!("building {part} does not exist")),
    })
    .map_err(CommandError::internal)?
    .map_err(refused)?;
    check_input(&next)?;
    // The save's own rule, before the editor takes the job over.
    let not_buildable = |detail| CommandError {
        code: "not_buildable",
        detail,
    };
    if let Some(r) = crate::edit::buildable::first_unbuildable(&[project], None, &next) {
        return Err(not_buildable(r.text()));
    }
    let was = &project.parts[part..=part];
    crate::edit::buildable::check_stages(was, part, &next.parts[part]).map_err(not_buildable)?;
    Ok(next)
}

/// The tower dialog's OK: tower `index` replaced, or `tower` added
/// (`edit::towers::set_tower`, the MCP tool set_tower); a tower with
/// problems is `refused` with the first one.
pub fn set_tower(
    project: &Project,
    index: Option<usize>,
    tower: crate::tower::Tower,
) -> Result<Value, CommandError> {
    check_input(project)?;
    let mut next = project.clone();
    let i = crate::model::guarded(|| crate::edit::towers::set_tower(&mut next, index, tower))
        .map_err(CommandError::internal)?
        .map_err(refused)?;
    check_input(&next)?;
    // A tower set over a chimney, window, opening or dormer of the job is
    // refused (owner decision 1 of audit r23), and one into another tower
    // (`INP-005`), before anything is stored, as the save and MCP set_tower
    // refuse it; a job too complex to calculate skips the rule, as the save
    // does.
    let bad = match crate::work::calculate(|| crate::edit::onroof::misplaced(Some(project), &next))
    {
        Ok(o) => o,
        Err(crate::work::Refusal::TooComplex) => None,
        Err(crate::work::Refusal::Failed(d)) => return Err(CommandError::internal(d)),
    };
    let code = match &bad {
        Some(Misplaced::OffRoof(off)) if off.by_tower => Some("tower_over_object"),
        Some(Misplaced::SamePlace(s)) if s.too_complex => Some("out_of_range"),
        Some(Misplaced::SamePlace(_)) => Some("objects_overlap"),
        _ => None,
    };
    if let (Some(code), Some(bad)) = (code, bad) {
        return Err(CommandError {
            code,
            detail: bad.message(),
        });
    }
    Ok(serde_json::json!({ "project": next, "index": i }))
}

/// A new tower from a preset (`edit::towers::preset`), for the tower
/// dialog's start and its preset buttons; a preset whose tiers do not fit
/// the tower's limits at that width is `refused` with the problem's code,
/// as `tower_preview` refuses it (audit r2 ERR-004).
pub fn tower_preset(
    kind: crate::edit::towers::TowerPreset,
    center: crate::geom::Point2,
    width: f64,
    base_height: f64,
) -> Result<crate::tower::Tower, CommandError> {
    let t = crate::edit::towers::preset(kind, center, width, base_height);
    if let Some((code, msg)) = t.problems().first() {
        return Err(refused(format!("{msg} ({code})")));
    }
    Ok(t)
}

/// The editor's "Delete building" (`edit::transform::apply_removal`, MCP
/// `delete_items` of a part): the project without part `part`, the towers
/// standing on it and the dormers, chimneys, roof windows and openings on
/// its roof; `towers_removed` the indices those towers had, `removed`
/// everything that went with it (`edit::transform::Removal`) and
/// `objects_by_plan` true when the roof could not be calculated and the
/// plan decided for an object ([`removal`]).
pub fn delete_part(project: &Project, part: usize) -> Result<Value, CommandError> {
    check_input(project)?;
    let (removed, by_plan) = removal(project, &[part])?;
    let mut next = project.clone();
    crate::model::guarded(|| crate::edit::transform::apply_removal(&mut next, &[part], &removed))
        .map_err(CommandError::internal)?
        .map_err(refused)?;
    check_input(&next)?;
    Ok(serde_json::json!({
        "project": next,
        "towers_removed": removed.towers,
        "removed": removed,
        "objects_by_plan": by_plan,
    }))
}

/// What [`delete_part`] would remove with part `part`, the job left as it
/// is (`edit::transform::removed_by_delete`): what the editor's "Delete
/// building" question names (audit r3 ARCH-003, toolbar check C2).
/// `{towers_removed, removed, objects_by_plan}` as [`delete_part`] gives
/// them, and `stays`: what is left in the job without a building
/// (`edit::transform::Stays`), or null; `refused` for a part the job does not have.
pub fn towers_removed_by(project: &Project, part: usize) -> Result<Value, CommandError> {
    check_input(project)?;
    let (removed, by_plan) = removal(project, &[part])?;
    let mut next = project.clone();
    crate::edit::transform::apply_removal(&mut next, &[part], &removed).map_err(refused)?;
    Ok(serde_json::json!({
        "towers_removed": removed.towers,
        "removed": removed,
        "objects_by_plan": by_plan,
        "stays": crate::edit::transform::stays_without_building(project, &next),
    }))
}

/// The front pitch a shed or trapezoid dormer like `params` gets on the roof of
/// `project` when none is typed (`edit::dormers::front_pitch_of_kind`, as MCP
/// `add_dormer` and `update_dormer` give it), its eave kept or, with
/// `wall_height`, solved for that front wall: `{front_pitch_deg}`. The usual
/// one where the job is too complex to calculate.
fn dormer_front_pitch(
    project: &Project,
    params: &crate::edit::dormers::DormerParams,
    had: Option<f64>,
    wall_height: Option<f64>,
) -> Result<Value, CommandError> {
    use crate::edit::dormers::{
        SectionTarget, build_dormer, default_params, front_pitch_of_kind, host_roof, host_slope_in,
        solve,
    };
    let had = had.filter(|v| (crate::model::MIN_PITCH_DEG..90.0).contains(v));
    let mut with = project.clone();
    with.dormers = vec![build_dormer(params)];
    check_input(&with)?;
    let pitch = crate::work::calculate(|| {
        let geos = host_roof(project);
        let host = host_slope_in(&geos, params);
        front_pitch_of_kind((project, &geos), params, had, |d| {
            match (host, wall_height) {
                (Some(h), Some(w)) => solve(d, h, Some(SectionTarget::WallHeight(w)), None).ok(),
                _ => Some(d.clone()),
            }
        })
    });
    let pitch = match pitch {
        Ok(deg) => deg,
        Err(crate::work::Refusal::TooComplex) => had.unwrap_or_else(|| {
            default_params(params.kind, params.start, params.angle, 0.0).front_pitch_deg
        }),
        Err(crate::work::Refusal::Failed(d)) => return Err(CommandError::internal(d)),
    };
    Ok(serde_json::json!({ "front_pitch_deg": pitch }))
}

/// What goes with dormer `dormer` when it is deleted, the job left as it is
/// (`edit::transform::removed_with_dormers`, MCP `delete_items`): what the
/// editor's question names and its edit removes, `{removed}` as
/// [`delete_part`] gives it. Nothing where the job is too complex to
/// calculate, so that a dormer can always be deleted; `refused` for one the
/// job does not have.
pub fn removed_with_dormer(project: &Project, dormer: usize) -> Result<Value, CommandError> {
    use crate::edit::transform::{Removal, removed_with_dormers};
    check_input(project)?;
    let removed = match crate::work::calculate(|| removed_with_dormers(project, &[dormer])) {
        Ok(r) => r.map_err(refused)?,
        Err(crate::work::Refusal::TooComplex) => Removal::default(),
        Err(crate::work::Refusal::Failed(d)) => return Err(CommandError::internal(d)),
    };
    Ok(serde_json::json!({ "removed": removed }))
}

/// The editor's "Replace the selected building" (`edit::transform::
/// replace_part`, MCP `create_standard_roof` with `replace_part`): part
/// `part` replaced by `new`, the towers that stood on it and stand on no
/// building now removed; and the indices those towers had.
pub fn replace_part(
    project: &Project,
    part: usize,
    new: crate::model::RoofPart,
) -> Result<Value, CommandError> {
    check_input(project)?;
    let mut next = project.clone();
    let towers =
        crate::model::guarded(|| crate::edit::transform::replace_part(&mut next, part, new))
            .map_err(CommandError::internal)?
            .map_err(refused)?;
    check_input(&next)?;
    Ok(serde_json::json!({ "project": next, "towers_removed": towers }))
}

/// A tower's roof as the dialog previews it (areas, lines, rings), or
/// `refused` with its first problem.
pub fn tower_preview(tower: &crate::tower::Tower) -> Result<Value, CommandError> {
    if let Some((code, msg)) = tower.problems().first() {
        return Err(refused(format!("{msg} ({code})")));
    }
    let r = crate::model::guarded(|| tower.calculate())
        .map_err(CommandError::internal)?
        .ok_or_else(|| {
            refused(format!(
                "the tower cannot be calculated ({})",
                crate::edit::towers::TOWER_NOT_CALCULATED
            ))
        })?;
    Ok(serde_json::json!({
        "result": r.settled(),
        "roof_area": crate::quantities::settled_area(r.roof_area()),
        "wall_area": crate::quantities::settled_area(r.wall_area()),
    }))
}

/// A curved wall operation of the plan: `round_corner` (radius),
/// `bend_wall` (bulge), `straighten_arc` or `reshape_arc` on part `part`
/// (`edit::arcs`, the MCP tool edit_walls' operations of the same names).
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ArcEdit {
    RoundCorner {
        index: usize,
        radius: f64,
        #[serde(default)]
        segments: Option<usize>,
    },
    BendWall {
        index: usize,
        bulge: f64,
        #[serde(default)]
        segments: Option<usize>,
    },
    /// The arc wall `index` belongs to made one straight wall again
    /// (`edit::arcs::straighten`, audit r2 UX-007).
    StraightenArc { index: usize },
    /// The arc wall `index` belongs to rebuilt on its chord with a new bend
    /// (`edit::arcs::reshape`).
    ReshapeArc {
        index: usize,
        bulge: f64,
        #[serde(default)]
        segments: Option<usize>,
    },
    /// The rounded corner wall `index` belongs to given a new radius
    /// (`edit::arcs::change_corner_radius`, audit r3 UX-004).
    ChangeCornerRadius {
        index: usize,
        radius: f64,
        #[serde(default)]
        segments: Option<usize>,
    },
}

impl ArcEdit {
    /// Applies it to `p`; returns where its walls went. Refused with the
    /// reason and its code; the building may be changed then.
    pub fn apply(self, p: &mut crate::model::RoofPart) -> Result<WallMap, String> {
        use crate::edit::arcs;
        let n = p.edges.len();
        match self {
            ArcEdit::RoundCorner {
                index,
                radius,
                segments,
            } => arcs::round_corner(p, index, radius, segments)
                .map(|walls| WallMap::added(n, index, walls)),
            ArcEdit::BendWall {
                index,
                bulge,
                segments,
            } => arcs::bend_wall(p, index, bulge, segments)
                .map(|walls| WallMap::cut(n, index, walls)),
            ArcEdit::StraightenArc { index } => {
                let map = arcs::walls_straightened(p, index);
                arcs::straighten(p, index).map(|_| map)
            }
            ArcEdit::ReshapeArc {
                index,
                bulge,
                segments,
            } => {
                let map = arcs::walls_straightened(p, index);
                let (chord, walls) = arcs::reshape(p, index, bulge, segments)?;
                Ok(map.then(&WallMap::cut(p.edges.len() + 1 - walls, chord, walls)))
            }
            ArcEdit::ChangeCornerRadius {
                index,
                radius,
                segments,
            } => {
                let map = arcs::walls_straightened(p, index);
                let (corner, walls) = arcs::change_corner_radius(p, index, radius, segments)?;
                Ok(map.then(&WallMap::added(p.edges.len() - walls, corner, walls)))
            }
        }
    }
}

/// Applies `edit` to part `part`, the readings of its walls with them
/// (`edit::follow`); `refused` with the reason when the arc does not fit or
/// the outline would cross itself.
pub fn arc_edit(project: &Project, part: usize, edit: ArcEdit) -> Result<Project, CommandError> {
    check_input(project)?;
    let mut next = project.clone();
    let done = crate::model::guarded(|| {
        let Some(p) = next.parts.get_mut(part) else {
            return Err(format!(
                "part {part} does not exist ({})",
                crate::edit::arcs::ARC_NO_PART
            ));
        };
        let walls = edit.apply(p)?;
        crate::edit::follow::follow_walls(&mut next, part, &project.parts[part], &walls);
        Ok(())
    })
    .map_err(CommandError::internal)?;
    done.map_err(refused)?;
    if let Some(e) = crate::edit::arcs::outline_spoiled(project, &next) {
        return Err(refused(e));
    }
    check_input(&next)?;
    Ok(next)
}

/// The wall rule `after` newly breaks against `before`, for the editor to
/// name the wall before it changes anything (Tauri `check_wall_rules`: the
/// wall bar's "apply height and overhang to all", audit r25 HUNT-2402), as
/// `{owner: "part" | "dormer", index, edge, code}`; else the rule of
/// `INP-007` it newly breaks (`edit::buildable`, owner `tower` too, `edge`
/// and `other` where there is one); `null` when the change keeps every rule. Checked within the limits; no calculation.
pub fn check_wall_rules(before: &Project, after: &Project) -> Result<Value, CommandError> {
    check_input(before)?;
    check_input(after)?;
    if let Some(r) = crate::edit::wallrules::first_new_wall_break(Some(before), after, &[]) {
        return Ok(serde_json::to_value(r).unwrap_or(Value::Null));
    }
    let r = crate::edit::buildable::first_unbuildable(&[before], None, after);
    Ok(serde_json::to_value(r).unwrap_or(Value::Null))
}

/// The checks of a save from the editor (HUNTC-003): the limits, the wall
/// rules ([`check_wall_rules`]), nothing that cannot be a
/// roof (`edit::buildable`, `edit::special`, `INP-007`), the job data (`store::jobrules`), and no roof
/// window the write makes unusable or larger than its face
/// (`edit::check_windows_write`), and no window, chimney or roof opening the
/// write puts off the roof (`edit::onroof`); `before` is the job as it was.
pub fn check_write(before: Option<&Project>, after: &Project) -> Result<(), CommandError> {
    check_write_with(before, before, after, &RestoredObjects::default(), &[])
}

/// [`check_write`]; the wall rules judge against `walls_before` and the walls
/// of `own`, the object rules against `before` and the buildings of `own`,
/// whose states are `steps` ([`RestoredObjects::steps`]).
/// What the states of `own` excuse is measured only where the write is refused
/// without them; where the work runs out over them, that refusal stands.
fn check_write_with(
    walls_before: Option<&Project>,
    before: Option<&Project>,
    after: &Project,
    own: &RestoredObjects,
    steps: &[Project],
) -> Result<(), CommandError> {
    // The towers' limits with their own codes (a tower duplicated in the
    // editor), still `too_many` as the general count limit.
    crate::edit::towers::check_tower_counts(after).map_err(|detail| CommandError {
        code: "too_many",
        detail,
    })?;
    check_input(after)?;
    crate::store::jobrules::check_job_write(walls_before, after, &own.jobs)
        .map_err(|(code, detail)| CommandError { code, detail })?;
    // Restored objects without buildings are no whole state: what they stood
    // with is not said, so they count as in the job.
    let whole = walls_before.filter(|_| !(own.parts.is_empty() && steps.is_empty()));
    let put_back = own.all();
    let w = crate::edit::Written {
        before: walls_before,
        restored: Some(&put_back),
        steps,
        ..Default::default()
    };
    // The object rules calculate the roof: inside the work bound, and a job too
    // complex to calculate skips them, as MCP `commit` does (ERR-003).
    let judged = |before: Option<&Project>, states: &[&Project], joined: &[Project]| {
        crate::work::calculate(|| crate::edit::check_object_from(before, states, joined, after))
    };
    // What stands for the two jobs before where they are too complex.
    let held = std::cell::OnceCell::new();
    let objects = || {
        let first = crate::work::apart_or(
            || judged(before, whole.or(before).as_slice(), &[]),
            || {
                let of = |p| crate::edit::held_unchanged(p, after);
                let (b, w) = held.get_or_init(|| (before.map(of), whole.map(of)));
                judged(b.as_ref(), w.as_ref().or(b.as_ref()).as_slice(), &[])
            },
        );
        let (before, whole) = match held.get() {
            Some((b, w)) => (b.as_ref(), w.as_ref()),
            None => (before, whole),
        };
        let (refused, b) = match (crate::edit::judged(first), whole) {
            (Err(e), Some(b)) => (e, b),
            (r, _) => return r,
        };
        let (restored, joined) = put_back_roofs(b, steps, &put_back, after);
        let states: Vec<&Project> = std::iter::once(b).chain(&restored).collect();
        let again = crate::work::apart(|| judged(before, &states, &joined));
        match crate::edit::judged(again) {
            Ok(false) => Err(refused),
            r => r,
        }
    };
    let r = crate::work::one_comparison(|| crate::edit::check_written_from(w, after, objects));
    r.map(|_| ()).map_err(|e| CommandError {
        code: e.code,
        detail: e.detail,
    })
}

/// The states the objects that Undo or Redo put back stood in, for the job `b`
/// before the save, and the roofs of those buildings and the job's together
/// (`check_object_from`: `states`, `joined`).
fn put_back_roofs(
    b: &Project,
    steps: &[Project],
    put_back: &Project,
    after: &Project,
) -> (Vec<Project>, Vec<Project>) {
    let (mut restored, mut joined) = (Vec::new(), Vec::new());
    // What the objects of one state shared they shared with each other,
    // on their own buildings or on the job's; objects of two states never
    // stood together (`INP-005`). Without the states: each building alone,
    // for those of several states would stand in each other.
    for s in steps {
        restored.push(s.clone());
        if s.parts != b.parts {
            restored.push(on(s, &b.parts));
        }
    }
    if steps.is_empty() {
        restored.push(on(put_back, &b.parts));
        let alone = put_back.parts.iter().map(std::slice::from_ref);
        restored.extend(alone.map(|part| on(put_back, part)));
    }
    // And together with the job's, where the roof of both makes the fault.
    let all = std::slice::from_ref(put_back);
    for s in if steps.is_empty() { all } else { steps } {
        let Some(both) = with_job(s, b, after) else {
            continue;
        };
        // One that is measured already excuses nothing more.
        let state = on(s, &both.parts);
        if !restored.contains(&state) {
            restored.push(state);
        }
        if !restored.contains(&both) {
            joined.push(both);
        }
    }
    (restored, joined)
}

/// Windows, chimneys, roof openings, dormers, towers and hand-drawn lines and
/// faces of a state the editor put back with Undo or Redo: the job's own
/// earlier state, not a new placement, so a save does not judge them against the roof or the
/// towers' shafts again (review 2026-11-28 ERR-001; a job saved before the
/// on-roof rule may hold such an object; audit r23 ARCH-2201: Undo is
/// never refused, also for a dormer under a tower).
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct RestoredObjects {
    pub windows: Vec<crate::model::RoofWindow>,
    pub chimneys: Vec<crate::model::Chimney>,
    pub roof_openings: Vec<crate::model::Chimney>,
    pub dormers: Vec<crate::model::Dormer>,
    pub towers: Vec<crate::tower::Tower>,
    /// Hand-drawn lines and faces: a stored one may have a length or a pitch
    /// no write gives one (`INP-007`).
    pub manual_lines: Vec<crate::model::ManualLine>,
    pub manual_faces: Vec<crate::model::ManualFace>,
    /// The buildings of those states: their walls count as the job's own
    /// for the wall rules (`edit::wallrules`, audit r25), and an overlap
    /// they were stored with is measured on them (`INP-005`).
    pub parts: Vec<crate::model::RoofPart>,
    /// The name, status and stored result of those states (`DATA-006`).
    pub jobs: Vec<crate::store::jobrules::JobState>,
    /// The states themselves, one for each step of Undo or Redo, at most
    /// [`MAX_SAVE_STEPS`]: what stood together (`INP-005`) and which numbers
    /// had a name there (`PROD-008`).
    pub states: Vec<RestoredState>,
}

/// One state Undo or Redo went back to.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(default)]
pub struct RestoredState {
    pub material_names: Vec<String>,
    pub parts: Vec<crate::model::RoofPart>,
    pub windows: Vec<crate::model::RoofWindow>,
    pub chimneys: Vec<crate::model::Chimney>,
    pub roof_openings: Vec<crate::model::Chimney>,
    pub dormers: Vec<crate::model::Dormer>,
    pub towers: Vec<crate::tower::Tower>,
    pub manual_lines: Vec<crate::model::ManualLine>,
    pub manual_faces: Vec<crate::model::ManualFace>,
}

/// The job `state` on the buildings `parts`.
fn on(state: &Project, parts: &[crate::model::RoofPart]) -> Project {
    Project {
        parts: parts.to_vec(),
        ..state.clone()
    }
}

impl RestoredObjects {
    /// Everything put back, in one job. Its materials have no names: those of
    /// each state are in [`RestoredObjects::steps`].
    fn all(&self) -> Project {
        Project {
            parts: self.parts.clone(),
            windows: self.windows.clone(),
            chimneys: self.chimneys.clone(),
            roof_openings: self.roof_openings.clone(),
            dormers: self.dormers.clone(),
            towers: self.towers.clone(),
            manual_lines: self.manual_lines.clone(),
            manual_faces: self.manual_faces.clone(),
            ..Project::new("")
        }
    }

    /// The states put back, each as a job. One over the limits (`INP-001`)
    /// was none of the job's and excuses nothing.
    fn steps(&self) -> Result<Vec<Project>, CommandError> {
        at_most_steps(self.states.len())?;
        let job = |s: &RestoredState| Project {
            material_names: s.material_names.clone(),
            parts: s.parts.clone(),
            windows: s.windows.clone(),
            chimneys: s.chimneys.clone(),
            roof_openings: s.roof_openings.clone(),
            dormers: s.dormers.clone(),
            towers: s.towers.clone(),
            manual_lines: s.manual_lines.clone(),
            manual_faces: s.manual_faces.clone(),
            ..Project::new("")
        };
        let mut jobs: Vec<Project> = Vec::with_capacity(self.states.len());
        for p in self.states.iter().map(job) {
            if !jobs.contains(&p) && p.check_input().is_ok() {
                jobs.push(p);
            }
        }
        Ok(jobs)
    }
}

/// The buildings `back` put back together with those that remained in the job
/// `before`, with the roof windows of both; `None` when no building comes
/// back. A building may be restored in several versions, or remain in one
/// and be restored in another, and must not stand in itself: those that
/// stand in the job `after` are taken, so none that was changed since.
fn with_job(back: &Project, before: &Project, after: &Project) -> Option<Project> {
    let restored = |p| back.parts.contains(p) && !before.parts.contains(p);
    if !after.parts.iter().any(restored) {
        return None;
    }
    let known = |p: &&crate::model::RoofPart| back.parts.contains(p) || before.parts.contains(p);
    let parts: Vec<_> = after.parts.iter().filter(known).cloned().collect();
    let mut joined = on(back, &parts);
    // Each window one of the two held, as often as that one held it.
    for w in &before.windows {
        let count = |p: &[crate::model::RoofWindow]| p.iter().filter(|x| *x == w).count();
        if count(&joined.windows) < count(&before.windows) {
            joined.windows.push(w.clone());
        }
    }
    Some(joined)
}

/// [`check_write`] for a save of the editor after Undo or Redo: the objects
/// in `restored` count as already there in `before` (only the on-roof rule
/// looks at them, by their place). A change made to such an object after the
/// restore is a new place and is judged as always. Not for MCP writes.
pub fn check_write_restoring(
    before: Option<&Project>,
    after: &Project,
    restored: &RestoredObjects,
) -> Result<(), CommandError> {
    let Some(before) = before else {
        return check_write(None, after);
    };
    check_write_since(before, after, restored, &restored.steps()?)
}

/// [`check_write_restoring`] with the states of `restored` read already.
fn check_write_since(
    before: &Project,
    after: &Project,
    restored: &RestoredObjects,
    states: &[Project],
) -> Result<(), CommandError> {
    let mut known = before.clone();
    known.windows.extend(restored.windows.iter().cloned());
    known.chimneys.extend(restored.chimneys.iter().cloned());
    known
        .roof_openings
        .extend(restored.roof_openings.iter().cloned());
    known.dormers.extend(restored.dormers.iter().cloned());
    known.towers.extend(restored.towers.iter().cloned());
    check_write_with(Some(before), Some(&known), after, restored, states)
}

/// Most states a save of the editor may bring along: those it went through
/// ([`check_write_stepwise`]) and those Undo and Redo put back
/// ([`RestoredObjects::states`]).
pub const MAX_SAVE_STEPS: usize = 32;

fn at_most_steps(n: usize) -> Result<(), CommandError> {
    if n > MAX_SAVE_STEPS {
        return Err(CommandError {
            code: "too_many",
            detail: format!("{n} states of the job in one save, the limit is {MAX_SAVE_STEPS}"),
        });
    }
    Ok(())
}

/// [`check_write_restoring`] for a save that may carry several edits
/// (`INP-007`): refused as one write, it is judged edit by edit over `steps`,
/// the states the editor went through from `before` to `after`. It is taken
/// when the rule takes the write to `after` from the last state it took: a
/// step it refuses is left out, for a later edit may have put it right. Else
/// the refusal is the one of the save as one write, about the job on screen.
/// The save as one write has the work bound of any write, the steps have one
/// together (`INP-004`), and comparing objects has one of its own for all: one that cannot be judged within what is left of it is
/// none that passed, nor is any after it.
pub fn check_write_stepwise(
    before: Option<&Project>,
    steps: &[Project],
    after: &Project,
    restored: &RestoredObjects,
) -> Result<(), CommandError> {
    at_most_steps(steps.len())?;
    let Some(before) = before else {
        return check_write(None, after);
    };
    let states = restored.steps()?;
    crate::work::one_comparison(|| stepwise(before, steps, after, restored, &states))
}

fn stepwise(
    before: &Project,
    steps: &[Project],
    after: &Project,
    restored: &RestoredObjects,
    states: &[Project],
) -> Result<(), CommandError> {
    let refused = match crate::work::shared(|| check_write_since(before, after, restored, states)) {
        Ok(()) => return Ok(()),
        Err(e) => e,
    };
    // A check that failed inside refuses on every route (issue #118).
    if steps.is_empty() || refused.code == "internal" {
        return Err(refused);
    }
    // One calculation, so that running out ends the chain, not only a rule.
    let chain = crate::work::calculate(|| {
        let taken = |from: &Project, to: &Project| {
            to == from || check_write_since(from, to, restored, states).is_ok()
        };
        let mut from = before;
        for to in steps {
            if taken(from, to) {
                from = to;
            }
        }
        // From the job before it is refused already.
        !std::ptr::eq(from, before) && taken(from, after)
    });
    if chain == Ok(true) {
        Ok(())
    } else {
        Err(refused)
    }
}

/// The values of a new job or standard roof (`edit::check_new_wall`,
/// `edit::check_job_name`) as a command error (ARCH-007, UI-010).
pub fn check_new_roof(
    name: Option<&str>,
    pitch_deg: f64,
    eave_height: f64,
    overhang: f64,
) -> Result<(), CommandError> {
    if let Some(n) = name {
        crate::edit::check_job_name(n).map_err(CommandError::out_of_range)?;
    }
    crate::edit::check_new_wall(pitch_deg, eave_height, overhang)
        .map_err(CommandError::out_of_range)
}

/// [`check_new_roof`] plus the standard-roof form's bounds of length and
/// width (`edit::check_standard_size`), for the app's `create_standard` and
/// `standard_part` as for MCP `create_standard_roof` (ARCH-001).
pub fn check_standard_roof(
    name: Option<&str>,
    length: f64,
    width: f64,
    pitch_deg: f64,
    eave_height: f64,
    overhang: f64,
) -> Result<(), CommandError> {
    check_new_roof(name, pitch_deg, eave_height, overhang)?;
    crate::edit::check_standard_size(length, width).map_err(CommandError::out_of_range)
}

/// The Export dialog's list, sheet and summary (`export::preview`) with the
/// guards of [`calc`]; `line_names` label the sheet's line codes. A job
/// whose figures are not whole is refused (`export::ready`, `DATA-006`), as
/// MCP `export_list` refuses it.
pub fn export_preview(
    project: &Project,
    title: String,
    stamp: String,
    line_names: &std::collections::BTreeMap<String, String>,
) -> Result<Value, CommandError> {
    check_input(project)?;
    let opts = crate::export::ListOptions::new(title, stamp);
    let p = crate::export::preview(project, &opts, line_names).map_err(no_figures)?;
    Ok(serde_json::to_value(p).unwrap_or(Value::Null))
}

/// [`Project::check_input`] as a command error, with its code.
pub fn check_input(project: &Project) -> Result<(), CommandError> {
    project.check_input().map_err(CommandError::input)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Point2;

    /// Audit r25 HUNT-2402 (owner decision 1): the eave raised over a
    /// wall's pitch break, as "apply height and overhang to all" did, is
    /// refused on the app's save and by `check_wall_rules`, naming the
    /// wall; a break the file already had below the eave saves around it, also
    /// after Undo put it back.
    #[test]
    fn a_save_that_puts_a_break_below_the_eave_is_refused() {
        use crate::model::PitchBreak;
        let mut before = crate::examples::find("hip").unwrap().project();
        before.parts[0].edges[0].breaks = vec![PitchBreak {
            height: 4.0,
            pitch_deg: 20.0,
        }];
        let mut after = before.clone();
        for e in &mut after.parts[0].edges {
            e.eave_height = 5.0;
        }
        let e = check_write(Some(&before), &after).unwrap_err();
        assert_eq!(e.code, "wall_rule");
        assert_eq!(
            e.detail,
            "edge 0: break_below_eave: pitch break lies below the eave"
        );
        let r = check_wall_rules(&before, &after).unwrap();
        assert_eq!(
            r,
            serde_json::json!({ "owner": "part", "index": 0, "edge": 0, "code": "break_below_eave" })
        );
        let mut fine = before.clone();
        fine.parts[0].edges[1].eave_height = 3.5;
        assert_eq!(check_wall_rules(&before, &fine).unwrap(), Value::Null);
        // Stored: an unrelated edit saves.
        let mut later = after.clone();
        later.parts[0].edges[2].material = 2;
        check_write(Some(&after), &later).unwrap();
        // Restored by Undo onto a version without it: saves too.
        let restored = RestoredObjects {
            parts: after.parts.clone(),
            ..Default::default()
        };
        assert!(check_write_restoring(Some(&before), &after, &RestoredObjects::default()).is_err());
        check_write_restoring(Some(&before), &after, &restored).unwrap();
    }

    /// Audit r2 ERR-004: a preset whose tiers the tower's limits refuse at
    /// that width is refused with the problem's code, not answered as a
    /// value out of the file's range.
    #[test]
    fn a_preset_that_does_not_fit_is_refused_with_its_code() {
        use crate::edit::towers::TowerPreset;
        let e = tower_preset(
            TowerPreset::Octagon,
            crate::geom::Point2::new(0.0, 0.0),
            70.0,
            10.0,
        )
        .unwrap_err();
        assert_eq!(e.code, "refused", "{e:?}");
        assert!(e.detail.ends_with("(tower_tier_size)"), "{e:?}");
    }

    /// Audit r2 UX-003: deleting or replacing a building through the
    /// commands takes its towers with it and says which.
    #[test]
    fn deleting_a_building_through_the_command_removes_its_tower() {
        let mut p = hip();
        let c = p.parts[0].outline()[0];
        p.towers.push(crate::tower::Tower::pyramid(
            crate::geom::Point2::new(c.x + 1.5, c.y + 1.5),
            1.0,
            8.0,
            1.0,
        ));
        let v = delete_part(&p, 0).unwrap();
        assert_eq!(v["towers_removed"], serde_json::json!([0]));
        assert_eq!(v["project"]["parts"].as_array().unwrap().len(), 0);
        assert!(v["project"].get("towers").is_none(), "{}", v["project"]);
        assert_eq!(delete_part(&p, 3).unwrap_err().code, "refused");
        let mut far = p.parts[0].clone();
        for e in &mut far.edges {
            e.start.x += 100.0;
        }
        let v = replace_part(&p, 0, far).unwrap();
        assert_eq!(v["towers_removed"], serde_json::json!([0]));
    }

    /// Toolbar check C2: the question and the delete name the same
    /// objects, and the delete removes the window on the building's roof.
    #[test]
    fn deleting_a_building_through_the_command_removes_its_window() {
        let mut p = hip();
        let c = p.parts[0].outline()[0];
        p.windows.push(crate::model::RoofWindow {
            x: c.x + 2.0,
            y: c.y + 1.0,
            width: 0.78,
            height: 1.18,
        });
        let asked = towers_removed_by(&p, 0).unwrap();
        assert_eq!(asked["removed"]["windows"], serde_json::json!([0]));
        let v = delete_part(&p, 0).unwrap();
        assert_eq!(v["removed"], asked["removed"]);
        assert_eq!(v["project"]["windows"], serde_json::json!([]));
    }

    /// Review ERR-001: Delete building of the building that carries the
    /// job's only roof opening removes it. The answer is the file format,
    /// which leaves an empty list out: a missing list is an empty one (the
    /// editor's `adoptProject`, `app/src/lib/adopt.ts`).
    #[test]
    fn deleting_the_building_with_the_only_roof_opening_leaves_none() {
        let mut p = hip();
        let c = p.parts[0].outline()[0];
        p.roof_openings.push(crate::model::Chimney {
            corners: vec![
                Point2::new(c.x + 2.0, c.y + 2.0),
                Point2::new(c.x + 2.6, c.y + 2.0),
                Point2::new(c.x + 2.6, c.y + 2.6),
                Point2::new(c.x + 2.0, c.y + 2.6),
            ],
            height: 0.0,
        });
        let mut far = p.parts[0].clone();
        for e in &mut far.edges {
            e.start.x += 40.0;
        }
        p.parts.push(far);
        let v = delete_part(&p, 0).unwrap();
        assert_eq!(v["removed"]["roof_openings"], serde_json::json!([0]));
        let left: Project = serde_json::from_value(v["project"].clone()).unwrap();
        assert!(left.roof_openings.is_empty());
        assert_eq!(left.parts.len(), 1);
    }

    /// Two hip roofs 40 m apart, with a chimney and a window on the first
    /// and a roof opening on the second.
    fn two_with_objects() -> Project {
        let mut p = hip();
        let mut far = p.parts[0].clone();
        for e in &mut far.edges {
            e.start.x += 40.0;
        }
        p.parts.push(far);
        let c = p.parts[0].outline()[0];
        let sq = |x: f64, y: f64, height: f64| crate::model::Chimney {
            corners: vec![
                Point2::new(x, y),
                Point2::new(x + 0.5, y),
                Point2::new(x + 0.5, y + 0.5),
                Point2::new(x, y + 0.5),
            ],
            height,
        };
        p.chimneys.push(sq(c.x + 3.0, c.y + 2.0, 9.0));
        p.roof_openings.push(sq(c.x + 43.0, c.y + 2.0, 0.0));
        p.windows.push(crate::model::RoofWindow {
            x: c.x + 2.0,
            y: c.y + 1.0,
            width: 0.78,
            height: 1.18,
        });
        p
    }

    /// `INP-007`: a dormer of a job too complex to calculate is deleted
    /// alone, and one that does not exist is refused.
    #[test]
    fn a_dormer_of_a_job_too_complex_can_be_deleted() {
        use crate::edit::dormers::{DormerKind, build_dormer, default_params};
        let mut p = two_with_objects();
        let c = p.parts[0].outline()[0];
        let at = Point2::new(c.x + 4.0, c.y + 1.0);
        p.dormers.push(build_dormer(&default_params(
            DormerKind::Gable,
            at,
            0.0,
            5.0,
        )));
        let r = crate::work::with_limit(1, || removed_with_dormer(&p, 0)).unwrap();
        assert_eq!(r["removed"]["chimneys"], serde_json::json!([]));
        let request = GeometryRequest::RemovedWithDormer {
            project: Box::new(p),
            dormer: 1,
        };
        assert_eq!(item_geometry(&request).unwrap_err().code, "refused");
    }

    /// Review ERR-002 / ARCH-001: Delete building and its question
    /// calculate inside the work bound; on a job too complex to calculate
    /// they still answer, with the objects judged by the plan and the flag
    /// set, so the user can always delete a building.
    #[test]
    fn a_building_of_a_job_too_complex_is_deleted_with_its_objects_judged_by_the_plan() {
        let p = two_with_objects();
        let calculated = delete_part(&p, 0).unwrap();
        assert_eq!(calculated["objects_by_plan"], false);
        let (asked, deleted) = crate::work::with_limit(1, || {
            (
                towers_removed_by(&p, 0).unwrap(),
                delete_part(&p, 0).unwrap(),
            )
        });
        assert_eq!(asked["objects_by_plan"], true, "{asked}");
        assert_eq!(deleted["objects_by_plan"], true, "{deleted}");
        assert_eq!(asked["removed"], deleted["removed"]);
        // The plan gives the same objects here as the roof does.
        assert_eq!(deleted["removed"], calculated["removed"]);
        assert_eq!(deleted["project"], calculated["project"]);
        // A part that does not exist is refused before any calculation.
        let e = crate::work::with_limit(1, || delete_part(&p, 7).unwrap_err());
        assert_eq!(e.code, "refused");
    }

    /// ERR-002 / ARCH-001: a mirror of a building on a job too complex to
    /// calculate is refused `too_complex` (it needs the window's face); a
    /// move takes the windows by the plan and says so.
    #[test]
    fn a_mirror_of_a_job_too_complex_is_refused_and_a_move_goes_by_the_plan() {
        use crate::edit::transform::PlanMap;
        let p = two_with_objects();
        let mirror = PlanMap::Mirror {
            centre: Point2::new(0.0, 0.0),
            deg: 90.0,
        };
        let e = crate::work::with_limit(1, || transform_part(&p, 0, mirror, 0).unwrap_err());
        assert_eq!(e.code, "too_complex", "{e}");
        let shift = PlanMap::Move { dx: 1.0, dy: 0.0 };
        let moved = crate::work::with_limit(1, || transform_part(&p, 0, shift, 0).unwrap());
        assert_eq!(moved["objects_by_plan"], true);
        let calculated = transform_part(&p, 0, shift, 0).unwrap();
        assert_eq!(calculated["objects_by_plan"], false);
        assert_eq!(moved["project"], calculated["project"]);
        assert!(transform_part(&p, 0, mirror, 0).is_ok());
    }

    /// Two hip buildings side by side with the given overhangs (the first
    /// one 12 x 8 at the origin, the second from x = 12.6 to 20) and, when
    /// `gables`, the second with gables only, which the core cannot roof.
    fn neighbours(second_overhang: f64, gables: bool) -> Project {
        let mut p = Project::new("N");
        let part = |x0: f64, x1: f64, pitch: f64, overhang: f64| crate::model::RoofPart {
            height: None,
            drawn_to: 0.0,
            name: "N".into(),
            edges: [(x0, 0.0), (x1, 0.0), (x1, 8.0), (x0, 8.0)]
                .iter()
                .map(|&(x, y)| crate::edit::plain_edge(Point2::new(x, y), pitch, 3.0, overhang))
                .collect(),
        };
        p.parts = vec![
            part(0.0, 12.0, 35.0, 0.5),
            part(
                12.6,
                20.0,
                if gables { 90.0 } else { 35.0 },
                second_overhang,
            ),
        ];
        p.chimneys.push(crate::model::Chimney {
            corners: vec![
                Point2::new(15.0, 2.0),
                Point2::new(15.6, 2.0),
                Point2::new(15.6, 2.6),
                Point2::new(15.0, 2.6),
            ],
            height: 6.0,
        });
        let w = |x: f64, y: f64| crate::model::RoofWindow {
            x,
            y,
            width: 0.78,
            height: 1.18,
        };
        p.windows = vec![w(12.3, 3.0), w(2.0, 1.0)];
        p
    }

    /// Review fix80 MATH-002 (P_planwin): on a job too complex to
    /// calculate, a window on the first building's east face whose level
    /// rectangle reaches over the second building's walls stays with its
    /// own building: the plan judges it by its corner.
    #[test]
    fn a_job_too_complex_keeps_a_window_with_the_building_it_stands_on() {
        use crate::edit::transform::PlanMap;
        let p = neighbours(0.0, false);
        let calculated = towers_removed_by(&p, 1).unwrap();
        assert_eq!(calculated["objects_by_plan"], false);
        let (asked, deleted, moved) = crate::work::with_limit(1, || {
            (
                towers_removed_by(&p, 1).unwrap(),
                delete_part(&p, 1).unwrap(),
                transform_part(&p, 1, PlanMap::Move { dx: 30.0, dy: 0.0 }, 0).unwrap(),
            )
        });
        assert_eq!(asked["objects_by_plan"], true);
        assert_eq!(asked["removed"], calculated["removed"], "{asked}");
        assert_eq!(
            deleted["removed"]["windows"],
            serde_json::json!([]),
            "{deleted}"
        );
        assert_eq!(moved["objects_by_plan"], true);
        assert_eq!(moved["project"]["windows"][0]["x"], 12.3, "{moved}");
        let own = crate::work::with_limit(1, || towers_removed_by(&p, 0).unwrap());
        assert_eq!(
            own["removed"]["windows"],
            serde_json::json!([0, 1]),
            "{own}"
        );
    }

    /// Review fix80 "To check": a building the core cannot roof leaves its
    /// objects to the plan, and Delete building, its question and a move
    /// say so, whatever made the roof fail; a whole roof does not.
    #[test]
    fn a_building_that_cannot_be_roofed_is_edited_with_the_plan_flag() {
        use crate::edit::transform::PlanMap;
        let p = neighbours(0.5, true);
        let asked = towers_removed_by(&p, 1).unwrap();
        let deleted = delete_part(&p, 1).unwrap();
        let moved = transform_part(&p, 1, PlanMap::Move { dx: 30.0, dy: 0.0 }, 0).unwrap();
        assert_eq!(asked["objects_by_plan"], true, "{asked}");
        assert_eq!(deleted["objects_by_plan"], true, "{deleted}");
        assert_eq!(moved["objects_by_plan"], true, "{moved}");
        assert_eq!(deleted["removed"]["chimneys"], serde_json::json!([0]));
        let whole = neighbours(0.0, false);
        assert_eq!(delete_part(&whole, 1).unwrap()["objects_by_plan"], false);
        let moved = transform_part(&whole, 1, PlanMap::Move { dx: 30.0, dy: 0.0 }, 0).unwrap();
        assert_eq!(moved["objects_by_plan"], false);
    }

    /// Review ARCH-002: the editor's replacing roof is put in place by the
    /// core (`put_in_place_of`), rounded as MCP rounds it: 9.9995 is 10.
    #[test]
    fn a_replacing_roof_is_put_in_place_by_the_core() {
        let mut old = hip().parts[0].clone();
        for e in &mut old.edges {
            e.start.x += 9.9995;
        }
        let low = old
            .outline()
            .iter()
            .map(|q| q.x)
            .fold(f64::INFINITY, f64::min);
        let new = hip().parts[0].clone();
        let v = item_geometry(&GeometryRequest::PutInPlaceOf {
            part: new.clone(),
            old: old.clone(),
        })
        .unwrap();
        let placed: crate::model::RoofPart = serde_json::from_value(v["part"].clone()).unwrap();
        let mut want = new;
        crate::edit::transform::put_in_place_of(&mut want, &old);
        assert_eq!(placed, want);
        let x = placed
            .outline()
            .iter()
            .map(|q| q.x)
            .fold(f64::INFINITY, f64::min);
        assert_eq!(x, crate::edit::round_to(low, 3));
        let mut bad = old.clone();
        bad.edges[0].start.x = f64::NAN;
        assert!(item_geometry(&GeometryRequest::PutInPlaceOf { part: bad, old }).is_err());
    }

    fn hip() -> Project {
        crate::examples::find("hip").expect("example").project()
    }

    fn far_off() -> Project {
        let mut p = hip();
        p.parts[0].edges[0].start.x = 1e12;
        p
    }

    #[test]
    fn calc_gives_totals_and_the_stored_result_status() {
        let v = calc(&hip()).expect("calculates");
        assert!(v["totals"]["roof_area"].as_f64().unwrap() > 0.0);
        assert!(v["totals"]["hip_length"].as_f64().unwrap() > 0.0);
        assert!(v.get("stored_result").is_some());
        assert_eq!(v["parts"].as_array().map(Vec::len), Some(1));
    }

    /// Roof calculations one call of `f` starts (review ARCH-006).
    fn runs(f: impl FnOnce()) -> u64 {
        let before = crate::calc::core_runs();
        f();
        crate::calc::core_runs() - before
    }

    #[test]
    fn one_request_calculates_the_roof_once() {
        // `calc` calculated the roof 3 times (5 with a stored result) before.
        let mut p = hip();
        assert_eq!(runs(|| drop(calc(&p).unwrap())), 1);
        assert_eq!(runs(|| drop(take_snapshot(&p).unwrap())), 1);
        assert_eq!(
            runs(|| drop(crate::snapshot::status(&p))),
            0,
            "no stored result"
        );
        assert!(p.set_status(crate::model::JobStatus::Offer));
        assert_eq!(runs(|| drop(calc(&p).unwrap())), 1, "with a stored result");
        assert_eq!(runs(|| drop(crate::snapshot::status(&p))), 1);
        // With an object the placements measure it on the bare roof: one
        // more calculation, of another design.
        p.chimneys.push(crate::model::Chimney {
            corners: [(3.0, 3.0), (4.0, 3.0), (4.0, 4.0), (3.0, 4.0)]
                .map(|(x, y)| crate::geom::Point2::new(x, y))
                .to_vec(),
            height: 6.0,
        });
        assert_eq!(runs(|| drop(calc(&p).unwrap())), 2, "with a chimney");
    }

    /// Audit r2: copies of a building whose towers take the job over the
    /// tiers of all towers are refused with `tower_tiers_limit`, as
    /// set_tower refuses one tower, and a save of such a job says the same.
    #[test]
    fn copies_over_the_tier_limit_are_refused_with_its_code() {
        let t = crate::edit::towers::preset(
            crate::edit::towers::TowerPreset::Baroque,
            crate::geom::Point2::new(6.0, 4.0),
            2.0,
            9.0,
        );
        let mut p = hip();
        let per = t.tiers.len();
        p.towers = vec![t; crate::tower::MAX_TIERS_TOTAL / per];
        let map = crate::edit::transform::PlanMap::Move { dx: 20.0, dy: 0.0 };
        let e = transform_part(&p, 0, map, 1).unwrap_err();
        assert_eq!(e.code, "refused", "{e}");
        assert!(
            e.detail
                .ends_with(&format!("({})", crate::edit::towers::TOWER_TIERS_LIMIT)),
            "{e}"
        );
        let mut over = p.clone();
        over.towers.push(over.towers[0].clone());
        let e = check_write(Some(&p), &over).unwrap_err();
        assert_eq!(e.code, "too_many", "{e}");
        assert!(
            e.detail
                .ends_with(&format!("({})", crate::edit::towers::TOWER_TIERS_LIMIT)),
            "{e}"
        );
    }

    /// Audit r2 UX-010: the tower dialog's pitch column asks for the rise.
    #[test]
    fn the_rise_of_a_tier_comes_from_its_pitch() {
        let t = crate::tower::Tower::pyramid(crate::geom::Point2::new(0.0, 0.0), 4.0, 9.0, 1.0);
        let v = item_geometry(&GeometryRequest::TowerTierRise {
            tower: t.clone(),
            tier: 0,
            pitch_deg: 45.0,
        })
        .unwrap();
        assert!((v["rise"].as_f64().unwrap() - 2.0).abs() < 1e-4, "{v}");
        let e = item_geometry(&GeometryRequest::TowerTierRise {
            tower: t.clone(),
            tier: 3,
            pitch_deg: 45.0,
        })
        .unwrap_err();
        assert_eq!(e.code, "refused");
        assert!(e.detail.ends_with("(tower_tier_pitch)"), "{e}");
        let e = item_geometry(&GeometryRequest::TowerTierRise {
            tower: t,
            tier: 0,
            pitch_deg: 90.0,
        })
        .unwrap_err();
        assert!(e.detail.ends_with("(tower_tier_pitch)"), "{e}");
    }

    /// Audit r2 UX-007: the editor straightens and reshapes an arc, finds
    /// it from any of its walls and refuses a wall of no arc with its code.
    #[test]
    fn an_arc_is_found_straightened_and_reshaped() {
        let bent = arc_edit(
            &hip(),
            0,
            ArcEdit::BendWall {
                index: 0,
                bulge: 2.0,
                segments: None,
            },
        )
        .unwrap();
        let walls = bent.parts[0].edges.len();
        let v = item_geometry(&GeometryRequest::ArcRun {
            part: bent.parts[0].clone(),
            edge: 2,
        })
        .unwrap();
        assert_eq!(v["run"]["start"], 0);
        assert!(
            (v["run"]["bulge"].as_f64().unwrap() - 2.0).abs() < 2e-3,
            "{v}"
        );
        let none = item_geometry(&GeometryRequest::ArcRun {
            part: hip().parts[0].clone(),
            edge: 0,
        })
        .unwrap();
        assert!(none["run"].is_null(), "{none}");
        let flat = arc_edit(&bent, 0, ArcEdit::StraightenArc { index: 1 }).unwrap();
        assert_eq!(flat.parts[0].edges.len(), hip().parts[0].edges.len());
        let again = arc_edit(
            &bent,
            0,
            ArcEdit::ReshapeArc {
                index: 1,
                bulge: 1.0,
                segments: Some(4),
            },
        )
        .unwrap();
        assert!(walls > 4 + 3);
        assert_eq!(again.parts[0].edges.len(), 4 + 3);
        let e = arc_edit(&hip(), 0, ArcEdit::StraightenArc { index: 0 }).unwrap_err();
        assert_eq!(e.code, "refused");
        assert!(
            e.detail
                .ends_with(&format!("({})", crate::edit::arcs::ARC_NONE)),
            "{e}"
        );
    }

    /// Audit r3 UX-004: a rounded corner's `arc_run` answer names the
    /// sharp corner it replaced and its radius, so the editor offers
    /// "Remove the rounding" and "Change the radius"; a bent wall has
    /// neither.
    #[test]
    fn a_rounded_corner_is_told_with_its_corner_and_radius() {
        let p = hip();
        let corner = p.parts[0].edges[1].start;
        let round = arc_edit(
            &p,
            0,
            ArcEdit::RoundCorner {
                index: 1,
                radius: 2.5,
                segments: None,
            },
        )
        .unwrap();
        let v = item_geometry(&GeometryRequest::ArcRun {
            part: round.parts[0].clone(),
            edge: 2,
        })
        .unwrap();
        assert!(!v["run"].is_null(), "{v}");
        assert!(
            (v["corner"]["x"].as_f64().unwrap() - corner.x).abs() < 1e-3,
            "{v}"
        );
        assert!(
            (v["corner"]["y"].as_f64().unwrap() - corner.y).abs() < 1e-3,
            "{v}"
        );
        assert!((v["radius"].as_f64().unwrap() - 2.5).abs() < 2e-3, "{v}");
        let bent = arc_edit(
            &p,
            0,
            ArcEdit::BendWall {
                index: 0,
                bulge: 2.0,
                segments: None,
            },
        )
        .unwrap();
        let b = item_geometry(&GeometryRequest::ArcRun {
            part: bent.parts[0].clone(),
            edge: 1,
        })
        .unwrap();
        assert!(
            !b["run"].is_null() && b["corner"].is_null() && b["radius"].is_null(),
            "{b}"
        );
    }

    /// Audit ERR-004: refusals that are not about a value carry their own
    /// code at the end of the detail (as a tower's problems do).
    #[test]
    fn a_missing_building_or_a_full_job_is_refused_with_its_own_code() {
        let e = arc_edit(
            &hip(),
            5,
            ArcEdit::BendWall {
                index: 0,
                bulge: 1.0,
                segments: None,
            },
        )
        .unwrap_err();
        assert_eq!(e.code, "refused");
        assert!(e.detail.starts_with("part 5 does not exist"), "{e}");
        assert!(
            e.detail
                .ends_with(&format!("({})", crate::edit::arcs::ARC_NO_PART)),
            "{e}"
        );
        let t = crate::edit::towers::preset(
            crate::edit::towers::TowerPreset::Pyramid,
            crate::geom::Point2::new(0.0, 0.0),
            2.0,
            9.0,
        );
        let mut p = hip();
        p.towers = vec![t.clone(); crate::tower::MAX_TOWERS];
        let e = set_tower(&p, None, t).unwrap_err();
        assert_eq!(e.code, "refused");
        assert!(
            e.detail
                .ends_with(&format!("({})", crate::edit::towers::TOWER_LIMIT)),
            "{e}"
        );
    }

    #[test]
    fn calc_refuses_out_of_range_input_with_its_code() {
        let e = calc(&far_off()).unwrap_err();
        assert_eq!(e.code, "out_of_range");
        assert!(!e.detail.is_empty());
        assert_eq!(calc_breakdown(&far_off()).unwrap_err().code, "out_of_range");
        assert_eq!(take_snapshot(&far_off()).unwrap_err().code, "out_of_range");
    }

    #[test]
    fn too_many_parts_are_refused_with_their_own_code() {
        let mut p = hip();
        let part = p.parts[0].clone();
        p.parts = vec![part; crate::model::MAX_PARTS + 1];
        for e in [
            calc(&p).unwrap_err(),
            calc_breakdown(&p).unwrap_err(),
            take_snapshot(&p).unwrap_err(),
            check_windows(&p).unwrap_err(),
        ] {
            assert_eq!(e.code, "too_many", "{e}");
        }
        assert_eq!(check_windows(&far_off()).unwrap_err().code, "out_of_range");
        assert!(check_windows(&hip()).unwrap().is_null());
    }

    #[test]
    fn snapshot_of_a_job_without_a_building_is_refused() {
        // An empty job has no figures to make an offer with (UX-102).
        let mut p = hip();
        p.parts.clear();
        assert_eq!(take_snapshot(&p).unwrap_err().code, "no_building");
        assert_eq!(
            crate::snapshot::take_checked(&p),
            Err(crate::snapshot::Refused::NoBuilding)
        );
    }

    /// Audit ARCH-004 / MATH-011: towers alone are figures to offer, and
    /// Clear removes them with the rest.
    #[test]
    fn a_job_of_towers_only_has_figures_and_clear_removes_them() {
        let mut p = hip();
        p.parts.clear();
        p.dormers.clear();
        p.chimneys.clear();
        p.windows.clear();
        p.roof_openings.clear();
        p.towers.push(crate::edit::towers::preset(
            crate::edit::towers::TowerPreset::Cone,
            crate::geom::Point2::new(0.0, 0.0),
            3.0,
            8.0,
        ));
        assert!(take_snapshot(&p).is_ok());
        assert_eq!(
            crate::quantities::RoofCoverage::of(&p, 0),
            crate::quantities::RoofCoverage::Complete
        );
        assert!(crate::edit::clear_roof(&mut p));
        assert!(p.towers.is_empty());
    }

    /// Audit 2026-11-21 TEST-203: hand-drawn faces alone are figures to
    /// offer, not "no building".
    #[test]
    fn snapshot_of_hand_drawn_faces_only_is_taken() {
        let mut p = hip();
        p.parts.clear();
        p.manual_faces.push(crate::model::ManualFace {
            points: [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)]
                .iter()
                .map(|&(x, y)| crate::geom::Point2::new(x, y))
                .collect(),
            pitch_deg: 30.0,
            label: String::new(),
            material: 1,
        });
        let s = take_snapshot(&p).unwrap();
        let want = 16.0 / 30f64.to_radians().cos();
        assert!((s.roof_area - want).abs() < 0.01, "{}", s.roof_area);
    }

    #[test]
    fn breakdown_and_snapshot_match_the_calculation() {
        let p = hip();
        let v = calc(&p).unwrap();
        let s = take_snapshot(&p).unwrap();
        let area = v["totals"]["roof_area"].as_f64().unwrap();
        assert!(
            (s.roof_area - area).abs() < 0.006,
            "{} vs {area}",
            s.roof_area
        );
        let b = calc_breakdown(&p).unwrap();
        assert!(!b.is_null());
    }

    fn gable_job() -> Project {
        crate::examples::find("gable").expect("example").project()
    }

    #[test]
    fn a_save_and_the_editor_refuse_a_chimney_put_off_the_roof() {
        let before = gable_job();
        let mut p = before.clone();
        p.chimneys.push(crate::model::Chimney {
            corners: [(12.2, 5.5), (12.8, 5.5), (12.8, 6.1), (12.2, 6.1)]
                .map(|(x, y)| crate::geom::Point2::new(x, y))
                .to_vec(),
            height: 9.0,
        });
        let e = check_write(Some(&before), &p).unwrap_err();
        assert!(e.detail.starts_with("object_off_roof: chimney 0"), "{e:?}");
        let v = object_off_roof(&before, &p).unwrap();
        assert_eq!(v["kind"], "chimney");
        assert_eq!(v["index"], 0);
        assert!(object_off_roof(&before, &before).unwrap().is_null());
    }

    #[test]
    fn a_save_after_undo_does_not_judge_the_restored_object_again() {
        let chimney = |x: f64| crate::model::Chimney {
            corners: [(x, 5.5), (x + 0.6, 5.5), (x + 0.6, 6.1), (x, 6.1)]
                .map(|(x, y)| crate::geom::Point2::new(x, y))
                .to_vec(),
            height: 9.0,
        };
        // The file holds the chimney moved onto the roof; Undo puts it back at 12.2 (off).
        let mut before = gable_job();
        before.chimneys.push(chimney(10.0));
        let mut after = before.clone();
        after.chimneys[0] = chimney(12.2);
        assert!(check_write(Some(&before), &after).is_err());
        let restored = RestoredObjects {
            chimneys: vec![chimney(12.2)],
            ..Default::default()
        };
        check_write_restoring(Some(&before), &after, &restored).unwrap();
        // An edit made after it saves too (the file now holds the off-roof state).
        let mut later = after.clone();
        later.parts[0].edges[0].pitch_deg = 35.0;
        check_write(Some(&after), &later).unwrap();
        // Another chimney the restore did not bring back is still judged.
        let mut moved = after.clone();
        moved.chimneys[0] = chimney(12.4);
        assert!(check_write_restoring(Some(&before), &moved, &restored).is_err());
    }

    /// The 10 x 8 m hip roof, a pyramid tower 2 m at (5, 1.6) and a gable
    /// dormer 1.6 m wide at `x` (at 4.2 it runs 2.2 m² into the shaft).
    fn tower_job(x: f64) -> Project {
        use crate::edit::dormers::{DormerKind, build_dormer, default_params};
        let e = |x: f64, y: f64| {
            crate::edit::plain_edge(crate::geom::Point2::new(x, y), 40.0, 3.0, 0.0)
        };
        let mut p = Project::new("Tower");
        p.parts.push(crate::model::RoofPart::new(
            "House",
            vec![e(0.0, 0.0), e(10.0, 0.0), e(10.0, 8.0), e(0.0, 8.0)],
        ));
        p.towers.push(crate::tower::Tower::pyramid(
            crate::geom::Point2::new(5.0, 1.6),
            2.0,
            8.0,
            3.0,
        ));
        let mut d = default_params(
            DormerKind::Gable,
            crate::geom::Point2::new(x, 0.3),
            0.0,
            4.26,
        );
        d.width = 1.6;
        p.dormers.push(build_dormer(&d));
        p
    }

    /// Audit r23 ARCH-2201 / TEST-2202: Undo puts a dormer back where the
    /// job had it, also into a tower's shaft: after a move out of the
    /// shaft, and after a deletion; the restore saves.
    #[test]
    fn undo_puts_a_dormer_back_into_a_shaft_it_already_stood_in() {
        let inside = tower_job(4.2);
        let clear = tower_job(0.8);
        assert!(check_write(Some(&inside), &clear).is_ok());
        let restored = RestoredObjects {
            dormers: inside.dormers.clone(),
            ..Default::default()
        };
        check_write_restoring(Some(&clear), &inside, &restored).unwrap();
        // Deleted, then Undo.
        let mut deleted = inside.clone();
        deleted.dormers.clear();
        assert!(check_write(Some(&inside), &deleted).is_ok());
        check_write_restoring(Some(&deleted), &inside, &restored).unwrap();
        // Without the restored list, the deleted dormer coming back is new.
        let e = check_write(Some(&deleted), &inside).unwrap_err();
        assert!(e.detail.starts_with("object_off_roof: dormer 0"), "{e:?}");
    }

    /// Audit r23 ARCH-2201: a tower Undo puts back over a chimney saves.
    #[test]
    fn undo_puts_a_tower_back_over_a_chimney() {
        let mut job = gable_job();
        job.chimneys.push(crate::model::Chimney {
            corners: [(5.8, 1.8), (6.2, 1.8), (6.2, 2.2), (5.8, 2.2)]
                .map(|(x, y)| crate::geom::Point2::new(x, y))
                .to_vec(),
            height: 9.0,
        });
        let mut with = job.clone();
        with.towers.push(crate::tower::Tower::pyramid(
            crate::geom::Point2::new(6.0, 2.0),
            2.0,
            4.0,
            2.0,
        ));
        let e = check_write(Some(&job), &with).unwrap_err();
        assert!(e.detail.starts_with("tower_over_object: tower 0"), "{e:?}");
        let restored = RestoredObjects {
            towers: with.towers.clone(),
            ..Default::default()
        };
        check_write_restoring(Some(&job), &with, &restored).unwrap();
    }

    /// Audit r23 UX-2201: the tower dialog's OK over a chimney answers
    /// `tower_over_object` naming the chimney, before anything is stored.
    #[test]
    fn the_tower_dialog_refuses_a_tower_over_a_chimney() {
        let mut job = gable_job();
        job.chimneys.push(crate::model::Chimney {
            corners: [(5.8, 1.8), (6.2, 1.8), (6.2, 2.2), (5.8, 2.2)]
                .map(|(x, y)| crate::geom::Point2::new(x, y))
                .to_vec(),
            height: 9.0,
        });
        let t = crate::tower::Tower::pyramid(crate::geom::Point2::new(6.0, 2.0), 2.0, 4.0, 2.0);
        let e = set_tower(&job, None, t.clone()).unwrap_err();
        assert_eq!(e.code, "tower_over_object", "{e:?}");
        assert!(e.detail.contains("would stand over chimney 0"), "{e:?}");
        let mut beside = t;
        beside.center = crate::geom::Point2::new(3.0, 6.0);
        assert!(set_tower(&job, None, beside).is_ok());
    }

    /// Undo of a delete puts back a dormer that a tower set over it later
    /// left standing in the shaft: the save takes it as the job's own state
    /// (review 2026-11-30 ERR-001 of PR #66).
    #[test]
    fn a_save_after_undo_brings_back_a_dormer_in_a_tower_shaft() {
        let mut with = gable_job();
        with.towers = serde_json::from_str(
            r#"[{"center": {"x": 6.0, "y": 2.0}, "shape": "rectangle", "width": 2.0,
                "base_height": 12.0, "tiers": [{"rise": 2.0, "top_width": 0.0}]}]"#,
        )
        .unwrap();
        with.dormers = serde_json::from_str(r#"[{"edges": [{"start": {"x": 5.2, "y": 0.3}, "pitch_deg": 45.0, "eave_height": 4.26, "overhang": 0.0, "direction_rad": 4.71238898038469}, {"start": {"x": 5.2, "y": 0.3}, "pitch_deg": 90.0, "eave_height": 4.26, "overhang": 0.0}, {"start": {"x": 6.8, "y": 0.3}, "pitch_deg": 45.0, "eave_height": 4.26, "overhang": 0.0, "direction_rad": 1.5707963267948966}], "end": {"x": 6.8, "y": 0.3}}]"#).unwrap();
        let mut without = with.clone();
        without.dormers.clear();
        let e = check_write(Some(&without), &with).unwrap_err();
        assert!(e.detail.starts_with("object_off_roof: dormer 0"), "{e:?}");
        let restored = RestoredObjects {
            dormers: with.dormers.clone(),
            ..Default::default()
        };
        check_write_restoring(Some(&without), &with, &restored).unwrap();
    }

    #[test]
    fn the_helper_preview_names_what_changes_and_what_is_the_same() {
        use crate::edit::calc::BuildUpEave;
        use crate::edit::helper::HelperRequest;
        let p = gable_job();
        let req = HelperRequest::BuildUp {
            thickness: 0.2,
            eave: BuildUpEave::Normal,
        };
        let v = roof_helper_preview(&p, 0, 0, &req).unwrap();
        assert_eq!(v["unchanged"], false);
        assert!(
            v["patches"]["0"]["eave_height"].as_f64().unwrap() > p.parts[0].edges[0].eave_height
        );
        // Nothing to change: the values equal the wall's.
        let zero = HelperRequest::BuildUp {
            thickness: 0.0,
            eave: BuildUpEave::Normal,
        };
        let v = roof_helper_preview(&p, 0, 0, &zero).unwrap();
        assert_eq!(v["unchanged"], true);
        assert!(v["patches"].as_object().unwrap().is_empty());
        // A wall that does not exist is a refusal, not a panic.
        assert_eq!(
            roof_helper_preview(&p, 0, 99, &req).unwrap_err().code,
            "refused"
        );
        assert_eq!(
            roof_helper_context(&p, 7, 0, false).unwrap_err().code,
            "refused"
        );
        assert_eq!(
            roof_helper_preview(&far_off(), 0, 0, &req)
                .unwrap_err()
                .code,
            "out_of_range"
        );
    }

    #[test]
    fn the_helper_apply_gives_the_project_back_and_refuses_what_changes_nothing() {
        use crate::edit::calc::BuildUpEave;
        use crate::edit::helper::HelperRequest;
        let p = gable_job();
        let req = HelperRequest::BuildUp {
            thickness: 0.2,
            eave: BuildUpEave::Normal,
        };
        let next = roof_helper_apply(&p, 0, 0, &req).unwrap();
        assert!(next.parts[0].edges[0].overhang > p.parts[0].edges[0].overhang);
        let zero = HelperRequest::BuildUp {
            thickness: 0.0,
            eave: BuildUpEave::Normal,
        };
        assert_eq!(
            roof_helper_apply(&p, 0, 0, &zero).unwrap_err().code,
            "refused"
        );
    }

    #[test]
    fn the_round_arc_answers_out_of_range_values_with_no_arc() {
        use crate::edit::round::{ArcInput, ArcMode};
        let input = ArcInput {
            span: 8.0,
            overhang: 0.5,
            eave_height: 3.0,
            segments: 0,
            mode: ArcMode::Default,
            value: 0.0,
        };
        let v = round_arc(&input).unwrap();
        assert!(v["arc"]["radius"].as_f64().unwrap() > 4.5);
        assert_eq!(v["min_radius"].as_f64(), Some(4.5));
        assert_eq!(v["default_arc"], v["arc"]);
        let small = ArcInput {
            mode: ArcMode::Radius,
            value: 1.0,
            ..input
        };
        let v = round_arc(&small).unwrap();
        assert!(v["arc"].is_null() && v["default_arc"].is_object());
        let huge = ArcInput {
            span: 1e300,
            ..input
        };
        assert_eq!(round_arc(&huge).unwrap_err().code, "out_of_range");
    }

    #[test]
    fn item_geometry_answers_shapes_and_refuses_what_it_cannot_do() {
        let ask = |v: Value| item_geometry(&serde_json::from_value(v).unwrap());
        let c = ask(
            serde_json::json!({ "op": "chimney_from_rect", "x": 4, "y": 1, "width": 0.6,
            "depth": 0.6, "rotation_deg": 20, "height": 6 }),
        )
        .unwrap();
        let corners = c["corners"].clone();
        assert_eq!(corners.as_array().map(Vec::len), Some(4));
        // The box gets stretched; the same box gives the corners back.
        let b = crate::edit::openings::opening_box(
            &serde_json::from_value::<Vec<crate::geom::Point2>>(corners.clone()).unwrap(),
        )
        .unwrap();
        let same = ask(serde_json::json!({ "op": "reshape_opening", "corners": corners, "to": b }))
            .unwrap();
        assert_eq!(same["corners"], corners);
        let wide = ask(
            serde_json::json!({ "op": "reshape_opening", "corners": corners,
            "to": { "x": b.x, "y": b.y, "width": 0.0, "depth": b.depth, "rotation_deg": b.rotation_deg } }),
        );
        assert_eq!(wide.unwrap_err().code, "refused");
        let far = ask(
            serde_json::json!({ "op": "reshape_opening", "corners": [{"x": 1e12, "y": 0}],
            "to": { "x": 0, "y": 0, "width": 1, "depth": 1, "rotation_deg": 0 } }),
        );
        assert_eq!(far.unwrap_err().code, "out_of_range");
        // Face area: plan area over the cosine, 0 where the core says so.
        let face = |pitch: f64| {
            serde_json::json!({ "op": "face_area", "face": { "points": [
            {"x": 0, "y": 0}, {"x": 4, "y": 0}, {"x": 4, "y": 3}, {"x": 0, "y": 3}], "pitch_deg": pitch } })
        };
        assert_eq!(ask(face(0.0)).unwrap()["area"], 12.0);
        assert!((ask(face(60.0)).unwrap()["area"].as_f64().unwrap() - 24.0).abs() < 1e-9);
        assert_eq!(ask(face(89.99999)).unwrap()["area"], 0.0);
        // A new face: refused with the reason's code when its outline
        // crosses itself (HUNT-1801), accepted in order.
        let check = |pts: Value| {
            ask(
                serde_json::json!({ "op": "check_face", "face": { "points": pts, "pitch_deg": 30 } }),
            )
        };
        let bow = serde_json::json!([{"x": 1, "y": 1}, {"x": 6, "y": 6}, {"x": 6, "y": 1}, {"x": 1, "y": 6}]);
        assert_eq!(check(bow).unwrap()["refused"], "face_crosses");
        let square = serde_json::json!([{"x": 1, "y": 1}, {"x": 6, "y": 1}, {"x": 6, "y": 6}, {"x": 1, "y": 6}]);
        assert_eq!(check(square).unwrap()["refused"], Value::Null);
        let far = serde_json::json!([{"x": 1e12, "y": 1}, {"x": 6, "y": 1}, {"x": 6, "y": 6}]);
        assert_eq!(check(far).unwrap_err().code, "out_of_range");
    }

    #[test]
    fn transform_commands_move_copy_and_refuse() {
        use crate::edit::transform::PlanMap;
        let p = gable_job();
        let moved = transform_part(&p, 0, PlanMap::Move { dx: 2.0, dy: 0.0 }, 0).unwrap();
        assert_eq!(moved["parts"], serde_json::json!([0]));
        let x0 = p.parts[0].edges[0].start.x;
        assert_eq!(
            moved["project"]["parts"][0]["edges"][0]["start"]["x"].as_f64(),
            Some(x0 + 2.0)
        );
        let copies = transform_part(&p, 0, PlanMap::Move { dx: 20.0, dy: 0.0 }, 2).unwrap();
        assert_eq!(copies["parts"], serde_json::json!([1, 2]));
        // A building stored with a direction change moves and is not copied:
        // the copy would be a new one with such a wall (INP-007).
        let mut old = p.clone();
        let mut wall = old.parts[0].edges[1].clone();
        wall.direction_rad = Some(std::f64::consts::FRAC_PI_4);
        old.parts[0].edges.insert(1, wall);
        assert!(transform_part(&old, 0, PlanMap::Move { dx: 2.0, dy: 0.0 }, 0).is_ok());
        let e = transform_part(&old, 0, PlanMap::Move { dx: 20.0, dy: 0.0 }, 2).unwrap_err();
        assert_eq!(e.code, "not_buildable");
        assert!(e.detail.starts_with("direction_change: part 1, edge 1: "));
        assert_eq!(
            transform_part(&p, 5, PlanMap::Move { dx: 1.0, dy: 0.0 }, 0)
                .unwrap_err()
                .code,
            "refused"
        );
        assert_eq!(
            transform_part(&p, 0, PlanMap::Move { dx: 1.0, dy: 0.0 }, 51)
                .unwrap_err()
                .code,
            "refused"
        );
        assert_eq!(
            transform_part(&far_off(), 0, PlanMap::Move { dx: 1.0, dy: 0.0 }, 0)
                .unwrap_err()
                .code,
            "out_of_range"
        );
        let w = offset_wall(&p, 0, 0, 1.0).unwrap();
        assert_ne!(w.parts[0].edges[0].start, p.parts[0].edges[0].start);
        assert_eq!(offset_wall(&p, 0, 99, 1.0).unwrap_err().code, "refused");
        assert_eq!(
            offset_wall(&p, 0, 0, f64::INFINITY).unwrap_err().code,
            "out_of_range"
        );
        let ask = |v: Value| item_geometry(&serde_json::from_value(v).unwrap());
        let poly = ask(serde_json::json!({ "op": "regular_polygon", "centre": {"x": 0, "y": 0}, "sides": 6, "side": 2 })).unwrap();
        assert_eq!(poly["corners"].as_array().map(Vec::len), Some(6));
        assert_eq!(ask(serde_json::json!({ "op": "regular_polygon", "centre": {"x": 0, "y": 0}, "sides": 1000000000, "side": 2 })).unwrap_err().code, "refused");
        let m = ask(
            serde_json::json!({ "op": "merge_dropped_corner", "part": p.parts[0], "vertex": 1 }),
        )
        .unwrap();
        assert_eq!(m["merged"], false);
        let r = ask(serde_json::json!({ "op": "without_repeats", "points": [{"x": 0, "y": 0}, {"x": 0, "y": 0.001}, {"x": 1, "y": 0}] })).unwrap();
        assert_eq!(r["points"].as_array().map(Vec::len), Some(2));
        let c = ask(serde_json::json!({ "op": "part_centre", "part": p.parts[0] })).unwrap();
        assert!(c["centre"]["x"].is_number());
        // UX-005: a typed wall length keeps the outline's angles.
        let l = ask(serde_json::json!({ "op": "set_wall_length", "part": p.parts[0], "edge": 0, "length": 20 })).unwrap();
        let part: crate::model::RoofPart = serde_json::from_value(l["part"].clone()).unwrap();
        let (e0, e1) = (&p.parts[0].edges, &part.edges);
        let len = |es: &[crate::model::EdgeDef], i: usize| {
            es[i].start.distance(es[(i + 1) % es.len()].start)
        };
        assert!((len(e1, 0) - 20.0).abs() < 1e-9);
        assert!(
            (len(e1, 1) - len(e0, 1)).abs() < 1e-9,
            "the next wall keeps its length"
        );
        assert_eq!(ask(serde_json::json!({ "op": "set_wall_length", "part": p.parts[0], "edge": 99, "length": 5 })).unwrap_err().code, "refused");
        assert_eq!(ask(serde_json::json!({ "op": "set_wall_length", "part": p.parts[0], "edge": 0, "length": 1e300 })).unwrap_err().code, "out_of_range");
        // The operation that made a wall without length is gone.
        let marker = serde_json::json!({ "op": "insert_direction_change", "part": p.parts[0], "edge": 1, "pitch_deg": 38.0 });
        let e = serde_json::from_value::<GeometryRequest>(marker).map(|_| ());
        assert!(e.unwrap_err().to_string().contains("unknown variant"));
    }

    #[test]
    fn errors_serialize_as_the_ui_reads_them() {
        let e = CommandError::out_of_range("x = 1e12".into());
        assert_eq!(
            serde_json::to_value(&e).unwrap(),
            serde_json::json!({ "code": "out_of_range", "detail": "x = 1e12" })
        );
    }

    /// Audit r24 ERR-2301 / TEST-2301: a building moved with its tower onto
    /// another building's chimney is refused by the transform itself, with
    /// the save's answer, not adopted by the editor for every later save to
    /// fail.
    #[test]
    fn a_building_moved_with_its_tower_onto_another_buildings_chimney_is_refused() {
        use crate::edit::transform::PlanMap;
        use crate::geom::Point2;
        let mut job = crate::examples::find("gable").unwrap().project();
        let copy = transform_part(&job, 0, PlanMap::Move { dx: 16.0, dy: 0.0 }, 1).unwrap();
        job = serde_json::from_value(copy["project"].clone()).unwrap();
        assert_eq!(job.parts.len(), 2);
        job.chimneys.push(crate::model::Chimney {
            corners: [(19.1, 4.1), (19.5, 4.1), (19.5, 4.5), (19.1, 4.5)]
                .map(|(x, y)| Point2::new(x, y))
                .to_vec(),
            height: 9.0,
        });
        job.towers.push(crate::tower::Tower::pyramid(
            Point2::new(6.0, 4.0),
            2.0,
            12.0,
            3.0,
        ));
        check_write(None, &job).expect("the start job is fine");
        let e = transform_part(&job, 0, PlanMap::Move { dx: 13.0, dy: 0.0 }, 0).unwrap_err();
        assert_eq!(e.code, "out_of_range", "{e:?}");
        assert!(
            e.detail
                .starts_with("tower_over_object: tower 0 would stand over chimney 0"),
            "{e:?}"
        );
        // Moved beside it: still a plain move.
        transform_part(&job, 0, PlanMap::Move { dx: 0.0, dy: -20.0 }, 0).expect("a free move");
    }

    // ---- a save judged inside its work bound (`INP-004`, `INP-007`) ----

    /// An L-shaped house, 10 x 10 m, with a roof window near its corner (10, 0).
    fn l_house() -> Project {
        let corners = [
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 6.0),
            (6.0, 6.0),
            (6.0, 10.0),
            (0.0, 10.0),
        ];
        let wall =
            |&(x, y): &(f64, f64)| crate::edit::plain_edge(Point2::new(x, y), 35.0, 3.0, 0.5);
        let mut p = Project::new("House");
        let part = crate::model::RoofPart::new("House", corners.iter().map(wall).collect());
        p.parts.push(part);
        p.windows.push(crate::model::RoofWindow {
            x: 4.0,
            y: 1.45,
            width: 0.8,
            height: 0.8,
        });
        p
    }

    fn moved_house(p: &Project, dx: f64, dy: f64) -> Project {
        let map = crate::edit::transform::PlanMap::Move { dx, dy };
        let answer = transform_part(p, 0, map, 0).unwrap();
        serde_json::from_value(answer["project"].clone()).unwrap()
    }

    /// The steps `f` counts without a bound.
    fn steps_of<T>(f: impl FnOnce() -> T) -> u64 {
        crate::work::bounded_by(u64::MAX, f).1
    }

    /// Review 2026-12-30 CODE-003: the 32 states Undo went over used up the
    /// bound, and the rules of the objects were then skipped for a job that
    /// alone is judged with ease. The refusal of the save stands.
    #[test]
    fn states_put_back_that_use_up_the_work_do_not_excuse_a_refused_save() {
        let before = l_house();
        let states: Vec<Project> = (0..MAX_SAVE_STEPS)
            .map(|i| {
                let mut s = before.clone();
                s.windows[0].x = 2.0 + 0.05 * i as f64;
                s
            })
            .collect();
        let mut after = states[MAX_SAVE_STEPS - 1].clone();
        after.windows.push(crate::model::RoofWindow {
            x: 1.0,
            y: 0.5,
            width: 20.0,
            height: 20.0,
        });
        let back = RestoredObjects {
            parts: before.parts.clone(),
            windows: states.iter().map(|s| s.windows[0].clone()).collect(),
            states: states
                .iter()
                .map(|s| RestoredState {
                    parts: s.parts.clone(),
                    windows: s.windows.clone(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let plain = check_write(Some(&before), &after).expect_err("larger than the face");
        assert_eq!(plain.code, "out_of_range", "{plain:?}");
        let alone = steps_of(|| check_write(Some(&before), &after));
        crate::work::with_limit(4 * alone, || {
            check_write(Some(&before), &after).expect_err("judged inside the bound");
            let got = check_write_restoring(Some(&before), &after, &back);
            assert_eq!(got.map_err(|e| e.code), Err("out_of_range"));
            // Also where the save brings its steps.
            let got = check_write_stepwise(Some(&before), &states, &after, &back);
            assert_eq!(got.map_err(|e| e.code), Err("out_of_range"));
        });
    }

    /// GAP-ARCH-001: one save is one calculation's worth of work, not one for
    /// each of its links. Over the bound the refusal is the one of the save as
    /// one write.
    #[test]
    fn the_steps_of_one_save_share_one_work_bound() {
        let job = l_house();
        let mut cut = job.clone();
        crate::edit::corners::delete_corner(&mut cut.parts[0].edges, 1);
        // The corner deleted, then the building moved a little with each step.
        let steps: Vec<Project> = (0..MAX_SAVE_STEPS)
            .map(|i| moved_house(&cut, 0.1 * i as f64, 0.0))
            .collect();
        let after = moved_house(&cut, 7.0, 4.0);
        let none = RestoredObjects::default();
        let refused = check_write(Some(&job), &after).expect_err("as one write");
        let save = || check_write_stepwise(Some(&job), &steps, &after, &none);
        // With work enough every step passes.
        crate::work::with_limit(2 * steps_of(save), || assert_eq!(save(), Ok(())));
        // A few of the steps' worth is not enough for 33 different roofs.
        let one = steps_of(|| check_write(Some(&job), &after))
            .max(steps_of(|| check_write(Some(&steps[1]), &steps[2])));
        crate::work::with_limit(4 * one, || assert_eq!(save(), Err(refused)));
    }

    /// ARCH, review 2026-12-30: a step too complex to judge is no step that
    /// passed. Here the window is put off the roof while twenty other
    /// buildings stand in the job, which are deleted again.
    #[test]
    fn a_step_too_complex_to_judge_passes_nothing() {
        let job = l_house();
        let mut after = job.clone();
        after.windows[0].x += 40.0;
        let mut heavy = after.clone();
        for i in 1..=20 {
            let mut part = job.parts[0].clone();
            for e in &mut part.edges {
                e.start.y += 30.0 * f64::from(i);
            }
            heavy.parts.push(part);
        }
        let refused = check_write(Some(&job), &after).expect_err("off the roof");
        assert!(refused.detail.contains("object_off_roof"), "{refused:?}");
        let one = steps_of(|| check_write(Some(&job), &after));
        crate::work::with_limit(2 * one, || {
            let none = RestoredObjects::default();
            // Alone such a job is saved without the objects judged (ERR-003).
            assert_eq!(check_write(Some(&job), &heavy), Ok(()));
            let got = check_write_stepwise(Some(&job), &[heavy.clone()], &after, &none);
            assert_eq!(got, Err(refused.clone()));
        });
    }

    /// A window off the roof by itself, for the job after.
    fn far_window() -> crate::model::RoofWindow {
        crate::model::RoofWindow {
            x: 900.0,
            y: 900.0,
            width: 1.0,
            height: 1.0,
        }
    }

    /// Review round 2, R2-7: the roof of the job before used up part of the
    /// bound of the job after, so a job that calculates by itself inside it had
    /// its object rules skipped as soon as it was not a new one. They are
    /// skipped only for a job that is too complex by itself.
    #[test]
    fn a_job_that_calculates_inside_the_bound_has_its_objects_judged() {
        let before = l_house();
        let mut after = before.clone();
        after.windows.push(far_window());
        let alone = steps_of(|| check_write(None, &after));
        let none = RestoredObjects::default();
        for tenths in [11, 13, 15, 17, 19, 22, 25, 30] {
            crate::work::with_limit(alone * tenths / 10, || {
                let code = |r: Result<(), CommandError>| r.map_err(|e| e.code);
                let what = format!("{tenths} tenths of the {alone} steps of the job after");
                let refused = Err("out_of_range");
                assert_eq!(code(check_write(None, &after)), refused, "new, {what}");
                assert_eq!(
                    code(check_write(Some(&before), &after)),
                    refused,
                    "over the job, {what}"
                );
                assert_eq!(
                    code(check_write_stepwise(Some(&before), &[], &after, &none)),
                    refused,
                    "the editor's save, {what}"
                );
            });
        }
    }

    /// The other side of it: what the job had already is still its own at such
    /// a bound, so the job before is measured too.
    #[test]
    fn what_the_job_had_stays_its_own_near_the_bound() {
        let mut before = l_house();
        before.windows.push(far_window());
        let mut after = before.clone();
        after.parts[0].edges[3].overhang = 0.6;
        let alone = steps_of(|| check_write(None, &after));
        let none = RestoredObjects::default();
        for tenths in [11, 15, 19, 25, 30] {
            crate::work::with_limit(alone * tenths / 10, || {
                assert_eq!(check_write(Some(&before), &after), Ok(()), "{tenths}");
                let got = check_write_stepwise(Some(&before), &[], &after, &none);
                assert_eq!(got, Ok(()), "{tenths}");
            });
        }
    }

    /// Review round 2, R2-7: two round chimneys in one place, which the job had
    /// already, are measured in every step of a save that moves one of them, by
    /// narrowing what they share some thirty times. Only a small part of that was counted: 32 steps
    /// over two chimneys of 48 corners took 12 s of a release build, over ten
    /// chimneys minutes. Here one step that moves a chimney a little out of the
    /// other, counted as what its narrowings do on the steps that comparing has.
    #[test]
    fn the_overlaps_measured_in_the_steps_of_a_save_are_counted() {
        const CORNERS: usize = 48;
        let mut before = l_house();
        for x in [2.0, 2.01] {
            let at = |i: usize| {
                let a = i as f64 / CORNERS as f64 * std::f64::consts::TAU;
                Point2::new(x + 0.35 * a.cos(), 6.0 + 0.35 * a.sin())
            };
            before.chimneys.push(crate::model::Chimney {
                corners: (0..CORNERS).map(at).collect(),
                height: 9.0,
            });
        }
        let mut step = before.clone();
        shift_chimney(&mut step, 1, 0.01);
        let mut after = step.clone();
        after.windows.push(far_window());
        let steps = [step];
        let none = RestoredObjects::default();
        let save = |steps: &[Project]| {
            let got = check_write_stepwise(Some(&before), steps, &after, &none);
            let refused = got.expect_err("the window is off the roof").detail;
            assert!(refused.starts_with("object_off_roof"), "{refused}");
        };
        let compared = |steps: &[Project]| crate::work::compared(|| save(steps)).1;
        let counted = compared(&steps) - compared(&[]);
        // Before and after of the step, some 0.7 m halved 29 times to a
        // nanometre each, with 12 steps due for every two sides that cross.
        let due = 2 * 29 * 12 * CORNERS * (CORNERS - 1) / 2;
        assert!(
            counted >= due as u64,
            "{counted} steps counted, {due} due at the least"
        );
    }

    // ---- only the job before is too complex (`INP-004`, review CODE-006) ----

    /// `p` with twenty more buildings, each 0.3 m from the last.
    fn stacked(p: &Project) -> Project {
        let mut p = p.clone();
        for i in 1..=20 {
            let mut part = p.parts[0].clone();
            for e in &mut part.edges {
                e.start.x += 0.3 * f64::from(i);
                e.start.y += 0.3 * f64::from(i);
            }
            p.parts.push(part);
        }
        p
    }

    /// The answers of a save over `before` with room for the job after `after`
    /// by itself and not for `before`: as [`check_write`] and as the editor's
    /// save.
    fn over_too_complex(
        before: &Project,
        after: &Project,
    ) -> [Result<(), (&'static str, String)>; 2] {
        let alone = steps_of(|| check_write(None, after));
        let none = RestoredObjects::default();
        crate::work::with_limit(3 * alone, || {
            let mut bad = before.clone();
            bad.windows.push(crate::model::RoofWindow {
                x: -900.0,
                ..far_window()
            });
            assert_eq!(check_write(None, &bad), Ok(()), "too complex to judge");
            [
                check_write(Some(before), after),
                check_write_stepwise(Some(before), &[], after, &none),
            ]
            .map(|r| r.map_err(|e| (e.code, e.detail)))
        })
    }

    /// A chimney off the roof, 0.5 m wide.
    fn far_chimney(x: f64) -> crate::model::Chimney {
        crate::model::Chimney {
            corners: [(0.0, 0.0), (0.5, 0.0), (0.5, 0.5), (0.0, 0.5)]
                .map(|(dx, dy)| Point2::new(x + dx, 900.0 + dy))
                .to_vec(),
            height: 9.0,
        }
    }

    /// The buildings on top of each other deleted, and an object put off the
    /// roof in the same save: a job that calculates by itself is judged
    /// whatever it was before.
    #[test]
    fn an_object_new_over_a_too_complex_job_is_judged() {
        let job = l_house();
        let before = stacked(&job);
        let (mut window, mut chimney) = (job.clone(), job.clone());
        window.windows.push(far_window());
        chimney.chimneys.push(far_chimney(900.0));
        for after in [window, chimney] {
            check_write(None, &after).expect_err("as a new job");
            for got in over_too_complex(&before, &after) {
                let (code, detail) = got.expect_err("put off the roof");
                assert_eq!(code, "out_of_range");
                assert!(detail.contains("object_off_roof"), "{detail}");
            }
        }
        for got in over_too_complex(&before, &job) {
            assert_eq!(got, Ok(()), "only the buildings deleted");
        }
    }

    /// What the too complex job held already stays its own as long as it stands
    /// as it stood: off the roof or on another object, from before those rules.
    #[test]
    fn an_object_a_too_complex_job_held_unchanged_is_no_reason_to_refuse() {
        let mut held = l_house();
        held.windows.push(far_window());
        held.chimneys = vec![far_chimney(900.0), far_chimney(900.2)];
        let before = stacked(&held);
        check_write(None, &held).expect_err("as a new job");
        let mut after = held.clone();
        after.parts[0].edges[3].overhang = 0.6;
        after.name = "Other".into();
        // Also with another object before it in the list deleted.
        let mut shifted = after.clone();
        shifted.windows.remove(0);
        for after in [held, after, shifted] {
            for got in over_too_complex(&before, &after) {
                assert_eq!(got, Ok(()));
            }
        }
    }

    /// Moved or made larger it is no longer what the job held: judged, as over
    /// a job that is not too complex.
    #[test]
    fn an_object_a_too_complex_job_held_is_judged_when_it_changes() {
        let mut held = l_house();
        held.windows.push(far_window());
        held.chimneys.push(far_chimney(900.0));
        let before = stacked(&held);
        type Edit = fn(&mut Project);
        let edits: [(&str, Edit); 4] = [
            ("window moved", |p| p.windows[1].x += 5.0),
            ("window larger", |p| p.windows[1].width = 2.0),
            ("chimney moved", |p| p.chimneys[0] = far_chimney(905.0)),
            ("chimney larger", |p| {
                for q in &mut p.chimneys[0].corners[1..3] {
                    q.x += 1.0;
                }
            }),
        ];
        for (what, edit) in edits {
            let mut after = held.clone();
            edit(&mut after);
            check_write(Some(&held), &after).expect_err(what);
            for got in over_too_complex(&before, &after) {
                let (code, detail) = got.expect_err(what);
                assert_eq!(code, "out_of_range", "{what}");
                assert!(detail.contains("object_off_roof"), "{what}: {detail}");
            }
        }
    }

    /// Review round 3: a save of a house with two saw-toothed chimneys standing
    /// in each other, as such a job was stored, one of them moved 5 mm deeper.
    /// How deep they stand in each other before and after is found by halving
    /// some 4 m to a nanometre, more than 25 times each, and each time what is
    /// left of the 200 sides and the 100 corners between the teeth is worked
    /// out (`clip::narrowed`). The save counts at least a step for every two of
    /// those sides and every such corner with every side, so with fewer steps
    /// for comparing it is stopped as too complex on the way; it never goes on for
    /// a minute inside the bound.
    #[test]
    fn a_save_of_toothed_chimneys_counts_its_work_or_is_stopped() {
        const TEETH: usize = 100;
        let mut before = Project::new("Saw");
        let wall =
            |&(x, y): &(f64, f64)| crate::edit::plain_edge(Point2::new(x, y), 35.0, 3.0, 0.5);
        let corners = [(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0)];
        let part = crate::model::RoofPart::new("House", corners.iter().map(wall).collect());
        before.parts.push(part);
        for x in [8.0, 8.01] {
            let at = |i: usize| {
                let a = i as f64 / (2 * TEETH) as f64 * std::f64::consts::TAU;
                let r = if i.is_multiple_of(2) { 2.0 } else { 1.9 };
                Point2::new(x + r * a.cos(), 6.0 + r * a.sin())
            };
            before.chimneys.push(crate::model::Chimney {
                corners: (0..2 * TEETH).map(at).collect(),
                height: 14.0,
            });
        }
        let mut after = before.clone();
        shift_chimney(&mut after, 1, -0.005);
        let sides = 2 * TEETH;
        let due = (2 * 25 * (sides * (sides - 1) / 2 + TEETH * sides)) as u64;
        assert!(due < crate::work::LIMIT, "{due}");
        // `due` steps for the comparing, and no bound on the job's own.
        let save = || crate::work::compared(|| check_write(Some(&before), &after));
        let limited = || crate::work::with_limit(due, save);
        let (saved, counted) = crate::work::bounded_by(u64::MAX, limited).0.unwrap();
        let what = format!("{counted} steps counted, {due} due at the least");
        assert_eq!(counted, due, "{what}");
        let refused = saved.expect_err(&what).detail;
        assert!(
            refused.starts_with("objects_too_complex"),
            "{what}: {refused}"
        );
    }

    // ---- stored objects that stand in each other (review round 4) ----

    /// A house of 30 x 20 m with `count` chimneys of `corners` corners, 0.35 m
    /// in radius and some centimetres apart, all in each other; every second
    /// corner at `inner` of that radius. And a window well away from them.
    fn crowded(corners: usize, count: usize, inner: f64) -> Project {
        let mut p = Project::new("Crowded");
        let wall =
            |&(x, y): &(f64, f64)| crate::edit::plain_edge(Point2::new(x, y), 35.0, 3.0, 0.5);
        let plan = [(0.0, 0.0), (30.0, 0.0), (30.0, 20.0), (0.0, 20.0)];
        let part = crate::model::RoofPart::new("House", plan.iter().map(wall).collect());
        p.parts.push(part);
        for i in 0..count {
            let (k, a) = (0.01 * i as f64, 2.4 * i as f64);
            let (x, y) = (8.0 + k * a.cos().abs().max(0.3), 6.0 + 0.3 * k * a.sin());
            let at = |j: usize| {
                let a = j as f64 / corners as f64 * std::f64::consts::TAU;
                let r = if j.is_multiple_of(2) {
                    0.35
                } else {
                    0.35 * inner
                };
                Point2::new(x + r * a.cos(), y + r * a.sin())
            };
            p.chimneys.push(crate::model::Chimney {
                corners: (0..corners).map(at).collect(),
                height: 14.0,
            });
        }
        p.windows.push(window_at(22.0, 3.0));
        p
    }

    fn window_at(x: f64, y: f64) -> crate::model::RoofWindow {
        crate::model::RoofWindow {
            x,
            y,
            width: 1.0,
            height: 1.0,
        }
    }

    fn shift_chimney(p: &mut Project, k: usize, dx: f64) {
        for q in &mut p.chimneys[k].corners {
            q.x += dx;
        }
    }

    /// The house with all that lies on it, 1 m to the right.
    fn all_moved(p: &Project) -> Project {
        let mut p = p.clone();
        (0..p.chimneys.len()).for_each(|k| shift_chimney(&mut p, k, 1.0));
        p.windows[0].x += 1.0;
        for e in &mut p.parts[0].edges {
            e.start.x += 1.0;
        }
        p
    }

    /// The answers of a save of `after` over `before`: as one write, and as the
    /// editor's with a step between.
    fn saves(before: &Project, after: &Project) -> [Result<(), CommandError>; 2] {
        let mut step = before.clone();
        step.name = "On the way".into();
        let none = RestoredObjects::default();
        [
            check_write(Some(before), after),
            check_write_stepwise(Some(before), &[step], after, &none),
        ]
    }

    /// The jobs of R4-1: each calculates by itself in a hundredth of the bound.
    fn crowded_jobs() -> impl Iterator<Item = (String, Project)> {
        [(48, 6), (48, 8), (100, 4), (200, 2)]
            .into_iter()
            .map(|(corners, count)| {
                let p = crowded(corners, count, 1.0);
                let alone = steps_of(|| calc(&p).map(|_| ()).unwrap());
                assert!(alone < crate::work::LIMIT / 20, "{alone} steps");
                (format!("{count} chimneys of {corners} corners"), p)
            })
    }

    /// R4-1: to measure how deep the stored chimneys stand in each other used up
    /// the steps of the job itself, and then no object was judged any more.
    #[test]
    fn a_window_put_on_another_is_refused_beside_stored_overlaps() {
        for (what, before) in crowded_jobs() {
            let mut after = before.clone();
            after.parts[0].edges[0].overhang = 0.6;
            after.windows.push(window_at(22.2, 3.1));
            for got in saves(&before, &after) {
                let e = got.expect_err(&what);
                assert_eq!(e.code, "out_of_range", "{what}: {e:?}");
                let said = "objects_overlap: roof window 1 would lie on roof window 0";
                assert!(e.detail.starts_with(said), "{what}: {e:?}");
            }
        }
    }

    /// The same with a chimney 900 m high, which its own rule refuses.
    #[test]
    fn a_chimney_too_high_is_refused_beside_stored_overlaps() {
        for (what, before) in crowded_jobs() {
            let mut after = before.clone();
            after.parts[0].edges[0].overhang = 0.6;
            after.chimneys.push(crate::model::Chimney {
                corners: [(25.0, 5.0), (25.5, 5.0), (25.5, 5.5), (25.0, 5.5)]
                    .map(|(x, y)| Point2::new(x, y))
                    .to_vec(),
                height: 900.0,
            });
            for got in saves(&before, &after) {
                let e = got.expect_err(&what);
                assert!(e.detail.contains("chimney_height"), "{what}: {e:?}");
            }
        }
    }

    /// R4-2: two objects that stand to each other as they stood cannot lie deeper
    /// in each other. So all the chimneys moved by one shift are saved, alone or
    /// with their building, as before the measuring was counted.
    #[test]
    fn stored_overlaps_moved_together_are_saved() {
        let jobs = [
            (48, 6, 1.0),
            (36, 10, 1.0),
            (100, 4, 1.0),
            (200, 2, 1.0),
            (150, 3, 0.95),
        ];
        for (corners, count, inner) in jobs {
            let before = crowded(corners, count, inner);
            let mut chimneys = before.clone();
            (0..count).for_each(|k| shift_chimney(&mut chimneys, k, 0.25));
            let building = all_moved(&before);
            for (what, after) in [("the chimneys", chimneys), ("the building", building)] {
                for got in saves(&before, &after) {
                    assert_eq!(got, Ok(()), "{what}, {count} of {corners} corners");
                }
            }
        }
    }

    /// The same through the editor's own move of the building.
    #[test]
    fn a_building_with_stored_overlaps_is_moved_in_the_editor() {
        let before = crowded(48, 6, 1.0);
        let map = crate::edit::transform::PlanMap::Move { dx: 1.0, dy: 0.0 };
        let moved = transform_part(&before, 0, map, 0).map(|_| ());
        assert_eq!(moved, Ok(()));
    }

    /// Nothing is measured where nothing can have grown: such a save counts some
    /// calculations of the job, not the thousands of narrowings of its pairs.
    #[test]
    fn a_save_that_leaves_stored_overlaps_as_they_were_measures_none() {
        for (corners, count) in [(48, 6), (200, 2)] {
            let before = crowded(corners, count, 1.0);
            let alone = steps_of(|| calc(&before).map(|_| ()).unwrap());
            let mut overhang = before.clone();
            overhang.parts[0].edges[0].overhang = 0.6;
            let building = all_moved(&before);
            // Measured, the pairs of one chimney would need more than this.
            let bound = 4 * alone;
            assert!(bound < crate::work::LIMIT / 10, "{bound}");
            let mut one = before.clone();
            shift_chimney(&mut one, 0, 0.002);
            let limited = || crate::work::with_limit(bound, || check_write(Some(&before), &one));
            let refused = crate::work::bounded_by(u64::MAX, limited).0.unwrap();
            let refused = refused.expect_err("dear to measure").detail;
            assert!(refused.starts_with("objects_too_complex"), "{refused}");
            for (what, after) in [("an overhang", overhang), ("the building", building)] {
                let save = || crate::work::compared(|| check_write(Some(&before), &after));
                let (saved, counted) = crate::work::bounded_by(bound, save);
                assert_eq!(
                    saved,
                    Ok((Ok(()), 0)),
                    "{what}, {count} of {corners} corners: {counted} steps, {alone} to calculate"
                );
            }
        }
    }

    /// One chimney moved deeper into the others is not
    /// excused, whether the others stand or are moved another way.
    #[test]
    fn one_chimney_moved_deeper_into_a_stored_overlap_is_refused() {
        let before = crowded(24, 2, 1.0);
        let mut one = before.clone();
        shift_chimney(&mut one, 0, 0.005);
        let mut both = before.clone();
        shift_chimney(&mut both, 0, 0.255);
        shift_chimney(&mut both, 1, 0.25);
        for after in [one, both] {
            for got in saves(&before, &after) {
                let e = got.expect_err("deeper by 5 mm");
                assert!(e.detail.starts_with("objects_overlap: "), "{e:?}");
            }
        }
    }

    /// R4-3: where a pair that did change cannot be compared within the steps the
    /// measuring has, the save is refused, and says that and not that two objects
    /// are in one place, which they were before. Held to a bound that the job
    /// needs a tenth of: with the real one every save here would measure for many
    /// seconds of a debug build.
    #[test]
    fn a_changed_pair_too_complex_to_compare_is_refused_as_that() {
        let before = crowded(200, 2, 0.95);
        let alone = steps_of(|| calc(&before).map(|_| ()).unwrap());
        // Deeper into the other one, and out of it.
        for dx in [0.002, -0.002] {
            let mut after = before.clone();
            shift_chimney(&mut after, 0, dx);
            crate::work::with_limit(10 * alone, || {
                calc(&after).expect("the job calculates inside the bound");
                for got in saves(&before, &after) {
                    let e = got.expect_err("nobody can say that it did not grow");
                    let said = format!("{}: {}", e.code, e.detail);
                    assert!(!said.contains("objects_overlap"), "{said}");
                    assert!(said.contains("complex"), "{said}");
                }
            });
        }
    }
}
