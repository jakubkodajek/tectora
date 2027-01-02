//! The wall tools: outlines, parts, wall edits, part transforms, shaped
//! parts and building heights. The geometry comes from [`tectora_core::edit`],
//! the same code the app's dialogs use.

use serde_json::{Value, json};
use tectora_core::commands::ArcEdit;
use tectora_core::edit::corners::{
    corner_group, delete_corner, insert_corner, is_point, without_corner,
};
use tectora_core::edit::follow::{WallMap, Why, follow_walls};
use tectora_core::edit::outline::{default_wall, match_walls};
use tectora_core::edit::plain_edge;
use tectora_core::edit::transform::{
    MAX_COPIES, MAX_POLYGON_SIDES, PlanMap, part_centre, regular_polygon, shift_wall,
    transform_part_judged,
};
use tectora_core::examples::{StandardRoof, standard_roof};
use tectora_core::geom::Point2;
use tectora_core::model::{EdgeDef, MAX_ABS_VALUE, MAX_HEIGHT, RoofPart};
use tectora_core::settings::Settings;

use crate::Server;
use crate::args::{
    DefaultsUsed, NOT_OF_A_GABLE, apply_edge_fields, apply_edge_fields_with, arc_segments, arg,
    arg_f64, arg_f64_in, arg_str, at_item, default_edge, edge_index, edge_indices, given,
    height_range, names_no_value, no_value_into, not_used, not_used_into, opt, overhang_range,
    parse_part, parse_points, part_arg, part_index, pitch_range, point, req, req_f64, req_f64_in,
    side_range, unused_by_gable, within,
};
use crate::present::{readings_told_into, round};
use crate::server::{ROOF_TOO_LONG, ToolResult};
use crate::tools::{edge_change_props, edge_props, id_prop, part_prop, schema, summary_prop};

pub(crate) fn update_edges_tool() -> Value {
    json!({
        "name": "update_edges",
        "description": "Change roof definitions of edges (pitch, gable, eave height, overhang, half-hip, breaks, priority, material). Select the edges of each change with one of `indices`, `index` or `all: true` (two in one change are refused). A `pitch_deg` a gable does not use is named in `not_used`.",
        "inputSchema": schema(json!({
            "id": { "type": "string" },
            "part": { "type": "integer", "description": "Part index (default 0)." },
            "changes": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": edge_change_props()
                }
            },
            "summary": summary_prop(),
        }), &["id", "changes", "summary"]),
    })
}

pub(crate) fn set_outline_tool() -> Value {
    let part_schema = part_schema();
    json!({
        "name": "set_outline",
        "description": "Replace the footprint points of a part. Each wall keeps its roof definition, and a stored direction change (`direction_change` in get_project) its corner, from whichever corner and whichever way round `points` starts, when the outline is the old one moved, turned, scaled, mirrored or corrected a little; the same corners, listed from any of them and either way round, change nothing: nothing is saved and the walls keep their numbers. A rectangle turned by exactly 180° cannot be told from one that was moved: turn a building with `transform_part`. Any other outline (corners added or left out, walls in new directions) keeps the definition of each wall it still has: the one between the same two corners, along the same line, from one of its corners (within 1 cm), or the one that stands in its place between walls that are found and runs the same way, the longest of several; where that cannot be told the wall is new, and a wall that is gone takes its definition with it (an outline in which no wall keeps both its corners and no corner stays where it was is taken as moved where a move puts at least two old corners on new ones with walls in the same directions, and matched as if changed in place and then moved; turn, mirror or scale it in a call of its own); stored direction changes are dropped and cannot be set again. A wall that is no old one is listed in the answer's `new_walls` (edge indices) and gets the building's most common eave, never a gable, or `defaults`: set its roof with `update_edges`. A wall keeps `roof_continues` only where all the old walls it is made of had it; a corner put into such a wall leaves both pieces as they were, with it (the shorter one is in `new_walls` all the same). Towers of the part left standing on no building are deleted with the old outline (`removed_with_outline`); chimneys, roof windows, openings and dormers stay where they were, and the answer warns of each one left off the roof: move a building with what stands on it with `transform_part`.",
        "inputSchema": schema(json!({
            "id": { "type": "string" },
            "part": { "type": "integer" },
            "points": part_schema["properties"]["points"].clone(),
            "defaults": { "type": "object", "properties": edge_props() },
            "summary": summary_prop(),
        }), &["id", "points", "summary"]),
    })
}

pub(crate) fn add_part_tool() -> Value {
    let part_schema = part_schema();
    json!({
        "name": "add_part",
        "description": "Add another roof part (e.g. a wing or garage) to an existing design.",
        "inputSchema": schema(json!({
            "id": { "type": "string" },
            "part": part_schema,
            "summary": summary_prop(),
        }), &["id", "part", "summary"]),
    })
}

