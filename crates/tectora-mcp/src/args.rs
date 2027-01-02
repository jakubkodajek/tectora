//! Reading a tool's arguments: the `arg` helpers, the wall and part
//! fields, and the check of the arguments against the tool's input schema.

use serde_json::{Value, json};
use tectora_core::edit::{MAX_STANDARD_SIDE, MAX_WINDOW_SIDE, MIN_STANDARD_SIDE, MIN_WINDOW_SIDE};
use tectora_core::geom::Point2;
use tectora_core::model::{
    MAX_ABS_VALUE, MAX_COORD, MAX_HEIGHT, MAX_WALL_OVERHANG, MIN_OBJECT_SIDE, MIN_PITCH_DEG,
};
use tectora_core::settings::Settings;
use tectora_core::{EdgeDef, HalfHip, JobStatus, PitchBreak, Project, RoofPart};

/// A given argument: `None` when `key` is left out or null, which is the
/// same in every tool and every nested object (PAR-007). Ask this, never
/// `args.get(key).is_some()`. Only where the schema documents null as
/// "clear" (`half_hip`, `breaks`, the settings' folders and locale) is null
/// read with `args.get(key)`.
///
/// `if given(args, "eave_height").is_some() { … }`
pub(crate) fn given<'a>(args: &'a Value, key: &str) -> Option<&'a Value> {
    args.get(key).filter(|v| !v.is_null())
}

/// A required argument of any type: "missing argument `points`" when it is
/// left out or null, never a default in its place (PAR-009).
///
/// `let parts = arg(args, "parts")?;`
pub(crate) fn arg<'a>(args: &'a Value, key: &str) -> Result<&'a Value, String> {
    given(args, key).ok_or_else(|| format!("missing argument `{key}`"))
}

/// Refuses a call that leaves out one of `keys`, before the tool reads any
/// of them (PAR-009). Which ones a call needs may depend on its kind.
///
/// `require(args, &["type", "length"])?;`
pub(crate) fn require(args: &Value, keys: &[&str]) -> Result<(), String> {
    keys.iter().try_for_each(|k| arg(args, k).map(|_| ()))
}

pub(crate) fn arg_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    arg(args, key)?
        .as_str()
        .ok_or_else(|| format!("`{key}` must be a string"))
}

/// An optional text argument: a string, or left out / null. Any other
/// value is refused, never dropped (HUNTIO-012, ERR-002).
pub(crate) fn text_arg(args: &Value, key: &str) -> Result<Option<String>, String> {
    match given(args, key) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(v) => Err(format!("`{key}` must be a string, not {}", shown(v))),
    }
}

/// The largest number any argument takes, in metres, millimetres or degrees:
/// far over every tool's own limit, which says what it is about. A larger
/// one is refused here, so no refusal echoes 300 digits.
const MAX_NUMBER: f64 = 1e9;

/// The ranges of numbers several tools take, as [`arg_f64_in`] names them.
pub(crate) fn pitch_range() -> String {
    format!("from {MIN_PITCH_DEG} to below 90 degrees")
}
pub(crate) fn height_range() -> String {
    format!("from 0 to {MAX_HEIGHT} m")
}
pub(crate) fn overhang_range() -> String {
    format!("from 0 to {MAX_WALL_OVERHANG} m")
}
pub(crate) fn side_range() -> String {
    format!("from {MIN_STANDARD_SIDE} to {MAX_STANDARD_SIDE} m")
}
pub(crate) fn window_range() -> String {
    format!("from {MIN_WINDOW_SIDE} to {MAX_WINDOW_SIDE} m")
}

/// Of a coordinate of an object.
pub(crate) fn place_range() -> String {
    format!("allowed ±{MAX_ABS_VALUE} m")
}
/// Of a height or length that only the range of a job bounds.
pub(crate) fn metres_range() -> String {
    format!("from 0 to {MAX_ABS_VALUE} m")
}
/// Of a side of a chimney or roof opening.
pub(crate) fn object_side_range() -> String {
    format!("from {MIN_OBJECT_SIDE} to {MAX_ABS_VALUE} m")
}
/// Of the turn of a chimney or roof opening.
pub(crate) fn turn_range() -> String {
    format!("within ±{MAX_COORD} degrees")
}

/// The number `v` sent as `name`, refused beyond [`MAX_NUMBER`] with the
/// argument's own `range` where the caller knows it; the limit here is no
/// argument's and is never named as one.
fn number(name: &str, v: &Value, range: Option<&str>) -> Result<f64, String> {
    let f = v
        .as_f64()
        .filter(|f| f.is_finite())
        .ok_or_else(|| format!("`{name}` must be a number, not {}", shown(v)))?;
    if f.abs() > MAX_NUMBER {
        return Err(format!(
            "`{name}` is out of range: {} ({})",
            shown(v),
            range.unwrap_or("no size, place or angle is that large")
        ));
    }
    Ok(f)
}

/// An optional number. Prefer [`arg_f64_in`] where the range is known.
///
/// `let height = arg_f64(args, "height")?.unwrap_or(1.0);`
pub(crate) fn arg_f64(args: &Value, key: &str) -> Result<Option<f64>, String> {
    given(args, key).map(|v| number(key, v, None)).transpose()
}

/// [`arg_f64`] of an argument whose range the caller knows: a number far
/// beyond it is refused with that range. One nearer is judged by the tool.
///
/// `let pitch = arg_f64_in(args, "pitch_deg", &pitch_range())?;`
pub(crate) fn arg_f64_in(args: &Value, key: &str, range: &str) -> Result<Option<f64>, String> {
    given(args, key)
        .map(|v| number(key, v, Some(range)))
        .transpose()
}

/// A required number (PAR-009).
///
/// `let width = req_f64(args, "width")?;`
pub(crate) fn req_f64(args: &Value, key: &str) -> Result<f64, String> {
    number(key, arg(args, key)?, None)
}

