//! The calculation helpers and the roof options.

use serde_json::{Value, json};
use tectora_core::edit::calc::{BuildUpEave, Target};
use tectora_core::edit::helper;
use tectora_core::edit::helper::{HelperRequest, HipBy, Neighbour, ParallelStep};
use tectora_core::edit::round::ArcMode;
use tectora_core::model::EdgeDef;

use crate::Server;
use crate::args::{
    MAX_MATERIAL, arg_f64, arg_str, edge_index, names_no_value, no_value_into, not_used,
    not_used_into, opt, part_index, req, req_f64,
};
use crate::present::patches_json;
use crate::server::ToolResult;
use crate::tools::{id_prop, part_prop, schema, summary_prop, target_prop};

pub(crate) fn set_roof_options_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "set_roof_options",
        "description": "Whole-roof options: `flat_roof` (calculate as a flat roof at the highest eave; dormers are left out) and `material_names` (own names of materials 1, 2, …, at most 255; an empty name keeps the default).",
        "inputSchema": schema(json!({
            "id": id,
            "flat_roof": { "type": "boolean" },
            "material_names": { "type": "array", "items": { "type": "string" } },
            "summary": summary_prop(),
        }), &["id", "summary"]),
    })
}

pub(crate) fn roof_helper_tool() -> Value {
    let id = id_prop();
    let part = part_prop();
    let target = target_prop;
    json!({
        "name": "roof_helper",
        "description": "The calculation helpers of the roof definition, for wall `edge` of a part. Returns the values they would set; with `apply: true` it also saves them. Tools: triangle (pitch from two of `width`, `rafter` and `ridge`, where `ridge` is a height above ±0.00, not above the eave, and `rafter` includes the overhang; all three must agree to 1 cm, else `rafter_disagrees`; with breaks, the top break's pitch, measured from the height of that break); parallel (two facing walls meeting in a ridge: type values in `steps` as in the dialog, solve for pitch, eave, overhang or position); point (the plane through a 3D point: `point` [x, y, z] or `point_index` into the roof corner list it returns); merge (walls parallel to this one take its plane; eave, overhang or position); hip (pitches of this wall and its neighbour from a hip or valley length and both rafters or eave pieces); build_up (correct for a build-up thickness); round_roof (this wall and the facing one get the polygon of a circular arc: default, radius, ridge or length). Tool `context` saves nothing and answers what the dialog shows before anything is typed: `opposite` (facing wall), `span`, `current` (where the two roofs meet now: w, h), `breaks`, `mates` (the walls the merge tool offers) and `roof_points` with their `kind`. Every answer also gives `unchanged` (true when every value the helper gives is the wall's already) and, where they apply, `rafters` (parallel: rafter lengths of this wall and the facing one), `default_arc`, `min_radius` and `span` (round_roof); point without `point` also lists `roof_point_kinds`. An argument the chosen tool does not read is named in `not_used`.",
        "inputSchema": schema(json!({
            "id": id, "part": part,
            "edge": { "type": "integer", "description": "The wall, by its index in the part." },
            "tool": { "type": "string", "enum": ["context", "triangle", "parallel", "point", "merge", "hip", "build_up", "round_roof"], "description": "The helper to run; each argument below begins with the tools that read it." },
            "target": described(target(&["pitch", "eave", "overhang", "position"]), "parallel, point, merge (which takes no pitch): the value of the wall that is solved for; required by these three."),
            "width": { "type": "number", "description": "triangle: horizontal distance from the wall line to the ridge, m, square to the wall; the wall's overhang is not in it unless `width_includes_overhang` is true." },
            "rafter": { "type": "number", "description": "triangle: length along the slope from the eave's outer edge (the overhang line) to the ridge, m; the overhang is always in it." },
            "ridge": { "type": "number", "description": "triangle: height of the ridge above ±0.00, m, as `eave_height` is measured, not above the eave; it must be over the wall's eave height (with pitch breaks, over the top break)." },
            "width_includes_overhang": { "type": "boolean", "description": "Whether a width is measured from the eave's outer edge (true) or from the wall line (false): `width` of triangle (default false), `width_a` and `width_b` of parallel (default true). Rafter lengths always include the overhang." },
            "steps": { "type": "array", "description": "parallel, which needs it: the typed values, applied in this order.", "items": { "type": "object", "properties": {
                "field": { "type": "string", "enum": ["width_a", "width_b", "rafter_a", "rafter_b", "ridge", "top"], "description": "a = this wall, b = the facing wall. width_a, width_b: horizontal distance from that wall to its ridge, m (see `width_includes_overhang`); rafter_a, rafter_b: length along the slope from the eave's outer edge to the ridge, m, overhang included; ridge: height of the ridge above ±0.00, m; top: width of a flat strip between two ridges, m." },
                "value": { "type": "number" }
            }, "required": ["field", "value"] } },
            "point": { "type": "array", "items": { "type": "number" }, "description": "point: [x, y, z], m; x and y in plan, z the height above ±0.00. Wins over `point_index`." },
            "point_index": { "type": "integer", "description": "point: index from 0 into the `roof_points` the tool lists when neither `point` nor `point_index` is given." },
            "walls": { "type": "array", "items": { "type": "integer" }, "description": "merge: walls to merge (default all parallel walls facing the same way)." },
            "neighbour": { "type": "string", "enum": ["next", "prev"], "description": "hip: the wall at the other side of the hip or valley: the one after this wall (default) or before it." },
            "hip": { "type": "number", "description": "hip: true length in space of the hip or valley line, m, from the eave corner (at the overhang lines) to its top end." },
            "by": { "type": "string", "enum": ["rafters", "eaves"], "description": "hip: what `first` and `second` are. rafters (default): the rafter lengths along the slope from the eave's outer edge to the height of the hip's top end; eaves: the pieces along each eave from the corner to the foot of that rafter." },
            "first": { "type": "number", "description": "hip: rafter or eave piece (see `by`) of this wall, m." },
            "second": { "type": "number", "description": "hip: rafter or eave piece (see `by`) of the neighbour, m." },
            "thickness": { "type": "number", "description": "build_up: thickness of the build-up, m, square to the roof plane; negative takes it off." },
            "eave": { "type": "string", "enum": ["normal", "horizontal", "vertical"], "description": "build_up: how the eave's edge moves with the plane: normal (default) square to the plane, so eave height and overhang change; horizontal: only the overhang; vertical: only the eave height." },
            "mode": { "type": "string", "enum": ["default", "radius", "ridge", "length"], "description": "round_roof: how the arc is given. default (45° on each side) reads no `value`; the others need it." },
            "value": { "type": "number", "description": "round_roof: by `mode`: radius: the arc's radius, m, at least `min_radius` of the answer (half the span plus the overhang); ridge: height of the ridge above ±0.00, m; length: length of the whole arc from eave edge to eave edge, m." },
            "segments": { "type": "integer", "description": "round_roof: straight pieces on each side of the ridge, 1 to 30; left out or 0, Tectora chooses." },
            "eave_height": { "type": "number", "description": "round_roof: eave height of the arc above ±0.00, m (default the wall's)." },
            "overhang": { "type": "number", "description": "round_roof: overhang of the arc, m (default the wall's)." },
            "apply": { "type": "boolean", "description": "true saves the values (then `summary` is needed); context saves nothing." },
            "summary": summary_prop(),
        }), &["id", "edge", "tool"]),
    })
}

