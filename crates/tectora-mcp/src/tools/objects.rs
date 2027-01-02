//! The object tools: chimneys, roof windows, openings, dormers, towers,
//! hand-drawn lines and faces, and moving, placing and deleting them.

use serde_json::{Value, json};
use tectora_core::edit::dormers;
use tectora_core::edit::dormers::{DormerKind, DormerParams, SectionTarget};
use tectora_core::edit::follow::Why;
use tectora_core::edit::openings::{OpeningBox, opening_box, reshape_opening};
use tectora_core::edit::probe::{
    calculated_lines, check_rect, face_on_roof, host_height_at, line_end_at, line_ends_at,
};
use tectora_core::edit::round::MAX_ROUND_SEGMENTS;
use tectora_core::edit::transform::{
    ItemKind, ItemRef, MAX_COPIES, PlanMap, follow_roof, item_centre, transform_items_on,
};
use tectora_core::geom::Point2;
use tectora_core::model::{
    MAX_ABS_VALUE, MAX_CHIMNEY_ABOVE_ROOF, MAX_COORD, MAX_DORMER_OVERHANG, MAX_OBJECTS,
    MIN_DORMER_WIDTH, ManualFace, ManualLine,
};
use tectora_core::settings::Settings;
use tectora_core::tower::{self, Tower, TowerShape, TowerTier};
use tectora_core::{Chimney, Project, RoofWindow};

use crate::Server;
use crate::args::{
    DefaultsUsed, MAX_INDEX, arg_f64, arg_f64_in, arg_str, at_item, footprint, given, height_range,
    index_arg, index_req, metres_range, names_no_value, no_value_into, not_used, not_used_into,
    object_side_range, opt, overhang_range, pitch_range, place_range, point, point_in, req,
    req_f64_in, require, shown, text_arg, turn_range, whole_arg, window_range,
};
use crate::present::{readings_told_into, round};
use crate::server::{ROOF_TOO_LONG, ToolResult};
use crate::tools::{id_prop, schema, summary_prop};

/// The top of a chimney given without one (`edit::facts::default_top`), in
/// centimetres; off the roof 1 m above the user's default eave.
fn default_top(geos: &[tectora_core::roof::RoofGeometry], corners: &[Point2]) -> f64 {
    let top = tectora_core::edit::facts::default_top(geos, corners)
        .unwrap_or_else(|| Settings::load().roof_defaults.eave_height + 1.0);
    round(top, 2)
}

/// `args` without the arguments `unused`, which are neither read nor judged:
/// the answer names them (PAR-010).
fn without(args: &Value, unused: &[String]) -> Value {
    let mut used = args.clone();
    if let Some(o) = used.as_object_mut() {
        o.retain(|k, _| !unused.contains(k));
    }
    used
}

/// Adds the sentence `said` to the answer's `note`.
fn add_note(out: &mut Value, said: &str) {
    out["note"] = match out["note"].as_str() {
        Some(n) => json!(format!("{n} {said}")),
        None => json!(said),
    };
}

/// The name of an enum value as the arguments write it (`roof_opening`).
fn word(v: impl serde::Serialize) -> String {
    json!(v).as_str().unwrap_or_default().to_string()
}

/// The dormer arguments a dormer of `kind` does not use (PAR-010). The
/// pitches are those `edit::dormers` judges for the kind, which a test
/// compares; `back_width` and `ridge_length` are refused by name instead.
pub(crate) fn dormer_args_not_used(kind: DormerKind) -> &'static [&'static str] {
    match kind {
        DormerKind::Gable | DormerKind::Pointed | DormerKind::Hip => &[
            "front_pitch_deg",
            "half_hip_height",
            "half_hip_pitch_deg",
            "segments",
        ],
        DormerKind::HalfHip => &["front_pitch_deg", "segments"],
        DormerKind::Shed => &[
            "pitch_deg",
            "half_hip_height",
            "half_hip_pitch_deg",
            "segments",
        ],
        DormerKind::Trapezoid => &["half_hip_height", "half_hip_pitch_deg", "segments"],
        DormerKind::Round => &[
            "pitch_deg",
            "front_pitch_deg",
            "half_hip_height",
            "half_hip_pitch_deg",
        ],
        DormerKind::General => &[],
    }
}

/// The arguments of `set_tower` a tower of `shape` does not use: the fields
/// the tower dialog hides for it (PAR-010).
fn tower_args_not_used(shape: TowerShape) -> &'static [&'static str] {
    match shape {
        TowerShape::Rectangle => &["sides"],
        TowerShape::Polygon => &["depth"],
        TowerShape::Circle => &["depth", "sides", "corner_radius"],
    }
}

/// The count limit of the lists of objects, asked before any roof is
/// calculated for them (INP-001), in the words of the job's own limit.
fn check_count(what: &str, n: usize) -> Result<(), String> {
    if n > MAX_OBJECTS {
        return Err(format!("too many {what}: {n} (at most {MAX_OBJECTS})"));
    }
    Ok(())
}

/// Refuses the place of an object past the range a job takes by its name.
fn check_place_range(x: f64, y: f64) -> Result<(), String> {
    match [("x", x), ("y", y)]
        .into_iter()
        .find(|(_, v)| v.abs() > MAX_ABS_VALUE)
    {
        Some((k, v)) => Err(format!(
            "`{k}` is out of range: {} ({})",
            shown(&json!(v)),
            place_range()
        )),
        None => Ok(()),
    }
}

/// Refuses a side of a rectangle beyond the plan's range by its name, before
/// corners are made of it.
fn check_rect_range(values: [(&str, f64); 2]) -> Result<(), String> {
    match values.iter().find(|(_, v)| v.abs() > MAX_ABS_VALUE) {
        Some((k, v)) => Err(format!(
            "`{k}` is out of range: {v} ({})",
            object_side_range()
        )),
        None => Ok(()),
    }
}

/// Refuses a turn `reshape_opening` cannot take, by its name.
fn check_turn(deg: f64) -> Result<(), String> {
    if deg.abs() < MAX_COORD {
        return Ok(());
    }
    Err(format!(
        "`rotation_deg` is out of range: {} ({})",
        shown(&json!(deg)),
        turn_range()
    ))
}

/// The `height` of a chimney: its top above ground.
fn chimney_top(args: &Value) -> Result<Option<f64>, String> {
    let range = format!("0 m or more, at most {MAX_CHIMNEY_ABOVE_ROOF} m above the roof under it");
    arg_f64_in(args, "height", &range)
}

/// Refuses a roof window over the largest side before it is measured
/// against its face; one of a size the job already holds is not asked
/// (INP-002). The smallest side is asked by the write.
fn check_window_side(before: &Project, w: &RoofWindow) -> Result<(), String> {
    let (min, max) = (
        tectora_core::edit::MIN_WINDOW_SIDE,
        tectora_core::edit::MAX_WINDOW_SIDE,
    );
    let held = |o: &RoofWindow| (o.width, o.height) == (w.width, w.height);
    if (w.width > max || w.height > max) && !before.windows.iter().any(held) {
        return Err(format!(
            "width and height of a roof window must be between {min} and {max} m, not {} × {}; check m against cm or mm",
            w.width, w.height
        ));
    }
    Ok(())
}

/// A refusal of `towers::set_tower` with the tier named as the call names
/// it: "`tiers[2]`: …" (from 0), where the core counts tiers from 1 or names
/// none.
fn tier_refusal(p: &Project, index: Option<usize>, t: &Tower, e: String) -> String {
    let ends = |e: &str, code: &str| e.ends_with(&format!("({code})"));
    let of_a_tier = [
        "tower_nan",
        "tower_tier_size",
        "tower_flat_bulge",
        "tower_bulge",
    ];
    let Some(code) = of_a_tier.into_iter().find(|c| ends(&e, c)) else {
        return e;
    };
    let mut job = Project::new("");
    job.towers = p.towers.clone();
    let refused = |tiers: Vec<TowerTier>| {
        let with = Tower { tiers, ..t.clone() };
        tectora_core::edit::towers::set_tower(&mut job.clone(), index, with)
            .is_err_and(|e| ends(&e, code))
    };
    // Refused with a plain tier too, the fault is the shaft's.
    let plain = Tower::pyramid(t.center, 1.0, 0.0, 1.0).tiers;
    if refused(plain) {
        return e;
    }
    match (0..t.tiers.len()).find(|&k| refused(t.tiers[..=k].to_vec())) {
        Some(k) => {
            let e = e.replace(&format!("tier {} takes", k + 1), "it takes");
            at_item("tiers", k, e)
        }
        None => e,
    }
}

/// The problems of the objects of `set_openings` with the place of each in
/// the call before it: "`windows[1]`: window index 1: needs …".
fn with_places(problems: &str) -> String {
    let mut out = problems.to_string();
    for (said, list) in [
        ("chimney index ", "chimneys"),
        ("roof opening index ", "roof_openings"),
        ("window index ", "windows"),
    ] {
        let mut parts = out.split(said);
        let mut named = parts.next().unwrap_or_default().to_string();
        for rest in parts {
            let digits = rest.chars().take_while(char::is_ascii_digit).count();
            let index = &rest[..digits];
            named += &format!("`{list}[{index}]`: {said}{rest}");
        }
        out = named;
    }
    out
}