/// [`req_f64`] with the argument's range, as [`arg_f64_in`].
pub(crate) fn req_f64_in(args: &Value, key: &str, range: &str) -> Result<f64, String> {
    number(key, arg(args, key)?, Some(range))
}

/// `v` as the client sent it, cut so an answer never echoes a whole
/// document.
pub(crate) fn shown(v: &Value) -> String {
    let t = v.to_string();
    if t.chars().count() > 60 {
        format!("{}…", t.chars().take(60).collect::<String>())
    } else {
        t
    }
}

/// The whole number `v` sent as `name`, from `min` to `max` (PAR-008): the
/// one place that reads a whole number. `1.0` is 1, as in JSON Schema; a
/// fraction, a number out of the bounds and any other value are refused with
/// the name, the value and the bound.
///
/// `let page: usize = whole("page", v, 0, MAX_INDEX)?;`
pub(crate) fn whole<T: TryFrom<i128>>(
    name: &str,
    v: &Value,
    min: i64,
    max: u64,
) -> Result<T, String> {
    let not_whole = || format!("`{name}` must be a whole number, not {}", shown(v));
    let n = match (v.as_u64(), v.as_i64(), v.as_f64()) {
        (Some(u), ..) => i128::from(u),
        (_, Some(i), _) => i128::from(i),
        // A float beyond i128 becomes its largest value: over every bound.
        (.., Some(f)) if f.is_finite() && f.fract() == 0.0 => f as i128,
        _ => return Err(not_whole()),
    };
    if n < i128::from(min) {
        return Err(format!(
            "`{name}` must be a whole number from {min}, not {}",
            shown(v)
        ));
    }
    // `MAX_INDEX` is no bound of any list, so it is not named as one.
    let above = || match max {
        MAX_INDEX => format!("`{name}` is out of range: {}", shown(v)),
        _ => format!("`{name}` must be at most {max}, not {}", shown(v)),
    };
    if n > i128::from(max) {
        return Err(above());
    }
    T::try_from(n).map_err(|_| above())
}

/// An optional whole number from `min` to `max` ([`whole`]). The bounds are
/// those of the argument, not of the Rust type.
///
/// `let copies: u32 = whole_arg(args, "copies", 0, 50)?.unwrap_or(0);`
/// `let shift: Option<i64> = whole_arg(args, "shift", -90, 90)?;`
pub(crate) fn whole_arg<T: TryFrom<i128>>(
    args: &Value,
    key: &str,
    min: i64,
    max: u64,
) -> Result<Option<T>, String> {
    given(args, key)
        .map(|v| whole(key, v, min, max))
        .transpose()
}

/// A required whole number from `min` to `max` ([`whole`], PAR-009).
///
/// `let ts: u64 = whole_req(args, "ts_ms", 0, u64::MAX)?;`
pub(crate) fn whole_req<T: TryFrom<i128>>(
    args: &Value,
    key: &str,
    min: i64,
    max: u64,
) -> Result<T, String> {
    whole(key, arg(args, key)?, min, max)
}

/// The largest index any argument takes; whether the item exists is asked
/// after, by the tool that knows its list.
pub(crate) const MAX_INDEX: u64 = 1_000_000_000;

/// The index `v` sent as `name`; `what` names what it counts.
fn index(name: &str, v: &Value, what: &str) -> Result<usize, String> {
    // A negative number is no missing argument (audit r22 HUNT-2105): say
    // what the index counts.
    if v.as_f64().is_some_and(|f| f < 0.0 && f.fract() == 0.0) {
        return Err(format!("`{name}` must be {what} from 0, not {}", shown(v)));
    }
    whole(name, v, 0, MAX_INDEX)
}

/// An optional index from 0. A negative one is refused with "`index` must
/// be a tower index from 0, not -1".
///
/// `let i = index_arg(args, "index", "a tower index")?;`
pub(crate) fn index_arg(args: &Value, key: &str, what: &str) -> Result<Option<usize>, String> {
    given(args, key).map(|v| index(key, v, what)).transpose()
}

/// A required index from 0 (PAR-009).
///
/// `let i = index_req(args, "index", "an opening index")?;`
pub(crate) fn index_req(args: &Value, key: &str, what: &str) -> Result<usize, String> {
    index(key, arg(args, key)?, what)
}

/// An optional list of indices; a bad one is named by its place
/// (`indices[2]`).
///
/// `let walls = index_list(args, "walls", "a wall index")?;`
pub(crate) fn index_list(
    args: &Value,
    key: &str,
    what: &str,
) -> Result<Option<Vec<usize>>, String> {
    let Some(v) = given(args, key) else {
        return Ok(None);
    };
    v.as_array()
        .ok_or_else(|| format!("`{key}` must be a list of whole numbers, not {}", shown(v)))?
        .iter()
        .enumerate()
        .map(|(i, v)| index(&format!("{key}[{i}]"), v, what))
        .collect::<Result<_, _>>()
        .map(Some)
}

/// A refusal of one item of a list, with its place: "`chimneys[1]`: a
/// chimney needs at least 3 corners".
///
/// `read(c).map_err(|e| at_item("chimneys", i, e))?`
pub(crate) fn at_item(list: &str, i: usize, refusal: impl std::fmt::Display) -> String {
    within(&format!("`{list}[{i}]`"), &refusal.to_string())
}

/// The codes of a wall value over its largest (`INP-007`), which begin a
/// refusal on every route.
const WALL_RANGES: [&str; 4] = [
    "eave_range",
    "overhang_range",
    "half_hip_range",
    "break_range",
];

/// `refusal` with the `place` in the call it is about before it, after its
/// code where it is one of [`WALL_RANGES`]: "eave_range: `changes[1]`: …".
///
/// `apply(…).map_err(|e| within("defaults", &e))?`
pub(crate) fn within(place: &str, refusal: &str) -> String {
    match refusal.split_once(": ") {
        Some((code, rest)) if WALL_RANGES.contains(&code) => format!("{code}: {place}: {rest}"),
        _ => format!("{place}: {refusal}"),
    }
}