/// `prop` with a description.
fn described(mut prop: Value, text: &str) -> Value {
    prop["description"] = json!(text);
    prop
}

/// The arguments of `roof_helper` its tool `tool` does not read with these
/// `args` (PAR-010).
fn unread_by(tool: &str, args: &Value) -> Vec<&'static str> {
    let reads: &[&str] = match tool {
        "context" => &[],
        "triangle" => &["width", "rafter", "ridge", "width_includes_overhang"],
        "parallel" => &["target", "steps", "width_includes_overhang"],
        "point" => &["target", "point", "point_index"],
        "merge" => &["target", "walls"],
        "hip" => &["neighbour", "hip", "by", "first", "second"],
        "build_up" => &["thickness", "eave"],
        "round_roof" => &["mode", "value", "segments", "eave_height", "overhang"],
        _ => return Vec::new(),
    };
    let given = |k: &str| crate::args::given(args, k).is_some();
    let widths = |k: &str| {
        let steps = args[k].as_array().into_iter().flatten();
        steps
            .filter_map(|s| s["field"].as_str())
            .any(|f| f.starts_with("width"))
    };
    // Read by the tool, but not beside this other argument, or not without it.
    let idle = |k: &str| match k {
        "point_index" => given("point"),
        // It says how a width is measured.
        "width_includes_overhang" => match tool {
            "triangle" => !given("width"),
            _ => !widths("steps"),
        },
        "value" => args["mode"].as_str().is_none_or(|m| m == "default"),
        "apply" => {
            tool == "context" || (tool == "point" && !given("point") && !given("point_index"))
        }
        _ => false,
    };
    [
        "target",
        "width",
        "rafter",
        "ridge",
        "width_includes_overhang",
        "steps",
        "point",
        "point_index",
        "walls",
        "neighbour",
        "hip",
        "by",
        "first",
        "second",
        "thickness",
        "eave",
        "mode",
        "value",
        "segments",
        "eave_height",
        "overhang",
        "apply",
    ]
    .into_iter()
    .filter(|k| (*k != "apply" && !reads.contains(k)) || idle(k))
    .collect()
}