pub(crate) fn edit_walls_tool() -> Value {
    let id = id_prop();
    let part = part_prop();
    json!({
        "name": "edit_walls",
        "description": "Edit the walls of a part step by step, as in the plan editor. Operations, applied in order: move_point {index, x, y}; insert_point {after, x, y} (new corner on wall `after`: that wall, now up to the corner, keeps its whole roof definition; the new wall after the corner gets the same pitch or gable, eave height, overhang, priority, material, `clad` and `roof_continues`, and an eave's pitch breaks, but no half-hip: of a gable with a half-hip it becomes a gable without half-hip and pitch breaks); delete_point {index} (a stored direction change on the corner goes with it; a part keeps at least 3 walls); set_length {index, length} (the angles stay: the end corner and the corners after it up to the next parallel wall move along the wall, so a rectangle stays a rectangle; with no parallel wall only the end corner moves); shift_wall {index, distance} (moves the wall parallel, + outward, its neighbours stretched; a rounded corner at its end goes along; refused with `shift_in_line` when the wall beside it runs in line with it, with `shift_arc` when it runs on into another arc); round_corner {index, radius, segments?} (rounds the corner at the start of wall `index` into an arc of short walls tangent to both walls; the arc walls carry the roof definition of the wall before the corner, except when that wall is a gable and wall `index`, behind the corner, is not: then they carry that of wall `index`); bend_wall {index, bulge, segments?} (bends wall `index` into an arc whose middle stands `bulge` m off the wall, + outward, at most half the wall; the arc walls keep its roof definition, but a gable becomes eaves like its neighbour: an apse). Arcs get 11.25° steps, 15° where a step would be under 0.4 m, unless `segments` (2-64) is given; the roof is calculated on the walls as for any polygon. An arc is refused (the reason ends with its code) when its walls would be under 0.15 m (`arc_too_short`), its corners turn under 2° (`arc_flat`: too many walls or too slight a bend; a tangent arc meets its walls at half a step), it would touch another wall (`arc_touches`), the bend is under 0.005 m or over half the wall (`arc_bulge`) or the radius under 0.01 m or too large for the walls (`arc_radius_min`, `arc_radius_max`). Wall indices after an arc shift by the walls it added. straighten_arc {index} (the arc wall `index` belongs to, found by its shape: at least 3 consecutive walls of one length whose corners turn alike by 2° to 60°; a rounded corner, an arc meeting both walls beside it tangentially where those walls run on to meet, becomes that sharp corner again, each wall keeping its roof definition; any other arc becomes one straight wall from its start to its end with the roof definition of its first wall, so a gable bent into an apse comes back as that eave: set the gable again; refused with `arc_none` when the wall is no part of an arc; an arc of 2 walls is recognised only as a rounded corner); reshape_arc {index, bulge, segments?} (change an arc: straighten_arc, then bend_wall on the straight wall with the new bulge; the arc's first wall keeps its index; get_project's walls do not mark arcs); change_corner_radius {index, radius, segments?} (give the rounded corner wall `index` belongs to a new radius: the sharp corner restored, then round_corner with the new radius; refused with `arc_none` when the wall is no part of a rounded corner). rename {name}. No wall may be shorter than 1 cm (`zero_length_wall`). A point moved onto a neighbouring corner merges into it, as a corner dragged there in the plan (the walls after it move down by one index). An argument its operation does not take (as listed in the braces above) changes nothing and is named in `not_used`.",
        "inputSchema": schema(json!({
            "id": id, "part": part,
            "operations": { "type": "array", "items": { "type": "object", "properties": {
                "op": { "type": "string", "enum": ["move_point", "insert_point", "delete_point", "set_length", "shift_wall", "round_corner", "bend_wall", "straighten_arc", "reshape_arc", "change_corner_radius", "rename"] },
                "index": { "type": "integer" }, "after": { "type": "integer" },
                "x": { "type": "number" }, "y": { "type": "number" },
                "radius": { "type": "number" }, "bulge": { "type": "number" }, "segments": { "type": "integer", "minimum": 2, "maximum": 64 },
                "length": { "type": "number" }, "distance": { "type": "number" }, "name": { "type": "string" }
            }, "required": ["op"] } },
            "summary": summary_prop(),
        }), &["id", "operations", "summary"]),
    })
}

pub(crate) fn transform_part_tool() -> Value {
    let id = id_prop();
    let part = part_prop();
    json!({
        "name": "transform_part",
        "description": "Move, rotate or mirror a part together with the dormers, chimneys, roof windows, openings, towers and hand-drawn lines and faces on it; with `copies` > 0 the part stays and that many copies are added, each one the transform applied once more (copy, copy-rotate, copy-mirror). The dormers, chimneys, roof windows and roof openings that go with the part are those delete_items would remove with it (the face they stand on; no object goes with two parts), the towers those on it and no other part, the hand-drawn lines and faces those on its roof, along its eaves and verges too, and on no other part's; a mirror turns `OL` lines into `OR` and back and puts each window on the mirror image of its outline. On a job too complex to calculate here a mirror is refused; where the plan decided for an object because the roof could not be calculated, `objects_note` says so.",
        "inputSchema": schema(json!({
            "id": id, "part": part,
            "op": { "type": "string", "enum": ["move", "rotate", "mirror"] },
            "dx": { "type": "number", "description": "move only: metres along x (default 0). rotate and mirror do not read it: move the part in a second call." },
            "dy": { "type": "number", "description": "move only: metres along y (default 0). rotate and mirror do not read it." },
            "centre": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "rotate/mirror: pivot or a point on the mirror line [x, y]; default the part's centre." },
            "deg": { "type": "number", "description": "rotate: angle, counter-clockwise; mirror: direction of the mirror line; both need it. move does not read it." },
            "copies": { "type": "integer", "minimum": 0, "maximum": 50, "description": "Copies to add (a mirror: 0 or 1); a move with copies needs `dx` or `dy`, a rotate a `deg` that brings no copy back onto the part." },
            "summary": summary_prop(),
        }), &["id", "op", "summary"]),
    })
}

