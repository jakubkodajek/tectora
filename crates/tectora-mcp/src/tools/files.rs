//! The attached files and the job bundles.

use std::path::PathBuf;

use serde_json::{Value, json};
use tectora_core::{Project, bundle};

use crate::Server;
use crate::args::arg_str;
use crate::present::status_name;
use crate::server::{ToolResult, same_folder};
use crate::tools::{id_prop, schema, summary_prop};

/// What `export_job` tells the AI about a job whose stored result is
/// Tectora's recalculation of the offer's: the bundle carries the
/// recalculated figures, the offer's own stay in this library, and
/// `restore_offer_result` is the way to send them (audit 2026-11-23
/// ERR-1104).
pub(crate) fn export_recalculated_note(
    project: &Project,
    r: &tectora_core::store::Recalculation,
) -> String {
    let fresh = project
        .result_snapshot
        .as_ref()
        .map_or(0.0, |s| s.roof_area);
    let offer = r
        .differences
        .iter()
        .find(|d| d.key == "roof_area")
        .map_or(fresh, |d| d.stored);
    format!(
        "The bundle carries the recalculated result (Tectora {}, {fresh:.2} m2). \
         The offer's own figures (Tectora {}, {offer:.2} m2) stay in this library only; \
         to send them, call restore_offer_result first (with the user's go) and export again. \
         Tell the user which figures the colleague gets.",
        r.to, r.from
    )
}

pub(crate) fn list_files_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "list_files",
        "description": "Files attached to a job (drawings, photos), with their paths on this computer.",
        "inputSchema": schema(json!({ "id": id }), &["id"]),
    })
}

pub(crate) fn attach_file_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "attach_file",
        "description": "Attach a file from this computer (e.g. the technical drawing the roof was made from) to a job. Only a regular file up to 256 MB of a drawing, photo or document type (pdf, png, jpg, jpeg, webp, gif, bmp, tif, tiff, heic, svg, txt, csv, dxf, dwg, xlsx, xls, ods, docx, doc, odt). Attach only files the user gave you for this job; the reply names the folder the file came from.",
        "inputSchema": schema(json!({ "id": id, "path": { "type": "string", "description": "Absolute path of the file. A file outside the jobs folder and the drawings inbox is refused until the user allows it in the app." }, "summary": summary_prop() }), &["id", "path", "summary"]),
    })
}

pub(crate) fn remove_file_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "remove_file",
        "description": "Remove an attached file from a job. It goes to the library's trash (kept 30 days): restore_project with the returned `trash.entry` brings it back.",
        "inputSchema": schema(json!({ "id": id, "name": { "type": "string" }, "summary": summary_prop() }), &["id", "name", "summary"]),
    })
}

pub(crate) fn export_job_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "export_job",
        "description": "Write a job to a .tectorajob file (project, attached files, history and a plan preview in one ZIP) in the `exports` folder of the job library. The file is named after the job (or `name`); an existing file is never replaced. Returns the path to give the user, the job's `status` and `roof_state` (as calc's), and a `note` when the job is unfinished (no building, a roof not calculated). When the job's stored result is Tectora's recalculation of an offer's, a `note` names the recalculated figures the bundle carries and the offer's own that stay in this library (restore_offer_result first to send those); tell the user.",
        "inputSchema": schema(json!({
            "id": id,
            "name": { "type": "string", "description": "File name without folder, e.g. \"Novak-strecha\", at most 100 bytes (about 50 to 100 characters with accents: č, ž, ü take two bytes); default: the job's id (cut at a `-` to 100 characters)." },
            "summary": summary_prop(),
        }), &["id", "summary"]),
    })
}

pub(crate) fn import_job_tool() -> Value {
    json!({
        "name": "import_job",
        "description": "Add a job from a .tectorajob file, or a .tectora project file from outside the library, as a new design. Returns its `id` and `name`. A bundle whose job (same name and number) is already in the library overwrites nothing: it is added as \"… (2)\" with `copy_of` (that job's id) and a `note`; tell the user. `load_warnings` (only when there is one, code `result_dropped`): the file's stored result for the offer had an impossible date or value and was left out; tell the user to check the roof and store the result again. `roof_trouble`, `warnings` and `input_notices` say what calc would about its roof.",
        "inputSchema": schema(json!({ "path": { "type": "string", "description": "Absolute path of the file. A file outside the jobs folder and the drawings inbox is refused until the user allows it in the app." }, "summary": summary_prop() }), &["path", "summary"]),
    })
}

impl Server {
    pub(crate) fn list_files(&self, args: &Value) -> ToolResult {
        self.load(args).and_then(|(id, _)| {
        // Never the files where a link in the library points (ARCH-602).
        Ok(json!(self
            .store
            .try_attachments(&id)
            .map_err(crate::present::coded_file)?
            .iter()
            .map(|a| json!({
                "name": a.name, "size": a.size, "modified_ms": a.modified_ms,
                "path": self.store.attachment_path(&id, &a.name).map(|p| p.display().to_string()).unwrap_or_default(),
            }))
            .collect::<Vec<_>>()))
    })
    }