/// Whether the call, or the item of a list, gives nothing but what says where
/// to write (`place`): then a write changes nothing because of that.
///
/// `names_no_value(args, &["id", "summary"])`
pub(crate) fn names_no_value(args: &Value, place: &[&str]) -> bool {
    args.as_object().is_none_or(|o| {
        o.iter()
            .all(|(k, v)| v.is_null() || place.contains(&k.as_str()))
    })
}

/// Says in the answer of a write that changed nothing that the call names no
/// value (`none`), not that the job has the values already.
///
/// `no_value_into(&mut out, names_no_value(args, &["id", "summary"]));`
pub(crate) fn no_value_into(out: &mut Value, none: bool) {
    if none && out["saved"] == json!(false) {
        out["note"] =
            json!("Nothing changed: the call names no value to change, so nothing was saved.");
    }
}

/// The names of `names` that the call gives (null is not given) though its
/// kind, shape or operation does not use them (PAR-010). `path` stands
/// before them for an item of a list (`tiers[2]`), "" for the call itself.
///
/// `let unused = not_used(args, "", &["pitch_deg", "sides"]);`
pub(crate) fn not_used(args: &Value, path: &str, names: &[&str]) -> Vec<String> {
    names
        .iter()
        .filter(|k| given(args, k).is_some())
        .map(|k| match path {
            "" => (*k).to_string(),
            _ => format!("{path}.{k}"),
        })
        .collect()
}

/// "`a` is" / "`a`, `b` are" of the arguments `unused`.
fn named(unused: &[String]) -> String {
    let list: Vec<String> = unused.iter().map(|k| format!("`{k}`")).collect();
    let verb = if list.len() == 1 { "is" } else { "are" };
    format!("{} {verb}", list.join(", "))
}

/// The answer of a call that could only have changed something through
/// arguments its kind does not use (PAR-010), for a tool that finds so
/// itself; [`not_used_into`] says it for an answer of `commit`.
///
/// `return Ok(json!({ "id": id, "saved": false, "note": nothing_changed(&unused, "a round tower") }));`
pub(crate) fn nothing_changed(unused: &[String], what: &str) -> String {
    format!(
        "Nothing changed: {} not used by {what}, and the job already has every other value given, so nothing was saved.",
        named(unused)
    )
}

/// Names the arguments a write did not use in its answer (PAR-010): adds
/// them to `not_used` and one sentence to `note`. A write that changed
/// nothing (`saved: false`) says [`nothing_changed`] instead of "the job
/// already has these values". Nothing is added when `unused` is empty.
///
/// `let mut out = self.commit(…)?; not_used_into(&mut out, &unused, "a window");`
pub(crate) fn not_used_into(out: &mut Value, unused: &[String], what: &str) {
    let Some(o) = out.as_object_mut().filter(|_| !unused.is_empty()) else {
        return;
    };
    let note = if o.get("saved") == Some(&json!(false)) {
        nothing_changed(unused, what)
    } else {
        let said = format!("Not used: {} not used by {what}.", named(unused));
        match o.get("note").and_then(Value::as_str) {
            Some(n) => format!("{n} {said}"),
            None => said,
        }
    };
    o.insert("note".into(), json!(note));
    let list = o.entry("not_used").or_insert_with(|| json!([]));
    if let Some(l) = list.as_array_mut() {
        l.extend(unused.iter().map(|k| json!(k)));
    }
}

/// The highest roof material number: a wall keeps it in one byte.
pub(crate) const MAX_MATERIAL: u64 = 255;

/// A roof material number as walls and tower tiers take it: a whole number
/// from 1 (DACAD numbering) to [`MAX_MATERIAL`]; 0, which the calculation
/// would count as tiles, is refused.
pub(crate) fn material_arg(m: &Value) -> Result<u8, String> {
    whole("material", m, 1, MAX_MATERIAL).map_err(|e| {
        format!("{e}; material must be a material number from 1 to {MAX_MATERIAL} (1 tiles, 2 sheet metal, 3 stone, 4 slate, 5 solar panels)")
    })
}

pub(crate) fn parse_status(s: &str) -> Result<JobStatus, String> {
    serde_json::from_value(json!(s)).map_err(|_| format!("unknown status `{s}`"))
}

/// The fields of a wall a gable does not use (PAR-010): the pitch, where the
/// same entry `v` makes or keeps the wall a gable. It keeps every other one:
/// eave height, overhang, priority, material and cladding are the gable's own,
/// and a half-hip, pitch breaks and `roof_continues` are refused where they
/// do not fit.
pub(crate) const NOT_OF_A_GABLE: &[&str] = &["pitch_deg"];

/// Whether `v` makes its wall a gable, or keeps it one.
fn to_gable(v: &Value) -> bool {
    given(v, "gable") == Some(&json!(true))
}

/// The fields of the wall entry `v` at `path` that its `gable: true` leaves
/// unused ([`NOT_OF_A_GABLE`]), for the answer's `not_used`.
pub(crate) fn unused_by_gable(v: &Value, path: &str) -> Vec<String> {
    if to_gable(v) {
        not_used(v, path, NOT_OF_A_GABLE)
    } else {
        Vec::new()
    }
}

/// Applies the optional per-edge fields of `v` to `edge`.
pub(crate) fn apply_edge_fields(edge: &mut EdgeDef, v: &Value) -> Result<(), String> {
    apply_edge_fields_with(edge, v, None)
}

