//! The library tools: listing, reading, creating, copying, deleting and
//! restoring jobs, the job's data, the stored result and the file schema.

use serde_json::{Value, json};
use tectora_core::examples::StandardRoof;
use tectora_core::quantities::{RoofCoverage, parts_without_roof};
use tectora_core::settings::Settings;
use tectora_core::store::StoreError;
use tectora_core::{JobStatus, Project, snapshot};

use crate::Server;
use crate::args::{
    DefaultsUsed, MAX_INDEX, arg, arg_f64_in, arg_str, height_range, names_no_value, no_value_into,
    not_used, not_used_into, overhang_range, parse_part, parse_status, pitch_range, req_f64_in,
    side_range, text_arg, whole_arg, whole_numbers, within, without_nulls,
};
use crate::present::{
    TRASH_NOTE_NOT_WRITTEN, calc_error_in, coded, coded_file, describe_part, low_buildings_into,
    not_written_into, placements_with_facts, quantities_of, restored_unreadable_note, round,
};
use crate::server::{ROOF_TOO_LONG, SAVED_VISIBLE, ToolResult};
use crate::tools::objects::describe_dormer;
use crate::tools::walls::{part_schema, standard_part, standard_width};
use crate::tools::{id_prop, schema, summary_prop};

/// The job data and notes a creating tool takes (`job` {number, customer,
/// address}, `notes`), as the app's New job dialog sets them.
pub(crate) fn apply_new_job_args(p: &mut Project, args: &Value) -> Result<(), String> {
    if let Some(job) = args.get("job").filter(|j| !j.is_null()) {
        for (key, slot) in [
            ("number", &mut p.job.number),
            ("customer", &mut p.job.customer),
            ("address", &mut p.job.address),
        ] {
            if let Some(s) = text_arg(job, key).map_err(|m| format!("job.{m}"))? {
                *slot = s;
            }
        }
    }
    if let Some(n) = text_arg(args, "notes")? {
        p.notes = n;
    }
    Ok(())
}

/// The `job` and `notes` properties of a creating tool's schema.
pub(crate) fn new_job_props() -> (Value, Value) {
    (
        json!({ "type": "object", "properties": {
            "number": { "type": "string" }, "customer": { "type": "string" }, "address": { "type": "string" }
        } }),
        json!({ "type": "string" }),
    )
}

/// Whether the figures of `p` are those of the whole roof (RES-04):
/// `partial` or `not_calculated`, and in one sentence what has no roof and
/// why, as `calc` says it. `None` for a whole roof and for a job without a
/// building.
fn roof_gap(
    geos: &[tectora_core::result::RoofGeometry],
    p: &Project,
) -> Option<(&'static str, String)> {
    let failed = parts_without_roof(geos, p);
    let (state, area) = match RoofCoverage::of(p, failed) {
        RoofCoverage::Partial => ("partial", "the figures are of the rest of the job only"),
        RoofCoverage::None => ("not_calculated", "the job has no roof area"),
        _ => return None,
    };
    if failed == 0 {
        return Some((
            state,
            "The calculation left out an object or a hand-drawn face, so the figures miss it; call calc, whose `problems` name it.".into(),
        ));
    }
    let problems = p.problems();
    let why = |i: usize, part: &tectora_core::RoofPart| {
        let input = (problems.iter())
            .find(|x| x.item == tectora_core::model::ProblemItem::Part && x.index == i);
        let error = geos.get(i).and_then(|g| g.error.as_ref());
        let why = match (input, error) {
            (Some(x), _) => format!("its walls have the input problem `{}`", x.code),
            (None, Some(e)) => {
                let e = calc_error_in(e, Some(part));
                e["message"].as_str().unwrap_or("no roof").to_string()
            }
            (None, None) => return None,
        };
        Some(format!("part {i} (\"{}\"): {why}", part.name))
    };
    let named: Vec<String> = (p.parts.iter().enumerate())
        .filter_map(|(i, part)| why(i, part))
        .take(3)
        .collect();
    let more = if failed > named.len() { "; …" } else { "" };
    Some((
        state,
        format!(
            "{failed} of {} buildings without a roof, so {area}; {}{more}",
            p.parts.len(),
            named.join("; ")
        ),
    ))
}

/// [`quantities_of`] a job for an answer that gives no other word of the roof:
/// a roof that is not whole says so in `roof` and `roof_note` ([`roof_gap`]),
/// and one that is not calculated has no area and no ridge, not 0 (RES-04).
pub(crate) fn job_quantities(geos: &[tectora_core::result::RoofGeometry], p: &Project) -> Value {
    let mut q = quantities_of(geos, p);
    if let Some((state, why)) = roof_gap(geos, p) {
        q["roof"] = json!(state);
        q["roof_note"] = json!(why);
        if state == "not_calculated" {
            q["roof_area_m2"] = Value::Null;
            q["ridge_height_m"] = Value::Null;
        }
    }
    q
}