/// The arguments of `op` that none of `items` uses, though the operation
/// does, and the kinds listed ("a roof window or a tower"): the angle a
/// roof window is turned by about itself, for it keeps its place and follows
/// its face, and `follow_roof` for what has no height of its own (PAR-010).
fn item_args_not_used(args: &Value, op: &str, items: &[ItemRef]) -> (Vec<String>, String) {
    let name: &str = match op {
        "rotate"
            if given(args, "centre").is_none()
                && items.iter().all(|it| it.kind == ItemKind::Window) =>
        {
            "deg"
        }
        "move"
            if !items.iter().any(|it| {
                matches!(
                    it.kind,
                    ItemKind::Chimney | ItemKind::Dormer | ItemKind::ManualLine
                )
            }) =>
        {
            "follow_roof"
        }
        _ => return (Vec::new(), String::new()),
    };
    let mut kinds: Vec<String> = Vec::new();
    for it in items {
        let kind = match it.kind {
            ItemKind::Window => "a roof window".to_string(),
            ItemKind::ManualFace => "a hand-drawn face".to_string(),
            k => format!("a {}", word(k).replace('_', " ")),
        };
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    (not_used(args, "", &[name]), kinds.join(" or "))
}

/// One object of the `items` of a call.
fn item_ref(v: &Value) -> Result<ItemRef, String> {
    Ok(ItemRef {
        kind: req(v, "kind")?,
        index: index_req(v, "index", "an object index")?,
    })
}

/// A dormer as the parameters of the dormer dialog, with its side section
/// on `host` (the roof without dormers, [`dormers::host_roof`]).
pub(crate) fn describe_dormer(
    index: usize,
    d: &tectora_core::Dormer,
    host: &[tectora_core::roof::RoofGeometry],
    above: Option<f64>,
) -> Value {
    let p = dormers::parse_dormer(d);
    let mut v = json!({
        "index": index,
        "kind": p.kind,
        "start": [p.start.x, p.start.y],
        "end": [d.end.x, d.end.y],
        "width": round(p.width, 3),
        "angle_deg": round(p.angle.to_degrees(), 2),
        "eave_height": p.eave_height,
        "overhang": p.overhang,
        "side_overhang": p.side_overhang,
    });
    match p.kind {
        DormerKind::Gable | DormerKind::Pointed | DormerKind::Hip | DormerKind::Round => {
            v["pitch_deg"] = json!(p.pitch_deg)
        }
        DormerKind::HalfHip => {
            v["pitch_deg"] = json!(p.pitch_deg);
            v["half_hip_height"] = json!(p.half_hip_height);
            v["half_hip_pitch_deg"] = json!(p.half_hip_pitch_deg);
        }
        DormerKind::Shed => v["front_pitch_deg"] = json!(p.front_pitch_deg),
        DormerKind::Trapezoid => {
            v["pitch_deg"] = json!(p.pitch_deg);
            v["front_pitch_deg"] = json!(p.front_pitch_deg);
        }
        DormerKind::General => v["edges"] = json!(d.edges),
    }
    if p.kind == DormerKind::Round {
        v["segments"] = json!(p.segments);
    }
    if p.material != tectora_core::model::DEFAULT_MATERIAL {
        v["material"] = json!(p.material);
    }
    if p.kind != DormerKind::General {
        v["section"] = describe_section(&p, host, above);
    }
    v
}

/// DACAD's dormer dialog section, rounded to mm; null off the roof.
pub(crate) fn describe_section(
    p: &DormerParams,
    host: &[tectora_core::roof::RoofGeometry],
    above: Option<f64>,
) -> Value {
    let Some(h) = dormers::host_slope_in(host, p) else {
        return Value::Null;
    };
    let s = dormers::section(p, h);
    let r = |v: Option<f64>| v.map(|v| round(v, 3));
    json!({
        // The calc warning `dormer_above_roof`, here per dormer.
        "above_roof": r(above),
        "roof_height": round(h.height, 3),
        "roof_pitch_deg": round(s.host_pitch_deg, 2),
        "wall_height": round(s.wall_height, 3),
        "depth": r(s.depth),
        "ridge_height": r(s.ridge_height),
        "ridge_length": r(s.ridge_length),
        "roof_length": r(s.roof_length),
        "top_height": r(s.top_height),
        "roof_slope_length": r(s.host_length),
        "back_width": r(s.back_width),
    })
}

pub(crate) fn dormer_props() -> Value {
    json!({
        "kind": { "type": "string", "enum": ["gable", "pointed", "hip", "half_hip", "shed", "trapezoid", "round"], "description": "Dormer type: gable (Satteldach), pointed (Spitzgaube), hip (Walm), half_hip (Krüppelwalm), shed (Schleppgaube), trapezoid, round (Rundgaube). A pointed dormer is a gable dormer with a front wall of 0: it is stored and listed as `gable`. An argument the kind does not use is named in the answer's `not_used`." },
        "start": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "Plan point [x, y] of the front's left corner seen from outside, on the roof." },
        "width": { "type": "number", "description": "Front width, m, at least 0.1 (default 2)." },
        "angle_deg": { "type": "number", "description": "Direction of the front wall, degrees; the dormer roof rises to its left. Default: straight down the slope of the roof face under `start`, along its eave. A front turned more than 45 degrees off the fall line of the roof under it is refused (`dormer_direction`)." },
        "eave_height": { "type": "number", "description": "Dormer eave height above ground, m. Default: the roof's height under the middle of the front + 1 m, less where the dormer would be too high (`dormer_too_high`); a `pointed` dormer's eave lies on the roof (front wall height 0, as the editor places it). Instead give one of wall_height, depth or ridge_length." },
        "wall_height": { "type": "number", "description": "Front wall height above the roof at the middle of the front, m (as the dormer dialog); sets eave_height." },
        "depth": { "type": "number", "description": "Horizontal distance from the front to where the dormer's ridge (shed: its roof) runs into the roof, m; sets eave_height." },
        "ridge_length": { "type": "number", "description": "Ridge length from its front end to the roof, m (not for shed); sets eave_height." },
        "pitch_deg": { "type": "number", "description": "Pitch of the cheek planes (gable, pointed, hip, half_hip, trapezoid; not used by shed and round), default 45." },
        "front_pitch_deg": { "type": "number", "description": "Pitch of the front plane (shed, trapezoid). Default 15; where a shed dormer would then not be flatter than the roof, or a dormer too high (`dormer_too_high`), half the roof's pitch or less. A trapezoid made a shed dormer (or the other way) keeps its own where that is accepted." },
        "overhang": { "type": "number", "description": "Overhang of the front and the cheeks together, m, 0 to 3 (default 0); front_overhang and side_overhang set them apart." },
        "front_overhang": { "type": "number", "description": "Overhang of the front only, m (the dialog's front overhang)." },
        "side_overhang": { "type": "number", "description": "Overhang of the cheeks only, m; the dormer roof is width + 2 × side_overhang wide." },
        "back_width": { "type": "number", "description": "trapezoid: width of the shed roof where it meets the roof, m, between 0 and width + 2 × side_overhang; sets pitch_deg (the cheek pitch), so do not give both." },
        "half_hip_height": { "type": "number", "description": "half_hip: height of the clipped part above the dormer eave, m, below the dormer's ridge; default 0.6, less on a narrow or flat dormer." },
        "half_hip_pitch_deg": { "type": "number", "description": "half_hip: its pitch, default 60." },
        "segments": { "type": "integer", "description": "round: polygon segments per side; 0 = automatic. Too many for the width (the flattest segment under 2°) is refused with `dormer_segments`." },
        "material": { "type": "integer", "minimum": 1, "description": "Roof material number, default 1." }
    })
}

pub(crate) fn apply_dormer_fields(p: &mut DormerParams, args: &Value) -> Result<(), String> {
    if let Some(k) = opt::<DormerKind>(args, "kind")? {
        if k == DormerKind::General {
            return Err(
                "kind must be one of gable, pointed, hip, half_hip, shed, trapezoid, round".into(),
            );
        }
        p.kind = k;
    }
    if let Some(s) = point_in(args, "start", Some(&place_range()))? {
        p.start = s;
    }
    if let Some(a) = arg_f64(args, "angle_deg")? {
        p.angle = a.to_radians();
    }
    let (pitch, metres) = (pitch_range(), metres_range());
    let width = format!("from {MIN_DORMER_WIDTH} to {MAX_ABS_VALUE} m");
    let over = format!("from 0 to {MAX_DORMER_OVERHANG} m");
    for (key, slot, range) in [
        ("width", &mut p.width, &width),
        ("eave_height", &mut p.eave_height, &metres),
        ("pitch_deg", &mut p.pitch_deg, &pitch),
        ("front_pitch_deg", &mut p.front_pitch_deg, &pitch),
        ("half_hip_height", &mut p.half_hip_height, &metres),
        ("half_hip_pitch_deg", &mut p.half_hip_pitch_deg, &pitch),
    ] {
        if let Some(v) = arg_f64_in(args, key, range)? {
            *slot = v;
        }
    }
    if let Some(v) = arg_f64_in(args, "overhang", &over)? {
        p.overhang = v;
        p.side_overhang = v;
    }
    if let Some(v) = arg_f64_in(args, "front_overhang", &over)? {
        p.overhang = v;
    }
    if let Some(v) = arg_f64_in(args, "side_overhang", &over)? {
        p.side_overhang = v;
    }
    for (name, v) in [("overhang", p.overhang), ("side_overhang", p.side_overhang)] {
        if !(v.is_finite() && v >= 0.0) {
            return Err(format!("{name} must be 0 or more"));
        }
    }
    if let Some(s) = whole_arg::<u32>(args, "segments", 0, MAX_ROUND_SEGMENTS.into())
        .map_err(|e| format!("{e} (`segments` is 0 to {MAX_ROUND_SEGMENTS})"))?
    {
        p.segments = s;
    }
    if let Some(m) = given(args, "material") {
        p.material = crate::args::material_arg(m)?;
    }
    if p.width.is_nan() || p.width <= 0.0 {
        return Err("width must be positive".into());
    }
    for (name, v) in [
        ("pitch_deg", p.pitch_deg),
        ("front_pitch_deg", p.front_pitch_deg),
        ("half_hip_pitch_deg", p.half_hip_pitch_deg),
    ] {
        if !(0.0 < v && v < 90.0) {
            return Err(format!("{name} must be between 0 and 90"));
        }
    }
    Ok(())
}

/// The `material` of a hand-drawn line or face, `None` when it is not given.
fn manual_material(v: &Value) -> Result<Option<u8>, String> {
    given(v, "material")
        .map(crate::args::material_arg)
        .transpose()
}

/// Gives each hand-drawn item sent without a covering the one it is stored
/// with (`PROD-008`): the list is replaced as a whole. Every stored item is
/// used once, as two may lie in one place: first by the item without a
/// covering that is alike and at its index, then by one sent with that very
/// covering, then by the others without one, the most alike first. An item
/// sent with another covering uses none. `given`: whether the item of `now`
/// came with a covering.
fn keep_coverings<T>(
    stored: &[T],
    now: &mut [T],
    given: &[bool],
    same_place: impl Fn(&T, &T) -> bool,
    alike: impl Fn(&T, &T) -> bool,
    material: impl Fn(&mut T) -> &mut u8,
    covering: impl Fn(&T) -> u8,
) {
    let mut free = vec![true; stored.len()];
    let mut open = vec![true; now.len()];
    for pass in 0..5 {
        for (i, item) in now.iter_mut().enumerate() {
            if !open[i] {
                continue;
            }
            let given = given.get(i).copied().unwrap_or(false);
            let at = (0..stored.len()).find(|&j| {
                let old = &stored[j];
                free[j]
                    && same_place(old, item)
                    && match pass {
                        0 => !given && i == j && alike(old, item),
                        1 => given && alike(old, item) && covering(old) == covering(item),
                        2 => !given && alike(old, item),
                        3 => !given && i == j,
                        _ => !given,
                    }
            });
            if let Some(j) = at {
                (free[j], open[i]) = (false, false);
                if !given {
                    *material(item) = covering(&stored[j]);
                }
            }
        }
    }
}

pub(crate) fn manual_line(
    v: &Value,
    geos: &[tectora_core::roof::RoofGeometry],
    lines: &[tectora_core::edit::probe::CalculatedLine],
) -> Result<ManualLine, String> {
    let end = |key: &str| -> Result<Vec<f64>, String> {
        let c: Vec<f64> = req(v, key)?;
        match c.len() {
            2 | 3 => Ok(c),
            _ => Err(format!("`{key}` must be [x, y] or [x, y, z]")),
        }
    };
    let code = text_arg(v, "code")?.unwrap_or_else(|| "M".into());
    const CODES: [&str; 15] = tectora_core::model::MANUAL_LINE_CODES;
    if !CODES.contains(&code.as_str()) {
        return Err(format!("code `{code}` is not one of {}", CODES.join(", ")));
    }
    let length = arg_f64(v, "length")?;
    if let Some(l) = length {
        tectora_core::edit::check_manual_line_length(l)?;
    }
    let (a, b) = (end("a")?, end("b")?);
    let [a, b] = match (a.as_slice(), b.as_slice()) {
        // Both in plan: along a calculated line it lies on that one (GEO-012).
        ([x, y], [u, w]) => {
            let points = [Point2::new(*x, *y), Point2::new(*u, *w)];
            line_ends_at(geos, lines, points, [None, None], &code)
        }
        _ => [&a, &b].map(|c| match c.as_slice() {
            [x, y, z] => [*x, *y, *z],
            c => line_end_at(geos, Point2::new(c[0], c[1])),
        }),
    };
    Ok(ManualLine {
        a,
        b,
        code,
        length,
        label: text_arg(v, "label")?.unwrap_or_default(),
        material: manual_material(v)?.unwrap_or(tectora_core::model::DEFAULT_MATERIAL),
    })
}

/// The label of a hand-drawn line or face, by the rule of every label; one
/// among `stored` is not asked (TEST-206).
fn check_new_label<'a>(
    field: &str,
    label: &str,
    mut stored: impl Iterator<Item = &'a String>,
) -> Result<(), String> {
    if stored.any(|s| s == label) {
        return Ok(());
    }
    tectora_core::edit::check_label(field, label)
}

/// A face of `set_manual` as it is sent, not yet laid on the roof.
fn manual_face(before: &Project, v: &Value) -> Result<ManualFace, String> {
    let points = footprint(v, "points", "a face")?;
    let pitch_deg = arg_f64(v, "pitch_deg")?.unwrap_or(30.0);
    tectora_core::edit::check_manual_face_pitch(pitch_deg)?;
    let face = ManualFace {
        points,
        pitch_deg,
        label: text_arg(v, "label")?.unwrap_or_default(),
        material: manual_material(v)?.unwrap_or(tectora_core::model::DEFAULT_MATERIAL),
    };
    check_new_label(
        "face label",
        &face.label,
        before.manual_faces.iter().map(|o| &o.label),
    )?;
    // Corners out of order (a bow tie) are refused (HUNT-1801).
    tectora_core::edit::check_manual_face(&face).map_err(|(_, m)| m)?;
    Ok(face)
}

/// A roof window of `set_openings`, a new one no larger than a window may be.
fn window_of(before: &Project, v: &Value) -> Result<RoofWindow, String> {
    let w = RoofWindow {
        x: req_f64_in(v, "x", &place_range())?,
        y: req_f64_in(v, "y", &place_range())?,
        width: req_f64_in(v, "width", &window_range())?,
        height: req_f64_in(v, "height", &window_range())?,
    };
    check_window_side(before, &w)?;
    Ok(w)
}