/// [`apply_edge_fields`]; `eave_fallback` is the pitch a gable turned into
/// an eave without a `pitch_deg` gets (`edit::eave_pitch`: the nearest eave
/// wall's, as in the editor), else the user's default pitch (ARCH-005).
pub(crate) fn apply_edge_fields_with(
    edge: &mut EdgeDef,
    v: &Value,
    eave_fallback: Option<f64>,
) -> Result<(), String> {
    let was_gable = edge.is_gable();
    // A flag stored where it does not belong stays (`INP-002`), and goes when
    // another edit would bring it to life (`PROD-013`).
    let misplaced = |e: &EdgeDef| e.roof_continues && !e.continues_roof();
    let (was_misplaced, continued) = (misplaced(edge), edge.continues_roof());
    let had: Vec<&str> = edge.problems().map(|(code, _)| code).collect();
    let pitch = arg_f64_in(v, "pitch_deg", &pitch_range());
    // Not the pitch of a gable, which is not judged (PAR-010).
    if !to_gable(v)
        && let Some(p) = pitch.clone()?
    {
        // The editor's wall bar refuses the same values (UX-010).
        tectora_core::edit::check_eave_pitch(p, MIN_PITCH_DEG)?;
        edge.pitch_deg = p;
    }
    let gable = match given(v, "gable") {
        None => None,
        Some(g) => Some(g.as_bool().ok_or("gable must be true or false")?),
    };
    // Owner decision 1 of audit r24 (UX-2301): a gable without a half-hip
    // has no pitch breaks; `gable: true` drops them unless the same call
    // gives it a half-hip, also on a wall that is a gable already (one
    // rule with the wall bar, `edit::wallrules::to_gable`, audit r25
    // ARCH-2403).
    let sets_half_hip = given(v, "half_hip").is_some();
    match gable {
        Some(true) => tectora_core::edit::wallrules::to_gable(edge, sets_half_hip),
        Some(false) if edge.is_gable() => {
            let pitch = match pitch? {
                Some(p) => p,
                None => eave_fallback.unwrap_or_else(|| Settings::load().roof_defaults.pitch_deg),
            };
            tectora_core::edit::wallrules::to_eave(edge, pitch);
        }
        _ => {}
    }
    // A `pitch_deg` alone that turns a gable into an eave does what
    // `gable: false` and the app's Eave button do.
    if was_gable && !edge.is_gable() && gable != Some(true) {
        tectora_core::edit::wallrules::to_eave(edge, edge.pitch_deg);
    }
    if let Some(h) = arg_f64_in(v, "eave_height", &height_range())? {
        if h < 0.0 {
            return Err(format!("eave_height {h} must be zero or positive"));
        }
        if h > edge.eave_height {
            at_most("eave_range", "an eave height", h, MAX_HEIGHT)?;
        }
        edge.eave_height = h;
    }
    if let Some(o) = arg_f64_in(v, "overhang", &overhang_range())? {
        if o < 0.0 {
            return Err("overhang must not be negative".into());
        }
        if o > edge.overhang {
            at_most("overhang_range", "an overhang", o, MAX_WALL_OVERHANG)?;
        }
        edge.overhang = o;
    }
    match v.get("half_hip") {
        // Half-hip off on a gable: its breaks go with it (owner decision 1
        // of audit r24, `edit::wallrules::half_hip_off`); an eave keeps
        // them.
        Some(Value::Null) => tectora_core::edit::wallrules::half_hip_off(edge),
        Some(h) => {
            let (height, pitch_deg) = height_and_pitch(h).map_err(|e| format!("half_hip: {e}"))?;
            // Checked like `breaks` (HUNTIO-012): a half-hip is a roof plane.
            if !edge.is_gable() {
                return Err("half_hip applies only to a gable wall; set `gable` first".into());
            }
            let stored = edge.half_hip.iter().any(|h| h.height == height);
            if !stored {
                at_most("half_hip_range", "a half-hip height", height, MAX_HEIGHT)
                    .map_err(|e| within("half_hip", &e))?;
            }
            edge.half_hip = Some(HalfHip { height, pitch_deg });
            // The core's own limits (pitch 2..90, not below the eave).
            if let Some((code, why)) = edge
                .problems()
                .find(|(c, _)| ["pitch_range", "stacked_nan", "half_hip_below_eave"].contains(c))
            {
                return Err(format!("half_hip: {code}: {why}"));
            }
        }
        None => {}
    }
    if let Some(m) = given(v, "material") {
        edge.material = material_arg(m)?;
    }
    if let Some(p) = given(v, "priority") {
        edge.priority = match p.as_bool() {
            Some(b) => b.into(),
            None => whole("priority", p, 0, 1).map_err(|_| "priority must be 0 or 1")?,
        };
    }
    if let Some(c) = given(v, "clad") {
        edge.clad = c.as_bool().ok_or("clad must be true or false")?;
    }
    if let Some(c) = given(v, "roof_continues") {
        edge.roof_continues = c.as_bool().ok_or("roof_continues must be true or false")?;
    }
    match v.get("breaks") {
        Some(Value::Null) => edge.breaks.clear(),
        Some(b) => {
            let breaks: Vec<PitchBreak> = b
                .as_array()
                .ok_or("breaks must be a list")?
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    height_and_pitch(b)
                        .map(|(height, pitch_deg)| PitchBreak { height, pitch_deg })
                        .map_err(|e| format!("breaks[{i}]: {e}"))
                })
                .collect::<Result<_, _>>()?;
            if let Some(bad) = breaks
                .iter()
                .find(|b| !(MIN_PITCH_DEG..=90.0).contains(&b.pitch_deg))
            {
                return Err(format!(
                    "breaks: pitch_deg {} must be between {MIN_PITCH_DEG} and 90",
                    bad.pitch_deg
                ));
            }
            for (i, b) in breaks.iter().enumerate() {
                if !edge.breaks.iter().any(|s| s.height == b.height) {
                    at_most("break_range", "a pitch break height", b.height, MAX_HEIGHT)
                        .map_err(|e| within(&format!("breaks[{i}]"), &e))?;
                }
            }
            // A break on a gable is calculated as a half-hip; given here
            // it is refused (owner decision 1 of audit r24, UX-2301). One a
            // stored job already has stays, with a `break_on_gable` warning.
            edge.breaks = breaks;
            if !edge.breaks.is_empty()
                && tectora_core::edit::wallrules::plain_gable_with_breaks(edge)
            {
                return Err(
                    "breaks apply to an eave wall or a gable with half_hip; set `gable: false` or a `half_hip` first (break_on_gable)"
                        .into(),
                );
            }
        }
        None => {}
    }
    if given(v, "roof_continues").is_none() {
        tectora_core::edit::wallrules::no_flag_comes_alive(edge, continued);
    }
    if misplaced(edge) && !was_misplaced {
        use tectora_core::edit::wallrules::{ROOF_CONTINUES, wall_rule_text};
        return Err(format!(
            "{ROOF_CONTINUES}: {}",
            wall_rule_text(ROOF_CONTINUES)
        ));
    }
    // The same input limits the editor and the engine use (DACAD's). A fault
    // the wall was stored with stays as in the editor (`INP-002`, `INP-007`):
    // `edit::check_written` refuses a worse one.
    if let Some((code, msg)) = edge.problems().find(|(code, _)| !had.contains(code)) {
        return Err(format!("{code}: {msg}"));
    }
    Ok(())
}

