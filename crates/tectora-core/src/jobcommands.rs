//! The library commands of the desktop app that do more than call the store:
//! saving with the write check, new and copied jobs, the files of the Export
//! dialog, the warnings at the start. The Tauri commands
//! (`app/src-tauri/src/lib.rs`) and the browser preview's bridge
//! (`examples/ui_bridge.rs`) both answer with these bodies, so the preview and
//! the end-to-end tests run what the app runs (`PAR-003`).

use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::Project;
use crate::commands::{CommandError, RestoredObjects, check_standard_roof, check_write_stepwise};
use crate::examples::{self, StandardRoof, standard_roof};
use crate::model::{JobInfo, RoofPart};
use crate::settings::Settings;
use crate::store::{
    self, CheckedSave, FileError, RevertedChanges, Store, StoreError, USER_ACTOR, card_outlines,
};

/// What a command answers the UI with when it fails: a stable code, the job
/// it is about and the English text for the details.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JobError {
    pub code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub detail: String,
}

impl JobError {
    fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            id: None,
            detail: detail.into(),
        }
    }
}

impl From<StoreError> for JobError {
    fn from(e: StoreError) -> Self {
        Self {
            code: e.code(),
            id: e.id().map(str::to_string),
            detail: e.to_string(),
        }
    }
}

impl From<FileError> for JobError {
    fn from(e: FileError) -> Self {
        Self {
            code: e.code,
            id: e.id,
            detail: e.detail,
        }
    }
}

impl From<CommandError> for JobError {
    fn from(e: CommandError) -> Self {
        Self::new(e.code, e.detail)
    }
}

type Answer<T> = Result<T, JobError>;

/// Saves `project` as job `id`, or as a new job without one, after the check
/// of a write against the job as it is stored (`commands::check_write`).
/// `steps` are the states the editor went through since it last read or wrote
/// the job, for a save refused as one write (`INP-007`).
pub fn save_project(
    store: &Store,
    id: Option<String>,
    project: &Project,
    restored: Option<RestoredObjects>,
    steps: Option<Vec<Project>>,
) -> Answer<String> {
    // A file that cannot be read now is not judged as a new job (`DATA-002`).
    let before = match &id {
        Some(i) => store.load_to_replace(i)?.0.map(|(p, _)| p),
        None => None,
    };
    let (steps, restored) = (steps.unwrap_or_default(), restored.unwrap_or_default());
    check_write_stepwise(before.as_ref(), &steps, project, &restored)?;
    Ok(store.save(id, project)?)
}

/// Saves the editor's edits of `base` only if the file still holds it
/// (`Store::save_checked`), after the same check over `steps`.
pub fn save_project_checked(
    store: &Store,
    id: &str,
    project: &Project,
    base: &Project,
    restored: Option<RestoredObjects>,
    steps: Option<Vec<Project>>,
) -> Answer<CheckedSave> {
    let (steps, restored) = (steps.unwrap_or_default(), restored.unwrap_or_default());
    check_write_stepwise(Some(base), &steps, project, &restored)?;
    Ok(store.save_checked(id, project, base)?)
}

/// A copy of job `id` is a new variant: draft, no stored result, the same
/// files. With `job` it starts a new job for another customer.
pub fn duplicate_project(
    store: &Store,
    id: &str,
    name: &str,
    job: Option<JobInfo>,
    with_files: Option<bool>,
) -> Answer<String> {
    crate::edit::check_job_name(name).map_err(|d| JobError::new("out_of_range", d))?;
    let mut project = store.load(id)?;
    crate::library::prepare_copy(&mut project, name, job);
    // A refused copy leaves no new job (ARCH-602).
    Ok(store.copy_job(id, &project, with_files.unwrap_or(true), None)?)
}

/// The values of the standard roof dialog, m and degrees.
#[derive(Debug, Clone, Copy)]
pub struct StandardInput {
    pub kind: StandardRoof,
    pub length: f64,
    pub width: f64,
    pub pitch_deg: f64,
    pub eave_height: f64,
    pub overhang: f64,
}