/// A chimney of `set_openings`, and whether its height was given (else 0).
/// `held`: the chimneys the job has.
fn chimney_of(c: &Value, held: &[Chimney]) -> Result<(Chimney, bool), String> {
    let height = chimney_top(c)?;
    let top = height.unwrap_or(0.0);
    // Corners and a rectangle together: one was dropped without a word
    // (HUNT-004, 2026-12-13 r1).
    let rect = ["x", "y", "width", "depth", "rotation_deg"]
        .into_iter()
        .find(|k| given(c, k).is_some());
    if given(c, "corners").is_some() {
        if let Some(k) = rect {
            return Err(format!(
                "give `corners` or the rectangle `x`, `y`, `width`, `depth`, not both (`{k}` given beside `corners`)"
            ));
        }
        let corners = footprint(c, "corners", "a chimney")?;
        return Ok((
            Chimney {
                corners,
                height: top,
            },
            height.is_some(),
        ));
    }
    let field = |k: &str, range: String| {
        arg_f64_in(c, k, &range)?.ok_or_else(|| {
            format!("a chimney needs `corners` or `x`, `y`, `width` and `depth` (`{k}` is missing)")
        })
    };
    let (width, depth) = (
        field("width", object_side_range())?,
        field("depth", object_side_range())?,
    );
    let rotation = arg_f64_in(c, "rotation_deg", &turn_range())?.unwrap_or(0.0);
    check_rect(width, depth, rotation, held)?;
    let (x, y) = (field("x", place_range())?, field("y", place_range())?);
    check_place_range(x, y)?;
    check_rect_range([("width", width), ("depth", depth)])?;
    let made = tectora_core::edit::probe::chimney_from_rect(x, y, width, depth, rotation, top);
    Ok((made, height.is_some()))
}

pub(crate) fn set_openings_tool() -> Value {
    json!({
        "name": "set_openings",
        "description": "Replace the roof windows, chimneys and/or roof openings of a design (omit a list to keep it). A window deducts what of it lies on its roof face (all of its width × height, unless it runs past the face); a window larger than what is left of its face is refused (check cm vs m and width vs height). Chimneys deduct their plan area / cos(pitch) and add wall-abutment lines WV/WH/WS; roof openings (holes) deduct like chimneys but their sides become an eave (uphill), a Pult (downhill) and verges.",
        "inputSchema": schema(json!({
            "id": { "type": "string" },
            "windows": {
                "type": "array",
                "description": "Roof windows. x, y = plan point of the lower corner at the start of the eave (left end seen from outside); width along the eave and height up the slope, in the roof plane, m.",
                "items": {
                    "type": "object",
                    "properties": { "x": { "type": "number" }, "y": { "type": "number" }, "width": { "type": "number" }, "height": { "type": "number" } },
                    "required": ["x", "y", "width", "height"]
                }
            },
            "chimneys": {
                "type": "array",
                "description": "Chimneys as plan polygons (`corners`, in order round the outline, which may turn inward but not cross itself), or as a rectangle: `x`, `y`, `width`, `depth` (all four required) and `rotation_deg` (default 0). `x`, `y` is a corner, not the centre: `width` runs from it in the direction `rotation_deg`, `depth` from it 90 degrees to the left of that.",
                "items": {
                    "type": "object",
                    "properties": {
                        "corners": { "type": "array", "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 } },
                        "x": { "type": "number" }, "y": { "type": "number" },
                        "width": { "type": "number" }, "depth": { "type": "number" }, "rotation_deg": { "type": "number" },
                        "height": { "type": "number", "description": "Top height, m above ground (drawn in 3D only; a chimney is calculated as a chimney whatever its height). Left out: 1 m above the roof at the chimney's middle, as add_object, listed in the answer's `chimney_heights_defaulted`." }
                    }
                }
            },
            "roof_openings": {
                "type": "array",
                "description": "Holes in the roof as plan polygons, the corners in order round the outline, which may turn inward but not cross itself.",
                "items": {
                    "type": "object",
                    "properties": {
                        "corners": { "type": "array", "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 } }
                    },
                    "required": ["corners"]
                }
            },
            "summary": summary_prop(),
        }), &["id", "summary"]),
    })
}

pub(crate) fn add_object_tool() -> Value {
    json!({
        "name": "add_object",
        "description": "Add one chimney, roof window or roof opening at a plan point, as the editor's toolbar places it, keeping the others (set_openings replaces whole lists). Defaults as in the editor: a chimney 0.6 × 0.6 m with its top 1 m above the roof there, an opening 1 × 1 m, both turned along the eave of the roof face under the point (just beside a hip, valley or ridge: of the face that holds its middle turned so, else of the corner's; on a dormer: of the building's own face under the dormer), off every roof along the nearest eave wall (`rotation_deg` overrides); a window 0.78 × 1.18 m (width along the face, height up the slope) with its lower left corner at the point. For a chimney and an opening `x`, `y` is the corner where the width starts, not the centre: `width` runs from it in the direction `rotation_deg` (0 = +x, counter-clockwise), `depth` from it 90 degrees to the left of that; so at 0 degrees the box covers x to x + width and y to y + depth, at 180 degrees x - width to x and y - depth to y. Give `rotation_deg` yourself when the place must be exact, or read the corners back. Returns `added` {kind, index}; get_project then gives its placement and facts.",
        "inputSchema": schema(json!({
            "id": { "type": "string" },
            "kind": { "type": "string", "enum": ["chimney", "roof_opening", "window"] },
            "x": { "type": "number", "description": "chimney and roof_opening: the corner where the width starts, not the centre; window: its lower left corner." }, "y": { "type": "number" },
            "width": { "type": "number" },
            "depth": { "type": "number", "description": "chimney and roof_opening: size across the width. A window has none: given for one, it is named in the answer's `not_used`." },
            "height": { "type": "number", "description": "chimney: top height above ground, m (default roof + 1 m); window: length up the slope." },
            "rotation_deg": { "type": "number", "description": "chimney and roof_opening: direction of the width side (default along the eave of the building's roof face under the point, off every roof along the nearest eave wall)." },
            "summary": summary_prop(),
        }), &["id", "kind", "x", "y", "summary"]),
    })
}

pub(crate) fn transform_items_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "transform_items",
        "description": "Move, rotate or copy single objects on the roof (not their part): dormers, chimneys, roof windows, roof openings, hand-drawn lines and faces, towers, as the user drags them in the plan or picks Duplicate / Rotate in their context menu. `rotate` turns each item about its own centre unless `centre` is given (a window keeps its place then, and only moves about a `centre`). With `copies` > 0 the items stay and that many copies of each are added, each one the transform applied once more; the reply lists the new indices. An argument the `op` does not use (`deg` and `centre` of a move; `dx`, `dy` and `follow_roof` of a rotate; all of them and `copies` of an align), or none of the listed items uses (`deg` for roof windows turned without a `centre`; `follow_roof` for windows, openings, towers and hand-drawn faces), is named in the answer's `not_used`. On a move, `follow_roof` (default true) keeps chimney tops, dormer eaves and line ends at the same height above the roof. A moved, turned or copied dormer takes the chimneys, windows and openings on its own roof along (`carried` in the reply), so they need not be listed.",
        "inputSchema": schema(json!({
            "id": id,
            "items": { "type": "array", "minItems": 1, "items": { "type": "object", "properties": {
                "kind": { "type": "string", "enum": ["dormer", "chimney", "window", "roof_opening", "manual_line", "manual_face", "tower"] },
                "index": { "type": "integer", "minimum": 0 }
            }, "required": ["kind", "index"] } },
            "op": { "type": "string", "enum": ["move", "rotate", "align"], "description": "align: turn each chimney or roof opening by the smallest angle that lines its first side up with the nearest eave wall (the context menu's Align to wall)." },
            "dx": { "type": "number" }, "dy": { "type": "number" },
            "deg": { "type": "number", "description": "rotate: angle in degrees, counter-clockwise." },
            "centre": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "rotate: one pivot [x, y] for all items." },
            "copies": { "type": "integer", "minimum": 0, "maximum": 50 },
            "follow_roof": { "type": "boolean" },
            "summary": summary_prop(),
        }), &["id", "items", "op", "summary"]),
    })
}

pub(crate) fn place_item_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "place_item",
        "description": "Put a dormer, chimney, roof window or roof opening at given distances on the roof face it stands on, as the editor's dimension fields (\"From eave\", \"From left\" / \"From right\"): `from_eave` is measured along the slope from the lowest edge of the face (the eave at the overhang, or a pitch break) to the object's lowest point; `from_left` or `from_right` level along the eave from the face's edge (verge, hip, valley) to the object, at the height of its lowest point, left and right as seen looking up the slope. An omitted `from_eave` keeps the distance from the eave; omitted side values keep the place along the eave (on a hip or valley face, whose sides slant, the side distances then change). The object must stay on the same face with each given value reached, else nothing is saved and the error says why (distances are 0 or more). The object keeps its height above the roof; a dormer takes the chimneys, windows and openings on its own roof along (`carried` in the reply). The reply's `placement` is where it stands now: `part`, `edge` (wall), `pitch_deg` and the distances (`on_dormer: true` for a chimney or opening on a dormer's own roof: `pitch_deg` is the dormer's, `edge` and the distances those of the building's face under it); get_project lists it for each object under `placements`.",
        "inputSchema": schema(json!({
            "id": id,
            "kind": { "type": "string", "enum": ["dormer", "chimney", "window", "roof_opening"] },
            "index": { "type": "integer", "minimum": 0 },
            "from_eave": { "type": "number", "description": "m along the slope from the eave edge of the face." },
            "from_left": { "type": "number", "description": "m from the left edge of the face (give this or from_right)." },
            "from_right": { "type": "number", "description": "m from the right edge of the face." },
            "summary": summary_prop(),
        }), &["id", "kind", "index", "summary"]),
    })
}

pub(crate) fn update_opening_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "update_opening",
        "description": "Change the position or size of one chimney, roof opening or roof window, as the object bar of the editor does. A chimney or roof opening is edited through its box: the smallest box around its plan polygon that lines up with its first side, with corner `x`, `y`, `width` along the first side, `depth` across it and `rotation_deg` (direction of the first side); every corner keeps its place in the box, so a rectangle stays a rectangle and any other shape is stretched. `height` is a chimney's top (m) or a window's height up the slope. Omitted fields keep their value; the reply has the new box.",
        "inputSchema": schema(json!({
            "id": id,
            "kind": { "type": "string", "enum": ["chimney", "roof_opening", "window"] },
            "index": { "type": "integer", "minimum": 0 },
            "x": { "type": "number" }, "y": { "type": "number" },
            "width": { "type": "number" }, "depth": { "type": "number" },
            "rotation_deg": { "type": "number" },
            "height": { "type": "number" },
            "summary": summary_prop(),
        }), &["id", "kind", "index", "summary"]),
    })
}

pub(crate) fn delete_items_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "delete_items",
        "description": "Delete parts, dormers, chimneys, roof windows, roof openings, hand-drawn lines or faces, or towers by index (indices as get_project lists them, all before the delete). A part goes with the towers standing on it (their centre in its walls and in no other building's) and with the dormers, chimneys, roof windows and roof openings on its roof (the face they stand on belongs to it; where no calculated face holds one, by the plan: a roof window by its corner, any other object by its centre, within the part's walls plus overhang and no other part's); hand-drawn lines and faces stay. The answer's `removed_with_parts` lists what went with the parts, by their indices before the delete, as the editor's Delete building question names them; where the roof could not be calculated (too complex here, or failed) and the plan decided for an object, `removed_with_parts_note` says so. A dormer goes with the chimneys, roof windows and roof openings that lie wholly on its own roof; `removed_with_dormers` lists them by their indices before the delete. When the last building goes and hand-drawn lines, faces or towers stay, `stays_without_building` says how many of each: all of it but lines of code M or X still counts; tell the user or delete it too. Every item is checked before anything is calculated.",
        "inputSchema": schema(json!({
            "id": id,
            "items": { "type": "array", "items": { "type": "object", "properties": {
                "kind": { "type": "string", "enum": ["part", "dormer", "chimney", "window", "roof_opening", "manual_line", "manual_face", "tower"] },
                "index": { "type": "integer" }
            }, "required": ["kind", "index"] } },
            "summary": summary_prop(),
        }), &["id", "items", "summary"]),
    })
}