pub(crate) fn list_projects_tool() -> Value {
    json!({
        "name": "list_projects",
        "description": "Search the user's library of roofs made so far (newest first by default): `projects` with id, name, job, roof area, pitch range, dormers, attached files (`files`, their number; null with `files_error` when they cannot be listed), stored offer result, last change, `review_pending` (how many AI steps wait for the user's review, null when nothing waits), `review_unread` (true: the job's change log or review file cannot be read now, so it is not known whether anything waits), and `broken`: job files the library cannot read (code `unreadable`: damaged, `newer_format`: saved by a newer Tectora, or a file system error), which you cannot open; tell the user about them. As the library cards: `stored_area_m2` (the offer's area, which the library lists; null without a stored result), `result_differs` (the roof changed since the offer), `changed_by_ai` (the last AI change: ts_ms, actor, summary), `notes`. `foreign`: entries in the library folder that block saving (tell the user). Sorting by area uses the offer's area where one is stored, as the app does. Use it to find a past roof to start a new job from (duplicate_project with `job`).",
        "inputSchema": schema(json!({
            "query": { "type": "string", "description": "Words that must all appear in the name, job number, customer, address or notes (case and accents ignored)." },
            "status": { "type": "string", "enum": ["draft", "offer", "ordered", "done"] },
            "by_ai": { "type": "boolean", "description": "Only jobs last changed by an AI client." },
            "review_pending": { "type": "boolean", "description": "Only jobs whose AI changes wait for the user's review (Accept or Revert in the app), and jobs whose review cannot be read now (`review_unread`)." },
            "modified_from": { "type": "string", "description": "Last changed on or after this day, YYYY-MM-DD." },
            "modified_to": { "type": "string", "description": "Last changed on or before this day, YYYY-MM-DD." },
            "min_area": { "type": "number", "description": "Roof area at least, m²." },
            "max_area": { "type": "number", "description": "Roof area at most, m²." },
            "sort": { "type": "string", "enum": ["modified", "name", "number", "customer", "area"] },
            "desc": { "type": "boolean", "description": "Descending; default true for modified and area, false otherwise." },
            "limit": { "type": "integer", "minimum": 1 }
        }), &[]),
    })
}

pub(crate) fn get_project_tool() -> Value {
    json!({
        "name": "get_project",
        "description": "Full design: parts with an edge table (index, from, to, length, eave/gable, pitch, eave height, overhang, half-hip, breaks, priority, material, `clad` for a clad gable, `direction_change` + `direction_deg` for a stored direction change, a wall without length: none can be added or turned; its other values can be changed, it moves with its corner and is deleted with it or alone, `edit_walls` delete_point), job data and quantities. `dormers[].section`: the dormer's section as the dormer dialog shows it (roof height and pitch under it, wall height, depth, ridge length, top height). `placements`: for every dormer, chimney, roof opening and window (null when off the roof) what the object editor shows: `part`, `edge` (wall), `face` and `pitch_deg` of the face it stands on (`on_dormer: true` for a chimney or opening on a dormer's own roof: `pitch_deg` and `slope_area` are the dormer's, `edge`, `face` and the distances those of the building's face under it), `from_eave` (along the slope; `measured_from`: eave or pitch_break), `from_eave_plan`, `from_left`, `from_right`, the dimension lines, `plan_area` and `slope_area` (the plan area laid on its face), for chimneys and openings `deducted_m2` (what the calculated roof loses to it over every face it cuts; quote this one), for chimneys `above_roof` {upper, lower} (top above the roof on its upper and lower side) and `top_below_roof`, for chimneys and openings `box` {x, y, width, depth, rotation_deg} (as update_opening takes it), for windows `outline` in plan. `result_recalculation`: Tectora's recalculation the stored result is (its `entry_ts_ms` for restore_offer_result), or null; with `offer_record_unreadable: true` it is null because the record cannot be read now, and `note` says so. `load_warnings`: what reading the job left out or cut (`result_dropped`: a stored result with an impossible date or figure, left out; `labels_cut`: names of buildings, towers, lines, faces or materials over 200 characters, cut; the next save stores the cut names); tell the user. `quantities.roof`, only when the roof is not whole: `partial` (some of it is not calculated, the figures are of the rest) or `not_calculated` (no roof: `roof_area_m2` and `ridge_height_m` are null), with `quantities.roof_note` saying what and why; call calc for the details and never quote such an area as the roof's. `files` is null with `files_error` when the attached files cannot be listed.",
        "inputSchema": schema(json!({ "id": { "type": "string" } }), &["id"]),
    })
}

pub(crate) fn create_standard_roof_tool() -> Value {
    json!({
        "name": "create_standard_roof",
        "description": "Create a new design from a rectangle, a standard roof: gable, shed, hip, pyramid or half_hip. The long side `length` runs along x.",
        "inputSchema": schema(json!({
            "name": { "type": "string" },
            "type": { "type": "string", "enum": ["gable", "shed", "hip", "pyramid", "half_hip"] },
            "length": { "type": "number", "description": "Wall length along x, m." },
            "width": { "type": "number", "description": "Wall width along y, m; required for every type but pyramid, which does not read it." },
            "pitch_deg": { "type": "number" },
            "eave_height": { "type": "number" },
            "overhang": { "type": "number" },
            "job": new_job_props().0,
            "notes": new_job_props().1,
            "summary": summary_prop(),
        }), &["name", "type", "length", "pitch_deg", "summary"]),
    })
}