pub(crate) fn add_shape_part_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "add_shape_part",
        "description": "Add a part from a shape: a standard roof on a rectangle (gable, shed, hip, pyramid, half_hip) or a regular polygon with a hip roof on every wall. Without `at`, a standard roof is placed 2 m right of the existing parts (as in the app). With `replace_part` it replaces that part instead, and without `at` the new roof takes the old part's place (the lowest x and y of its corners on the old part's); towers of the old part that stand on no building then are deleted with it.",
        "inputSchema": schema(json!({
            "id": id,
            "shape": { "type": "string", "enum": ["gable", "shed", "hip", "pyramid", "half_hip", "regular_polygon"] },
            "length": { "type": "number", "description": "Standard roof: wall length along x, m; required for every shape but regular_polygon, which does not read it." },
            "width": { "type": "number", "description": "Standard roof: wall width along y, m; required for every shape but pyramid (a square of `length`) and regular_polygon, which do not read it." },
            "sides": { "type": "integer", "minimum": 3, "maximum": 64, "description": "regular_polygon only, which needs it: number of walls." },
            "side": { "type": "number", "description": "regular_polygon only, which needs it: wall length, m." },
            "rotation_deg": { "type": "number", "description": "regular_polygon only: turn of the polygon, degrees counter-clockwise (default 0). A standard roof does not read it: turn it afterwards with transform_part." },
            "at": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "Standard roof: its first corner; polygon: its centre [x, y]. Default: 2 m right of the parts (a polygon: 0, 0); with `replace_part`, the replaced part's place." },
            "pitch_deg": { "type": "number" }, "eave_height": { "type": "number" }, "overhang": { "type": "number" },
            "name": { "type": "string" },
            "replace_part": { "type": "integer", "description": "Index of the part the new roof replaces (its name and place are kept unless `name` or `at` is given)." },
            "summary": summary_prop(),
        }), &["id", "shape", "summary"]),
    })
}

pub(crate) fn set_part_height_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "set_part_height",
        "description": "Set the height of a building (part) in one change, as the editor's \"Building height\" and \"Eave height\" fields. Give `height` for the building height (top of the walls, m above ground): the roof moves with it, every wall's eave height, pitch breaks and half-hips shift by the change, and so do the dormers, chimneys, towers (their base_height) and hand-drawn lines on it, along its eaves and verges too; each wall keeps its own eave below or above the wall top. A height that would put a dormer, chimney or line below the ground is refused (`below_ground`, naming it). The building height itself changes no roof figure (the roof is calculated from the eave heights; an eave is measured at the overhang line and is usually lower than the building). Give `eave_height` instead to put every wall of the part at that eave height (breaks, half-hips and objects move with them) and keep the building height. Where buildings of different heights meet, the roofs are joined by their eave heights, so use it to make a wing lower or higher than the main roof. To change only some walls, use update_edges.",
        "inputSchema": schema(json!({
            "id": id,
            "part": { "type": "integer", "minimum": 0, "description": "Part index (as get_project lists them)." },
            "height": { "type": "number", "minimum": tectora_core::edit::height::MIN_PART_HEIGHT, "maximum": tectora_core::edit::height::MAX_PART_HEIGHT, "description": "Building height (top of the walls), m above ground. Give this or eave_height." },
            "eave_height": { "type": "number", "minimum": tectora_core::edit::height::MIN_PART_HEIGHT, "maximum": tectora_core::edit::height::MAX_PART_HEIGHT, "description": "Eave height of every wall, m above ground. Give this or height." },
            "summary": summary_prop(),
        }), &["id", "part", "summary"]),
    })
}

/// The schema of one part (`create_project`, `set_outline`, `add_part`).
pub(crate) fn part_schema() -> Value {
    json!({
    "type": "object",
    "properties": {
        "name": { "type": "string" },
        "points": {
            "type": "array",
            "description": "Wall-line footprint corners [[x, y], …] in metres, in order.",
            "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }
        },
        "defaults": { "type": "object", "description": "Values for every edge.", "properties": edge_props() },
        "edges": {
            "type": "array",
            "description": "Optional per-edge overrides; edge i runs from points[i] to points[i+1].",
            "items": { "type": "object", "properties": edge_props() }
        }
    },
    "required": ["points"]
    })
}

/// Refuses a shape of which a corner lies farther out than a job file takes
/// ([`MAX_ABS_VALUE`]), in the words of the tools that take the corners.
fn corners_in_range(part: &RoofPart, at: Option<Point2>) -> Result<(), String> {
    let far = |p: &Point2| p.x.abs().max(p.y.abs()) > MAX_ABS_VALUE;
    let told = |p: Point2| json!([round(p.x, 3), round(p.y, 3)]);
    let most = format!("(at most {MAX_ABS_VALUE} m either way)");
    if let Some(q) = at.filter(far) {
        return Err(format!("`at` is out of range: {} {most}", told(q)));
    }
    match part.edges.iter().map(|e| e.start).find(far) {
        Some(c) => Err(format!(
            "a corner of the new building is out of range: {} {most}; place it nearer with `at`",
            told(c)
        )),
        None => Ok(()),
    }
}

/// The most states of a building a list of operations is judged against.
const MAX_STAGES: usize = 32;