pub(crate) fn face_to_part_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "face_to_part",
        "description": "Turn a hand-drawn face (`set_manual` faces, index from 0 as get_project lists them) into a building with the same outline, in one change, as the editor's \"Make it a building\": a hand-drawn face only adds its area and calculates no roof; the new part gets every wall as an eave with `pitch_deg`, `eave_height` and `overhang` (default: the user's roof defaults). Use it when a footprint was traced as a face.",
        "inputSchema": schema(json!({
            "id": id,
            "index": { "type": "integer", "minimum": 0, "description": "The hand-drawn face." },
            "name": { "type": "string", "description": "Name of the new part (default Main for the first part, else Part N)." },
            "pitch_deg": { "type": "number", "description": "Degrees, at least 2 and below 89.999, as for any new wall; the face's own pitch is not taken over." },
            "eave_height": { "type": "number", "description": "m, 0 to 1000." },
            "overhang": { "type": "number", "description": "m, 0 to 20." },
            "summary": summary_prop(),
        }), &["id", "index", "summary"]),
    })
}

pub(crate) fn clear_roof_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "clear_roof",
        "description": "Remove everything drawn (parts, dormers, chimneys, roof windows, roof openings, towers, hand-drawn lines and faces) and leave an empty canvas, as the editor's Clear. Job data, notes, roof options and the stored result stay; the change can be reverted like any other.",
        "inputSchema": schema(json!({
            "id": id,
            "summary": summary_prop(),
        }), &["id", "summary"]),
    })
}

pub(crate) fn set_tower_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "set_tower",
        "description": "Add a tower or turret standing through the roof, or change one (`index`). A tower is a shaft of a plan `shape` (rectangle `width` × `depth`, regular `polygon` with `sides` and `width` across the flats, or `circle` of diameter `width`; rectangles and polygons may have rounded corners `corner_radius`) around `center`, turned by `rotation_deg`, whose own roof starts at `base_height` (m above ground, like eave heights) and is a stack of `tiers` from the bottom up. Each tier rises `rise` m and ends `top_width` wide (measured like `width`; 0 = a point); the plan at every height is the base shape scaled about the centre. `bulge` curves the tier's profile: positive outward (onion), negative inward (bell); see there for the most it takes. A tier with the same width at bottom and top is a vertical wall (a lantern): listed as wall area, not roof area. `material` per tier as on walls (default 2, sheet metal). The shaft is cut out of the roofs it stands in like a chimney (deduction and abutment lines WV/WH/WS), and the tower's roof adds its area, eaves (T), pitch breaks (c), Pult lines (P) and hips (G) to the totals; calc lists every tower's tiers. Without `tiers`, `preset` gives a profile in proportion to the width: pyramid, octagon, cone, helm (bell-shaped), onion, baroque (helm, onion, lantern, small onion, spire). On a tower that exists a preset makes it anew, as the app's tower dialog does: `shape`, `sides`, `depth` (gone: a square again), `corner_radius` and all `tiers` are replaced; `center`, `width`, `base_height`, `label`, `rotation_deg` and `overhang` stay. Other arguments of the same call are applied after the preset. An argument the shape does not use (`sides` but for a polygon, `depth` but for a rectangle, `corner_radius` for a circle) is not stored and is named in the answer's `not_used`. A refusal names a tier as `tiers[N]`, from 0 at the bottom. Read heights from the section drawing: base_height is where the shaft's walls end and the tower's roof begins (over the wall line); `overhang` carries the roof on beyond the shaft to its eave. Limits: shaft width and depth 0.1-100 m, 3-64 sides, a tier rises 0-100 m and ends 0-200 m wide but reaches at most 20 m out from the shaft, at most 24 tiers a tower, 50 towers and 120 tiers of all towers in a job; a refusal of a rule ends with its code in parentheses (`tower_size`, `tower_tier_size`, `tower_overhang`, `tower_limit`, `tower_tiers_limit`, `tower_label`, …); a missing or malformed argument has none. The codes every write shares stand at the start instead (`height_range` for a `base_height` over 1000 m, `material_unknown`, `tower_over_object`, `object_off_roof`). A tower moves, is copied and is deleted with the building its centre stands in, and rises with it when the building's height changes. A new or moved tower whose shaft would stand over a chimney, roof window, opening or dormer of the job is refused with `tower_over_object: tower T would stand over <object> N (… m²)`: place it clear of them, or move the object first.",
        "inputSchema": schema(json!({
            "id": id,
            "index": { "type": "integer", "minimum": 0, "description": "Tower to change; omit to add one." },
            "preset": { "type": "string", "enum": ["pyramid", "octagon", "cone", "helm", "onion", "baroque"] },
            "label": { "type": "string" },
            "center": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 },
            "shape": { "type": "string", "enum": ["rectangle", "polygon", "circle"] },
            "width": { "type": "number" },
            "depth": { "type": "number", "description": "rectangle: size across `width`, m; a new tower without it is square." },
            "sides": { "type": "integer", "minimum": 3, "maximum": 64, "description": "polygon: number of sides (default 8)." },
            "corner_radius": { "type": "number", "description": "rectangle and polygon: radius of the rounded corners, m (default 0)." }, "rotation_deg": { "type": "number" },
            "base_height": { "type": "number" },
            "overhang": { "type": "number", "minimum": 0, "maximum": tectora_core::tower::MAX_OVERHANG, "description": "Eave overhang of the tower's roof beyond the shaft, m (default 0): the first tier runs on at its pitch to the overhang line, where the eave is, overhang · tan(pitch) below base_height. For a cone on a round building with an overhang." },
            "tiers": { "type": "array", "items": { "type": "object", "properties": {
                "rise": { "type": "number" }, "top_width": { "type": "number" },
                "pitch_deg": { "type": "number", "description": "In place of `rise`: the tier's pitch along its chord (0-90° narrowing, 90-180° a tier leaning outward), the rise worked out from the width below it and `top_width`; refused with `tower_tier_pitch` when no rise of 0-100 m gives it." },
                "bulge": { "type": "number", "description": "How far the middle of the tier's arc stands off its chord, m (default 0, straight; + outward, - inward). The arc may be at most a semicircle, must stay between the heights of the tier's two ends and must not cross the tower's axis. With c the chord and p the tier's pitch, the most is therefore about c / 2 · tan(p / 2) (180° - p for p over 90°; c / 2 for a vertical tier), and inward the less of that and (√a + √b)² / (4 · (1 + sin p)), where the axis stops the curve, with a and b the tier's widths at its bottom and top (on a tier that ends in a point this is c / 2 · tan((90° - p) / 2)). A greater one is refused with `tower_bulge` and the most the tier takes." }, "material": { "type": "integer", "minimum": 1, "description": "Roof material as on walls: 1 tiles, 2 sheet metal (default), 3 stone, 4 slate, 5 solar panels." }
            }, "required": ["top_width"] } },
            "summary": summary_prop(),
        }), &["id", "summary"]),
    })
}

pub(crate) fn add_dormer_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "add_dormer",
        "description": "Place a dormer on the roof. The front's left corner is `start`; get_project lists dormers with these parameters. Refused on a flat roof (`flat_roof_dormer`), which has no dormers; one a job has when its roof is made flat stays stored, out of the figures.",
        "inputSchema": schema({
            let mut p = dormer_props();
            p["id"] = id.clone();
            p["summary"] = summary_prop();
            p
        }, &["id", "kind", "start", "summary"]),
    })
}

pub(crate) fn update_dormer_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "update_dormer",
        "description": "Change a dormer: any of the add_dormer parameters; the rest is kept. Changing `kind` converts it; a new kind or pitch keeps the front wall's height and `eave_height` follows, unless you give it. A new `start` or direction takes the chimneys, windows and openings on the dormer's own roof along (`carried` in the reply).",
        "inputSchema": schema({
            let mut p = dormer_props();
            p["id"] = id.clone();
            p["index"] = json!({ "type": "integer" });
            p["summary"] = summary_prop();
            p
        }, &["id", "index", "summary"]),
    })
}

pub(crate) fn set_manual_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "set_manual",
        "description": "Add lines and faces drawn by hand to a roof that is modelled as buildings: this tool calculates no roof and gives no 3D model, and it is not the way to enter a roof from a drawing (build the walls with create_project or add_part; tectora_guide topic `roof-plan` for a plan that shows only roof faces). A hand-drawn face only adds its area and a hand-drawn line only its length; a job of hand-drawn faces without a building gets the notice `manual_only`. A line counts with its own `material`, tiles by default: give the lines around a face of another covering that face's `material`, or they are told as `manual_line_material`. The call replaces the lines and/or faces of the design (omit a list to keep it). A line end given as [x, y] snaps to the nearest roof point within 0.25 m, else lies on the calculated roof under it (the height `roof_at` gives), else on the roof edge (eave, verge) within 0.25 m, and at height 0 only farther from every roof; a line whose two ends are given so along one calculated line (within 5 cm), a tower's too or one under a higher roof, lies on that line, of several in one place on the one of its `code` (an abutment on a tower's foot, an eave on its eave); [x, y, z] is taken as it is. A line of a counted code adds to that code's totals; M (dimension) and X do not, and a line sent without `code` is an M line (`lines_without_code` lists them). A face is a plan polygon with its pitch (default 30°) and adds its sloped area to its `material`; a line or face sent back unmoved without `material` keeps the one it has; a corner within 0.25 m of a roof corner or a line of the calculated roof (eave, verge, ridge, hip, valley) is moved onto it, unless the job holds that corner already (`faces_on_roof` lists the faces moved); give its corners in order around the face: an outline that crosses itself (a bow tie, also with the crossing point given as a corner), folds back along an edge or lies on one line is refused, and so is one that covers part of its area twice (walked round twice, or with a loop inside that turns the same way: `face_overlaps_itself`); one that only meets itself in a point, its parts all running the same way round (two squares corner to corner), is taken, and its area is the sum of the parts. A line whose ends lie on one point, also only once both snapped to one roof point, is refused (the editor cannot draw one), unless the job already holds it as it is. A line counting over 200 m (typed `length`, else drawn) gets the input notice `unusual_line_length` in calc and get_project. calc also tells a line that lies on another counted one (`doubled_line` with `line`) and lines and faces that cannot be true as given (`line_not_level`, `line_below_ground`, `line_typed_length`, `unusual_face_size`, `unusual_face_pitch`).",
        "inputSchema": schema(json!({
            "id": id,
            "lines": { "type": "array", "items": { "type": "object", "properties": {
                "a": { "type": "array", "items": { "type": "number" } },
                "b": { "type": "array", "items": { "type": "number" } },
                "code": { "type": "string", "enum": ["M", "T", "F", "G", "K", "P", "OL", "OR", "OS", "c", "S", "WV", "WH", "WS", "X"], "description": "What the line is. Counted: T eave, F ridge, G hip, K valley, P top edge of a shed roof against its wall, OL / OR / OS verge left / right / oblique, c pitch break, S horizontal valley between two buildings, WV / WH / WS wall abutment downhill / uphill / side. In no total: M dimension line and X division. Default M: a line that shall count needs its code." },
                "length": { "type": "number", "minimum": 0, "description": "Length to count instead of the measured one (0 or more)." },
                "label": { "type": "string" },
                "material": { "type": "integer", "minimum": 1, "description": "Covering the line counts with, as on walls: 1 tiles (default), 2 sheet metal, 3 stone, 4 slate, 5 solar panels." }
            }, "required": ["a", "b"] } },
            "faces": { "type": "array", "items": { "type": "object", "properties": {
                "points": { "type": "array", "items": { "type": "array", "items": { "type": "number" } } },
                "pitch_deg": { "type": "number", "minimum": 0, "maximum": 89.9 }, "label": { "type": "string" },
                "material": { "type": "integer", "minimum": 1, "description": "Covering of the face, numbered as a line's; 1 tiles by default." }
            }, "required": ["points"] } },
            "summary": summary_prop(),
        }), &["id", "summary"]),
    })
}

