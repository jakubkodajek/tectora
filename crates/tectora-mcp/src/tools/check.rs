//! The roof check (ADR 0010): `set_evidence` records what the builder read
//! from the drawings in the job, `check_roof` checks the job against its
//! calculation, that evidence and the drawn lines of its roof plan. The
//! rules are the core's ([`tectora_core::roofcheck`]); here the drawn lines
//! are read, in a drawing worker with a memory and time cap, so a PDF that
//! fails makes only the drawing items `cannot_check`.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::commands::CommandError;
use tectora_core::edit::evidence::EvidenceInput;
use tectora_core::roofcheck::{DrawnLines, SheetFit, SheetLines};

use crate::Server;
use crate::args::{
    MAX_INDEX, arg, arg_str, at_item, given, not_used, not_used_into, require, shown, whole,
    whole_numbers, without_nulls,
};
use crate::server::ToolResult;
use crate::tools::{id_prop, schema, summary_prop};

/// The worker call that reads a sheet's drawn lines and answers the shares
/// the check asks for. Not a tool: the server starts it for `check_roof`.
pub(crate) const SHEET_SHARES: &str = "sheet_shares";

/// The reason of a sheet whose PDF is cut off before its end.
const FILE_TRUNCATED: &str = "file_truncated";

/// How far outside its page a reading may be placed, mm (rounding).
const OFF_PAGE_MM: f64 = 1.0;

/// One share the check asks for: sheet ends (mm) and the tolerance.
type Query = ([f64; 2], [f64; 2], f64);

const READING_KINDS: [&str; 10] = [
    "roof_area",
    "plan_area",
    "area_by_pitch",
    "ridge_height",
    "eave_height",
    "pitch",
    "overhang",
    "wall_length",
    "extent_x",
    "extent_y",
];

pub(crate) fn set_evidence_tool() -> Value {
    let point =
        json!({ "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 });
    json!({
        "name": "set_evidence",
        "description": "Record what you read from the drawings in the job (step 6 of the guide), replacing the evidence it has: the `sheets` you used and every value you read (`readings`). `[]` for both removes it. A sheet: `file` (the attached drawing, see attach_file), `page` from 0, `role` (roof_plan | plan | elevation | section | other), `title` as printed, and for the roof plan the measured `scale` (100 for 1:100) and `origin_sheet_mm`, the sheet point of the model's (0, 0) as trace_outline gives it (sheet mm, y down): check_roof then measures the walls and roof lines against that sheet. A reading: `kind` (roof_area, plan_area: of `part`, or of the whole job without it, m²; area_by_pitch with `pitch_deg`: one pitch group of the whole job, m²; ridge_height of `part`, eave_height of `part` (and `wall`), m; pitch, overhang, wall_length of `part` + `wall`; extent_x / extent_y of the wall lines, of `part` or the whole job, m; `extent_x`, `extent_y` and `wall_length` are measured on the wall lines, not along the roof edge: a dimension of the roof edge is the wall-line value plus the overhang at both ends (roof edge 21.90 m = walls 20.42 m + 2 × 0.74 m), so record the wall-line value.), `value`, `text` as printed (\"+5,810\"), `sheet` (index into `sheets`) and `at_sheet_mm` where you read it, `unsure: true` and `note` (why) for a value you could not read or had to assume. The checker sees a reading's `note`, not its value: say there what the sheet measures when it is not the wall line. A `part`, `wall` or `pitch_deg` the kind does not read is not stored and is named in the answer's `not_used`. Readings keep an `id` you pass back; new ones get the job's next id (`evidence.next_reading_id`), never one used before. Not roof input: it changes no figure and no stored offer result. Limits: 50 sheets, 500 readings; a sheet's `page` that its attached PDF does not have, and an `at_sheet_mm` outside that page, are refused (`out_of_range`), one without its `sheet` with `evidence_sheet`; a refusal of a rule ends with its code (`evidence_limit`, `evidence_file`, `evidence_sheet`, `evidence_target` for a part or wall the job does not have or a kind without the part, wall or pitch it needs, `evidence_duplicate_id`, `out_of_range`), a missing or malformed argument has none; a refused call saves nothing. The answer counts the evidence and names sheets not attached to the job yet; `cut` lists the texts that were too long: `field`, characters `kept` and `given`. `plan_area` is the roof's plan projection with the overhangs, not the built-up area of the building, compared gross (roof windows, chimneys and openings counted in); `roof_area` and `area_by_pitch` are net of them, as calc gives them. Ids run from 1 to 2147483647; after 2147483647 a reading without `id` is refused.",
        "inputSchema": schema(json!({
            "id": id_prop(),
            "sheets": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "file": { "type": "string" },
                        "page": { "type": "integer" },
                        "role": { "type": "string", "enum": ["roof_plan", "plan", "elevation", "section", "other"] },
                        "title": { "type": "string" },
                        "scale": { "type": "number", "description": "Plot scale denominator, 1 to 10000." },
                        "origin_sheet_mm": point,
                    },
                    "required": ["file", "role"]
                }
            },
            "readings": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "integer" },
                        "kind": { "type": "string", "enum": READING_KINDS, "description": "What was read; extent_x, extent_y and wall_length on the wall lines, not the roof edge (the roof edge adds the overhang at both ends)." },
                        "value": { "type": "number" },
                        "text": { "type": "string" },
                        "sheet": { "type": "integer" },
                        "at_sheet_mm": point,
                        "part": { "type": "integer" },
                        "wall": { "type": "integer" },
                        "pitch_deg": { "type": "number" },
                        "unsure": { "type": "boolean" },
                        "note": { "type": "string" },
                    },
                    "required": ["kind", "value"]
                }
            },
            "summary": summary_prop(),
        }), &["id", "summary", "readings"]),
    })
}