impl StandardInput {
    fn part(&self, name: Option<&str>) -> Answer<RoofPart> {
        let s = self;
        check_standard_roof(
            name,
            s.length,
            s.width,
            s.pitch_deg,
            s.eave_height,
            s.overhang,
        )?;
        Ok(standard_roof(
            s.kind,
            s.length,
            s.width,
            s.pitch_deg,
            s.eave_height,
            s.overhang,
        ))
    }
}

/// A standard roof part for the dialog in the editor.
pub fn standard_part(input: &StandardInput) -> Answer<RoofPart> {
    input.part(None)
}

/// A new job with one standard roof.
pub fn create_standard(store: &Store, name: &str, input: &StandardInput) -> Answer<String> {
    let part = input.part(Some(name))?;
    let mut project = Project::new(name);
    project.parts.push(part);
    Ok(store.save(None, &project)?)
}

/// An example roof as the gallery shows it.
#[derive(Debug, Clone, Serialize)]
pub struct ExampleInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub outlines: Vec<Vec<[f64; 2]>>,
    pub lines: Vec<[[f64; 2]; 2]>,
}

pub fn list_examples() -> Vec<ExampleInfo> {
    examples::EXAMPLES
        .iter()
        .map(|e| ExampleInfo {
            id: e.id,
            name: e.name,
            description: e.description,
            outlines: card_outlines(&e.project()),
            lines: store::roof_lines(&e.project()),
        })
        .collect()
}

/// A new job from example `example_id`, under `name` unless it is blank.
pub fn create_from_example(
    store: &Store,
    example_id: &str,
    name: Option<String>,
) -> Answer<String> {
    let example =
        examples::find(example_id).ok_or_else(|| JobError::new("unknown_example", example_id))?;
    let mut project = example.project();
    if let Some(name) = name.filter(|n| !n.trim().is_empty()) {
        project.name = name;
    }
    Ok(store.save(None, &project)?)
}

/// A new job with the first example's house.
pub fn new_project(store: &Store, name: String) -> Answer<String> {
    crate::edit::check_job_name(&name).map_err(|d| JobError::new("out_of_range", d))?;
    let mut project = examples::find("gable").expect("built-in example").project();
    project.name = name;
    Ok(store.save(None, &project)?)
}

/// Undoes the change recorded at `ts_ms` and everything after it
/// (`Store::revert_to_counted_seen`), or, with `review`, the review that
/// starts there (`Store::revert_review`).
pub fn revert_changes(
    store: &Store,
    id: &str,
    ts_ms: u64,
    seen_ts: Option<u64>,
    review: Option<bool>,
) -> Answer<RevertedChanges> {
    Ok(if review == Some(true) {
        store.revert_review(id, ts_ms, USER_ACTOR, None)?
    } else {
        store.revert_to_counted_seen(id, ts_ms, seen_ts, USER_ACTOR, None)?
    })
}

/// What is wrong with the settings at the start: a file that cannot be read
/// (`settings_unreadable`: the defaults are in use, ERR-005), or an inbox it
/// names that Tectora does not use (`inbox_not_allowed`,
/// [`Settings::refused_inbox`], `DATA-007`).
pub fn settings_warnings() -> Vec<JobError> {
    let (settings, damaged) = Settings::load_checked();
    warnings_of(&settings, damaged)
}