impl Server {
    pub(crate) fn set_openings(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        if let Some(windows) = opt::<Vec<Value>>(args, "windows")? {
            check_count("roof windows", windows.len())?;
            p.windows = (windows.iter().enumerate())
                .map(|(i, w)| window_of(&before, w).map_err(|e| at_item("windows", i, e)))
                .collect::<Result<_, _>>()?;
            // A window larger than its face makes the face area
            // negative: refused, as in the editor.
            self.check_windows_bounded(&before, &p)?;
        }
        // Chimneys given without a height get the editor's (and
        // `add_object`'s) default, 1 m above the roof at their middle, and
        // the answer says so (audit r25 ERR-2401: they were 0 m).
        let mut defaulted: Vec<Value> = Vec::new();
        if let Some(chimneys) = opt::<Vec<Value>>(args, "chimneys")? {
            check_count("chimneys", chimneys.len())?;
            let mut missing = Vec::new();
            p.chimneys = Vec::with_capacity(chimneys.len());
            for (i, c) in chimneys.iter().enumerate() {
                let (chimney, height) =
                    chimney_of(c, &before.chimneys).map_err(|e| at_item("chimneys", i, e))?;
                if !height {
                    missing.push(i);
                }
                p.chimneys.push(chimney);
            }
            if !missing.is_empty() {
                let geos = self.roof_of(&p).ok_or(ROOF_TOO_LONG)?;
                for i in missing {
                    let Some(c) = p.chimneys.get_mut(i) else {
                        continue;
                    };
                    c.height = default_top(&geos, &c.corners);
                    defaulted.push(json!({ "index": i, "height": c.height }));
                }
            }
        }
        if let Some(openings) = opt::<Vec<Value>>(args, "roof_openings")? {
            check_count("roof openings", openings.len())?;
            p.roof_openings = (openings.iter().enumerate())
                .map(|(i, o)| {
                    let corners = footprint(o, "corners", "a roof opening")
                        .map_err(|e| at_item("roof_openings", i, e))?;
                    Ok(Chimney {
                        corners,
                        height: 0.0,
                    })
                })
                .collect::<Result<_, String>>()?;
        }
        // A chimney or opening without plan area (width 0 for an
        // unknown size) would take the whole roof face away.
        let flat = |objects: &[Chimney], list: &str, what: &str| {
            objects.iter().position(|c| c.corners.len() >= 3 && !c.has_area() && !c.crosses()).map(|i| {
                format!(
                    "`{list}[{i}]`: {what} index {i} has no plan area: give it its real width and depth (at least 5 cm each), or leave it out and tell the user its size is unknown"
                )
            })
        };
        if let Some(e) = flat(&p.chimneys, "chimneys", "chimney").or(flat(
            &p.roof_openings,
            "roof_openings",
            "roof opening",
        )) {
            return Err(e);
        }
        // A window of size 0 would block later edits (HUNTC-005).
        tectora_core::edit::buildable::check_new_problems(&before, &p)
            .map_err(|e| with_places(&e))?;
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        no_value_into(&mut out, names_no_value(args, &["id", "summary"]));
        if !defaulted.is_empty() {
            out["chimney_heights_defaulted"] = json!(defaulted);
            add_note(
                &mut out,
                "chimneys given without `height` were set 1 m above the roof at their middle (chimney_heights_defaulted); tell the user, or set their heights",
            );
        }
        Ok(out)
    }

    /// The turn in degrees of a `w` by `d` m box placed with its first corner
    /// `at`: along the eave of the roof face under that point, or of the face
    /// its middle lies on where it also does so turned along that one (a
    /// corner just beyond a hip or ridge). Off the roof, and where the roof
    /// takes too long to calculate here, along the nearest eave wall.
    fn box_turn(&self, p: &Project, at: Point2, (w, d): (f64, f64)) -> f64 {
        let degrees = |angle: f64| round(angle.to_degrees(), 2);
        let Some(geos) = self.host_roof_of(p) else {
            return degrees(dormers::nearest_wall_angle(&p.parts, at));
        };
        // A front of no width: it lies on no other face than the point does.
        let along = |at: Point2| {
            let front = DormerParams {
                width: 0.0,
                ..dormers::default_params(DormerKind::Gable, at, 0.0, 0.0)
            };
            degrees(dormers::default_angle((&p.parts, &geos), &front))
        };
        let on_roof = |at: Point2| host_height_at(&geos, at).is_some();
        let middle = |deg: f64| {
            let (sin, cos) = deg.to_radians().sin_cos();
            let (x, y) = (w / 2.0, d / 2.0);
            Point2::new(at.x + cos * x - sin * y, at.y + sin * x + cos * y)
        };
        let under = along(at);
        if !on_roof(at) || !on_roof(middle(under)) {
            return under;
        }
        let other = along(middle(under));
        let holds = on_roof(middle(other)) && along(middle(other)) == other;
        if holds { other } else { under }
    }

    pub(crate) fn add_object(&self, args: &Value) -> ToolResult {
        // The editor's toolbar Chimney / Window / Opening, placed at
        // a plan point with the editor's defaults (Editor.svelte
        // placeChimney / placeWindow / placeHole).
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let kind = arg_str(args, "kind")?;
        // A window has no depth: its height runs up the slope (PAR-010).
        let unused = match kind {
            "window" => not_used(args, "", &["depth"]),
            _ => Vec::new(),
        };
        let x = req_f64_in(args, "x", &place_range())?;
        let y = req_f64_in(args, "y", &place_range())?;
        check_place_range(x, y)?;
        let turned = arg_f64_in(args, "rotation_deg", &turn_range())?;
        // Of the roof, so only once the other arguments are checked.
        let along_eave = |p: &Project, w, d| self.box_turn(p, Point2::new(x, y), (w, d));
        let index = match kind {
            "chimney" => {
                check_count("chimneys", p.chimneys.len() + 1)?;
                let w = arg_f64_in(args, "width", &object_side_range())?.unwrap_or(0.6);
                let d = arg_f64_in(args, "depth", &object_side_range())?.unwrap_or(0.6);
                check_rect(w, d, turned.unwrap_or(0.0), &p.chimneys)?;
                check_rect_range([("width", w), ("depth", d)])?;
                let rotation = turned.unwrap_or_else(|| along_eave(&p, w, d));
                let mut c = tectora_core::edit::probe::chimney_from_rect(x, y, w, d, rotation, 0.0);
                c.height = match chimney_top(args)? {
                    Some(h) => h,
                    None => {
                        // 1 m above the roof at the chimney's middle.
                        let geos = self.roof_of(&p).ok_or(ROOF_TOO_LONG)?;
                        default_top(&geos, &c.corners)
                    }
                };
                p.chimneys.push(c);
                p.chimneys.len() - 1
            }
            "roof_opening" => {
                check_count("roof openings", p.roof_openings.len() + 1)?;
                if given(args, "height").is_some() {
                    return Err("a roof opening has no height".into());
                }
                let w = arg_f64_in(args, "width", &object_side_range())?.unwrap_or(1.0);
                let d = arg_f64_in(args, "depth", &object_side_range())?.unwrap_or(1.0);
                check_rect(w, d, turned.unwrap_or(0.0), &p.roof_openings)?;
                check_rect_range([("width", w), ("depth", d)])?;
                let rotation = turned.unwrap_or_else(|| along_eave(&p, w, d));
                p.roof_openings
                    .push(tectora_core::edit::probe::chimney_from_rect(
                        x, y, w, d, rotation, 0.0,
                    ));
                p.roof_openings.len() - 1
            }
            "window" => {
                check_count("roof windows", p.windows.len() + 1)?;
                if given(args, "rotation_deg").is_some() {
                    return Err("a roof window follows its face; it has no rotation".into());
                }
                let w = RoofWindow {
                    x,
                    y,
                    width: arg_f64_in(args, "width", &window_range())?.unwrap_or(0.78),
                    height: arg_f64_in(args, "height", &window_range())?.unwrap_or(1.18),
                };
                check_window_side(&before, &w)?;
                p.windows.push(w);
                self.check_windows_bounded(&before, &p)?;
                p.windows.len() - 1
            }
            other => {
                return Err(format!(
                    "`kind` must be chimney, roof_opening or window, not `{other}`"
                ));
            }
        };
        let flat = p
            .chimneys
            .last()
            .filter(|_| kind == "chimney")
            .or(p.roof_openings.last().filter(|_| kind == "roof_opening"))
            .is_some_and(|c| !c.has_area());
        if flat {
            return Err(
                "the object has no plan area: give it a width and depth of at least 5 cm".into(),
            );
        }
        tectora_core::edit::buildable::check_new_problems(&before, &p)?;
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        out["added"] = json!({ "kind": kind, "index": index });
        not_used_into(&mut out, &unused, "a roof window");
        Ok(out)
    }

    pub(crate) fn place_item(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let it = item_ref(args)?;
        let (fe, fl, fr) = (
            arg_f64(args, "from_eave")?,
            arg_f64(args, "from_left")?,
            arg_f64(args, "from_right")?,
        );
        // Kind, index and distances at once, before any roof
        // (HUNT-2001); the move and its new placement within the
        // work bound, and for a heavy job within the commit timeout.
        tectora_core::edit::position::check_place(&p, it, fe, fl, fr)?;
        let q = p.clone();
        let (moved, q) = self
            .bounded(&p, move || {
                let mut q = q;
                tectora_core::work::calculate(|| {
                    let moved =
                        tectora_core::edit::position::place_and_carry(&mut q, it, fe, fl, fr);
                    let pl = tectora_core::edit::position::placement(&q, it);
                    (moved, pl)
                })
                .map(|r| (r, q))
            })
            .ok_or(crate::server::ROOF_TOO_LONG)?
            .map_err(|e| match e {
                tectora_core::work::Refusal::TooComplex => crate::server::ROOF_TOO_LONG.to_string(),
                tectora_core::work::Refusal::Failed(d) => d,
            })?;
        let (moved, pl) = moved;
        let (moved, carried) = moved?;
        if !moved {
            return Err("the object already is at these distances".into());
        }
        p = q;
        tectora_core::edit::buildable::check_new_problems(&before, &p)?;
        let r = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        let mut out = json!({ "saved": r, "placement": pl });
        if !carried.is_empty() {
            out["carried"] = json!(carried);
        }
        Ok(out)
    }

    pub(crate) fn face_to_part(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let index = index_req(args, "index", "a hand-drawn face's index")?;
        let preset = tectora_core::settings::Settings::load().roof_defaults;
        let n = p.parts.len();
        let name = text_arg(args, "name")?.unwrap_or_else(|| {
            if n == 0 {
                "Main".into()
            } else {
                format!("Part {}", n + 1)
            }
        });
        tectora_core::edit::face_to_part(
            &mut p,
            index,
            &name,
            arg_f64_in(args, "pitch_deg", &pitch_range())?.unwrap_or(preset.pitch_deg),
            arg_f64_in(args, "eave_height", &height_range())?.unwrap_or(preset.eave_height),
            arg_f64_in(args, "overhang", &overhang_range())?.unwrap_or(preset.overhang),
        )?;
        tectora_core::edit::buildable::check_new_problems(&before, &p)?;
        let mut used = DefaultsUsed::default();
        let walls = p.parts.iter().skip(n).flat_map(|q| &q.edges);
        walls.for_each(|e| used.wall(e, &[args]));
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        used.into_answer(&mut out);
        Ok(out)
    }

    pub(crate) fn clear_roof(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        if !tectora_core::edit::clear_roof(&mut p) {
            return Err("the job has nothing drawn to clear".into());
        }
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        readings_told_into(&mut out, &before, &p, |_| Why::BuildingDeleted);
        Ok(out)
    }