/// `height` and `pitch_deg` of a half-hip or a pitch break, both needed.
fn height_and_pitch(v: &Value) -> Result<(f64, f64), String> {
    let pitch = format!("from {MIN_PITCH_DEG} to 90 degrees");
    Ok((
        req_f64_in(v, "height", &height_range())?,
        req_f64_in(v, "pitch_deg", &pitch)?,
    ))
}

/// The largest value `max` of `what` (`INP-007`) for the one `v` a call sets;
/// one the wall already has, or a smaller one, is not asked (`INP-002`).
fn at_most(code: &str, what: &str, v: f64, max: f64) -> Result<(), String> {
    if v <= max {
        return Ok(());
    }
    Err(format!(
        "{code}: {what} is at most {max} m, not {v}; check m against cm or mm"
    ))
}

pub(crate) fn parse_points(v: &Value) -> Result<Vec<Point2>, String> {
    corners_of("points", v, "a footprint needs at least 3 points")
}

/// The required plan corners `key` of the object `what`, which a refusal
/// names: "a chimney needs at least 3 corners".
///
/// `footprint(c, "corners", "a chimney").map_err(|e| at_item("chimneys", i, e))?`
pub(crate) fn footprint(args: &Value, key: &str, what: &str) -> Result<Vec<Point2>, String> {
    let few = format!("{what} needs at least 3 corners");
    corners_of(key, arg(args, key)?, &few)
}

fn corners_of(name: &str, v: &Value, few: &str) -> Result<Vec<Point2>, String> {
    let pts: Vec<[f64; 2]> =
        serde_json::from_value(v.clone()).map_err(|_| format!("`{name}` must be [[x, y], …]"))?;
    if pts.len() < 3 {
        return Err(few.into());
    }
    let max = MAX_ABS_VALUE;
    if let Some(i) = pts.iter().position(|p| p.iter().any(|c| c.abs() > max)) {
        return Err(format!(
            "`{name}[{i}]` is out of range: {} (at most {max} m either way)",
            shown(&v[i])
        ));
    }
    let mut pts: Vec<Point2> = pts.into_iter().map(|[x, y]| Point2::new(x, y)).collect();
    // A closed polygon as most tools write it, the first corner repeated
    // at the end: that corner is dropped, not made a wall of no length
    // that leaves the building out (HUNT-108).
    if pts.len() > 3 && pts[0].distance(pts[pts.len() - 1]) < tectora_core::model::MIN_WALL_LENGTH {
        pts.pop();
    }
    Ok(pts)
}

/// The `pitch_deg` of `defaults` on an eave is held to the rule of a wall's
/// own, as `update_edges` and an entry of `edges` take it: [`EdgeDef::problems`]
/// takes a wall leaning outward too.
fn check_default_pitch(pitch: Option<f64>) -> Result<(), String> {
    pitch.map_or(Ok(()), |p| {
        tectora_core::edit::check_eave_pitch(p, MIN_PITCH_DEG).map_err(|m| format!("defaults: {m}"))
    })
}

/// A new wall: every edge field given in `defaults`; pitch, eave height and
/// overhang otherwise from the user's settings (Settings › New roofs).
pub(crate) fn default_edge(defaults: &Value) -> Result<EdgeDef, String> {
    let preset = Settings::load().roof_defaults;
    // Not the pitch of gables, which is not judged (PAR-010).
    let pitch = if to_gable(defaults) {
        None
    } else {
        arg_f64_in(defaults, "pitch_deg", &pitch_range())?
    };
    let edge = EdgeDef {
        start: Point2::new(0.0, 0.0),
        pitch_deg: pitch.unwrap_or(preset.pitch_deg),
        eave_height: arg_f64_in(defaults, "eave_height", &height_range())?
            .unwrap_or(preset.eave_height),
        overhang: arg_f64_in(defaults, "overhang", &overhang_range())?.unwrap_or(preset.overhang),
        half_hip: None,
        direction_rad: None,
        breaks: Vec::new(),
        priority: 0,
        clad: false,
        roof_continues: false,
        material: tectora_core::model::DEFAULT_MATERIAL,
        source: None,
    };
    at_most("eave_range", "an eave height", edge.eave_height, MAX_HEIGHT)
        .and_then(|()| {
            at_most(
                "overhang_range",
                "an overhang",
                edge.overhang,
                MAX_WALL_OVERHANG,
            )
        })
        .map_err(|e| within("defaults", &e))?;
    if let Some((code, msg)) = edge.problems().next() {
        return Err(format!("defaults: {code}: {msg}"));
    }
    check_default_pitch(pitch)?;
    // Every other field of an edge (gable, breaks, half_hip, material,
    // priority, clad, roof_continues) applies to every edge too, as the schema says.
    let mut edge = edge;
    let basic = ["pitch_deg", "eave_height", "overhang"];
    let more = defaults
        .as_object()
        .is_some_and(|o| o.keys().any(|k| !basic.contains(&k.as_str())));
    if more {
        apply_edge_fields(&mut edge, defaults).map_err(|m| within("defaults", &m))?;
    }
    Ok(edge)
}