pub(crate) fn check_roof_tool() -> Value {
    json!({
        "name": "check_roof",
        "description": "Check a job without changing it (step 6 of the guide): every item has a stable `code`, a `group` (calc, drawing, evidence, process), a `status` (ok, warning, cannot_check with its `reason`) and the numbers behind it. calc: `calc_error` (`detail`: the error kind, `target.part`), `calc_warning` / `calc_notice` (`detail`: the warning kind, `warning`: the warning as calc gives it; notices are ok), `input_notice` (`break` for a pitch break), `model_problem`, `not_calculated`, `calc_ok`. drawing (on each roof plan of the evidence with `scale` and `origin_sheet_mm`, or the `sheet` given here): `outline_on_drawing` per wall (`actual`: share of the wall, or of its eave line, `on`: wall | eave, lying on drawn lines; warning under `threshold` 0.5; only the pieces outside the other buildings are measured, a wall wholly inside another building has no item), `walls_on_roof_edge` (a warning per building, `target.walls`, only on a sheet the evidence registers as roof_plan: these walls have an overhang and lie on the drawn line that the ridges, hips and valleys end on, the roof edge, so they may have been entered there and the roof is bigger by the overhang; move them in by the overhang, or leave them when the sheet says the line is the wall; where no roof line tells, `detail` says so and gives both readings of a line outside them; `actual` is the share of their eave lines on drawn lines when it is under `threshold`), `overhang_off_drawing` (instead of it: the walls stand right and the roof edge is drawn at another distance than their overhang, both in `detail`: correct the overhang), `roof_lines_on_drawing` per kind (ridge, hip, valley; length-weighted share, `lines`, `below`) and `roof_line_on_drawing` for each line under the threshold (`a`, `b` in m), `drawing_not_checked` (`reason`: no_sheet, sheet_not_attached, sheet_unreadable (`detail` says so when the page does not exist, with the pages the PDF has), file_truncated (the PDF is cut off before its end, so nothing is measured on it: no fault of the roof; ask the user for the whole file), no_vector_lines, roof_off_sheet, not_calculated, too_many_sheets for a roof plan past the first 4, out_of_range for a sheet out of range, no_file_name for a sheet whose file name in the job file was only control characters, files_unreadable when the job's files cannot be listed, evidence_over_limit). evidence: `evidence_reading` per reading (`expected`: the drawing's value, `actual`: the calculation's, `difference` = actual − expected, `tolerance`, `unit`, `unsure`; cannot_check reasons target_missing, not_calculated, no_pitch_group, gable_wall, out_of_range), `evidence_missing`, `evidence_over_limit` (a job file with more than 50 sheets or 500 readings: none is read; record the evidence again with set_evidence). process (jobs with evidence): `sheet_not_attached`, `job_data_missing`, `notes_empty`, `files_not_listed` (cannot_check, reason files_unreadable: the job's files cannot be listed; list_files says why). `status` is the worst item, `counts` per status and the unsure readings. An ok on the drawing items is not a proof: any drawn line along a roof line counts (tile hatching); look at view_drawing with `overlay` too. A floor plan draws no ridges, hips or valleys: checked against one, the `roof_line_on_drawing` and `roof_lines_on_drawing` warnings are no fault of the roof; give a roof plan as `sheet`, or leave them and say so in the check's notes. Every other warning is yours to resolve: fix the roof or a reading you entered wrong, at most two rounds, then tell the user what is still open; never bend the roof or a reading to make an item pass.",
        "inputSchema": schema(json!({
            "id": id_prop(),
            "sheet": {
                "type": "object",
                "description": "A roof plan to check against instead of the evidence's (a job drawn by hand, or before set_evidence): either the attached `file` or a `path`, not both, `page` from 0, the measured `scale` and the sheet point (mm) of the model's (0, 0) as `origin`.",
                "properties": {
                    "file": { "type": "string" },
                    "path": { "type": "string" },
                    "page": { "type": "integer" },
                    "scale": { "type": "number" },
                    "origin": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 },
                },
                "required": ["scale", "origin"]
            },
        }), &["id"]),
    })
}

/// Records the queries of a first pass of the check (the shares asked do
/// not depend on the answers), answering 0.
#[derive(Default)]
struct Recorder(RefCell<Vec<Query>>);

impl DrawnLines for Recorder {
    fn share(&self, a: [f64; 2], b: [f64; 2], tol_mm: f64) -> f64 {
        self.0.borrow_mut().push((a, b, tol_mm));
        0.0
    }
}

/// Answers the shares read in the worker, in the order they were asked.
struct Replay {
    shares: Vec<f64>,
    next: Cell<usize>,
    page_mm: Option<[f64; 2]>,
}

impl DrawnLines for Replay {
    fn share(&self, _: [f64; 2], _: [f64; 2], _: f64) -> f64 {
        let i = self.next.get();
        self.next.set(i + 1);
        self.shares.get(i).copied().unwrap_or(0.0)
    }