    pub(crate) fn transform_items(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let op = arg_str(args, "op")?;
        let list: Vec<Value> = req(args, "items")?;
        if list.is_empty() {
            return Err("`items` is empty".into());
        }
        if list.len() > 500 {
            return Err("at most 500 items".into());
        }
        let mut seen = std::collections::HashSet::new();
        let mut items: Vec<ItemRef> = Vec::with_capacity(list.len());
        for (i, v) in list.iter().enumerate() {
            let at = |e: String| at_item("items", i, e);
            let it = item_ref(v).map_err(at)?;
            if op == "align" && !matches!(it.kind, ItemKind::Chimney | ItemKind::RoofOpening) {
                return Err(at("align turns only chimneys and roof openings".into()));
            }
            let name = format!("{} {}", word(it.kind), it.index);
            if item_centre(&p, it).is_none() {
                return Err(at(format!("{name} does not exist")));
            }
            if !seen.insert(it) {
                return Err(at(format!("{name} is listed twice")));
            }
            items.push(it);
        }
        let mut unused = not_used(
            args,
            "",
            match op {
                "move" => &["deg", "centre"],
                "rotate" => &["dx", "dy", "follow_roof"],
                "align" => &["dx", "dy", "deg", "centre", "copies", "follow_roof"],
                _ => &[],
            },
        );
        // What no listed item uses is not judged either.
        let (idle, kinds) = item_args_not_used(args, op, &items);
        let mut whose = format!("the operation `{op}`");
        if unused.is_empty() {
            whose = kinds;
        } else if !idle.is_empty() {
            whose += &format!(" of {kinds}");
        }
        let turns = !idle.iter().any(|k| k == "deg");
        unused.extend(idle);
        let args = &without(args, &unused);
        let copies: u32 = whole_arg(args, "copies", 0, MAX_INDEX)?.unwrap_or(0);
        if copies > MAX_COPIES {
            return Err(format!("at most {MAX_COPIES} copies"));
        }
        // Turned about its own centre, each item is followed by its copies;
        // else each round holds all items.
        let mut one_by_one = false;
        let mut unfollowed = false;
        let moved = match op {
            "move" => {
                let (dx, dy) = (
                    arg_f64(args, "dx")?.unwrap_or(0.0),
                    arg_f64(args, "dy")?.unwrap_or(0.0),
                );
                if !(dx.is_finite() && dy.is_finite() && dx.abs() < 1e4 && dy.abs() < 1e4) {
                    return Err("dx and dy must be finite and under 10 km".into());
                }
                let from: Vec<Point2> =
                    items.iter().filter_map(|&it| item_centre(&p, it)).collect();
                // A move or turn reads no roof.
                let out =
                    transform_items_on(&mut p, &items, PlanMap::Move { dx, dy }, copies, &[])?;
                let follow = opt::<bool>(args, "follow_roof")?.unwrap_or(true);
                let roof = follow.then(|| self.roof_of(&before)).flatten();
                // Too complex to calculate here: moved as given, said (HUNT-1802).
                unfollowed = follow && roof.is_none();
                if let Some(geos) = roof {
                    let n = items.len();
                    let pairs: Vec<_> = out
                        .iter()
                        .enumerate()
                        .map(|(j, &r)| {
                            let a = from[j % n];
                            let k = (j / n + 1) as f64;
                            (r, a, Point2::new(a.x + dx * k, a.y + dy * k))
                        })
                        .collect();
                    follow_roof(&mut p, &pairs, |q| host_height_at(&geos, q));
                }
                out
            }
            "rotate" => {
                let deg = if turns {
                    req_f64_in(args, "deg", &turn_range())?
                } else {
                    0.0
                };
                match point(args, "centre")? {
                    Some(c) => transform_items_on(
                        &mut p,
                        &items,
                        PlanMap::Rotate { centre: c, deg },
                        copies,
                        &[],
                    )?,
                    None => {
                        one_by_one = true;
                        let mut out = Vec::new();
                        for &it in &items {
                            let c = item_centre(&p, it).ok_or_else(|| {
                                format!("{} {} does not exist", word(it.kind), it.index)
                            })?;
                            out.extend(transform_items_on(
                                &mut p,
                                &[it],
                                PlanMap::Rotate { centre: c, deg },
                                copies,
                                &[],
                            )?);
                        }
                        out
                    }
                }
            }
            "align" => {
                let mut out = Vec::new();
                for &it in &items {
                    let corners = match it.kind {
                        ItemKind::Chimney => p.chimneys.get(it.index),
                        ItemKind::RoofOpening => p.roof_openings.get(it.index),
                        _ => return Err("align turns only chimneys and roof openings".into()),
                    }
                    .ok_or_else(|| format!("{} {} does not exist", word(it.kind), it.index))?
                    .corners
                    .clone();
                    let c = item_centre(&p, it)
                        .ok_or_else(|| format!("{} {} does not exist", word(it.kind), it.index))?;
                    if corners.len() < 2 {
                        continue;
                    }
                    let now = (corners[1].y - corners[0].y)
                        .atan2(corners[1].x - corners[0].x)
                        .to_degrees();
                    let want = dormers::nearest_wall_angle(&p.parts, c).to_degrees();
                    // Any quarter turn of a rectangle lines up the same.
                    let mut d = (want - now).rem_euclid(90.0);
                    if d > 45.0 {
                        d -= 90.0;
                    }
                    let d = (d * 1e4).round() / 1e4;
                    if d.abs() < 1e-6 {
                        continue;
                    }
                    out.extend(transform_items_on(
                        &mut p,
                        &[it],
                        PlanMap::Rotate { centre: c, deg: d },
                        0,
                        &[],
                    )?);
                }
                out
            }
            other => return Err(format!("unknown op `{other}`")),
        };
        // Turned chimneys may each give none (align): no dormer is among them.
        let rounds = copies.max(1) as usize;
        let source = |j: usize| {
            items[if one_by_one {
                j / rounds
            } else {
                j % items.len()
            }]
        };
        let dormers = (moved.iter().enumerate())
            .filter(|(_, it)| it.kind == ItemKind::Dormer)
            .map(|(j, it)| (source(j).index, it.index))
            .collect();
        let carried = self.carry(&before, &mut p, dormers, &items);
        unfollowed |= carried.is_none();
        let carried = carried.unwrap_or_default();
        let mut out = self.items_reply(&id, &before, &p, args, (moved, carried), unfollowed)?;
        no_value_into(
            &mut out,
            op == "move" && given(args, "dx").or(given(args, "dy")).is_none(),
        );
        not_used_into(&mut out, &unused, &whose);
        Ok(out)
    }

    /// The commit of [`Server::transform_items`] with the items it made and
    /// those their dormers took along;
    /// `unfollowed`: a move that could not follow the roof (too complex to
    /// calculate here, HUNT-1802) says so.
    pub(crate) fn items_reply(
        &self,
        id: &str,
        before: &Project,
        p: &Project,
        args: &Value,
        (moved, carried): (Vec<ItemRef>, Vec<ItemRef>),
        unfollowed: bool,
    ) -> ToolResult {
        // Copies of towers over their limits, as set_tower refuses them.
        tectora_core::edit::towers::check_tower_counts(p)
            .map_err(|e| format!("{e}; nothing was saved"))?;
        let mut reply = self.commit(Some(id), Some(before), p, arg_str(args, "summary")?)?;
        if let Some(o) = reply.as_object_mut() {
            o.insert("items".into(), json!(moved));
            if !carried.is_empty() {
                o.insert("carried".into(), json!(carried));
            }
            if unfollowed {
                o.insert(
                    "follow_roof_note".into(),
                    json!("the roof of this job takes too long to calculate here, so the items were moved as given, without following the roof (chimney tops and dormer eaves keep their heights, and what lies on a dormer's own roof stayed where it was); tell the user"),
                );
            }
        }
        Ok(reply)
    }

    pub(crate) fn update_opening(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let index = index_req(args, "index", "an object index")?;
        let kind = arg_str(args, "kind")?;
        let num = |k: &str| match k {
            "x" | "y" => arg_f64_in(args, k, &place_range()),
            "rotation_deg" => arg_f64_in(args, k, &turn_range()),
            // The most the object bar takes, as it does for a window.
            _ => arg_f64_in(args, k, &window_range()),
        };
        check_place_range(num("x")?.unwrap_or(0.0), num("y")?.unwrap_or(0.0))?;
        let reply_box = match kind {
            "window" => {
                if num("depth")?.is_some() || num("rotation_deg")?.is_some() {
                    return Err("a roof window has x, y, width and height (up the slope)".into());
                }
                let w = p
                    .windows
                    .get_mut(index)
                    .ok_or_else(|| format!("window {index} does not exist"))?;
                let was = w.clone();
                w.x = num("x")?.unwrap_or(w.x);
                w.y = num("y")?.unwrap_or(w.y);
                w.width = arg_f64_in(args, "width", &window_range())?.unwrap_or(w.width);
                w.height = arg_f64_in(args, "height", &window_range())?.unwrap_or(w.height);
                // One an older job holds smaller stays editable otherwise.
                let (min, max) = (
                    tectora_core::edit::MIN_WINDOW_SIDE,
                    tectora_core::edit::MAX_WINDOW_SIDE,
                );
                let ok = |now: f64, was: f64| {
                    let off = |v: f64| (min - v).max(v - max).max(0.0);
                    now > 0.0 && off(now) <= off(was)
                };
                if !(ok(w.width, was.width) && ok(w.height, was.height)) {
                    return Err(format!(
                        "width and height must be between {min} and {max} m"
                    ));
                }
                let out = json!({ "x": w.x, "y": w.y, "width": w.width, "height": w.height });
                self.check_windows_bounded(&before, &p)?;
                out
            }
            "chimney" | "roof_opening" => {
                let list = if kind == "chimney" {
                    &mut p.chimneys
                } else {
                    &mut p.roof_openings
                };
                let c = list
                    .get_mut(index)
                    .ok_or_else(|| format!("{kind} {index} does not exist"))?;
                let was = opening_box(&c.corners)
                    .ok_or_else(|| format!("{kind} {index} has no area to resize"))?;
                check_turn(num("rotation_deg")?.unwrap_or(0.0))?;
                let to = OpeningBox {
                    x: num("x")?.unwrap_or(was.x),
                    y: num("y")?.unwrap_or(was.y),
                    width: num("width")?.unwrap_or(was.width),
                    depth: num("depth")?.unwrap_or(was.depth),
                    rotation_deg: num("rotation_deg")?.unwrap_or(was.rotation_deg),
                };
                c.corners = reshape_opening(&c.corners, &to)?;
                if let Some(h) = chimney_top(args)? {
                    if kind != "chimney" {
                        return Err("a roof opening has no height".into());
                    }
                    c.height = h;
                }
                json!(opening_box(&c.corners))
            }
            other => return Err(format!("unknown kind `{other}`")),
        };
        let mut reply = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        no_value_into(
            &mut reply,
            names_no_value(args, &["id", "kind", "index", "summary"]),
        );
        if let Some(o) = reply.as_object_mut() {
            o.insert("box".into(), reply_box);
        }
        Ok(reply)
    }