fn warnings_of(settings: &Settings, damaged: Option<String>) -> Vec<JobError> {
    let inbox = settings
        .refused_inbox()
        .map(|d| JobError::new("inbox_not_allowed", d.display().to_string()));
    (damaged
        .map(|d| JobError::new("settings_unreadable", d))
        .into_iter())
    .chain(inbox)
    .collect()
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

fn write(path: &Path, bytes: &[u8]) -> Answer<()> {
    std::fs::write(path, bytes).map_err(|e| JobError::new("io", format!("{}: {e}", path.display())))
}

/// Writes the plan sheet to `path` as PDF or SVG, by its extension.
pub fn export_plan_file(
    project: &Project,
    stamp: &str,
    path: &Path,
    line_names: &BTreeMap<String, String>,
) -> Answer<()> {
    let bytes =
        crate::export::checked_sheet_file_named(project, stamp, &extension(path), line_names)
            .map_err(|d| JobError::new("out_of_range", d))?;
    write(path, &bytes)
}

/// Writes the PNG the export dialog rendered to `path`; nothing else.
pub fn save_png(path: &Path, bytes: &[u8]) -> Answer<()> {
    if extension(path) != "png" || !bytes.starts_with(b"\x89PNG") || bytes.len() > 64 << 20 {
        return Err(JobError::new("invalid_input", "not a PNG image"));
    }
    write(path, bytes)
}

/// The job's bundle at `path`, which gets the bundle's ending when it has
/// another: never the job file itself (HUNTIO-002).
pub fn export_job(store: &Store, id: &str, path: &Path) -> Answer<()> {
    // Before the bundle is written: without the record of the offer's figures
    // the job is not whole (`DATA-010`), as MCP `export_job` asks.
    store.recalculation(id)?;
    crate::bundle::export(store, id, &crate::bundle::with_extension(path))?;
    Ok(())
}

/// The editor's "Make it a building" (`edit::face_to_part`).
pub fn face_to_part(
    mut project: Project,
    index: usize,
    name: &str,
    pitch_deg: f64,
    eave_height: f64,
    overhang: f64,
) -> Answer<Project> {
    crate::commands::check_input(&project)?;
    crate::edit::face_to_part(&mut project, index, name, pitch_deg, eave_height, overhang)
        .map_err(|d| JobError::new("refused", d))?;
    Ok(project)
}

/// The editor's "Building height" (`edit::height::set_part_height`).
pub fn set_part_height(mut project: Project, part: usize, height: f64) -> Answer<Project> {
    crate::commands::check_input(&project)?;
    crate::edit::height::set_part_height(&mut project, part, height)
        .map_err(|d| JobError::new("refused", d))?;
    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::JobStatus;

    /// The preview saved a new job without the check of a write: every save
    /// goes through it, also the first one of a job.
    #[test]
    fn a_new_job_is_checked_as_a_stored_one() {
        let dir = std::env::temp_dir().join(format!("tectora-jobcommands-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::new(dir.clone()).unwrap();
        let mut empty = Project::new("Empty");
        empty.job.status = JobStatus::Ordered;
        let e = save_project(&store, None, &empty, None, None).unwrap_err();
        assert_eq!(e.code, "no_building");
        assert!(store.list().is_empty(), "nothing is saved");
        empty.job.status = JobStatus::Draft;
        let id = save_project(&store, None, &empty, None, None).unwrap();
        empty.job.status = JobStatus::Ordered;
        let e = save_project(&store, Some(id.clone()), &empty, None, None).unwrap_err();
        assert_eq!(e.code, "no_building");
        let base = store.load(&id).unwrap();
        let e = save_project_checked(&store, &id, &empty, &base, None, None).unwrap_err();
        assert_eq!(e.code, "no_building");
        let e = save_png(&dir.join("x.txt"), b"\x89PNG").unwrap_err();
        assert_eq!(e.code, "invalid_input");
        let e = create_from_example(&store, "none", None).unwrap_err();
        assert_eq!(e.code, "unknown_example");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_inbox_that_is_not_used_is_told_at_the_start() {
        let root = std::env::temp_dir();
        let root = root.ancestors().last().unwrap().to_path_buf();
        let s = Settings {
            drawings_dir: Some(root.clone()),
            ..Settings::default()
        };
        let w = warnings_of(&s, None);
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].code, "inbox_not_allowed");
        assert_eq!(w[0].detail, root.display().to_string());
        assert!(warnings_of(&Settings::default(), None).is_empty());
    }
}