pub(crate) fn create_project_tool() -> Value {
    let part_schema = part_schema();
    json!({
        "name": "create_project",
        "description": "Create a new design from footprint points with per-edge roof definitions (any shape, several parts). `parts: []` creates an empty job to draw on, as the app's New job \"Draw the footprint\". `job` and `notes` set the job data in the same change.",
        "inputSchema": schema(json!({
            "name": { "type": "string" },
            "parts": { "type": "array", "items": part_schema },
            "job": { "type": "object", "properties": {
                "number": { "type": "string" }, "customer": { "type": "string" }, "address": { "type": "string" }
            } },
            "notes": { "type": "string" },
            "summary": summary_prop(),
        }), &["name", "parts", "summary"]),
    })
}

pub(crate) fn update_job_tool() -> Value {
    json!({
        "name": "update_job",
        "description": "Change the design name, notes or job data (number, customer, address, status: draft | offer | ordered | done). When the status leaves draft and the job has no stored result, the current result is stored as the job's result (the figures for the offer). A result stored earlier is kept, also when the roof was changed since: the answer then says that it differs. To store the current figures for a revised offer, call store_result.",
        "inputSchema": schema(json!({
            "id": { "type": "string" },
            "name": { "type": "string" }, "notes": { "type": "string" },
            "number": { "type": "string" }, "customer": { "type": "string" }, "address": { "type": "string" },
            "status": { "type": "string", "enum": ["draft", "offer", "ordered", "done"] },
            "summary": summary_prop(),
        }), &["id", "summary"]),
    })
}

pub(crate) fn show_project_tool() -> Value {
    json!({
        "name": "show_project",
        "description": "Bring a design to the front in the user's Tectora app. The answer has `shown: false` and the reason when the app does not look at this jobs folder, could not be told, or the user has switched off following the AI in the app: then tell the user which job it is and where.",
        "inputSchema": schema(json!({ "id": { "type": "string" } }), &["id"]),
    })
}

pub(crate) fn list_examples_tool() -> Value {
    json!({
        "name": "list_examples",
        "description": "The example roofs a new design can start from.",
        "inputSchema": schema(json!({}), &[]),
    })
}

pub(crate) fn create_from_example_tool() -> Value {
    json!({
        "name": "create_from_example",
        "description": "Create a new design from an example roof; `job` and `notes` set the job data in the same change, as the app's New job dialog.",
        "inputSchema": schema(json!({ "example_id": { "type": "string" }, "name": { "type": "string" }, "job": crate::tools::library::new_job_props().0, "notes": crate::tools::library::new_job_props().1, "summary": summary_prop() }), &["example_id", "summary"]),
    })
}

pub(crate) fn duplicate_project_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "duplicate_project",
        "description": "Copy a design under a new name as a new draft (no stored offer result). Pass `job` to start a new job for another customer from a past roof; attached files are copied unless `with_files` is false. `roof_trouble`, `warnings` and `input_notices` say what calc would about the copy.",
        "inputSchema": schema(json!({
            "id": id,
            "name": { "type": "string" },
            "job": {
                "type": "object",
                "description": "Job data of the new job; omitted fields are empty. Without `job` the old job data is kept.",
                "properties": {
                    "number": { "type": "string" }, "customer": { "type": "string" }, "address": { "type": "string" }
                }
            },
            "with_files": { "type": "boolean", "description": "Copy the attached drawings and photos (default true)." },
            "summary": summary_prop()
        }), &["id", "name", "summary"]),
    })
}

pub(crate) fn delete_project_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "delete_project",
        "description": "Delete a design with its history and attached files. Only when the user asked for it. The job goes to the library's trash (kept 30 days): restore_project with the returned `trash.entry` brings it back.",
        "inputSchema": schema(json!({ "id": id, "summary": summary_prop() }), &["id", "summary"]),
    })
}

pub(crate) fn list_deleted_tool() -> Value {
    json!({
        "name": "list_deleted",
        "description": "Jobs and attached files deleted in the last 30 days (by the user in the app or by an AI client), newest first: `entry` (pass it to restore_project), job id and name, `file` for a removed attachment, who deleted it, when (ts_ms) and why (summary). `job_in_trash` on a removed file: the trash entry of its job, which is deleted too; restore that first, then the file.",
        "inputSchema": schema(json!({}), &[]),
    })
}