    fn page_mm(&self) -> Option<[f64; 2]> {
        self.page_mm
    }
}

/// The drawn lines of a page as the check reads them, sorted so that a share
/// looks only at the lines that can lie along it: the check asks thousands
/// of them, and a page has up to a million lines (REV2-3).
pub(crate) struct PageLines(Vec<Row>);

/// The lines of a page that run one way, to half of [`ROW_DEG`].
struct Row {
    /// The normal of that way, and its angle in degrees.
    normal: [f64; 2],
    deg: f64,
    /// Half of its longest line, mm.
    reach: f64,
    /// By the place of the line's middle along the normal, mm.
    lines: Vec<(f64, tectora_drawing::Segment)>,
}

/// How far the ways of two rows lie apart, degrees.
const ROW_DEG: f64 = 0.25;
/// More than a line may be turned to one it lies along
/// ([`tectora_drawing::PageContent::drawn_share`]: 1.5), and half a row.
const TURN_DEG: f64 = 1.7;

impl PageLines {
    pub(crate) fn new(segments: &[tectora_drawing::Segment]) -> Self {
        let rows = (180.0 / ROW_DEG) as usize;
        let mut out: Vec<Row> = (0..rows)
            .map(|i| {
                let deg = i as f64 * ROW_DEG;
                let (sin, cos) = deg.to_radians().sin_cos();
                Row {
                    normal: [-sin, cos],
                    deg,
                    reach: 0.0,
                    lines: Vec::new(),
                }
            })
            .collect();
        for s in segments {
            let row = (s.angle_deg() / ROW_DEG).round();
            if !row.is_finite() {
                continue;
            }
            let row = &mut out[row as usize % rows];
            let mid = [(s.a[0] + s.b[0]) / 2.0, (s.a[1] + s.b[1]) / 2.0];
            row.reach = row.reach.max(s.length() / 2.0);
            row.lines.push((row.place(mid), *s));
        }
        out.retain(|r| !r.lines.is_empty());
        for r in &mut out {
            r.lines.sort_by(|p, q| p.0.total_cmp(&q.0));
        }
        PageLines(out)
    }
}

impl Row {
    fn place(&self, p: [f64; 2]) -> f64 {
        p[0] * self.normal[0] + p[1] * self.normal[1]
    }
}

impl DrawnLines for PageLines {
    fn share(&self, a: [f64; 2], b: [f64; 2], tol_mm: f64) -> f64 {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len = dx.hypot(dy);
        if !len.is_finite() || len <= 0.0 {
            return 0.0;
        }
        let deg = dy.atan2(dx).to_degrees();
        let mut near = tectora_drawing::PageContent::default();
        for row in &self.0 {
            let turn = (row.deg - deg).rem_euclid(180.0);
            if turn.min(180.0 - turn) > TURN_DEG {
                continue;
            }
            // The middle of a line along it lies at most half a line past
            // its ends.
            let past = [dx / len * row.reach, dy / len * row.reach];
            let from = row.place([a[0] - past[0], a[1] - past[1]]);
            let to = row.place([b[0] + past[0], b[1] + past[1]]);
            let (lo, hi) = (from.min(to) - tol_mm - 1e-6, from.max(to) + tol_mm + 1e-6);
            let first = row.lines.partition_point(|l| l.0 < lo);
            let found = row.lines[first..].iter().take_while(|l| l.0 <= hi);
            near.segments.extend(found.map(|l| l.1));
        }
        near.drawn_share(a, b, tol_mm)
    }
}

/// A sheet to check against: where its file is, or why it cannot be read.
struct Source {
    index: usize,
    fit: SheetFit,
    file: Option<String>,
    path: Result<(PathBuf, usize), &'static str>,
}

fn finite_pair(v: &Value) -> Option<[f64; 2]> {
    let a = v.as_array().filter(|a| a.len() == 2)?;
    let p = [a[0].as_f64()?, a[1].as_f64()?];
    p.iter()
        .all(|x| x.is_finite() && x.abs() <= tectora_core::model::MAX_ABS_VALUE)
        .then_some(p)
}