/// The arguments of an `edit_walls` operation that `op` does not read
/// (PAR-010).
fn unread_by(op: &str) -> Vec<&'static str> {
    let reads: &[&str] = match op {
        "move_point" => &["index", "x", "y"],
        "insert_point" => &["after", "x", "y"],
        "delete_point" | "straighten_arc" => &["index"],
        "set_length" => &["index", "length"],
        "shift_wall" => &["index", "distance"],
        "round_corner" | "change_corner_radius" => &["index", "radius", "segments"],
        "bend_wall" | "reshape_arc" => &["index", "bulge", "segments"],
        "rename" => &["name"],
        // Refused by the tool.
        _ => return Vec::new(),
    };
    [
        "index", "after", "x", "y", "radius", "bulge", "segments", "length", "distance", "name",
    ]
    .into_iter()
    .filter(|k| !reads.contains(k))
    .collect()
}

/// The `width` of a standard roof `length` long: required for every kind but
/// the pyramid, a square that does not read it (PAR-009); both sides checked
/// with the standard-roof form's bounds (ARCH-001).
pub(crate) fn standard_width(args: &Value, kind: StandardRoof, length: f64) -> Result<f64, String> {
    let pyramid = kind == StandardRoof::Pyramid;
    let width = if pyramid {
        length
    } else {
        req_f64_in(args, "width", &side_range())?
    };
    if length <= 0.0 || width <= 0.0 {
        let sides = if pyramid {
            "length"
        } else {
            "length and width"
        };
        return Err(format!("{sides} must be positive"));
    }
    tectora_core::edit::check_standard_size(length, width)?;
    Ok(width)
}

/// A standard roof, refused where the pitch and the sides lift its half-hips
/// over the highest a job takes: the write would name a place in the job, not
/// the arguments that made it.
pub(crate) fn standard_part(
    kind: StandardRoof,
    length: f64,
    width: f64,
    pitch: f64,
    eave: f64,
    overhang: f64,
) -> Result<RoofPart, String> {
    let part = standard_roof(kind, length, width, pitch, eave, overhang);
    let hips = part.edges.iter().filter_map(|e| e.half_hip.as_ref());
    match hips.map(|h| h.height).find(|h| *h > MAX_HEIGHT) {
        Some(h) => Err(format!(
            "`pitch_deg` {pitch} with `width` {width} gives a half-hip {h} m high (at most {MAX_HEIGHT} m); give a lower pitch, a smaller width or a lower `eave_height`; nothing was saved"
        )),
        None => Ok(part),
    }
}

/// The first of `copies` copies that `map` lays on the building itself: one
/// not moved, or turned all the way round. Under half a millimetre a copy
/// comes to the original's corners.
fn copy_on_original(part: &RoofPart, map: &PlanMap, copies: u32) -> Option<u32> {
    let moved = |k: u32| match *map {
        PlanMap::Move { dx, dy } => dx.abs().max(dy.abs()),
        PlanMap::Rotate { centre, deg } => {
            let far = part.edges.iter().map(|e| e.start.distance(centre));
            let half = (f64::from(k) * deg).rem_euclid(360.0).to_radians() / 2.0;
            2.0 * far.fold(0.0, f64::max) * half.sin().abs()
        }
        // The second image is the building itself (`transform` says so).
        PlanMap::Mirror { .. } => f64::INFINITY,
    };
    (1..=copies).find(|&k| moved(k) < 0.0005)
}

/// Names the changes of `update_edges` that select no wall (`empty`) in the
/// answer's note: a write that changed nothing because of them alone (`only`)
/// does not say that the job has the values already.
fn no_wall_into(out: &mut Value, empty: &[String], only: bool) {
    if empty.is_empty() {
        return;
    }
    let said = empty.join(", ");
    let note = out["note"].as_str().unwrap_or_default();
    let note = if out["saved"] != json!(false) {
        format!("{note} {said}.")
    } else if only {
        format!("Nothing changed: {said}, so nothing was saved.")
    } else {
        let rest = match out.get("not_used") {
            // "`changes[1].pitch_deg` is not used by a gable, and …"
            Some(_) => note.trim_start_matches("Nothing changed: "),
            None => "and the job already has every other value given, so nothing was saved.",
        };
        format!("Nothing changed: {said}, {rest}")
    };
    out["note"] = json!(note);
}

/// The arc operation `kind` of `edit_walls` with the values of `op`, on a
/// building of `n` walls.
fn arc_edit(kind: &str, op: &Value, n: usize) -> Result<ArcEdit, String> {
    let index = edge_index(op, "index", n)?;
    Ok(match kind {
        "round_corner" => ArcEdit::RoundCorner {
            index,
            radius: req_f64(op, "radius")?,
            segments: arc_segments(op)?,
        },
        "bend_wall" => ArcEdit::BendWall {
            index,
            bulge: req_f64(op, "bulge")?,
            segments: arc_segments(op)?,
        },
        "reshape_arc" => ArcEdit::ReshapeArc {
            index,
            bulge: req_f64(op, "bulge")?,
            segments: arc_segments(op)?,
        },
        "change_corner_radius" => ArcEdit::ChangeCornerRadius {
            index,
            radius: req_f64(op, "radius")?,
            segments: arc_segments(op)?,
        },
        _ => ArcEdit::StraightenArc { index },
    })
}