/// The roof values of new walls that no argument gave, with the values they
/// got: for an answer's `defaults_used` (PAR-009).
#[derive(Default)]
pub(crate) struct DefaultsUsed(serde_json::Map<String, Value>);

impl DefaultsUsed {
    /// Of the wall `e`, made from the entries `sent` (its own and the
    /// `defaults`). A gable has no pitch to name.
    pub(crate) fn wall(&mut self, e: &EdgeDef, sent: &[&Value]) {
        let values = [
            ("pitch_deg", json!(e.pitch_deg)),
            ("eave_height", json!(e.eave_height)),
            ("overhang", json!(e.overhang)),
            ("material", json!(e.material)),
        ];
        for (key, value) in values {
            let given = sent.iter().any(|v| given(v, key).is_some());
            if !given && !(key == "pitch_deg" && e.is_gable()) {
                self.0.entry(key).or_insert(value);
            }
        }
    }

    /// The pitch `deg` of the settings that a gable made an eave got.
    pub(crate) fn pitch(&mut self, deg: f64) {
        self.0.entry("pitch_deg").or_insert(json!(deg));
    }

    /// Names them in the answer `out`; nothing when every value was given.
    pub(crate) fn into_answer(self, out: &mut Value) {
        if self.0.is_empty() {
            return;
        }
        let said = "The values in `defaults_used` were not given: they are Tectora's defaults for new roofs, not from the drawing; set them before quoting a figure.";
        out["note"] = match out["note"].as_str() {
            Some(n) => json!(format!("{n} {said}")),
            None => json!(said),
        };
        out["defaults_used"] = Value::Object(self.0);
        settings_error_into(out);
    }
}

/// Says in the answer `out`, which used the settings, why their file could
/// not be read: the built-in values stand in for the user's then.
pub(crate) fn settings_error_into(out: &mut Value) {
    if let Some(why) = Settings::load_checked().1 {
        out["settings_error"] = json!(why);
    }
}

/// A part of the arguments, and what its answer says of them.
pub(crate) struct ParsedPart {
    pub(crate) part: RoofPart,
    /// The arguments its gables do not use ([`unused_by_gable`]).
    pub(crate) unused: Vec<String>,
}

/// Builds a part from `{name?, points, defaults?, edges?}`, sent as `path`.
/// The values nobody gave are added to `used`.
pub(crate) fn parse_part(
    v: &Value,
    index: usize,
    path: &str,
    used: &mut DefaultsUsed,
) -> Result<ParsedPart, String> {
    let raw = arg(v, "points")?;
    let points = parse_points(raw)?;
    let defaults = v.get("defaults").cloned().unwrap_or(json!({}));
    let base = default_edge(&defaults)?;
    let mut unused = Vec::new();
    let mut specs = v
        .get("edges")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    // The entry of a dropped closing corner went with it.
    if raw.as_array().is_some_and(|a| a.len() == points.len() + 1)
        && specs.len() == points.len() + 1
    {
        specs.pop();
    }
    if !specs.is_empty() && specs.len() != points.len() {
        return Err(format!(
            "`edges` has {} entries but there are {} points (one edge per point)",
            specs.len(),
            points.len()
        ));
    }
    let mut edges = Vec::with_capacity(points.len());
    // A wall took the pitch of `defaults`.
    let mut took = false;
    for (i, p) in points.iter().enumerate() {
        let mut e = base.clone();
        e.start = *p;
        let spec = specs.get(i).unwrap_or(&Value::Null);
        // The pitch for every wall is also that of a wall `gable: false`
        // takes out of `defaults.gable: true`; judged only where it is used.
        let to_eave = given(spec, "gable") == Some(&json!(false));
        let fallback = if base.is_gable() && to_eave && given(spec, "pitch_deg").is_none() {
            arg_f64_in(&defaults, "pitch_deg", &pitch_range())?
        } else {
            None
        };
        apply_edge_fields_with(&mut e, spec, fallback)
            .map_err(|m| within(&format!("edge {i}"), &m))?;
        check_default_pitch(fallback)?;
        took |= !e.is_gable() && given(spec, "pitch_deg").is_none();
        used.wall(&e, &[spec, &defaults]);
        unused.extend(unused_by_gable(spec, &format!("{path}.edges[{i}]")));
        edges.push(e);
    }
    // Nor a wall's own pitch in place of it: a gable left it (PAR-010).
    if !took && edges.iter().any(EdgeDef::is_gable) {
        let at = format!("{path}.defaults");
        unused.splice(0..0, not_used(&defaults, &at, NOT_OF_A_GABLE));
    }
    let mut part = RoofPart {
        height: None,
        drawn_to: 0.0,
        name: v
            .get("name")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| {
                if index == 0 {
                    "Main".into()
                } else {
                    format!("Part {}", index + 1)
                }
            }),
        edges,
    };
    part.normalize_ccw();
    Ok(ParsedPart { part, unused })
}

/// The refusal of a wall of a building that has none (ERR-007).
const NO_WALLS: &str = "the part has no walls; give it an outline with set_outline first";