    pub(crate) fn attach_file(&self, args: &Value) -> ToolResult {
        let (id, _) = self.load(args)?;
        let summary = arg_str(args, "summary")?;
        let src = PathBuf::from(arg_str(args, "path")?);
        self.readable_path(&src, "attach")?;
        // Drawings, photos and documents only, the rule the app
        // shares (`Store::attach_file`): a path from text in a
        // drawing must not copy a key or a program into a job that
        // is later handed over (ARCH-001, HUNTIO-001).
        let name = self
            .store
            .attach_file_as(&id, &src, &self.client)
            .map_err(crate::present::coded_file)?;
        self.live_follow(
            "attached",
            Some(&name),
            format!("Attached {name}: {summary}"),
            &id,
        );
        let from = src
            .parent()
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        Ok(json!({ "id": id, "name": name, "from": from }))
    }

    pub(crate) fn remove_file(&self, args: &Value) -> ToolResult {
        let (id, _) = self.load(args)?;
        let name = arg_str(args, "name")?;
        let summary = arg_str(args, "summary")?;
        let entry = self
            .store
            .remove_attachment(&id, name, &self.client, summary)
            .map_err(|e| match e.code {
                // The name the client knows, not where the file would be.
                "file_not_found" => format!(
                    "file_not_found: the job has no attached file `{name}`, so nothing was removed; call list_files to see the names"
                ),
                _ => crate::present::coded_file(e),
            })?;
        self.live_follow(
            "removed",
            Some(name),
            format!("Removed {name}: {summary}"),
            &id,
        );
        Ok(json!({ "id": id, "removed": name, "trash": entry }))
    }

    pub(crate) fn export_job(&self, args: &Value) -> ToolResult {
        let (id, project) = self.load(args)?;
        let summary = arg_str(args, "summary")?;
        let name = match args.get("name").and_then(Value::as_str) {
            Some(n) => n.trim().trim_end_matches(".tectorajob").to_string(),
            // The id, cut to the folder's 100 bytes (audit r24 HUNT-2307).
            None => bundle::default_export_name(&id),
        };
        // Asked before the bundle is written, of the same file.
        let recalculated = self
            .store
            .recalculation(&id)
            .map_err(crate::present::coded)?;
        let (path, m) =
            bundle::export_named(&self.store, &id, &name).map_err(crate::present::coded_file)?;
        self.live(
            "exported",
            Some(&path.display().to_string()),
            format!("Exported to {}: {summary}", path.display()),
            Some(&id),
        );
        let mut out = json!({
            "id": id, "path": path.display().to_string(), "manifest": m,
            "status": status_name(&project),
        });
        // An unfinished job may be handed over, but not without a word.
        let mut notes = Vec::new();
        let geos = self.roof_of(&project);
        out["roof_state"] = match &geos {
            Some(geos) => {
                let failed = tectora_core::quantities::parts_without_roof(geos, &project);
                if let Err(why) = tectora_core::export::ready::check(geos, &project) {
                    notes.push(format!(
                        "The job was handed over unfinished: {why}. Tell the user."
                    ));
                }
                json!(tectora_core::quantities::RoofCoverage::of(&project, failed))
            }
            None => Value::Null,
        };
        // The bundle carries no offer figures (owner decision
        // 2026-11-23): the AI must hear what stays behind, as the
        // app's user does (audit 2026-11-23 ERR-1104).
        if let Some(r) = recalculated {
            notes.push(export_recalculated_note(&project, &r));
        }
        if !notes.is_empty() {
            out["note"] = json!(notes.join(" "));
        }
        Ok(out)
    }

    pub(crate) fn import_job(&self, args: &Value) -> ToolResult {
        let path = PathBuf::from(arg_str(args, "path")?);
        let summary = arg_str(args, "summary")?;
        self.readable_path(&path, "import")?;
        let imported =
            bundle::open_path_named(&self.store, &path).map_err(crate::present::coded_file)?;
        let id = imported.id.as_str();
        // A job file of this library is no import: nothing was added. A
        // bundle lying in the jobs folder is one.
        let job_file = (path.extension())
            .is_some_and(|e| e.eq_ignore_ascii_case(tectora_core::store::EXTENSION));
        let here = job_file
            && (path.parent()).is_some_and(|d| same_folder(d, &self.store.dir))
            && path.file_stem().and_then(|s| s.to_str()) == Some(id);
        if here {
            self.live_follow(
                "showing",
                Some(&imported.name),
                format!("Showing “{}”", imported.name),
                id,
            );
            let mut out = json!({
                "id": id,
                "name": imported.name,
                "already_in_library": true,
                "note": "This file is a job of this library already, so nothing was imported or added: work on it by its id. To make a second one, call duplicate_project.",
            });
            self.stored_notes_into(&mut out, id);
            return Ok(out);
        }
        // The job's name in the app's top bar, not the file's path (audit
        // r24 UX-2307).
        self.live_follow(
            "imported",
            Some(&imported.name),
            format!("Imported {}: {summary}", imported.name),
            id,
        );
        let mut out = json!({ "id": id, "name": imported.name });
        // What reading the file left out: the job in the library no longer
        // has it, so no later read says so (INP-003).
        if !imported.load_warnings.is_empty() {
            out["load_warnings"] = json!(imported.load_warnings);
        }
        self.stored_notes_into(&mut out, id);
        // The same job imported again: a copy beside it, nothing
        // overwritten (owner decision 3 of audit r24, UX-2306).
        if let Some(of) = &imported.copy_of {
            out["copy_of"] = json!(of);
            out["note"] = json!(format!(
                "The library already has a job with the same name and number (id `{of}`); nothing was overwritten. This one was added beside it as `{}`. Tell the user, and offer to delete one if it was imported twice by mistake.",
                imported.name
            ));
        }
        Ok(out)
    }
}