/// The tool `tool` as its answer names it beside arguments it did not use
/// (PAR-010): with the mode or the arguments that leave one unread, where
/// the tool does read it in another call.
fn not_read_by(tool: &str, args: &Value, unused: &[String]) -> String {
    let has = |k: &str| unused.iter().any(|u| u == k);
    match tool {
        "round_roof" if has("value") => "`round_roof` in mode `default`".into(),
        "point" if has("point_index") && crate::args::given(args, "point").is_some() => {
            "`point` with a `point` given".into()
        }
        "triangle" if has("width_includes_overhang") => "`triangle` without a `width`".into(),
        "parallel" if has("width_includes_overhang") => {
            "`parallel` without a step `width_a` or `width_b`".into()
        }
        _ => format!("`{tool}`"),
    }
}

/// Names the arguments a `roof_helper` answer that saved nothing did not use:
/// [`not_used_into`] would say of `saved: false` that the job has the values.
fn not_used_in_preview(out: &mut Value, unused: &[String], what: &str) {
    let saved = out.as_object_mut().and_then(|o| o.remove("saved"));
    not_used_into(out, unused, what);
    if let Some(saved) = saved {
        out["saved"] = saved;
    }
}

/// Why no triangle of `width`, `rafter` and `ridge` fits wall `e`, with what
/// they were measured from (OBJ-03).
fn no_triangle(e: &EdgeDef, why: &str) -> String {
    // A break at the eave, or stored a hair below it, starts at the eave.
    let top = e.breaks.iter().map(|b| b.height).reduce(f64::max);
    let (from, base) = match top {
        Some(h) if h > e.eave_height => ("top pitch break", h),
        _ => ("eave", e.eave_height),
    };
    format!(
        "{why}: `ridge` is a height above ±0.00 and must be over this wall's {from} at {base} m; `rafter` runs from the eave's outer edge, so the wall's overhang of {} m is in it, and must be longer than the width with the overhang and than the rise from the {from}",
        e.overhang
    )
}

impl Server {
    pub(crate) fn set_roof_options(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        if let Some(f) = opt::<bool>(args, "flat_roof")? {
            p.flat_roof = f;
        }
        if let Some(names) = opt::<Vec<String>>(args, "material_names")? {
            if names.len() > MAX_MATERIAL as usize {
                return Err(format!(
                    "`material_names`: too many material names: {} (at most {MAX_MATERIAL})",
                    names.len()
                ));
            }
            p.material_names = names;
            while p.material_names.last().is_some_and(|n| n.trim().is_empty()) {
                p.material_names.pop();
            }
        }
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        no_value_into(&mut out, names_no_value(args, &["id", "summary"]));
        Ok(out)
    }