    /// `set_tower`: adds a tower from a preset, or changes tower `index`;
    /// fields given override the preset or the tower's own.
    pub(crate) fn set_tower(&self, args: &Value) -> ToolResult {
        use tectora_core::edit::towers::{TowerPreset, preset, set_tower};
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        // A negative or broken index is said as such, as for `edit_walls`
        // (audit r23, rest of r22 HUNT-2105), not with serde's words.
        let index = index_arg(args, "index", "a tower index")?;
        let side = format!("from {} to {} m", tower::MIN_WIDTH, tower::MAX_WIDTH);
        let mut t = match index {
            Some(i) => p.towers.get(i).cloned().ok_or_else(|| {
                format!("tower {i} does not exist (the job has {})", p.towers.len())
            })?,
            None => {
                require(args, &["center", "width", "base_height"])?;
                let center = point(args, "center")?.ok_or("missing argument `center`")?;
                let width = req_f64_in(args, "width", &side)?;
                let base = req_f64_in(args, "base_height", &height_range())?;
                let kind: TowerPreset = opt(args, "preset")?.unwrap_or(TowerPreset::Pyramid);
                preset(kind, center, width, base)
            }
        };
        if index.is_some() {
            if let Some(c) = point(args, "center")? {
                t.center = c;
            }
            if let Some(w) = arg_f64_in(args, "width", &side)? {
                t.width = w;
            }
            if let Some(b) = arg_f64_in(args, "base_height", &height_range())? {
                t.base_height = b;
            }
            if let Some(kind) = opt::<TowerPreset>(args, "preset")? {
                // A preset on an existing tower makes it anew, sized to its
                // width, the new one when given in the same call (audit
                // ARCH-003), as the tower dialog's: only its place, width,
                // base height, label, turn and overhang stay. The fields
                // below, typed after the preset there, still win.
                t = Tower {
                    label: t.label,
                    rotation_deg: t.rotation_deg,
                    overhang: t.overhang,
                    ..preset(kind, t.center, t.width, t.base_height)
                };
            }
        }
        if let Some(shape) = opt::<TowerShape>(args, "shape")? {
            t.shape = shape;
        }
        let unused = not_used(args, "", tower_args_not_used(t.shape));
        let args = &without(args, &unused);
        if let Some(d) = arg_f64_in(args, "depth", &side)? {
            t.depth = Some(d);
        }
        if let Some(v) = given(args, "sides") {
            // Every count no polygon has, also one below 0 or of no whole
            // number, is refused by the rule of the sides.
            let (min, max) = (
                tectora_core::tower::MIN_SIDES,
                tectora_core::tower::MAX_SIDES,
            );
            t.sides = whole_arg(args, "sides", min.into(), max.into())
                .ok()
                .flatten()
                .ok_or_else(|| {
                    format!(
                        "a polygon needs {min} to {max} sides, not {} (tower_sides)",
                        shown(v)
                    )
                })?;
        }
        if let Some(r) = arg_f64(args, "corner_radius")? {
            t.corner_radius = r;
        }
        if let Some(r) = arg_f64(args, "rotation_deg")? {
            t.rotation_deg = r;
        }
        if let Some(o) = arg_f64_in(
            args,
            "overhang",
            &format!("from 0 to {} m", tower::MAX_OVERHANG),
        )? {
            t.overhang = o;
        }
        if let Some(l) = opt::<String>(args, "label")? {
            t.label = l;
        }
        if let Some(tiers) = opt::<Vec<Value>>(args, "tiers")? {
            // A tier's `pitch_deg` in place of `rise`, as the tower dialog's
            // pitch column (audit r2 UX-010): from the width below it.
            let mut below = t.width;
            let mut read = |v: &Value| {
                let wide = format!("from 0 to {} m", 2.0 * tower::MAX_WIDTH);
                let top_width = req_f64_in(v, "top_width", &wide)?;
                let high = format!("from 0 to {} m", tower::MAX_RISE);
                let rise = match (
                    arg_f64_in(v, "rise", &high)?,
                    arg_f64_in(v, "pitch_deg", "from 0 to 180 degrees")?,
                ) {
                    (Some(_), Some(_)) => {
                        return Err("give `rise` or `pitch_deg`, not both".to_string());
                    }
                    (Some(r), None) => r,
                    (None, Some(p)) => {
                        tectora_core::edit::towers::rise_for_pitch(below, top_width, p)?
                    }
                    (None, None) => return Err("missing `rise` or `pitch_deg`".into()),
                };
                below = top_width;
                Ok(TowerTier {
                    rise,
                    top_width,
                    bulge: arg_f64(v, "bulge")?.unwrap_or(0.0),
                    // As on walls (audit: 0 counted as tiles).
                    material: match given(v, "material") {
                        None => tectora_core::tower::DEFAULT_TOWER_MATERIAL,
                        Some(m) => crate::args::material_arg(m)?,
                    },
                })
            };
            t.tiers = (tiers.iter().enumerate())
                .map(|(k, v)| read(v).map_err(|e| at_item("tiers", k, e)))
                .collect::<Result<_, String>>()?;
        }
        let shape = match t.shape {
            TowerShape::Rectangle => "a square or rectangular tower",
            TowerShape::Polygon => "a polygon tower",
            TowerShape::Circle => "a round tower",
        };
        let i = set_tower(&mut p, index, t.clone()).map_err(|e| tier_refusal(&p, index, &t, e))?;
        let mut r = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        no_value_into(&mut r, names_no_value(args, &["id", "index", "summary"]));
        not_used_into(&mut r, &unused, shape);
        let calc = p.towers[i].calculate();
        let mut out = json!({
            "saved": r,
            "index": i,
            "roof_area_m2": calc.as_ref().map(|c| tectora_core::quantities::round_area(c.roof_area())),
            "wall_area_m2": calc.as_ref().map(|c| tectora_core::quantities::round_area(c.wall_area())),
            "top_height_m": calc.as_ref().map(|c| round(c.top_height, 3)),
        });
        if !unused.is_empty() {
            out["not_used"] = json!(unused);
        }
        Ok(out)
    }

    pub(crate) fn delete_items(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let items: Vec<Value> = req(args, "items")?;
        let mut gone: std::collections::BTreeMap<&str, std::collections::BTreeSet<usize>> =
            Default::default();
        for (n, v) in items.iter().enumerate() {
            let at = |e: String| at_item("items", n, e);
            let kind = arg_str(v, "kind").map_err(at)?;
            let i = index_req(v, "index", "an object index").map_err(at)?;
            let len = match kind {
                "part" => p.parts.len(),
                "dormer" => p.dormers.len(),
                "chimney" => p.chimneys.len(),
                "window" => p.windows.len(),
                "roof_opening" => p.roof_openings.len(),
                "manual_line" => p.manual_lines.len(),
                "manual_face" => p.manual_faces.len(),
                "tower" => p.towers.len(),
                other => return Err(at(format!("unknown kind `{other}`"))),
            };
            if i >= len {
                return Err(at(format!("{kind} {i} does not exist")));
            }
            gone.entry(kind).or_default().insert(i);
        }
        // Every argument is checked; now the buildings' towers and the
        // objects on their roofs (the rule of the editor's Delete building,
        // edit::transform::removed_by_delete, toolbar check C2) are judged
        // on the job as it is, before anything is removed, from the roof
        // calculated within the bound (review ARCH-001); too complex to
        // calculate here, by the plan alone.
        let parts: Vec<usize> = gone
            .get("part")
            .map(|s| s.iter().copied().collect())
            .unwrap_or_default();
        let mut by_plan = false;
        let with = if parts.is_empty() {
            None
        } else {
            let objects =
                p.dormers.len() + p.chimneys.len() + p.windows.len() + p.roof_openings.len();
            let roof = if objects == 0 {
                Some(Vec::new())
            } else {
                self.bare_roof_of(&p)
            };
            let (r, plan) = tectora_core::edit::transform::removal_judged(
                &p,
                &parts,
                roof.as_deref().unwrap_or(&[]),
            )?;
            by_plan = plan;
            Some(r)
        };
        // What lies wholly on a deleted dormer's own roof belongs to it
        // (INP-005, INP-007); too complex to calculate, only the dormer goes.
        let dormers: Vec<usize> = (gone.get("dormer").into_iter().flatten().copied()).collect();
        let on_dormers = if dormers.is_empty() {
            Default::default()
        } else {
            let job = p.clone();
            self.bounded(&p, move || {
                tectora_core::work::calculate(|| {
                    tectora_core::edit::transform::removed_with_dormers(&job, &dormers)
                })
                .ok()
            })
            .flatten()
            .transpose()?
            .unwrap_or_default()
        };
        let listed = |kind: &str| -> Vec<usize> {
            gone.get(kind)
                .map(|s| s.iter().copied().collect())
                .unwrap_or_default()
        };
        let joined = |kind: &str, also: Option<&Vec<usize>>| -> Vec<usize> {
            let mut v = listed(kind);
            v.extend(also.into_iter().flatten().copied());
            v
        };
        // One removal with the editor's Delete building (ARCH-003).
        let mut all = tectora_core::edit::transform::Removal {
            towers: joined("tower", with.as_ref().map(|w| &w.towers)),
            dormers: joined("dormer", with.as_ref().map(|w| &w.dormers)),
            chimneys: joined("chimney", with.as_ref().map(|w| &w.chimneys)),
            windows: joined("window", with.as_ref().map(|w| &w.windows)),
            roof_openings: joined("roof_opening", with.as_ref().map(|w| &w.roof_openings)),
        };
        // Named are those no argument and no building names.
        let own = |mut v: Vec<usize>, known: &[usize]| {
            v.retain(|i| !known.contains(i));
            v
        };
        let on_dormers = tectora_core::edit::transform::Removal {
            chimneys: own(on_dormers.chimneys, &all.chimneys),
            windows: own(on_dormers.windows, &all.windows),
            roof_openings: own(on_dormers.roof_openings, &all.roof_openings),
            ..Default::default()
        };
        all.chimneys.extend(&on_dormers.chimneys);
        all.windows.extend(&on_dormers.windows);
        all.roof_openings.extend(&on_dormers.roof_openings);
        tectora_core::edit::transform::apply_removal(&mut p, &parts, &all)?;
        fn take<T>(v: &mut Vec<T>, idx: Option<&std::collections::BTreeSet<usize>>) {
            // Highest index first, so the others keep theirs.
            for &i in idx.into_iter().flatten().rev() {
                if i < v.len() {
                    v.remove(i);
                }
            }
        }
        take(&mut p.manual_lines, gone.get("manual_line"));
        take(&mut p.manual_faces, gone.get("manual_face"));
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        readings_told_into(&mut out, &before, &p, |_| Why::BuildingDeleted);
        no_value_into(&mut out, items.is_empty());
        if let Some(o) = out
            .as_object_mut()
            .filter(|_| on_dormers != Default::default())
        {
            o.insert(
                "removed_with_dormers".into(),
                serde_json::to_value(&on_dormers).map_err(|e| e.to_string())?,
            );
        }
        // Of the last building's delete: what is left without one (INP-007).
        let stays = tectora_core::edit::transform::stays_without_building(&before, &p);
        if let (Some(stays), Some(o)) = (stays, out.as_object_mut()) {
            o.insert(
                "stays_without_building".into(),
                serde_json::to_value(stays).map_err(|e| e.to_string())?,
            );
        }
        if let (Some(w), Some(o)) = (with, out.as_object_mut()) {
            o.insert(
                "removed_with_parts".into(),
                serde_json::to_value(&w).map_err(|e| e.to_string())?,
            );
            if by_plan {
                o.insert(
                    "removed_with_parts_note".into(),
                    json!(crate::tools::BY_PLAN_DELETE_NOTE),
                );
            }
        }
        Ok(out)
    }