pub(crate) fn restore_project_tool() -> Value {
    json!({
        "name": "restore_project",
        "description": "Bring a deleted job (with its history and files) or a removed attached file back from the trash. A job whose id is taken by now comes back under a new id, a file whose name is taken under a new name; returns the id (for a file also `file`, the name it has now), with `roof_trouble`, `warnings` and `input_notices` as calc would give them. `restored_unreadable: true`: the job is back, but its file cannot be opened; `code` and `note` say why, tell the user.",
        "inputSchema": schema(json!({ "entry": { "type": "string", "description": "`entry` from list_deleted or from the delete_project / remove_file reply." }, "summary": summary_prop() }), &["entry", "summary"]),
    })
}

pub(crate) fn store_result_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "store_result",
        "description": "Store the current result as the job's result (the figures for the offer), replacing the stored one. When a job without a stored result leaves the draft status, the result is stored by itself; one stored earlier is kept then, so call this tool to put the current figures in its place.",
        "inputSchema": schema(json!({ "id": id, "summary": summary_prop() }), &["id", "summary"]),
    })
}

pub(crate) fn get_schema_tool() -> Value {
    json!({
        "name": "get_schema",
        "description": "JSON Schema of the .tectora project file.",
        "inputSchema": schema(json!({}), &[]),
    })
}

impl Server {
    pub(crate) fn list_projects(&self, args: &Value) -> ToolResult {
        self.live("browsing", None, "Browsing the design library".into(), None);
        let limit: Option<usize> = whole_arg(args, "limit", 1, MAX_INDEX)?;
        let mut q: tectora_core::library::Query =
            serde_json::from_value(without_nulls(&whole_numbers(args)))
                .map_err(|e| format!("invalid search: {e}"))?;
        q.limit = limit;
        if let Some(text) = args.get("query").and_then(Value::as_str) {
            q.text = text.to_string();
        }
        let (all, broken) = self.store.scan().map_err(coded)?;
        let list: Vec<Value> = tectora_core::library::search(all, &q)?
            .into_iter()
            .map(|p| {
                // The count is 0 also where the files cannot be listed.
                let unlisted = (p.files == 0)
                    .then(|| self.store.try_attachments(&p.id).err())
                    .flatten();
                let mut v = json!({
                    "id": p.id, "name": p.name, "job": p.job,
                    // A roof the core refused has no area, not 0 m² (ERRU-005).
                    // Hand-drawn faces are a roof too (ERR-202); a
                    // job with nothing has no figure.
                    "roof_area_m2": matches!(
                        p.coverage(),
                        Some(RoofCoverage::Complete | RoofCoverage::Partial)
                    )
                    .then(|| round(p.roof_area, 2)),
                    "roof_state": p.coverage(),
                    "figures_pending": p.figures_pending, "parts": p.parts,
                    "parts_without_roof": p.parts_failed, "too_complex": p.too_complex,
                    "pitch_range_deg": p.pitch_range.map(|[a, b]| [round(a, 2), round(b, 2)]),
                    "dormers": p.dormers, "files": p.files, "has_result": p.has_result,
                    "modified_ms": p.modified_ms, "last_change": p.last_activity,
                    "review_pending": p.review_pending,
                    "review_unread": p.review_unread,
                    // The library card's offer figures and AI tag.
                    "stored_area_m2": p.stored_area.filter(|_| p.has_result).map(|a| round(a, 2)),
                    "result_differs": p.has_result && p.result_differs,
                    "changed_by_ai": p.changed_by_ai,
                    "notes": p.notes,
                });
                if let Some(e) = unlisted {
                    v["files"] = Value::Null;
                    v["files_error"] = json!(coded_file(e));
                }
                v
            })
            .collect();
        // Files the library cannot read, as the app's library lists
        // them: the user should hear about them, not miss them.
        let broken: Vec<Value> = broken
            .iter()
            .map(|b| json!({ "id": b.id, "code": b.code, "detail": b.detail }))
            .collect();
        // Entries in the library folder that block saving (the
        // library's warning list).
        let foreign = self.store.foreign_entries();
        let mut out = json!({ "projects": list, "broken": broken });
        if !foreign.is_empty() {
            out["foreign"] = json!(foreign);
        }
        Ok(out)
    }