/// Selected edge indices: `indices: [..]`, `all: true`, or `index`.
pub(crate) fn edge_indices(v: &Value, n: usize) -> Result<Vec<usize>, String> {
    if n == 0 {
        return Err(NO_WALLS.into());
    }
    // One change names its walls one way only: a second selector beside
    // the first was dropped without a word (HUNT-004, 2026-12-13 r1).
    let all = v.get("all").and_then(Value::as_bool) == Some(true);
    let ways = usize::from(all)
        + usize::from(given(v, "index").is_some())
        + usize::from(given(v, "indices").is_some());
    if ways > 1 {
        return Err(
            "give one of `all: true`, `index` or `indices` per change, not several".to_string(),
        );
    }
    if all {
        return Ok((0..n).collect());
    }
    let list = match index_arg(v, "index", "an edge number")? {
        Some(i) => vec![i],
        None => index_list(v, "indices", "an edge number")?
            .ok_or("missing argument `index` (or `indices`, or `all: true`)")?,
    };
    if let Some(bad) = list.iter().find(|&&i| i >= n) {
        return Err(format!(
            "edge {bad} does not exist (the part has {n} edges, 0..{})",
            n - 1
        ));
    }
    Ok(list)
}

/// The `part` argument: a part index from 0, 0 when left out. A string,
/// a fraction or a negative number is refused instead of editing part 0
/// (ERR-007).
pub(crate) fn part_arg(args: &Value) -> Result<usize, String> {
    Ok(index_arg(args, "part", "a part index")?.unwrap_or(0))
}

/// Collects the keys of `value` that `schema` does not name, as paths
/// (`changes[0].pitch`). Objects without `properties`, or that allow
/// additional ones, take any key.
pub(crate) fn unknown_keys(schema: &Value, value: &Value, path: &str, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            let Some(props) = schema.get("properties").and_then(Value::as_object) else {
                return;
            };
            if schema
                .get("additionalProperties")
                .is_some_and(|a| a != false)
            {
                return;
            }
            for (k, v) in map {
                let here = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                match props.get(k) {
                    Some(sub) => unknown_keys(sub, v, &here, out),
                    None => out.push(format!("`{here}`")),
                }
            }
        }
        Value::Array(items) => {
            if let Some(sub) = schema.get("items") {
                for (i, v) in items.iter().enumerate() {
                    unknown_keys(sub, v, &format!("{path}[{i}]"), out);
                }
            }
        }
        _ => {}
    }
}

/// Checks `value` against the types, enums and item counts of `schema`
/// (the tool's published `inputSchema`): a value of the wrong type or
/// outside an enum used to be dropped or replaced by a default, and the
/// tool still answered "Saved" (ERR-002, ERR-005). `null` counts as left
/// out, as every tool reads it. Number ranges stay with each tool, which
/// says why a value is out of range. Returns the first mismatch, with its
/// path.
pub(crate) fn schema_mismatch(schema: &Value, value: &Value, path: &str) -> Option<String> {
    if value.is_null() {
        return None;
    }
    let shown = shown(value);
    let at = if path.is_empty() {
        "the arguments".to_string()
    } else {
        format!("`{path}`")
    };
    let is = |t: &str| match t {
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "object" => value.is_object(),
        "array" => value.is_array(),
        "number" => value.is_number(),
        "integer" => {
            value.is_i64()
                || value.is_u64()
                || value
                    .as_f64()
                    .is_some_and(|f| f.is_finite() && f.fract() == 0.0)
        }
        "null" => value.is_null(),
        _ => true,
    };
    let types: Vec<&str> = match schema.get("type") {
        Some(Value::String(t)) => vec![t.as_str()],
        Some(Value::Array(ts)) => ts.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    };
    if !types.is_empty() && !types.iter().any(|t| is(t)) {
        let want: Vec<&str> = types
            .iter()
            .filter(|t| **t != "null")
            // Asserted as they are, but a fraction is told in words (PAR-008).
            .map(|t| {
                if *t == "integer" {
                    "a whole number"
                } else {
                    *t
                }
            })
            .collect();
        return Some(format!("{at} must be {}, not {shown}", want.join(" or ")));
    }
    if let Some(options) = schema.get("enum").and_then(Value::as_array)
        && !options.contains(value)
        // 1.0 is the option 1 (PAR-008).
        && !(value.is_number() && options.iter().any(|o| o.as_f64() == value.as_f64()))
    {
        let list: Vec<String> = options
            .iter()
            .filter(|o| !o.is_null())
            .map(|o| o.as_str().map_or_else(|| o.to_string(), str::to_string))
            .collect();
        return Some(format!(
            "{at} must be one of {}, not {shown}",
            list.join(", ")
        ));
    }
    match value {
        Value::Object(map) => {
            let props = schema.get("properties").and_then(Value::as_object);
            let extra = schema.get("additionalProperties").filter(|a| a.is_object());
            for (k, v) in map {
                let here = if path.is_empty() {
                    k.clone()
                } else {
                    format!("{path}.{k}")
                };
                if let Some(sub) = props.and_then(|p| p.get(k)).or(extra)
                    && let Some(m) = schema_mismatch(sub, v, &here)
                {
                    return Some(m);
                }
            }
            None
        }
        Value::Array(items) => {
            let n = items.len() as u64;
            if let Some(min) = schema.get("minItems").and_then(Value::as_u64)
                && n < min
            {
                return Some(format!("{at} must have at least {min} entries, not {n}"));
            }
            if let Some(max) = schema.get("maxItems").and_then(Value::as_u64)
                && n > max
            {
                return Some(format!("{at} must have at most {max} entries, not {n}"));
            }
            let sub = schema.get("items")?;
            items
                .iter()
                .enumerate()
                .find_map(|(i, v)| schema_mismatch(sub, v, &format!("{path}[{i}]")))
        }
        _ => None,
    }
}

/// `v` with every number without a fraction written as a whole one, so
/// that `2.0` reads as 2 where a count or an index is expected (PAR-008).
/// For an argument read into a type of its own at once; [`whole`] reads a
/// single one.
///
/// `serde_json::from_value::<Query>(whole_numbers(args))`
pub(crate) fn whole_numbers(v: &Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => {
            whole::<i64>("", v, i64::MIN, i64::MAX as u64).map_or_else(|_| v.clone(), |i| json!(i))
        }
        Value::Array(a) => a.iter().map(whole_numbers).collect(),
        Value::Object(o) => (o.iter())
            .map(|(k, v)| (k.clone(), whole_numbers(v)))
            .collect(),
        _ => v.clone(),
    }
}