    pub(crate) fn dormer(&self, args: &Value, add: bool) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        if add && p.flat_roof {
            return Err(tectora_core::edit::special::dormer_on_flat_roof(
                p.dormers.len(),
            ));
        }
        let (index, mut params) = if add {
            let start =
                point_in(args, "start", Some(&place_range()))?.ok_or("missing argument `start`")?;
            let kind: DormerKind = req(args, "kind")?;
            // The direction and the eave height are filled in from the roof
            // once the arguments are checked (HUNT-1802).
            (
                p.dormers.len(),
                dormers::default_params(kind, start, 0.0, f64::NAN),
            )
        } else {
            let i = index_req(args, "index", "a dormer index")?;
            let d = p
                .dormers
                .get(i)
                .ok_or_else(|| format!("dormer {i} does not exist"))?;
            let mut params = dormers::parse_dormer(d);
            if params.kind == DormerKind::General && given(args, "kind").is_none() {
                return Err(format!(
                    "dormer {i} is not one of the standard kinds; give `kind` to rebuild it"
                ));
            }
            if params.kind == DormerKind::General {
                params.kind = DormerKind::Gable;
            }
            (i, params)
        };
        let was_kind = params.kind;
        // What the kind does not use is neither read nor judged, and named in
        // the answer (PAR-010).
        let kind = opt::<DormerKind>(args, "kind")?.unwrap_or(was_kind);
        let mut unused = not_used(args, "", dormer_args_not_used(kind));
        let mut whose = format!("a {} dormer", word(kind).replace('_', "-"));
        if ["overhang", "front_overhang", "side_overhang"]
            .iter()
            .all(|k| given(args, k).is_some())
        {
            unused.push("overhang".into());
            whose += " given its `front_overhang` and `side_overhang`";
        }
        let args = &without(args, &unused);
        apply_dormer_fields(&mut params, args)?;
        // A shed or trapezoid dormer added, or made one, without a front pitch
        // gets one its roof can carry, as in the editor, not the 45 degrees it
        // had no use for; a trapezoid made a shed dormer keeps the one it had
        // where the shed dormer is accepted with it (R2-UI-10).
        let had_front =
            (!add && dormers::has_front_pitch(was_kind)).then_some(params.front_pitch_deg);
        let front_of_its_own = dormers::has_front_pitch(params.kind)
            && (add || params.kind != was_kind)
            && given(args, "front_pitch_deg").is_none();
        let targets: Vec<SectionTarget> = [
            (
                "wall_height",
                SectionTarget::WallHeight as fn(f64) -> SectionTarget,
            ),
            ("depth", SectionTarget::Depth),
            ("ridge_length", SectionTarget::RidgeLength),
        ]
        .into_iter()
        .filter_map(|(k, f)| {
            arg_f64_in(args, k, &metres_range())
                .transpose()
                .map(|v| v.map(f))
        })
        .collect::<Result<_, _>>()?;
        let target = match targets.as_slice() {
            [] => None,
            [t] => {
                if given(args, "eave_height").is_some() {
                    return Err(
                        "give eave_height or one of wall_height, depth, ridge_length, not both"
                            .into(),
                    );
                }
                Some(*t)
            }
            _ => return Err("give only one of wall_height, depth, ridge_length".into()),
        };
        let back_width = arg_f64_in(args, "back_width", &metres_range())?;
        if back_width.is_some() {
            if params.kind != DormerKind::Trapezoid {
                return Err("back_width is only for a trapezoid dormer".into());
            }
            if given(args, "pitch_deg").is_some() {
                return Err(
                    "give back_width or pitch_deg, not both: the back width sets the cheek pitch"
                        .into(),
                );
            }
        }
        // A narrow or flat dormer's half-hip starts below its ridge, not at
        // a default its caller never gave; one given is checked as given.
        let was = p.dormers.get(index).map(dormers::parse_dormer);
        let made_half_hip = params.kind == DormerKind::HalfHip
            && was.as_ref().is_none_or(|w| w.kind != DormerKind::HalfHip);
        // The arguments are checked: now the roof, within the bound of a
        // write (HUNT-1802). The roof without the dormers: a dormer already
        // standing at this start is no roof to place on (MATH-004 r1).
        let host_roof = self.host_roof_of(&p).ok_or(crate::server::ROOF_TOO_LONG)?;
        if add && given(args, "angle_deg").is_none() {
            params.angle = dormers::default_angle((&p.parts, &host_roof), &params);
        }
        // A kind whose eave has its own place (a pointed dormer's lies on
        // the roof) is solved for it when nothing else sets the eave and
        // the kind is given (MATH-004, 2026-12-13 r1).
        let target = match target {
            None if given(args, "eave_height").is_none()
                && given(args, "kind").is_some()
                && dormers::host_slope_in(&host_roof, &params).is_some() =>
            {
                dormers::default_target(params.kind)
            }
            t => t,
        };
        let default_eave = params.eave_height.is_nan();
        if default_eave {
            params.eave_height = dormers::default_eave(&host_roof, &params);
        }
        // A new kind, pitch or number of segments keeps the front wall, and
        // the eave follows, as in the editor (R3-OBJ-03, R3-OBJ-04, DORM-06);
        // a back width sets the pitch.
        let shaped = !add
            && target.is_none()
            && given(args, "eave_height").is_none()
            && [
                "kind",
                "pitch_deg",
                "front_pitch_deg",
                "back_width",
                "segments",
            ]
            .into_iter()
            .any(|k| given(args, k).is_some());
        let target = match (&was, back_width) {
            (Some(w), Some(_)) if shaped && w.kind != DormerKind::General => {
                dormers::host_slope_in(&host_roof, w)
                    .map(|h| dormers::section(w, h).wall_height)
                    .filter(|h| h.is_finite() && *h >= 0.0)
                    .map(SectionTarget::WallHeight)
            }
            _ => target,
        };
        if made_half_hip && given(args, "half_hip_height").is_none() {
            dormers::fit_half_hip(&mut params);
        }
        if let Some(w) = was.clone().filter(|_| shaped && back_width.is_none()) {
            let (walls, geos, like) = (p.clone(), host_roof.clone(), params.clone());
            params = self
                .bounded(&p, move || {
                    tectora_core::work::calculate(|| {
                        dormers::reshaped((&walls, &geos), &w, &like, !front_of_its_own)
                    })
                    .ok()
                })
                .flatten()
                .ok_or(crate::server::ROOF_TOO_LONG)?;
        } else if front_of_its_own {
            let (walls, geos, like) = (p.clone(), host_roof.clone(), params.clone());
            params.front_pitch_deg = self
                .bounded(&p, move || {
                    tectora_core::work::calculate(|| {
                        let host = dormers::host_slope_in(&geos, &like);
                        dormers::front_pitch_of_kind((&walls, &geos), &like, had_front, |d| {
                            match host {
                                Some(h) => dormers::solve(d, h, target, back_width).ok(),
                                None => Some(d.clone()),
                            }
                        })
                    })
                    .ok()
                })
                .flatten()
                .ok_or(crate::server::ROOF_TOO_LONG)?;
        }
        if target.is_some() || back_width.is_some() {
            let host = dormers::host_slope_in(&host_roof, &params)
                .ok_or("the dormer's front is not on the roof, so wall_height, depth, ridge_length and back_width cannot be used; give eave_height and pitch_deg")?;
            params = dormers::solve(&params, host, target, back_width)?;
        }
        // Nobody gave its height: it is let down where it is too high (R3-OBJ-02).
        if add && default_eave && target.is_none() {
            let (walls, geos, mut like) = (p.clone(), host_roof.clone(), params.clone());
            params = self
                .bounded(&p, move || {
                    tectora_core::work::calculate(|| {
                        dormers::fit_default_eave((&walls, &geos), &mut like);
                        like
                    })
                    .ok()
                })
                .flatten()
                .ok_or(crate::server::ROOF_TOO_LONG)?;
        }
        // The rules of the editor's dormer bar (MATH-001, MATH-003,
        // INP-007): a dormer flatter than 2° or below the roof is left out
        // or takes the building's roof with it. One that broke a rule already
        // may be edited as long as it does not break it further.
        let mut d = dormers::build_dormer(&params);
        let old = p.dormers.get(index).cloned();
        // The record goes where the front went, as `transform_items` takes it.
        d.host_wall = old.as_ref().and_then(|o| dormers::host_wall_after(o, &d));
        let above = {
            let (walls, geos, d) = (p.clone(), host_roof.clone(), d.clone());
            self.bounded(&p, move || {
                tectora_core::work::calculate(|| {
                    dormers::check_edit((&walls, &geos), old.as_ref(), (&d, &params))
                })
                .ok()
            })
            .flatten()
            .ok_or(crate::server::ROOF_TOO_LONG)?
            .map_err(|(code, why)| format!("{code}: {why}"))?
        };
        if index < p.dormers.len() {
            p.dormers[index] = d;
        } else {
            p.dormers.push(d);
        }
        // Moved or turned with the same width, it takes what is on it along.
        let moved = if add { vec![] } else { vec![(index, index)] };
        let carried = self
            .carry(&before, &mut p, moved, &[])
            .ok_or(crate::server::ROOF_TOO_LONG)?;
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        // The host is the roof without the dormers: the same as before the save.
        out["dormer"] = describe_dormer(index, &p.dormers[index], &host_roof, above);
        if !carried.is_empty() {
            out["carried"] = json!(carried);
        }
        no_value_into(&mut out, names_no_value(args, &["id", "index", "summary"]));
        not_used_into(&mut out, &unused, &whose);
        Ok(out)
    }

    pub(crate) fn set_manual(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let covered = |v: &Value| manual_material(v).map(|m| m.is_some());
        let faces = opt::<Vec<Value>>(args, "faces")?;
        if let Some(faces) = &faces {
            check_count("hand-drawn faces", faces.len())?;
            p.manual_faces = (faces.iter().enumerate())
                .map(|(i, v)| manual_face(&before, v).map_err(|m| format!("face {i}: {m}")))
                .collect::<Result<_, String>>()?;
        }
        // Faces and lines are checked before they are laid on the roof, so a
        // refused one answers at once (HUNT-1802).
        let lines = opt::<Vec<Value>>(args, "lines")?;
        let parse = |geos: &[tectora_core::roof::RoofGeometry], on: &[_]| {
            (lines.iter().flatten().enumerate())
                .map(|(i, v)| manual_line(v, geos, on).map_err(|m| format!("line {i}: {m}")))
                .collect::<Result<Vec<_>, _>>()
        };
        check_count("hand-drawn lines", lines.as_ref().map_or(0, Vec::len))?;
        let as_sent = parse(&[], &[])?;
        for (i, l) in as_sent.iter().enumerate() {
            check_new_label(
                "line label",
                &l.label,
                before.manual_lines.iter().map(|o| &o.label),
            )
            .map_err(|m| format!("line {i}: {m}"))?;
        }
        let new_face = |f: &ManualFace| !before.manual_faces.iter().any(|o| o.points == f.points);
        let laid =
            lines.as_ref().is_some_and(|l| !l.is_empty()) || p.manual_faces.iter().any(new_face);
        // The roof as it is without what is drawn by hand; too complex to
        // calculate here: saved as given, said (HUNT-1802).
        let mut unsnapped = false;
        let geos = if laid {
            self.roof_of(&p).unwrap_or_else(|| {
                unsnapped = true;
                Vec::new()
            })
        } else {
            Vec::new()
        };
        let mut on_roof = Vec::new();
        for (i, face) in p.manual_faces.iter_mut().enumerate() {
            let on = face_on_roof(&geos, face.clone(), &before.manual_faces);
            if on != *face {
                *face = on;
                on_roof.push(i);
            }
        }
        // Once the faces lie where they are stored.
        if let Some(faces) = &faces {
            let given = faces.iter().map(covered).collect::<Result<Vec<_>, _>>()?;
            keep_coverings(
                &before.manual_faces,
                &mut p.manual_faces,
                &given,
                |a, b| a.points == b.points,
                |a, b| a.pitch_deg == b.pitch_deg && a.label == b.label,
                |f| &mut f.material,
                |f| f.material,
            );
        }
        if let Some(sent) = &lines {
            let on = if unsnapped {
                Vec::new()
            } else {
                calculated_lines(&p, &geos)
            };
            p.manual_lines = parse(&geos, &on)?;
            let given = sent.iter().map(covered).collect::<Result<Vec<_>, _>>()?;
            keep_coverings(
                &before.manual_lines,
                &mut p.manual_lines,
                &given,
                |a, b| a.a == b.a && a.b == b.b,
                |a, b| a.code == b.code && a.length == b.length && a.label == b.label,
                |l| &mut l.material,
                |l| l.material,
            );
            // A line without length, which the editor cannot draw, is
            // refused (toolbar check C7); one the job already holds as it
            // is stays, so a job with one remains editable.
            for (i, l) in p.manual_lines.iter().enumerate() {
                if let Err(m) = tectora_core::edit::check_manual_line_ends(l.a, l.b)
                    && !before.manual_lines.iter().any(|o| o.a == l.a && o.b == l.b)
                {
                    // Apart as sent, both laid on one point of the roof.
                    let m = match as_sent.get(i) {
                        Some(s) if tectora_core::edit::check_manual_line_ends(s.a, s.b).is_ok() => {
                            format!(
                                "both its ends fall onto the same roof point [{}, {}, {}], as an end given as [x, y] goes to a roof point within {} m: give the ends as [x, y, z], which are taken as they are, or a longer line",
                                round(l.a[0], 3),
                                round(l.a[1], 3),
                                round(l.a[2], 3),
                                tectora_core::edit::probe::ROOF_SNAP
                            )
                        }
                        _ => m,
                    };
                    return Err(format!("line {i}: {m}"));
                }
            }
        }
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        no_value_into(&mut out, names_no_value(args, &["id", "summary"]));
        if !on_roof.is_empty() {
            out["faces_on_roof"] = json!(on_roof);
        }
        // A line sent without a code counts nothing: said, not refused.
        let uncoded: Vec<usize> = (lines.iter().flatten().enumerate())
            .filter(|(_, v)| given(v, "code").is_none())
            .map(|(i, _)| i)
            .collect();
        if !uncoded.is_empty() && out["saved"] == json!(true) {
            add_note(
                &mut out,
                &format!(
                    "{} of the {} lines sent came without `code` (lines_without_code) and {} stored as M, a dimension line, which is in no total: give the `code` of a line that shall count (T eave, F ridge, …).",
                    uncoded.len(),
                    lines.as_ref().map_or(0, Vec::len),
                    if uncoded.len() == 1 { "is" } else { "are" },
                ),
            );
            out["lines_without_code"] = json!(uncoded);
        }
        if unsnapped {
            out["snap_note"] = json!(
                "the roof of this job takes too long to calculate here, so the lines and faces were saved as given, without snapping to the roof (an end given as [x, y] lies at height 0); tell the user"
            );
        }
        Ok(out)
    }
}