impl Server {
    pub(crate) fn update_edges(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let pi = part_arg(args)?;
        let part = p
            .parts
            .get_mut(pi)
            .ok_or_else(|| format!("part {pi} does not exist"))?;
        let changes = arg(args, "changes")?
            .as_array()
            .ok_or("`changes` must be a list")?;
        // The walls of each change, before any is made.
        let picked: Vec<Vec<usize>> = (changes.iter().enumerate())
            .map(|(k, c)| edge_indices(c, part.edges.len()).map_err(|m| at_item("changes", k, m)))
            .collect::<Result<_, _>>()?;
        let empty: Vec<String> = (picked.iter().enumerate())
            .filter(|(_, walls)| walls.is_empty())
            .map(|(k, _)| format!("`changes[{k}]` selects no wall"))
            .collect();
        let mut unused = Vec::new();
        // The eaves whose pitch is the settings': a later change of the same
        // call can give them their own.
        let mut from_settings = std::collections::BTreeSet::new();
        // A wall's eave is not the building height: the building
        // keeps the height it shows (RoofPart::freeze_height).
        if (changes.iter().zip(&picked))
            .any(|(c, walls)| !walls.is_empty() && given(c, "eave_height").is_some())
        {
            part.freeze_height();
        }
        for (k, (c, walls)) in changes.iter().zip(&picked).enumerate() {
            // As the editor's "apply to all walls": a pitch for every
            // wall leaves gables and direction changes as they are,
            // unless the same change turns the gables into eaves
            // (then they take that pitch, ERR-020).
            let all = c.get("all").and_then(Value::as_bool) == Some(true);
            let to_eave = c.get("gable").and_then(Value::as_bool) == Some(false);
            let mut no_pitch = c.clone();
            if let Some(o) = no_pitch.as_object_mut() {
                o.remove("pitch_deg");
            }
            let preset = Settings::load().roof_defaults.pitch_deg;
            let mut uses_pitch = false;
            for &i in walls {
                let e = &part.edges[i];
                let keep = all && ((e.is_gable() && !to_eave) || e.direction_rad.is_some());
                uses_pitch |= !keep;
                let fallback = tectora_core::edit::eave_pitch(&part.edges, i, None, preset);
                // With no eave beside it, it is the settings' (PAR-009).
                let other = tectora_core::edit::eave_pitch(&part.edges, i, None, f64::NAN);
                let (gable, pitch) = (e.is_gable(), given(c, "pitch_deg"));
                if gable && to_eave && pitch.is_none() {
                    // Also of a wall that has it from them by this call.
                    if other.is_nan() || !from_settings.is_empty() && fallback == preset {
                        from_settings.insert(i);
                    }
                } else if pitch.is_some() && !keep {
                    from_settings.remove(&i);
                }
                apply_edge_fields_with(
                    &mut part.edges[i],
                    if keep { &no_pitch } else { c },
                    Some(fallback),
                )
                .map_err(|m| at_item("changes", k, within(&format!("edge {i}"), &m)))?;
            }
            let path = format!("changes[{k}]");
            if walls.is_empty() {
                continue;
            }
            // A pitch every wall of the change is a gable for (ERR-06).
            unused.extend(if uses_pitch {
                unused_by_gable(c, &path)
            } else {
                not_used(c, &path, NOT_OF_A_GABLE)
            });
        }
        let mut used = DefaultsUsed::default();
        for &i in &from_settings {
            let e = &p.parts[pi].edges[i];
            if !e.is_gable() {
                used.pitch(e.pitch_deg);
            }
        }
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        // Null clears a half-hip and breaks: a value.
        let none = |c: &Value| {
            names_no_value(c, &["index", "indices", "all"])
                && c.get("half_hip").or(c.get("breaks")).is_none()
        };
        let idle = |(c, walls): (&Value, &Vec<usize>)| walls.is_empty() || none(c);
        let idle = changes.iter().zip(&picked).all(idle);
        no_value_into(&mut out, idle);
        not_used_into(&mut out, &unused, "a gable");
        no_wall_into(&mut out, &empty, idle);
        used.into_answer(&mut out);
        Ok(out)
    }