/// `args` without its null keys, at every depth (PAR-007), for arguments
/// read into a type of their own at once. Not where null means "clear".
///
/// `serde_json::from_value::<Query>(without_nulls(&whole_numbers(args)))`
pub(crate) fn without_nulls(v: &Value) -> Value {
    match v {
        Value::Array(a) => a.iter().map(without_nulls).collect(),
        Value::Object(o) => (o.iter())
            .filter(|(_, v)| !v.is_null())
            .map(|(k, v)| (k.clone(), without_nulls(v)))
            .collect(),
        _ => v.clone(),
    }
}

/// An optional argument of any type the core reads. Prefer [`whole_arg`],
/// [`index_arg`] and [`arg_f64`] for numbers: they know the bound and what
/// the number counts.
///
/// `let target: Option<Target> = opt(args, "target")?;`
pub(crate) fn opt<T: serde::de::DeserializeOwned>(
    args: &Value,
    key: &str,
) -> Result<Option<T>, String> {
    let Some(v) = given(args, key) else {
        return Ok(None);
    };
    serde_json::from_value(v.clone())
        .or_else(|e| serde_json::from_value(whole_numbers(v)).map_err(|_| e))
        .map(Some)
        .map_err(|e| misfit::<T>(key, v, &e.to_string()))
}

/// Why `v` is no `T`, in words for the client: never the reader's own
/// ("expected usize"). What `T` takes is asked of `T` itself.
fn misfit<T: serde::de::DeserializeOwned>(key: &str, v: &Value, e: &str) -> String {
    let takes = |v: Value| serde_json::from_value::<T>(v).is_ok();
    // The bounds of a whole number, or of the ones in a list.
    let bounds = |wrap: &dyn Fn(Value) -> Value| {
        let min = if takes(wrap(json!(-1))) { i64::MIN } else { 0 };
        let max = [u64::MAX, i64::MAX as u64, u32::MAX.into(), u16::MAX.into()]
            .into_iter()
            .find(|m| takes(wrap(json!(m))))
            .unwrap_or(u8::MAX.into());
        (min, max)
    };
    let list = |v: Value| json!([v]);
    let must = |what: &str| format!("`{key}` must be {what}, not {}", shown(v));
    if takes(json!(0)) && !takes(json!(0.5)) {
        let (min, max) = bounds(&|v| v);
        return whole::<i128>(key, v, min, max)
            .err()
            .unwrap_or_else(|| must("a whole number"));
    }
    if takes(list(json!(0))) && !takes(list(json!(0.5))) {
        let (min, max) = bounds(&list);
        let bad = v.as_array().into_iter().flatten().enumerate();
        return bad
            .filter_map(|(i, v)| whole::<i128>(&format!("{key}[{i}]"), v, min, max).err())
            .next()
            .unwrap_or_else(|| must("a list of whole numbers"));
    }
    for (example, what) in [
        (json!(0.5), "a number"),
        (json!(true), "true or false"),
        (json!("?"), "a string"),
        (json!([0.5]), "a list of numbers"),
        (json!(["?"]), "a list of strings"),
        (json!([]), "a list"),
    ] {
        if takes(example) {
            return must(what);
        }
    }
    // An unknown name lists the known ones, a missing field its name.
    if e.starts_with("unknown variant") || e.starts_with("missing field") {
        return format!("`{key}`: {e}");
    }
    format!(
        "`{key}` does not take {}; see the tool's input schema",
        shown(v)
    )
}

/// [`opt`] of a required argument (PAR-009).
///
/// `let kind: DormerKind = req(args, "kind")?;`
pub(crate) fn req<T: serde::de::DeserializeOwned>(args: &Value, key: &str) -> Result<T, String> {
    opt(args, key)?.ok_or_else(|| format!("missing argument `{key}`"))
}

/// An optional point `[x, y]`: exactly two finite numbers, never a missing
/// coordinate taken as 0 (audit r25 ERR-2401: `centre: [6]` turned the
/// building about (6, 0)).
pub(crate) fn point(args: &Value, key: &str) -> Result<Option<Point2>, String> {
    point_in(args, key, None)
}

/// [`point`] whose range the caller knows, as [`arg_f64_in`].
pub(crate) fn point_in(
    args: &Value,
    key: &str,
    range: Option<&str>,
) -> Result<Option<Point2>, String> {
    let Some(v) = given(args, key) else {
        return Ok(None);
    };
    match v.as_array().map(Vec::as_slice) {
        Some([x, y]) if x.is_number() && y.is_number() => Ok(Some(Point2::new(
            number(&format!("{key}[0]"), x, range)?,
            number(&format!("{key}[1]"), y, range)?,
        ))),
        _ => Err(format!("`{key}` must be [x, y]: two numbers")),
    }
}

pub(crate) fn part_index(args: &Value, p: &Project) -> Result<usize, String> {
    let pi = part_arg(args)?;
    if pi >= p.parts.len() {
        return Err(format!(
            "part {pi} does not exist (the design has {} parts)",
            p.parts.len()
        ));
    }
    Ok(pi)
}

/// `segments` of an arc operation: absent for DACAD's steps.
pub(crate) fn arc_segments(op: &Value) -> Result<Option<usize>, String> {
    whole_arg(op, "segments", 0, MAX_INDEX)
}

pub(crate) fn edge_index(args: &Value, key: &str, n: usize) -> Result<usize, String> {
    let i = index_req(args, key, "a wall index")?;
    if n == 0 {
        return Err(NO_WALLS.into());
    }
    if i >= n {
        return Err(format!(
            "edge {i} does not exist (the part has {n} edges, 0..{})",
            n - 1
        ));
    }
    Ok(i)
}