    pub(crate) fn get_project(&self, args: &Value) -> ToolResult {
        // A read: the stored result stays as it is. Only the app's
        // open recalculates an older engine's result (Jakub's
        // decision 2026-11-22, audit UX-702h).
        let (id, p) = self.load(args)?;
        self.live(
            "reading",
            Some(&p.name),
            format!("Reading “{}”", p.name),
            Some(&id),
        );
        // The roof figures in the work bound: a job too complex to
        // calculate is still read, walls and objects, so the AI can
        // repair it (ARCH-103); only its figures are left out.
        let calculated = tectora_core::work::calculate(|| {
            let host = if p.dormers.is_empty() {
                Vec::new()
            } else {
                tectora_core::edit::dormers::host_roof(&p)
            };
            let geos = tectora_core::calc::generate_project(&p);
            (
                (
                    host,
                    tectora_core::edit::dormers::above_in(&geos, p.dormers.len()),
                ),
                // Each object's distances from the eave and the sides
                // of its face, as place_item takes them, with the
                // facts the object editor shows beside them.
                {
                    let any = !p.dormers.is_empty()
                        || !p.chimneys.is_empty()
                        || !p.roof_openings.is_empty()
                        || !p.windows.is_empty();
                    if any {
                        placements_with_facts(
                            &p,
                            &tectora_core::edit::position::bare_roof(&p),
                            &geos,
                        )
                    } else {
                        json!(tectora_core::edit::position::Placements::default())
                    }
                },
                json!(tectora_core::snapshot::status_of(&geos, &p)),
                job_quantities(&geos, &p),
                tectora_core::notices::input_notices(&p, &geos),
            )
        });
        let ((host, above), placements, stored_result, quantities, notices, refusal) =
            match calculated {
                Ok((h, pl, st, q, n)) => (h, pl, st, q, n, None),
                Err(r) => (
                    Default::default(),
                    Value::Null,
                    Value::Null,
                    Value::Null,
                    tectora_core::notices::unusual_input(&p),
                    Some(r),
                ),
            };
        let dormers: Vec<Value> = p
            .dormers
            .iter()
            .enumerate()
            .map(|(i, d)| describe_dormer(i, d, &host, above.get(i).copied().flatten()))
            .collect();
        // The design is there to read also while the offer's record is not.
        let (recalculation, unread) = match self.store.recalculation(&id) {
            Ok(r) => (r, None),
            Err(e) => (None, Some(e)),
        };
        // Files that cannot be listed are not "no files" (`DATA-010`).
        let (files, unlisted) = match self.store.try_attachments(&id) {
            Ok(list) => (
                json!(list.iter().map(|a| &a.name).collect::<Vec<_>>()),
                None,
            ),
            Err(e) => (Value::Null, Some(coded_file(e))),
        };
        let mut v = json!({
            "id": id,
            "name": p.name,
            "notes": p.notes,
            "job": p.job,
            "parts": p.parts.iter().map(describe_part).collect::<Vec<_>>(),
            "chimneys": p.chimneys,
            "windows": p.windows,
            "roof_openings": p.roof_openings,
            "dormers": dormers,
            "placements": placements,
            "manual_lines": p.manual_lines,
            "manual_faces": p.manual_faces,
            // Towers as set_tower takes them (audit MATH-009).
            "towers": p.towers,
            "flat_roof": p.flat_roof,
            // What the builder read from the drawings (set_evidence).
            "evidence": p.evidence,
            "materials": (1..=tectora_core::model::DACAD_MATERIALS).map(|m| json!({ "material": m, "name": p.material_label(m) })).collect::<Vec<_>>(),
            "files": files,
            "stored_result": stored_result,
            "quantities": quantities,
            // The recalculation the stored result is (its entry
            // for restore_offer_result), also once the change log
            // no longer holds the entry (audit 2026-11-23 HUNT-902).
            "result_recalculation": recalculation,
        });
        // What reading the job left out, as the app says it on
        // open (audit 2026-11-23 ARCH-902).
        let warnings = self.load_warnings(&id);
        if !warnings.is_empty() {
            v["load_warnings"] = Value::Array(warnings);
        }
        if !notices.is_empty() {
            v["input_notices"] = json!(notices);
        }
        low_buildings_into(&mut v, &p);
        let mut notes = Vec::new();
        match refusal {
            None => {}
            Some(tectora_core::work::Refusal::TooComplex) => {
                v["too_complex"] = json!(true);
                notes.push(format!(
                    "{}. The walls and objects are listed; the roof, its figures, placements and the stored result's status are not calculated.",
                    tectora_core::work::TOO_COMPLEX
                ));
            }
            Some(tectora_core::work::Refusal::Failed(d)) => {
                v["calc_error"] = json!(d);
                notes.push("the roof could not be calculated; the walls and objects are listed, its figures are not.".to_string());
            }
        }
        if let Some(e) = unread {
            v["offer_record_unreadable"] = json!(true);
            notes.push(format!(
                "The record of the offer's own figures (`.activity/{id}.result.json`) cannot be read now, so whether the stored result is Tectora's recalculation is not known ({e}). Tell the user before you quote the stored result."
            ));
        }
        if let Some(e) = unlisted {
            notes.push(format!(
                "The files attached to the job cannot be listed ({e}), so it is not known whether it has any. Tell the user."
            ));
            v["files_error"] = json!(e);
            v["files_unreadable"] = json!(true);
        }
        if !notes.is_empty() {
            v["note"] = json!(notes.join(" "));
        }
        Ok(v)
    }