    pub(crate) fn roof_helper(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let pi = part_index(args, &before)?;
        let es = &before.parts[pi].edges;
        let edge = edge_index(args, "edge", es.len())?;
        let target: Option<Target> = opt(args, "target")?;
        let need_target = || {
            target.ok_or_else(|| {
                "missing argument `target` (pitch, eave, overhang or position)".to_string()
            })
        };
        let tool = arg_str(args, "tool")?;
        let unused = not_used(args, "", &unread_by(tool, args));
        let what = not_read_by(tool, args, &unused);
        let req = match tool {
            "triangle" => HelperRequest::Triangle {
                width: arg_f64(args, "width")?,
                rafter: arg_f64(args, "rafter")?,
                ridge: arg_f64(args, "ridge")?,
                width_includes_overhang: opt(args, "width_includes_overhang")?.unwrap_or(false),
            },
            "parallel" => {
                let target = need_target()?;
                let steps: Vec<Value> = req(args, "steps")?;
                let mut parsed = Vec::with_capacity(steps.len());
                for s in &steps {
                    parsed.push(ParallelStep {
                        field: req(s, "field")?,
                        value: req_f64(s, "value")?,
                    });
                }
                HelperRequest::Parallel {
                    target,
                    steps: parsed,
                    width_includes_overhang: opt(args, "width_includes_overhang")?.unwrap_or(true),
                }
            }
            "point" => {
                let target = need_target()?;
                // The arguments first; the roof only for its corner points,
                // within the bound of a write (HUNT-1802).
                let kinded = || {
                    self.roof_of(&before)
                        .map(|geos| tectora_core::edit::probe::roof_corner_points_kinded(&geos))
                        .ok_or(crate::server::ROOF_TOO_LONG)
                };
                let corners =
                    || kinded().map(|k| k.into_iter().map(|(q, _)| q).collect::<Vec<_>>());
                let q = match (
                    opt::<Vec<f64>>(args, "point")?,
                    opt::<usize>(args, "point_index")?,
                ) {
                    (Some(v), _) if v.len() == 3 => [v[0], v[1], v[2]],
                    (Some(_), _) => return Err("`point` must be [x, y, z]".into()),
                    (None, Some(i)) => *corners()?
                        .get(i)
                        .ok_or_else(|| format!("point_index {i} out of range"))?,
                    (None, None) => {
                        // With the kind of line each lies on, as the dialog
                        // lists them (ridge, hip, valley, …).
                        let k = kinded()?;
                        let mut v = json!({
                            "roof_points": k.iter().map(|(q, _)| q).collect::<Vec<_>>(),
                            "roof_point_kinds": k.iter().map(|(_, kind)| kind).collect::<Vec<_>>(),
                        });
                        not_used_into(&mut v, &unused, "`point` without a point");
                        return Ok(v);
                    }
                };
                HelperRequest::Point { target, point: q }
            }
            "merge" => HelperRequest::Merge {
                target: need_target()?,
                walls: opt(args, "walls")?,
            },
            "hip" => HelperRequest::Hip {
                // Refused unless one of the schema's values (ERR-005): a
                // misspelt neighbour gave the other wall's pitch.
                neighbour: opt::<Neighbour>(args, "neighbour")?.unwrap_or_default(),
                by: opt::<HipBy>(args, "by")?.unwrap_or_default(),
                hip: req_f64(args, "hip")?,
                first: req_f64(args, "first")?,
                second: req_f64(args, "second")?,
            },
            "build_up" => HelperRequest::BuildUp {
                thickness: req_f64(args, "thickness")?,
                eave: opt::<BuildUpEave>(args, "eave")?.unwrap_or_default(),
            },
            "context" => {
                // What the calculation dialog knows about the wall before
                // anything is typed: the facing wall, the span, the
                // current meeting of the two roofs, whether it has pitch
                // breaks, the walls parallel to it (the merge tool's
                // list) and the roof's corner points with their kinds.
                let p = before.clone();
                let c = self
                    .bounded(&before, move || helper::context(&p, pi, edge, true))
                    .ok_or(crate::server::ROOF_TOO_LONG)??;
                let mut v = json!(c);
                v["id"] = json!(id);
                v["part"] = json!(pi);
                v["edge"] = json!(edge);
                not_used_into(&mut v, &unused, &what);
                return Ok(v);
            }
            "round_roof" => {
                let mode = opt::<ArcMode>(args, "mode")?.unwrap_or_default();
                HelperRequest::RoundRoof {
                    // The dialog's eave height and overhang of the arc; left
                    // out, the walls' own.
                    eave_height: arg_f64(args, "eave_height")?,
                    overhang: arg_f64(args, "overhang")?,
                    segments: opt(args, "segments")?.unwrap_or(0),
                    mode,
                    // Never 0 in the place of a missing one (OBJ-12).
                    value: match mode {
                        ArcMode::Default => 0.0,
                        _ => req_f64(args, "value")?,
                    },
                }
            }
            other => return Err(format!("unknown tool `{other}`")),
        };
        let helped = helper::run(&before, pi, edge, &req).map_err(|e| match &req {
            HelperRequest::Triangle { .. } if !e.starts_with(helper::RAFTER_DISAGREES) => {
                no_triangle(&es[edge], &e)
            }
            _ => e,
        })?;
        let mut p = before.clone();
        // A helper that sets eave heights keeps the building's height, as
        // update_edges does (review ARCH-001).
        let applied = helper::apply_to_part(&mut p, pi, &helped.patches);
        // The wall bar's ranges, as the dialog's OK (ARCH-003).
        let mut refused = helper::check_applied(&before.parts[pi].edges, &p, pi, &applied).err();
        let apply = args.get("apply").and_then(Value::as_bool) == Some(true);
        // What the save itself would refuse, said before it is asked for.
        if !apply && refused.is_none() && !applied.is_empty() {
            refused = self.check_write(Some(&before), &p).err();
        }
        if apply && let Some(why) = refused.clone() {
            return Err(format!("{why}; nothing was saved"));
        }
        // Every value the helper gives is the wall's already.
        let unchanged = !helped.patches.is_empty() && applied.is_empty();
        let mut out = if apply && !applied.is_empty() {
            self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?
        } else {
            let note = match (applied.is_empty(), unchanged) {
                (true, true) => "Nothing changed: the job already has these values.",
                (true, false) => "Nothing changed: the helper gives no new value for any wall.",
                _ => "Not saved; call again with apply: true to save.",
            };
            json!({ "id": id, "saved": false, "note": note })
        };
        if let Some(why) = refused {
            out["note"] = json!(format!("Not saved: apply would be refused, {why}."));
        }
        out["patches"] = patches_json(&applied);
        if let Some(t) = helped.triangle {
            out["triangle"] = json!(t);
        }
        if let Some(o) = helped.opposite_edge {
            out["opposite_edge"] = json!(o);
        }
        if let Some(st) = &helped.state {
            out["state"] = json!(st);
        }
        if let Some(arc) = &helped.arc {
            out["arc"] = json!(arc);
        }
        if let Some(r) = &helped.rafters {
            // The parallel tool's rafter lengths A and B, as the dialog
            // shows them live.
            out["rafters"] = json!(r);
        }
        out["unchanged"] = json!(unchanged);
        if matches!(req, HelperRequest::RoundRoof { .. }) {
            // The dialog's suggested arc and its smallest radius.
            let es = &before.parts[pi].edges;
            let span = tectora_core::edit::round::opposite_wall(es, edge)
                .map(|o| tectora_core::edit::round::span_between(es, edge, o));
            if let Some(span) = span {
                let e = &before.parts[pi].edges[edge];
                let input = tectora_core::edit::round::ArcInput {
                    span,
                    overhang: arg_f64(args, "overhang")?.unwrap_or(e.overhang),
                    eave_height: arg_f64(args, "eave_height")?.unwrap_or(e.eave_height),
                    segments: 0,
                    mode: tectora_core::edit::round::ArcMode::Default,
                    value: 0.0,
                };
                if let Ok(r) = tectora_core::commands::round_arc(&input) {
                    out["default_arc"] = r["default_arc"].clone();
                    out["min_radius"] = r["min_radius"].clone();
                    out["span"] = json!(span);
                }
            }
        }
        if apply {
            not_used_into(&mut out, &unused, &what);
        } else {
            not_used_in_preview(&mut out, &unused, &what);
        }
        Ok(out)
    }
}