    pub(crate) fn set_outline(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let pi = part_arg(args)?;
        let old = p
            .parts
            .get(pi)
            .ok_or_else(|| format!("part {pi} does not exist"))?
            .clone();
        let points = parse_points(arg(args, "points")?)?;
        // A part stored without walls (ERR-010) takes the new-roof
        // defaults, as `add_part` does.
        // A wall that is no old one gets the building's usual eave.
        let mut template = match (default_wall(&old), old.edges.first()) {
            (Some(eave), _) => eave,
            (None, Some(gable)) => EdgeDef {
                eave_height: gable.eave_height,
                overhang: gable.overhang,
                ..default_edge(&json!({}))?
            },
            (None, None) => default_edge(&json!({}))?,
        };
        let mut unused = Vec::new();
        let mut bad = None;
        if let Some(d) = given(args, "defaults") {
            bad = apply_edge_fields(&mut template, d).err();
            unused = unused_by_gable(d, "defaults");
        }
        let edges = points
            .iter()
            .map(|&start| EdgeDef {
                start,
                ..template.clone()
            })
            .collect();
        let mut part = RoofPart {
            // A new outline keeps the building's height (review ARCH-001).
            height: old.height,
            drawn_to: 0.0,
            name: old.name.clone(),
            edges,
        };
        part.normalize_ccw();
        // Each wall that is an old one keeps its definitions, whatever corner
        // the outline starts from (INP-007).
        let found = match_walls(&old, &mut part, &template);
        let walls = WallMap::of_outline(&old, &part, &found);
        let mut new_walls = found.new_walls;
        // Values of no wall of the building and not given either: all of a
        // building without walls, the pitch of a new eave beside gables only.
        let mut used = DefaultsUsed::default();
        let sent = given(args, "defaults").unwrap_or(&Value::Null);
        for e in new_walls.iter().filter_map(|&i| part.edges.get(i)) {
            if old.edges.is_empty() {
                used.wall(e, &[sent]);
            } else if default_wall(&old).is_none() {
                let kept = json!({ "eave_height": true, "overhang": true });
                used.wall(e, &[sent, &kept]);
            }
        }
        if old.edges.is_empty() {
            new_walls.clear();
        }
        // They are for new walls alone; an empty object gives none.
        let given_defaults = args["defaults"].as_object();
        let mut by = "a gable";
        if new_walls.is_empty()
            && !old.edges.is_empty()
            && given_defaults.is_some_and(|d| d.values().any(|v| !v.is_null()))
        {
            unused = vec!["defaults".into()];
            by = "an outline without a new wall";
        } else if let Some(e) = bad {
            // Judged only where a wall takes them (PAR-010).
            return Err(within("defaults", &e));
        }
        // Towers left standing on no building go with the old
        // outline (audit r2 UX-003).
        let gone = tectora_core::edit::transform::replace_outline(&mut p, pi, part, &walls)?;
        let summary = arg_str(args, "summary")?;
        let mut out = self.commit_outline(&id, &before, &p, pi, summary)?;
        if let Some(o) = out.as_object_mut() {
            if !gone.is_empty() {
                o.insert("removed_with_outline".into(), json!({ "towers": gone }));
            }
            if !new_walls.is_empty() {
                o.insert("new_walls".into(), json!(new_walls));
            }
        }
        readings_told_into(&mut out, &before, &p, |r| walls.why(r));
        not_used_into(&mut out, &unused, by);
        used.into_answer(&mut out);
        Ok(out)
    }

    pub(crate) fn add_part(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let mut used = DefaultsUsed::default();
        let parsed = parse_part(arg(args, "part")?, p.parts.len(), "part", &mut used)?;
        p.parts.push(parsed.part);
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        not_used_into(&mut out, &parsed.unused, "a gable");
        used.into_answer(&mut out);
        Ok(out)
    }