    pub(crate) fn create_standard_roof(&self, args: &Value) -> ToolResult {
        let kind: StandardRoof = serde_json::from_value(arg(args, "type")?.clone())
            .map_err(|_| "type must be gable, shed, hip, pyramid or half_hip".to_string())?;
        let length = req_f64_in(args, "length", &side_range())?;
        let width = standard_width(args, kind, length)?;
        let pitch = req_f64_in(args, "pitch_deg", &pitch_range())?;
        let preset = Settings::load().roof_defaults;
        let eave = arg_f64_in(args, "eave_height", &height_range())?.unwrap_or(preset.eave_height);
        let overhang = arg_f64_in(args, "overhang", &overhang_range())?.unwrap_or(preset.overhang);
        // One check for every creating command (ARCH-007), the pitch with its
        // real lower limit (HUNT-108).
        tectora_core::edit::check_new_wall(pitch, eave, overhang)?;
        tectora_core::edit::check_job_name(arg_str(args, "name")?)?;
        let empty = Project::new(arg_str(args, "name")?);
        let mut p = empty.clone();
        p.parts
            .push(standard_part(kind, length, width, pitch, eave, overhang)?);
        // The New job dialog's job data with the roof, in one change.
        apply_new_job_args(&mut p, args)?;
        tectora_core::edit::buildable::check_new_problems(&empty, &p)?;
        let mut out = self.commit(None, None, &p, arg_str(args, "summary")?)?;
        if kind == StandardRoof::Pyramid {
            not_used_into(&mut out, &not_used(args, "", &["width"]), "`pyramid`");
        }
        let mut used = DefaultsUsed::default();
        (p.parts.iter().flat_map(|q| &q.edges)).for_each(|e| used.wall(e, &[args]));
        used.into_answer(&mut out);
        Ok(out)
    }

    pub(crate) fn create_project(&self, args: &Value) -> ToolResult {
        tectora_core::edit::check_job_name(arg_str(args, "name")?)?;
        let mut p = Project::new(arg_str(args, "name")?);
        let parts = arg(args, "parts")?
            .as_array()
            .ok_or("`parts` must be a list")?;
        // No parts is an empty job to draw on, as the app's New
        // job "Draw the footprint" makes.
        let (mut unused, mut used) = (Vec::new(), DefaultsUsed::default());
        for (i, v) in parts.iter().enumerate() {
            let parsed = parse_part(v, i, &format!("parts[{i}]"), &mut used)
                .map_err(|m| within(&format!("part {i}"), &m))?;
            p.parts.push(parsed.part);
            unused.extend(parsed.unused);
        }
        apply_new_job_args(&mut p, args)?;
        let mut out = self.commit(None, None, &p, arg_str(args, "summary")?)?;
        not_used_into(&mut out, &unused, "a gable");
        used.into_answer(&mut out);
        Ok(out)
    }