impl Server {
    pub(crate) fn set_evidence(&self, args: &Value) -> ToolResult {
        let summary = arg_str(args, "summary")?;
        let (id, before) = self.load(args)?;
        require(args, &["readings"])?;
        check_evidence_items(args, &before)?;
        check_sheet_points(args)?;
        let input: EvidenceInput = serde_json::from_value(without_nulls(&whole_numbers(&json!({
            "sheets": given(args, "sheets").unwrap_or(&json!([])),
            "readings": args["readings"],
        }))))
        .map_err(|e| format!("evidence: {e}; nothing was changed"))?;
        let mut p = before.clone();
        tectora_core::edit::evidence::set_evidence(&mut p, &input)?;
        let loose = |r: &tectora_core::model::Reading| r.at_sheet_mm.is_some() && r.sheet.is_none();
        if let Some(i) = (p.evidence.iter().flat_map(|e| &e.readings)).position(loose) {
            return Err(format!(
                "`readings[{i}].at_sheet_mm` is a place on a sheet: give its `sheet` too, or leave the place out; nothing was changed ({})",
                tectora_core::edit::evidence::EVIDENCE_SHEET
            ));
        }
        self.check_sheet_pages(&id, &p)?;
        let mut out = self.commit(Some(&id), Some(&before), &p, summary)?;
        let ev = p.evidence.clone().unwrap_or_default();
        out["evidence"] = json!({
            "sheets": ev.sheets.len(),
            "readings": ev.readings.len(),
            "unsure": ev.unsure(),
        });
        let unused: Vec<String> = (input.readings.iter().enumerate())
            .flat_map(|(i, r)| {
                let places = tectora_core::edit::evidence::unread_places(r.kind);
                not_used(&args["readings"][i], &format!("readings[{i}]"), places)
            })
            .collect();
        not_used_into(&mut out, &unused, "the `kind` of its reading");
        let cut = input.cuts();
        if !cut.is_empty() {
            out["cut"] = json!(cut);
        }
        // Only files that could be listed are called missing (ERR-003).
        let listed = self.store.try_attachments(&id);
        let attached: Vec<String> = listed
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|a| tectora_core::nfc::nfc(&a.name).into_owned())
            .collect();
        let missing: Vec<&str> = ev
            .sheets
            .iter()
            .map(|s| s.file.as_str())
            .filter(|f| !attached.iter().any(|a| a == f))
            .collect();
        if let Err(e) = &listed
            && !ev.sheets.is_empty()
        {
            let note = out["note"].as_str().unwrap_or("Saved.").to_string();
            out["note"] = json!(format!(
                "{note} The job's files could not be listed ({e}), so check_roof cannot read the sheets; tell the user (list_files gives the reason)."
            ));
        } else if !missing.is_empty() {
            let note = out["note"].as_str().unwrap_or("Saved.").to_string();
            out["note"] = json!(format!(
                "{note} Not attached to the job yet: {}; attach them with attach_file so the user and check_roof can read them.",
                missing.join(", ")
            ));
            // Every file has a page 0.
            let later: Vec<String> = (ev.sheets.iter().enumerate())
                .filter(|(_, s)| s.page > 0 && missing.contains(&s.file.as_str()))
                .map(|(i, _)| format!("`sheets[{i}]`"))
                .collect();
            if !later.is_empty() {
                let note = out["note"].as_str().unwrap_or_default().to_string();
                out["note"] = json!(format!(
                    "{note} A page is checked once its file is attached: call set_evidence again then for {}.",
                    later.join(", ")
                ));
            }
        }
        Ok(out)
    }

    pub(crate) fn check_roof(&self, args: &Value) -> ToolResult {
        let (id, p) = self.load(args)?;
        // `None` when the job's files cannot be listed (ERR-003).
        let listed = self.store.try_attachments(&id).ok();
        let attachments = listed.as_deref();
        let sources = match given(args, "sheet") {
            Some(sheet) => vec![self.given_sheet(&id, &p, attachments, sheet)?],
            None => self.registered_sheets(&id, &p, attachments),
        };
        self.live(
            "comparing",
            Some(&p.name),
            format!("Checking “{}”", p.name),
            Some(&id),
        );
        let roofs = self.roof_of(&p).ok_or_else(|| CommandError {
            code: tectora_core::work::CODE,
            detail: tectora_core::work::TOO_COMPLEX.into(),
        });
        // First pass: the shares the check asks of each sheet.
        let recorders: Vec<Recorder> = sources.iter().map(|_| Recorder::default()).collect();
        let first: Vec<(usize, SheetFit, SheetLines)> = sources
            .iter()
            .zip(&recorders)
            .map(|(s, r)| (s.index, s.fit, sheet_lines(s, r)))
            .collect();
        let _ = tectora_core::roofcheck::run_listed(&p, &roofs, attachments, &first, "no_sheet");
        // The shares of every sheet, read in one capped worker: one time
        // budget for the whole call, each file and page read once (BUG-1).
        let queries: Vec<Vec<Query>> = recorders.iter().map(|r| r.0.borrow().clone()).collect();
        let read = self.sheets_shares(&sources, &queries);
        let second: Vec<(usize, SheetFit, SheetLines)> = sources
            .iter()
            .zip(&read)
            .map(|(s, r)| {
                let lines = match r {
                    Ok(replay) => SheetLines::Lines(replay as &dyn DrawnLines),
                    Err(unread) => SheetLines::Unavailable(unread.reason),
                };
                (s.index, s.fit, lines)
            })
            .collect();
        let answer =
            tectora_core::roofcheck::run_listed(&p, &roofs, attachments, &second, "no_sheet");
        let mut v = serde_json::to_value(answer).map_err(|e| e.to_string())?;
        v["id"] = json!(id);
        say_why_unread(&mut v, &sources, &read);
        // A sheet given here may not be in the evidence: name its file.
        if let Some(list) = v["checked"]["sheets"].as_array_mut() {
            for (entry, s) in list.iter_mut().zip(&sources) {
                if entry.get("file").is_none_or(Value::is_null)
                    && let Some(f) = &s.file
                {
                    entry["file"] = json!(f);
                }
            }
        }
        Ok(v)
    }

    /// Refuses a sheet of `p`'s evidence whose page its attached PDF does not
    /// have, and a reading placed outside that page. A file that cannot be
    /// opened (missing, no PDF, damaged, cut off) is not judged here:
    /// `check_roof` says so (`sheet_unreadable`, `file_truncated`).
    fn check_sheet_pages(&self, id: &str, p: &tectora_core::Project) -> Result<(), String> {
        let Some(ev) = &p.evidence else {
            return Ok(());
        };
        let placed =
            |i: usize| (ev.readings.iter()).any(|r| r.sheet == Some(i) && r.at_sheet_mm.is_some());
        // Every file has a page 0.
        let mut asked: Vec<(usize, PathBuf)> = (ev.sheets.iter().enumerate())
            .filter(|(i, s)| s.page > 0 || placed(*i))
            .filter_map(|(i, s)| Some((i, self.store.attachment_path(id, &s.file).ok()?)))
            .collect();
        // The pages of a file side by side: the worker keeps one file open.
        asked.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
        if asked.is_empty() {
            return Ok(());
        }
        let pages: Vec<Value> = (asked.iter())
            .map(|(i, f)| json!({ "path": f.display().to_string(), "page": ev.sheets[*i].page, "measure": true }))
            .collect();
        let Ok(answer) = self.run_sheet_worker(&json!({ "pages": pages })) else {
            return Ok(());
        };
        let mut size: Vec<Option<[f64; 2]>> = vec![None; ev.sheets.len()];
        for (k, (i, _)) in asked.iter().enumerate() {
            let got = &answer["pages"][k];
            let s = &ev.sheets[*i];
            if let Some(n) = got["page_count"].as_u64()
                && u64::from(s.page) >= n
            {
                return Err(format!(
                    "`sheets[{i}]`: {}; nothing was changed ({})",
                    no_such_page(s.page.into(), &s.file, n),
                    tectora_core::edit::evidence::OUT_OF_RANGE
                ));
            }
            size[*i] = got.get("page_mm").and_then(finite_pair);
        }
        for (i, r) in ev.readings.iter().enumerate() {
            let (Some(sheet), Some([x, y])) = (r.sheet, r.at_sheet_mm) else {
                continue;
            };
            let Some([w, h]) = size.get(sheet).copied().flatten() else {
                continue;
            };
            let s = &ev.sheets[sheet];
            if let Some(why) = off_the_page([x, y], [w, h], s.page.into(), &s.file) {
                return Err(format!(
                    "`readings[{i}].at_sheet_mm` {why}; nothing was changed ({})",
                    tectora_core::edit::evidence::OUT_OF_RANGE
                ));
            }
        }
        Ok(())
    }

    /// Refuses the place `at` of a finding of the open check `check_id`
    /// outside the page of its attached drawing, as [`Self::check_sheet_pages`]
    /// does for a reading. A file that is not attached or cannot be opened is
    /// not judged.
    pub(crate) fn check_finding_place(
        &self,
        check_id: &str,
        file: &str,
        page: u64,
        at: [f64; 2],
    ) -> Result<(), String> {
        let path = (self.store.find_check(check_id))
            .and_then(|id| self.store.attachment_path(&id, file).ok());
        let Some(path) = path else {
            return Ok(());
        };
        let ask = json!({ "path": path.display().to_string(), "page": page, "measure": true });
        let Ok(answer) = self.run_sheet_worker(&json!({ "pages": [ask] })) else {
            return Ok(());
        };
        let size = answer["pages"][0].get("page_mm").and_then(finite_pair);
        match size.and_then(|size| off_the_page(at, size, page, file)) {
            Some(why) => Err(format!(
                "out_of_range: `drawing.at_sheet_mm` {why}; nothing was saved"
            )),
            None => Ok(()),
        }
    }

    /// The evidence's roof plans with a scale and an origin.
    fn registered_sheets(
        &self,
        id: &str,
        p: &tectora_core::Project,
        attachments: Option<&[tectora_core::store::Attachment]>,
    ) -> Vec<Source> {
        let sheets = p.evidence.as_ref().map_or(&[][..], |e| e.sheets.as_slice());
        tectora_core::roofcheck::drawing::registered_roof_plans(p)
            .into_iter()
            .filter_map(|(index, fit)| {
                let s = sheets.get(index)?;
                let attached = attachments.map(|list| {
                    list.iter()
                        .any(|a| tectora_core::nfc::nfc(&a.name) == tectora_core::nfc::nfc(&s.file))
                });
                let path = if attached.is_none() {
                    Err("files_unreadable")
                } else if attached == Some(true) {
                    self.store
                        .attachment_path(id, &s.file)
                        .map(|p| (p, s.page as usize))
                        .map_err(|_| "sheet_unreadable")
                } else {
                    Err("sheet_not_attached")
                };
                Some(Source {
                    index,
                    fit,
                    file: Some(s.file.clone()),
                    path,
                })
            })
            .collect()
    }

    /// The `sheet` argument: an attached `file` or a readable `path`, with
    /// its scale and origin.
    fn given_sheet(
        &self,
        id: &str,
        p: &tectora_core::Project,
        attachments: Option<&[tectora_core::store::Attachment]>,
        sheet: &Value,
    ) -> Result<Source, String> {
        require(sheet, &["scale", "origin"]).map_err(|e| format!("`sheet`: {e}"))?;
        let scale = sheet["scale"]
            .as_f64()
            .filter(|s| s.is_finite() && (1.0..=10_000.0).contains(s))
            .ok_or("`sheet.scale` must be the plot scale denominator, 1 to 10000")?;
        let origin = sheet
            .get("origin")
            .and_then(finite_pair)
            .ok_or("`sheet.origin` must be [x, y] in sheet mm, within ±100000")?;
        let page: usize = given(sheet, "page").map_or(Ok(0), |v| {
            let max = tectora_core::model::MAX_SHEET_PAGE;
            whole("sheet.page", v, 0, max.into())
        })?;
        let file = sheet.get("file").and_then(Value::as_str);
        let path = sheet.get("path").and_then(Value::as_str);
        let (path, name) = match (file, path) {
            (Some(f), None) => {
                let Some(attachments) = attachments else {
                    return Err(format!(
                        "the files of job `{id}` could not be listed (list_files gives the reason); pass `path` or tell the user"
                    ));
                };
                let attached = attachments
                    .iter()
                    .any(|a| tectora_core::nfc::nfc(&a.name) == tectora_core::nfc::nfc(f));
                if !attached {
                    return Err(format!(
                        "`{}` is not attached to job `{id}`; attach it with attach_file or pass `path`",
                        tectora_core::edit::clean_line(f, 80)
                    ));
                }
                (
                    self.store
                        .attachment_path(id, f)
                        .map_err(crate::present::coded_file)?,
                    f.to_string(),
                )
            }
            (None, Some(path)) => {
                let path = PathBuf::from(path);
                self.readable_path(&path, "read_drawing")?;
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                (path, name)
            }
            (Some(_), Some(_)) => {
                return Err(
                    "`sheet`: give either `path`, or `file` (an attached drawing), not both".into(),
                );
            }
            (None, None) => {
                return Err("`sheet` needs `file` (an attached drawing) or `path`".into());
            }
        };
        // The evidence's sheet of this file and page, if it has one.
        let sheets = p.evidence.as_ref().map_or(&[][..], |e| e.sheets.as_slice());
        let index = sheets
            .iter()
            .position(|s| {
                tectora_core::nfc::nfc(&s.file) == tectora_core::nfc::nfc(&name)
                    && s.page as usize == page
            })
            .unwrap_or(sheets.len());
        Ok(Source {
            index,
            fit: SheetFit {
                scale,
                origin_sheet_mm: origin,
            },
            file: Some(name),
            path: Ok((path, page)),
        })
    }

    /// The shares of each source's `queries` (and its page size), read in
    /// one drawing worker with one time budget: the sources grouped by
    /// file and page, so a page shared by several sheets is read once.
    /// The reason code for a source whose sheet gives none.
    fn sheets_shares(
        &self,
        sources: &[Source],
        queries: &[Vec<Query>],
    ) -> Vec<Result<Replay, Unread>> {
        // The distinct pages, and for each source its page and offset there.
        let mut pages: Vec<(PathBuf, usize, Vec<Query>)> = Vec::new();
        let mut slot: Vec<Result<(usize, usize, usize), Unread>> = Vec::new();
        for (s, q) in sources.iter().zip(queries) {
            slot.push(s.path.clone().map_err(Unread::because).map(|(path, page)| {
                let k = match pages.iter().position(|(p, n, _)| *p == path && *n == page) {
                    Some(k) => k,
                    None => {
                        pages.push((path, page, Vec::new()));
                        pages.len() - 1
                    }
                };
                let at = pages[k].2.len();
                pages[k].2.extend_from_slice(q);
                (k, at, q.len())
            }));
        }
        let answers: Vec<PageAnswer> = if pages.is_empty() {
            Vec::new()
        } else {
            // The pages of a file side by side: the worker keeps one file
            // open at a time.
            let mut order: Vec<usize> = (0..pages.len()).collect();
            order.sort_by(|&a, &b| pages[a].0.cmp(&pages[b].0));
            let args = json!({
                "pages": order.iter().map(|&k| &pages[k]).map(|(path, page, q)| json!({
                    "path": path.display().to_string(),
                    "page": page,
                    "queries": q.iter().map(|(a, b, t)| [a[0], a[1], b[0], b[1], *t]).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            });
            match self.run_sheet_worker(&args) {
                Ok(answer) => {
                    let mut got = vec![Err(Unread::SHEET); pages.len()];
                    for (sent, &k) in order.iter().enumerate() {
                        got[k] = page_answer(answer["pages"].get(sent));
                    }
                    got
                }
                // Out of time or memory, or broken: no page was read.
                Err(_) => vec![Err(Unread::SHEET); pages.len()],
            }
        };
        slot.into_iter()
            .map(|s| {
                let (k, at, n) = s?;
                let (shares, page_mm) = answers.get(k).cloned().unwrap_or(Err(Unread::SHEET))?;
                Ok(Replay {
                    shares: shares
                        .get(at..at + n)
                        .map_or_else(Vec::new, <[f64]>::to_vec),
                    next: Cell::new(0),
                    page_mm,
                })
            })
            .collect()
    }

    /// [`SHEET_SHARES`] in this process: opens each file once (the paths
    /// were checked by the server that asked) and answers the shares and
    /// the size of each page.
    pub(crate) fn sheet_shares_here(&self, args: &Value) -> ToolResult {
        let max = tectora_drawing::MAX_PDF_BYTES as u64;
        let unreadable = "sheet_unreadable";
        let open = |path: &str| {
            let file = tectora_core::store::open_regular(std::path::Path::new(path), max)
                .map_err(|_| unreadable)?;
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(&mut std::io::Read::take(file, max + 1), &mut bytes)
                .map_err(|_| unreadable)?;
            if bytes.len() as u64 > max {
                return Err(unreadable);
            }
            tectora_drawing::Drawing::open(bytes).map_err(|e| match e {
                tectora_drawing::DrawingError::CutOff => CUT_OFF,
                _ => unreadable,
            })
        };
        let pages = args["pages"].as_array().map_or(&[][..], Vec::as_slice);
        // The file read last, kept for its next pages (the server groups
        // the pages of a file together).
        let mut current: Option<(String, Result<tectora_drawing::Drawing, &str>)> = None;
        let mut out = Vec::with_capacity(pages.len());
        for p in pages {
            let path = p.get("path").and_then(Value::as_str).unwrap_or("");
            let page = p.get("page").and_then(Value::as_u64).unwrap_or(0) as usize;
            if current.as_ref().is_none_or(|(c, _)| c != path) {
                // The previous file is freed before the next is read.
                drop(current.take());
                current = Some((path.to_string(), open(path)));
            }
            let drawing = match &current {
                Some((_, Ok(d))) => d,
                Some((_, Err(why))) => {
                    out.push(json!({ "unavailable": why }));
                    continue;
                }
                None => continue,
            };
            // What is left of a file cut off before its end may lack any
            // line (or page): nothing is measured on it (PAR-012).
            if drawing.is_truncated() {
                out.push(json!({ "unavailable": FILE_TRUNCATED }));
                continue;
            }
            // Asked by `set_evidence`: only the pages and this one's size.
            if p["measure"] == true {
                let mut told = json!({ "page_count": drawing.page_count() });
                if let Ok((w, h)) = drawing.page_size_mm(page) {
                    told["page_mm"] = json!([w, h]);
                }
                out.push(told);
                continue;
            }
            if page >= drawing.page_count() {
                out.push(json!({
                    "unavailable": "sheet_unreadable",
                    "page_count": drawing.page_count(),
                }));
                continue;
            }
            // The size first: a page without a usable one is not read
            // (`INP-004`).
            let sized = drawing.page_size_mm(page);
            let Ok(((w, h), content)) = sized.and_then(|size| Ok((size, drawing.content(page)?)))
            else {
                out.push(json!({ "unavailable": "sheet_unreadable" }));
                continue;
            };
            if content.segments.is_empty() {
                out.push(json!({ "unavailable": "no_vector_lines" }));
                continue;
            }
            let lines = PageLines::new(&content.segments);
            let shares: Vec<f64> = p["queries"]
                .as_array()
                .map_or(&[][..], Vec::as_slice)
                .iter()
                .map(|q| {
                    let n: Vec<f64> = q
                        .as_array()
                        .map_or(&[][..], Vec::as_slice)
                        .iter()
                        .filter_map(Value::as_f64)
                        .collect();
                    match n[..] {
                        [ax, ay, bx, by, t] if n.iter().all(|x| x.is_finite()) => {
                            lines.share([ax, ay], [bx, by], t)
                        }
                        _ => 0.0,
                    }
                })
                .collect();
            out.push(json!({ "shares": shares, "page_mm": [w, h] }));
        }
        Ok(json!({ "pages": out }))
    }
}

/// A whole number of an evidence item: its key, its bounds and the code
/// of its refusal.
type WholeField = (&'static str, i64, u64, &'static str);

/// The whole numbers and the required values of `set_evidence`'s lists, told
/// with the item's place, the value, the tool's own bounds and its code before the lists are
/// read as a whole (PAR-008, PAR-009). Whether a sheet, part or wall exists
/// is the core's to say.
fn check_evidence_items(args: &Value, job: &Project) -> Result<(), String> {
    use tectora_core::edit::evidence::{EVIDENCE_SHEET, EVIDENCE_TARGET, OUT_OF_RANGE};
    use tectora_core::model::{MAX_READING_ID, MAX_SHEET_PAGE};
    let sheet = [("page", 0, MAX_SHEET_PAGE.into(), OUT_OF_RANGE)];
    let reading = [
        ("id", 1, MAX_READING_ID.into(), OUT_OF_RANGE),
        ("sheet", 0, MAX_INDEX, EVIDENCE_SHEET),
        ("part", 0, MAX_INDEX, EVIDENCE_TARGET),
        ("wall", 0, MAX_INDEX, EVIDENCE_TARGET),
    ];
    let lists: [(&str, [&str; 2], &[WholeField]); 2] = [
        ("sheets", ["file", "role"], &sheet),
        ("readings", ["kind", "value"], &reading),
    ];
    for (list, required, numbers) in lists {
        let items = given(args, list).and_then(Value::as_array);
        for (i, item) in items.into_iter().flatten().enumerate() {
            for key in required {
                arg(item, key).map_err(|e| at_item(list, i, e))?;
            }
            for (key, min, max, code) in numbers {
                if let Some(v) = given(item, key) {
                    // Past every index: told with what there is.
                    if *max == MAX_INDEX && v.as_f64().is_some_and(|n| n > MAX_INDEX as f64) {
                        let there = match *key {
                            "sheet" => format!("{} sheets are given", count(args, "sheets")),
                            "part" => format!("the job has {} parts", job.parts.len()),
                            _ => "its part has no such wall".into(),
                        };
                        let e = format!("`{key}` {} does not exist: {there} ({code})", shown(v));
                        return Err(at_item(list, i, e));
                    }
                    whole::<u64>(key, v, *min, *max)
                        .map_err(|e| at_item(list, i, format!("{e} ({code})")))?;
                }
            }
        }
    }
    Ok(())
}

/// The items of the list `key` of the call.
fn count(args: &Value, key: &str) -> usize {
    args[key].as_array().map_or(0, Vec::len)
}

/// Refuses a sheet point of `set_evidence`'s lists that is not two numbers;
/// null inside a pair is no left-out argument (PAR-007, PAR-008). How large
/// they may be is the core's to say.
fn check_sheet_points(args: &Value) -> Result<(), String> {
    for (list, key) in [("sheets", "origin_sheet_mm"), ("readings", "at_sheet_mm")] {
        let items = given(args, list).and_then(Value::as_array);
        for (i, item) in items.into_iter().flatten().enumerate() {
            let Some(v) = given(item, key) else { continue };
            let pair = v.as_array().filter(|a| a.len() == 2);
            if !pair.is_some_and(|a| a.iter().all(Value::is_number)) {
                return Err(format!(
                    "`{list}[{i}].{key}` must be [x, y]: two numbers, not {}; nothing was changed ({})",
                    shown(v),
                    tectora_core::edit::evidence::OUT_OF_RANGE
                ));
            }
        }
    }
    Ok(())
}

/// Why a sheet gives no lines: the reason code, and the pages its PDF has
/// when the one asked for is not among them.
#[derive(Debug, Clone, Copy)]
struct Unread {
    reason: &'static str,
    page_count: Option<u64>,
    /// The file is cut off or damaged before its first page.
    cut_off: bool,
}

/// The worker's word for [`Unread::cut_off`].
const CUT_OFF: &str = "cut_off";

impl Unread {
    const SHEET: Unread = Unread::because("sheet_unreadable");

    const fn because(reason: &'static str) -> Unread {
        Unread {
            reason,
            page_count: None,
            cut_off: false,
        }
    }
}

/// Why the place `at` cannot be on page `page` of `file`, `w` x `h` mm large:
/// "[5000, 205] is outside its sheet: …". None on the page or just beside it.
fn off_the_page(at: [f64; 2], [w, h]: [f64; 2], page: u64, file: &str) -> Option<String> {
    let on = |v: f64, max: f64| (-OFF_PAGE_MM..=max + OFF_PAGE_MM).contains(&v);
    let [x, y] = at;
    (!(on(x, w) && on(y, h))).then(|| {
        format!(
            "[{x}, {y}] is outside its sheet: page {page} of `{file}` is {w:.0} x {h:.0} mm, measured from its top left corner"
        )
    })
}

/// "page 7 does not exist: `house.pdf` has 1 page, counted from 0".
fn no_such_page(page: u64, file: &str, count: u64) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("page {page} does not exist: `{file}` has {count} page{plural}, counted from 0")
}

/// Says in the `detail` of `check_roof`'s answer `v` why a sheet was not
/// read: its PDF does not have the page (one recorded before its file was
/// attached, or a file replaced since), or is cut off before its end.
fn say_why_unread(v: &mut Value, sources: &[Source], read: &[Result<Replay, Unread>]) {
    let Some(items) = v["items"].as_array_mut() else {
        return;
    };
    for (s, r) in sources.iter().zip(read) {
        let (Ok((_, page)), Err(unread)) = (&s.path, r) else {
            continue;
        };
        let file = s.file.as_deref().unwrap_or_default();
        let why = match unread.page_count {
            Some(count) => no_such_page(*page as u64, file, count),
            None if unread.reason == FILE_TRUNCATED => format!(
                "`{file}` is cut off before its end, so drawn lines may be missing and nothing was measured on it; ask the user for the whole file"
            ),
            None if unread.cut_off => format!(
                "`{file}` is cut off or damaged before its first page, so it cannot be read; ask the user for the whole file"
            ),
            None => continue,
        };
        for i in items.iter_mut().filter(|i| {
            i["code"] == "drawing_not_checked"
                && i["reason"] == unread.reason
                && i["target"]["sheet"] == s.index
        }) {
            i["detail"] = json!(why);
        }
    }
}

/// One page of the worker's answer: its shares and size (mm), or why it
/// gives none.
type PageAnswer = Result<(Vec<f64>, Option<[f64; 2]>), Unread>;

/// [`PageAnswer`] of the worker's JSON for one page.
fn page_answer(a: Option<&Value>) -> PageAnswer {
    let a = a.ok_or(Unread::SHEET)?;
    if let Some(reason) = a.get("unavailable").and_then(Value::as_str) {
        return Err(match reason {
            "no_vector_lines" => Unread::because("no_vector_lines"),
            FILE_TRUNCATED => Unread::because(FILE_TRUNCATED),
            CUT_OFF => Unread {
                cut_off: true,
                ..Unread::SHEET
            },
            _ => Unread {
                page_count: a["page_count"].as_u64(),
                ..Unread::SHEET
            },
        });
    }
    let shares = a["shares"]
        .as_array()
        .ok_or(Unread::SHEET)?
        .iter()
        .map(|s| s.as_f64().filter(|x| x.is_finite()).unwrap_or(0.0))
        .collect();
    let page_mm = a.get("page_mm").and_then(finite_pair);
    Ok((shares, page_mm))
}

/// The lines of the first pass: the recorder for a sheet that can be read,
/// else the reason it cannot.
fn sheet_lines<'a>(s: &Source, r: &'a Recorder) -> SheetLines<'a> {
    match &s.path {
        Ok(_) => SheetLines::Lines(r),
        Err(reason) => SheetLines::Unavailable(reason),
    }
}