    pub(crate) fn set_part_height(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let part: usize = req(args, "part")?;
        let range = format!(
            "from {} to {} m",
            tectora_core::edit::height::MIN_PART_HEIGHT,
            tectora_core::edit::height::MAX_PART_HEIGHT
        );
        match (
            arg_f64_in(args, "height", &range)?,
            arg_f64_in(args, "eave_height", &range)?,
        ) {
            (Some(h), None) => {
                if !tectora_core::edit::height::set_part_height(&mut p, part, h)? {
                    let now = tectora_core::edit::height::part_height(&p, part).unwrap_or(h);
                    return Err(format!("part {part} already is {now} m high"));
                }
            }
            (None, Some(h)) => {
                if !tectora_core::edit::height::set_part_eave_height(&mut p, part, h)? {
                    let now = tectora_core::edit::height::common_eave_height(&p, part).unwrap_or(h);
                    return Err(format!(
                        "every wall of part {part} already has eave height {now} m"
                    ));
                }
            }
            _ => {
                return Err("give one of `height` (building) or `eave_height` (every wall)".into());
            }
        }
        tectora_core::edit::buildable::check_new_problems(&before, &p)?;
        self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)
    }

    pub(crate) fn edit_walls(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let pi = part_index(args, &p)?;
        let ops = arg(args, "operations")?
            .as_array()
            .ok_or("`operations` must be a list")?;
        // The building before each run of shifted walls: none of them may
        // go through it (`INP-007`).
        let mut stages: Vec<RoofPart> = Vec::new();
        let mut shifting = false;
        let mut unused = Vec::new();
        // Where the walls of the building as it was are now (PAR-014).
        let mut walls = WallMap::same(p.parts[pi].edges.len());
        for (k, op) in ops.iter().enumerate() {
            let at = |m: String| format!("operation {k}: {m}");
            let part = &mut p.parts[pi];
            let shifts = op.get("op").and_then(Value::as_str) == Some("shift_wall");
            if shifts && !shifting && stages.len() < MAX_STAGES {
                let sound = tectora_core::edit::buildable::check_stages(&stages, pi, part);
                stages.extend(sound.is_ok().then(|| part.clone()));
            }
            shifting = shifts;
            let n = part.edges.len();
            let xy = || -> Result<Point2, String> {
                Ok(Point2::new(req_f64(op, "x")?, req_f64(op, "y")?))
            };
            let kind = arg_str(op, "op").map_err(at)?;
            unused.extend(not_used(op, &format!("operations[{k}]"), &unread_by(kind)));
            match kind {
                "move_point" => {
                    let i = edge_index(op, "index", n).map_err(at)?;
                    let to = xy().map_err(at)?;
                    // As a corner drag in the plan: direction changes on the
                    // corner move with it.
                    for j in corner_group(&part.edges, i) {
                        part.edges[j].start = to;
                    }
                    // A corner dropped onto its neighbour merges into it,
                    // as at the end of a corner drag in the plan (the
                    // later operations' indices count without it).
                    let gone = without_corner(&part.edges, i);
                    if tectora_core::edit::corners::merge_dropped_corner(&mut part.edges, i) {
                        walls = walls.then(&gone);
                    }
                }
                "insert_point" => {
                    let i = edge_index(op, "after", n).map_err(at)?;
                    if is_point(&part.edges, i) {
                        return Err(at(format!(
                            "wall {i} is a direction change without length; put the corner on a wall beside it"
                        )));
                    }
                    let to = xy().map_err(at)?;
                    if let Some(cut) = insert_corner(&mut part.edges, i, to) {
                        walls = walls.then(&cut);
                    }
                }
                "delete_point" => {
                    let i = edge_index(op, "index", n).map_err(at)?;
                    let real = part
                        .edges
                        .iter()
                        .filter(|e| e.direction_rad.is_none())
                        .count();
                    if part.edges[i].direction_rad.is_none() && real <= 3 {
                        return Err(at("a part keeps at least 3 walls".into()));
                    }
                    walls = walls.then(&without_corner(&part.edges, i));
                    delete_corner(&mut part.edges, i);
                }
                "set_length" => {
                    let i = edge_index(op, "index", n).map_err(at)?;
                    let len = req_f64(op, "length").map_err(at)?;
                    if len <= 0.0 {
                        return Err(at("`length` must be positive".into()));
                    }
                    // As the wall bar's length field: the angles stay (UX-005).
                    if !tectora_core::edit::corners::set_wall_length(&mut part.edges, i, len) {
                        return Err(at("the wall is a direction change or has no length".into()));
                    }
                }
                "shift_wall" => {
                    let i = edge_index(op, "index", n).map_err(at)?;
                    let d = req_f64(op, "distance").map_err(at)?;
                    shift_wall(part, i, d).map_err(at)?;
                }
                "rename" => part.name = arg_str(op, "name").map_err(at)?.to_string(),
                "round_corner"
                | "bend_wall"
                | "straighten_arc"
                | "reshape_arc"
                | "change_corner_radius" => {
                    let edit = arc_edit(kind, op, n).map_err(at)?;
                    walls = walls.then(&edit.apply(part).map_err(at)?);
                }
                other => return Err(at(format!("unknown op `{other}`"))),
            }
        }
        tectora_core::edit::buildable::check_stages(&stages, pi, &p.parts[pi])?;
        // An arc that makes the outline invalid is refused, as in the
        // editor (audit ARCH-005).
        let arcs = ops.iter().any(|o| {
            matches!(
                o.get("op").and_then(Value::as_str),
                Some(
                    "round_corner"
                        | "bend_wall"
                        | "straighten_arc"
                        | "reshape_arc"
                        | "change_corner_radius"
                )
            )
        });
        if arcs && let Some(e) = tectora_core::edit::arcs::outline_spoiled(&before, &p) {
            return Err(format!("{e}; nothing was saved"));
        }
        follow_walls(&mut p, pi, &before.parts[pi], &walls);
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        readings_told_into(&mut out, &before, &p, |r| walls.why(r));
        no_value_into(&mut out, ops.is_empty());
        not_used_into(&mut out, &unused, "the operation");
        Ok(out)
    }

    pub(crate) fn transform(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let pi = part_index(args, &p)?;
        let centre = || -> Result<Point2, String> {
            Ok(point(args, "centre")?.unwrap_or_else(|| part_centre(&p.parts[pi])))
        };
        let op = arg_str(args, "op")?;
        let m = match op {
            "move" => PlanMap::Move {
                dx: arg_f64(args, "dx")?.unwrap_or(0.0),
                dy: arg_f64(args, "dy")?.unwrap_or(0.0),
            },
            "rotate" => PlanMap::Rotate {
                centre: centre()?,
                deg: req_f64(args, "deg")?,
            },
            "mirror" => PlanMap::Mirror {
                centre: centre()?,
                deg: req_f64(args, "deg")?,
            },
            other => return Err(format!("unknown op `{other}`")),
        };
        let copies: u32 = opt(args, "copies")?.unwrap_or(0);
        if copies > MAX_COPIES {
            return Err(format!("at most {MAX_COPIES} copies"));
        }
        if let Some(k) = copy_on_original(&p.parts[pi], &m, copies) {
            let why = match (m, k) {
                (PlanMap::Move { .. }, _) => {
                    "a copy needs `dx` or `dy`: it would lie on the original".to_string()
                }
                (_, 1) => "a copy needs a turn: it would lie on the original (`deg` is a full turn or none)".to_string(),
                _ => format!(
                    "copy {k} would lie on the original, turned all the way round; give at most {} copies or another `deg`",
                    k - 1
                ),
            };
            return Err(format!("{why}; nothing was saved"));
        }
        // The second mirror image is the part itself, stacked on it (HUNTC-001).
        if matches!(m, PlanMap::Mirror { .. }) && copies > 1 {
            return Err("a mirror adds at most 1 copy (a second mirror image lies on the building itself); use copies 0 or 1, or `rotate` / `move` with copies for a row".into());
        }
        // What stands on the building (by the face, Delete building's
        // rule) and for a mirror which way each window's width runs come
        // from the roof without objects, within the bound (review
        // ARCH-001). Too complex to calculate here: a move or turn takes the
        // objects by the plan and says so; a mirror cannot turn a window
        // over without its face.
        let objects = p.dormers.len() + p.chimneys.len() + p.windows.len() + p.roof_openings.len();
        let roof = if objects == 0 {
            Some(Vec::new())
        } else {
            self.bare_roof_of(&p)
        };
        if roof.is_none() && m.flips() {
            return Err(ROOF_TOO_LONG.into());
        }
        let (_, by_plan) =
            transform_part_judged(&mut p, pi, m, copies, roof.as_deref().unwrap_or(&[]));
        tectora_core::edit::towers::check_tower_counts(&p)
            .map_err(|e| format!("{e}; nothing was saved"))?;
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        if by_plan && let Some(o) = out.as_object_mut() {
            o.insert(
                "objects_note".into(),
                json!(crate::tools::BY_PLAN_TRANSFORM_NOTE),
            );
        }
        // A mirror image has its walls the other way round; none is gone.
        readings_told_into(&mut out, &before, &p, |_| Why::WallGone);
        let unread: &[&str] = match m {
            PlanMap::Move { .. } => &["centre", "deg"],
            _ => &["dx", "dy"],
        };
        no_value_into(
            &mut out,
            op == "move" && given(args, "dx").or(given(args, "dy")).is_none(),
        );
        not_used_into(&mut out, &not_used(args, "", unread), &format!("`{op}`"));
        Ok(out)
    }

    pub(crate) fn add_shape_part(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        let preset = tectora_core::settings::Settings::load().roof_defaults;
        let pitch = arg_f64_in(args, "pitch_deg", &pitch_range())?.unwrap_or(preset.pitch_deg);
        let eave = arg_f64_in(args, "eave_height", &height_range())?.unwrap_or(preset.eave_height);
        let overhang = arg_f64_in(args, "overhang", &overhang_range())?.unwrap_or(preset.overhang);
        tectora_core::edit::check_new_wall(pitch, eave, overhang)?;
        let at = point(args, "at")?;
        let shape = arg_str(args, "shape")?;
        let mut part = if shape == "regular_polygon" {
            let sides: usize = req(args, "sides")?;
            let side = req_f64_in(args, "side", &side_range())?;
            if !(3..=MAX_POLYGON_SIDES).contains(&sides) || side.is_nan() || side <= 0.0 {
                return Err(format!(
                    "a polygon needs 3 to {MAX_POLYGON_SIDES} sides of positive length"
                ));
            }
            // The standard-roof form's side bounds (HUNTC-007): a side of
            // 1 cm left walls without length after the corners' rounding.
            tectora_core::edit::check_standard_size(side, side)
                .map_err(|m| m.replacen("length", "side", 1))?;
            let c = at.unwrap_or(Point2::new(0.0, 0.0));
            let pts = regular_polygon(
                c,
                sides,
                side,
                arg_f64(args, "rotation_deg")?.unwrap_or(0.0),
            );
            RoofPart {
                height: None,
                drawn_to: 0.0,
                name: String::new(),
                edges: pts
                    .into_iter()
                    .map(|q| plain_edge(q, pitch, eave, overhang))
                    .collect(),
            }
        } else {
            let kind: StandardRoof = serde_json::from_value(json!(shape))
                .map_err(|_| format!("unknown shape `{shape}`"))?;
            let length = req_f64_in(args, "length", &side_range())?;
            let width = standard_width(args, kind, length)?;
            let mut part = standard_part(kind, length, width, pitch, eave, overhang)?;
            let (dx, dy) = match at {
                Some(q) => (q.x, q.y),
                None if given(args, "replace_part").is_none() => {
                    let max_x = p
                        .parts
                        .iter()
                        .flat_map(|q| q.edges.iter().map(|e| e.start.x))
                        .reduce(f64::max);
                    (max_x.map_or(0.0, |x| x + 2.0), 0.0)
                }
                None => (0.0, 0.0),
            };
            for e in &mut part.edges {
                e.start = Point2::new(round(e.start.x + dx, 3), round(e.start.y + dy, 3));
            }
            part
        };
        let replace: Option<usize> = opt(args, "replace_part")?;
        // Replacing without `at`: the new roof takes the old one's place
        // (its lowest corner x and y), as the editor's "Replace the
        // selected building" (toolbar check C3; it was put at 0,0).
        if at.is_none()
            && let Some(old) = replace.and_then(|r| p.parts.get(r))
        {
            tectora_core::edit::transform::put_in_place_of(&mut part, old);
        }
        part.name = match (args.get("name").and_then(Value::as_str), replace) {
            (Some(n), _) => n.to_string(),
            (None, Some(r)) => p.parts.get(r).map(|q| q.name.clone()).unwrap_or_default(),
            (None, None) if p.parts.is_empty() => "Main".into(),
            (None, None) => format!("Part {}", p.parts.len() + 1),
        };
        corners_in_range(&part, at)?;
        part.normalize_ccw();
        let mut used = DefaultsUsed::default();
        part.edges.iter().for_each(|e| used.wall(e, &[args]));
        match replace {
            // Towers left standing on no building go with it (audit r2
            // UX-003), as in the editor.
            Some(r) => {
                tectora_core::edit::transform::replace_part(&mut p, r, part)?;
            }
            None => p.parts.push(part),
        }
        // As every other creating tool: no new input problem (HUNTC-007).
        tectora_core::edit::buildable::check_new_problems(&before, &p)?;
        let unread: &[&str] = match shape {
            "regular_polygon" => &["length", "width"],
            "pyramid" => &["width", "sides", "side", "rotation_deg"],
            _ => &["sides", "side", "rotation_deg"],
        };
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        readings_told_into(&mut out, &before, &p, |_| Why::BuildingReplaced);
        not_used_into(&mut out, &not_used(args, "", unread), &format!("`{shape}`"));
        used.into_answer(&mut out);
        Ok(out)
    }
}