    pub(crate) fn update_job(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        // A present key of the wrong type is refused, not ignored
        // (HUNTIO-012).
        let text = |key: &str| text_arg(args, key);
        if let Some(s) = text("name")? {
            tectora_core::edit::check_job_name(&s)?;
            p.name = s;
        }
        if let Some(s) = text("notes")? {
            p.notes = s;
        }
        for (key, slot) in [
            ("number", &mut p.job.number),
            ("customer", &mut p.job.customer),
            ("address", &mut p.job.address),
        ] {
            if let Some(s) = text(key)? {
                *slot = s;
            }
        }
        if let Some(s) = text("status")? {
            let s = s.as_str();
            let status = parse_status(s)?;
            let mut next = p.clone();
            next.job.status = status;
            if let Some(fresh) = self.status_step(&p, &next)? {
                p.result_snapshot.get_or_insert(fresh);
            }
            p.set_status(status);
        }
        let mut out = self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)?;
        no_value_into(&mut out, names_no_value(args, &["id", "summary"]));
        Ok(out)
    }

    /// The figures of `next` when it steps from another status to an offer, an
    /// order or a job done, which is only of a roof that is whole (DATA-006),
    /// also when an offer is ordered after its roof was cleared or broken;
    /// `None` when it does not. Leaving the draft stores them as the offer's:
    /// refused for a roof that cannot be calculated, with the app's check
    /// (JobPanel `takeSnapshot`), also when the job keeps a result stored for
    /// an earlier offer, which is not of this roof (HUNT-504, ERR-303). The
    /// kept result stays the offer's.
    pub(crate) fn status_step(
        &self,
        before: &Project,
        next: &Project,
    ) -> Result<Option<tectora_core::snapshot::ResultSnapshot>, String> {
        if next.job.status == before.job.status || next.job.status == JobStatus::Draft {
            return Ok(None);
        }
        // Within the bound of a heavy job too (HUNT-1903).
        let q = next.clone();
        self.bounded(next, move || tectora_core::snapshot::take_checked(&q))
            .ok_or(ROOF_TOO_LONG)?
            .map(Some)
            .map_err(|e| e.to_string())
    }

    pub(crate) fn show_project(&self, args: &Value) -> ToolResult {
        let (id, p) = self.load(args)?;
        let asked = tectora_core::store::now_ms();
        self.live_follow(
            "showing",
            Some(&p.name),
            format!("Showing “{}”", p.name),
            &id,
        );
        Ok(match self.not_shown(&id, &p, asked) {
            None => json!({ "id": id, "shown": true }),
            Some(why) => json!({ "id": id, "shown": false, "note": why }),
        })
    }

    /// Why the app does not show job `id` though it was asked to at `asked`
    /// (ERR-14): it looks at another jobs folder, as the note of a write
    /// says ([`Server::saved_note`]), the user does not follow the AI, or the
    /// request could not be written.
    fn not_shown(&self, id: &str, p: &Project, asked: u64) -> Option<String> {
        let here = self.store.dir.display();
        if self.saved_note() != SAVED_VISIBLE {
            let (settings, error) = Settings::load_checked();
            return Some(match error {
                Some(e) => format!(
                    "Not known to be shown: the Tectora settings file cannot be read now ({e}), so it is not known whether the app shows the jobs folder {here}; tell the user where the job is."
                ),
                None => format!(
                    "Not shown: the job is in the jobs folder {here}, which is not the one of the Tectora app ({}), so the user does not see it in the app; tell the user where it is.",
                    settings.projects_dir().display()
                ),
            });
        }
        if !Settings::load().follow_ai {
            let number = p.job.number.trim();
            let job = if number.is_empty() {
                format!("name, “{}”: it has no number", p.name)
            } else {
                format!("number {number} (“{}”)", p.name)
            };
            return Some(format!(
                "Not shown: the user has switched off following the AI in the app, so the app does not open the job by itself: tell them the job's {job}, to open it in the library."
            ));
        }
        // Ours, or what another program wrote after it.
        let written = self.store.live().is_some_and(|l| {
            l.ts_ms > asked || (l.ts_ms == asked && l.project_id.as_deref() == Some(id) && l.follow)
        });
        (!written).then(|| {
            format!(
                "Not shown: the app could not be told, because its status file in the `.activity` folder of {here} cannot be written; ask the user to open the job in the app."
            )
        })
    }

    pub(crate) fn create_from_example(&self, args: &Value) -> ToolResult {
        let ex_id = arg_str(args, "example_id")?;
        let ex = tectora_core::examples::find(ex_id)
            .ok_or_else(|| format!("no example `{ex_id}`; see list_examples"))?;
        let mut p = ex.project();
        if let Some(n) = args.get("name").and_then(Value::as_str) {
            p.name = n.to_string();
        }
        // The New job dialog's job data with the roof, in one change.
        crate::tools::library::apply_new_job_args(&mut p, args)?;
        self.commit(None, None, &p, arg_str(args, "summary")?)
    }

    pub(crate) fn duplicate_project(&self, args: &Value) -> ToolResult {
        let (id, mut p) = self.load(args)?;
        let job = match args.get("job") {
            None | Some(Value::Null) => None,
            Some(j) => {
                // A number sent as a JSON number is refused, not dropped (ERR-002).
                let field = |k: &str| {
                    crate::args::text_arg(j, k)
                        .map(Option::unwrap_or_default)
                        .map_err(|m| format!("job.{m}"))
                };
                Some(tectora_core::JobInfo {
                    number: field("number")?,
                    customer: field("customer")?,
                    address: field("address")?,
                    status: tectora_core::JobStatus::Draft,
                })
            }
        };
        tectora_core::edit::check_job_name(arg_str(args, "name")?)?;
        let original = p.clone();
        tectora_core::library::prepare_copy(&mut p, arg_str(args, "name")?, job);
        // The copy's new job texts keep the rules of `update_job`
        // (ARCH-202); what the original had is copied as it is.
        tectora_core::edit::check_texts_change(Some(&original), &p)?;
        let summary = arg_str(args, "summary")?;
        let with_files = args
            .get("with_files")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        // A refused copy leaves no new job (ARCH-602).
        let new_id = self
            .store
            .copy_job(&id, &p, with_files, Some((&self.client, summary)))
            .map_err(coded_file)?;
        self.live_follow(
            "copied",
            Some(&p.name),
            format!("Copied “{}”", p.name),
            &new_id,
        );
        let mut out = json!({ "id": new_id });
        self.stored_notes_into(&mut out, &new_id);
        Ok(out)
    }

    pub(crate) fn delete_project(&self, args: &Value) -> ToolResult {
        let id = arg_str(args, "id")?.to_string();
        let summary = arg_str(args, "summary")?;
        // A damaged job can be deleted too, so it is not loaded first.
        let (entry, not_written) = self
            .store
            .delete_reported(&id, &self.client, summary)
            .map_err(|e| match e {
                StoreError::NotFound(_) if self.not_a_file(&id) => format!(
                    "`{id}` is not a job file but another entry of the library folder (list_projects lists it under `broken`), so it cannot be deleted here; ask the user to look at it in the jobs folder"
                ),
                StoreError::NotFound(_) | StoreError::InvalidId(_) => {
                    format!("no design with id `{id}`, so nothing was deleted; call list_projects to see the ids")
                }
                e => coded(e),
            })?;
        // Else the store's own line says so, and this one would hide it.
        if !not_written {
            self.live(
                "deleted",
                Some(&entry.name),
                format!("Deleted “{}”: {summary}", entry.name),
                None,
            );
        }
        let mut out = json!({
            "id": id, "deleted": true, "trash": entry,
            "note": "Moved to the library's trash for 30 days; restore_project with trash.entry brings it back.",
        });
        not_written_into(
            &mut out,
            not_written,
            "trash_note_not_written",
            TRASH_NOTE_NOT_WRITTEN,
        );
        Ok(out)
    }

    /// Whether the library folder has something under the name of job `id`
    /// that is no file.
    fn not_a_file(&self, id: &str) -> bool {
        (self.store.path(id).ok())
            .and_then(|path| std::fs::symlink_metadata(path).ok())
            .is_some_and(|m| !m.is_file())
    }

    pub(crate) fn restore_project(&self, args: &Value) -> ToolResult {
        let entry = arg_str(args, "entry")?;
        let summary = arg_str(args, "summary")?;
        let names = |id: &str| -> Vec<String> {
            (self.store.attachments(id).into_iter())
                .map(|a| a.name)
                .collect()
        };
        // A removed file, with the names its job has now.
        let trashed = self.store.trash().into_iter().find(|t| t.entry == entry);
        let was_named = trashed.as_ref().map(|t| t.name.clone());
        // Listed, but what stands in the place of its job file is none.
        let no_file = trashed.as_ref().filter(|t| t.file.is_none()).and_then(|t| {
            let name = format!("{}.{}", t.id, tectora_core::store::EXTENSION);
            let path = self.store.trash_dir().join(&t.entry).join(name);
            let there = std::fs::symlink_metadata(&path).ok()?;
            (!there.is_file()).then(|| {
                let what = if there.is_dir() { "a folder" } else { "a link or another entry that is no file" };
                format!(
                    "foreign_entry: {}: {what} stands where the trash keeps the file of the deleted job, so nothing was restored; tell the user, who can move it away and put the job file back there",
                    path.display()
                )
            })
        });
        let file = trashed.and_then(|t| Some((t.file?, names(&t.id))));
        let back = self.store.restore_reported(entry, &self.client).map_err(|e| match (e, &file) {
            (StoreError::NotFound(job), Some((f, _))) => format!(
                "the job `{job}` the file {f} was attached to is not in the library, so nothing was restored; if list_deleted has the job, restore it first, then the file"
            ),
            (StoreError::NotFound(_), None) if no_file.is_some() => no_file.unwrap_or_default(),
            (StoreError::NotFound(_), None) => format!(
                "no entry `{entry}` in the trash (restored already, or deleted for good after 30 days), so nothing was restored; call list_deleted to see the entries"
            ),
            (e, _) => coded(e),
        })?;
        let (id, not_written) = (back.id, back.trash_note_not_written);
        let name = (self.store.load(&id).ok().map(|p| p.name))
            .or(was_named.filter(|n| !n.is_empty()))
            .unwrap_or_else(|| id.clone());
        let mut out = json!({ "id": id, "restored": true });
        if let Some(broken) = &back.unreadable {
            out["code"] = json!(broken.code);
            not_written_into(
                &mut out,
                true,
                "restored_unreadable",
                &restored_unreadable_note(&id, broken),
            );
            // Not followed: the app has nothing to open.
            if !not_written {
                self.live(
                    "restored_unreadable",
                    Some(&name),
                    format!("Restored “{name}”, whose file cannot be opened: {summary}"),
                    Some(&id),
                );
            }
        } else {
            self.live_written(
                not_written,
                "restored",
                Some(&name),
                format!("Restored “{name}”: {summary}"),
                &id,
            );
        }
        if let Some((file, had)) = file {
            // The file goes back under a free name (SES-09).
            let new: Vec<String> = (names(&id).into_iter())
                .filter(|n| !had.contains(n))
                .collect();
            let stem = file.rsplit_once('.').map_or(file.as_str(), |(s, _)| s);
            let now = (new.iter().find(|n| **n == file))
                .or_else(|| new.iter().find(|n| n.starts_with(stem)))
                .or_else(|| new.first());
            if let Some(now) = now {
                out["file"] = json!(now);
                if *now != file {
                    out["note"] = json!(format!(
                        "The job has another file named {file} by now, so the restored one is named {now}."
                    ));
                }
            }
        }
        not_written_into(
            &mut out,
            not_written,
            "trash_note_not_written",
            TRASH_NOTE_NOT_WRITTEN,
        );
        self.stored_notes_into(&mut out, &id);
        Ok(out)
    }

    pub(crate) fn store_result(&self, args: &Value) -> ToolResult {
        let (id, before) = self.load(args)?;
        let mut p = before.clone();
        // Within the bound of a heavy job too (HUNT-1903).
        let q = p.clone();
        p.result_snapshot = Some(
            self.bounded(&p, move || snapshot::take_checked(&q))
                .ok_or(crate::server::ROOF_TOO_LONG)?
                .map_err(|e| e.to_string())?,
        );
        self.commit(Some(&id), Some(&before), &p, arg_str(args, "summary")?)
    }
}
