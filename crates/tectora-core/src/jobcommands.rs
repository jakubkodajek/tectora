//! The library commands of the desktop app that do more than call the store:
//! saving with the write check, new and copied jobs, the files of the Export
//! dialog, the warnings at the start. The Tauri commands
//! (`app/src-tauri/src/lib.rs`) and the browser preview's bridge
//! (`examples/ui_bridge.rs`) both answer with these bodies, so the preview and
//! the end-to-end tests run what the app runs (`PAR-003`).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use serde::Serialize;

use crate::Project;
use crate::commands::{CommandError, RestoredObjects, check_standard_roof, check_write_stepwise};
use crate::examples::{self, StandardRoof, standard_roof};
use crate::model::{JobInfo, RoofPart};
use crate::settings::Settings;
use crate::store::{
    self, CheckedSave, FileError, Restored, RevertedChanges, Store, StoreError, USER_ACTOR,
    card_outlines,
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

/// Brings trash entry `entry` back (`Store::restore_reported`): the job's
/// id, and why it cannot be opened when its file is damaged or a newer
/// Tectora's.
pub fn restore_deleted(store: &Store, entry: &str) -> Answer<Restored> {
    Ok(store.restore_reported(entry, USER_ACTOR)?)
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

/// Writes `bytes` to `path`, the file the user chose: beside it first and
/// moved there when whole, as a job bundle is, so a failed export leaves the
/// earlier file as it was and no half one (hunt 2026-12-31 ERRJ-09).
fn write(path: &Path, bytes: &[u8]) -> Answer<()> {
    let (file, part) = crate::bundle::create_part(path)?;
    write_part(file, bytes)
        .and_then(|()| std::fs::rename(&part, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&part);
            FileError::io(path, e)
        })?;
    Ok(())
}

/// Writes and closes `file`, with a way for tests to make it fail part way.
fn write_part(mut file: std::fs::File, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(test)]
    if let Some(kind) = tests::FAIL_WRITE.with(|f| f.get()) {
        file.write_all(&bytes[..bytes.len() / 2])?;
        return Err(kind.into());
    }
    file.write_all(bytes)?;
    store::sync_file(&file)
}

impl From<crate::work::Refusal> for JobError {
    fn from(r: crate::work::Refusal) -> Self {
        let code = match r {
            crate::work::Refusal::TooComplex => crate::work::CODE,
            crate::work::Refusal::Failed(_) => "internal",
        };
        Self::new(code, r.to_string())
    }
}

/// Why a file name that does not end in what is written to it (`endings`) is
/// refused; the app tells it by these words (`errors.ts`, `wrongEnding`).
fn wrong_ending(path: &Path, endings: &str) -> String {
    format!("{}: the file name must end in {endings}", path.display())
}

/// Writes the plan sheet to `path` as PDF or SVG, by its extension.
pub fn export_plan_file(
    project: &Project,
    stamp: &str,
    path: &Path,
    line_names: &BTreeMap<String, String>,
) -> Answer<()> {
    let format = crate::export::SheetFormat::of_ending(&extension(path))
        .ok_or_else(|| JobError::new("wrong_file_ending", wrong_ending(path, ".pdf or .svg")))?;
    crate::commands::check_input(project)?;
    let bytes = crate::export::sheet_file_named(project, stamp, format, line_names)?;
    write(path, &bytes)
}

/// Largest picture [`save_png`] writes, bytes.
const MAX_PNG: usize = 64 << 20;

/// Writes the PNG the export dialog rendered to `path`; nothing else.
pub fn save_png(path: &Path, bytes: &[u8]) -> Answer<()> {
    if extension(path) != "png" {
        return Err(JobError::new("invalid_input", wrong_ending(path, ".png")));
    }
    if !bytes.starts_with(b"\x89PNG") {
        return Err(JobError::new("invalid_input", "not a PNG image"));
    }
    if bytes.len() > MAX_PNG {
        return Err(JobError::new(
            "too_large",
            format!("the picture is larger than {} MB", MAX_PNG >> 20),
        ));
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

    thread_local! {
        /// What a plan's write fails with after half its bytes on this test
        /// thread, as a full disk makes it fail.
        pub(super) static FAIL_WRITE: std::cell::Cell<Option<std::io::ErrorKind>> = const { std::cell::Cell::new(None) };
    }

    /// Hunt 2026-12-31 ERRJ-09: a plan or picture export that failed left
    /// half a file where the last good one was, under the code `io`.
    #[test]
    fn a_failed_plan_export_keeps_the_earlier_file_and_says_why() {
        use std::io::ErrorKind;
        let dir = std::env::temp_dir().join(format!(
            "tectora-plan-write-{}-{}",
            std::process::id(),
            store::now_ms()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let p = examples::find("hip").unwrap().project();
        let png = [b"\x89PNG".as_slice(), &[7; 4096]].concat();
        let export = |name: &str| {
            let path = dir.join(name);
            match name.ends_with("png") {
                true => save_png(&path, &png),
                false => export_plan_file(&p, "01.01.2027 08:00", &path, &BTreeMap::new()),
            }
        };
        let names = || {
            let mut names: Vec<_> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        };
        let files = ["plan.pdf", "plan.png", "plan.svg"];
        for name in files {
            std::fs::write(dir.join(name), "the earlier file").unwrap();
        }
        for (kind, code) in [
            (ErrorKind::StorageFull, "disk_full"),
            (ErrorKind::PermissionDenied, "permission_denied"),
            (ErrorKind::Other, "io"),
        ] {
            FAIL_WRITE.with(|f| f.set(Some(kind)));
            for name in files {
                let e = export(name).unwrap_err();
                assert_eq!(e.code, code, "{name}: {e:?}");
                assert!(e.detail.contains(name), "{e:?}");
                let now = std::fs::read(dir.join(name)).unwrap();
                assert_eq!(now, b"the earlier file", "{name}, {code}");
                // A new file is not left half written either.
                export(&format!("new-{name}")).unwrap_err();
            }
            FAIL_WRITE.with(|f| f.set(None));
            assert_eq!(names(), files, "{code}: something is left");
        }
        for name in files {
            export(name).unwrap();
            assert_ne!(std::fs::read(dir.join(name)).unwrap(), b"the earlier file");
        }
        assert_eq!(names(), files);
        assert_eq!(std::fs::read(dir.join("plan.png")).unwrap(), png);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same in a folder nothing can be written into. (An administrator
    /// may write there all the same; the test then says nothing.)
    #[cfg(unix)]
    #[test]
    fn a_plan_export_into_a_read_only_folder_changes_nothing() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!(
            "tectora-plan-read-only-{}-{}",
            std::process::id(),
            store::now_ms()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("plan.png");
        std::fs::write(&path, "the earlier file").unwrap();
        let mode = |m| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m)).unwrap();
        mode(0o555);
        if std::fs::write(dir.join("probe"), "x").is_err() {
            let e = save_png(&path, b"\x89PNG new").unwrap_err();
            assert_eq!(e.code, "permission_denied", "{e:?}");
            assert_eq!(std::fs::read(&path).unwrap(), b"the earlier file");
        }
        mode(0o755);
        let _ = std::fs::remove_dir_all(&dir);
    }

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

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n and the rest";

    /// An empty folder of the test `name`.
    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("tectora-plan-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut found: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        found.sort();
        found
    }

    fn plan(project: &Project, path: &Path) -> Answer<()> {
        export_plan_file(project, "s", path, &BTreeMap::new())
    }

    fn house() -> Project {
        examples::find("gable").unwrap().project()
    }

    /// What the two commands of the Export dialog that write a file answer
    /// for `<stem>.pdf` and `<stem>.png` in `dir`.
    fn both(dir: &Path, stem: &str) -> [Answer<()>; 2] {
        [
            plan(&house(), &dir.join(format!("{stem}.pdf"))),
            save_png(&dir.join(format!("{stem}.png")), PNG),
        ]
    }

    #[test]
    fn a_plan_and_a_picture_replace_the_file_that_was_there_whole() {
        let dir = folder("over");
        for name in ["a.pdf", "a.png"] {
            std::fs::write(dir.join(name), vec![b'x'; 100_000]).unwrap();
        }
        assert_eq!(both(&dir, "a"), [Ok(()), Ok(())]);
        let pdf = std::fs::read(dir.join("a.pdf")).unwrap();
        assert!(pdf.starts_with(b"%PDF") && pdf.trim_ascii_end().ends_with(b"%%EOF"));
        assert_eq!(std::fs::read(dir.join("a.png")).unwrap(), PNG);
        assert_eq!(names(&dir), ["a.pdf", "a.png"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ERR-04: a save cut off part-way had left half a PDF where the offer's
    /// was. The test runs itself again as a process that may write files of a
    /// few hundred bytes only.
    #[cfg(unix)]
    #[test]
    fn a_plan_whose_write_is_cut_off_leaves_the_old_file() {
        const IN: &str = "TECTORA_TEST_CUT_OFF_IN";
        const SELF: &str = "jobcommands::tests::a_plan_whose_write_is_cut_off_leaves_the_old_file";
        if let Some(dir) = std::env::var_os(IN) {
            let dir = std::path::PathBuf::from(dir);
            let png = [PNG, &[0; 9000]].concat();
            let failed = [
                plan(&house(), &dir.join("offer.pdf")),
                save_png(&dir.join("offer.png"), &png),
                plan(&house(), &dir.join("new.pdf")),
            ];
            for r in failed {
                assert_eq!(r.unwrap_err().code, "io");
            }
            return;
        }
        let dir = folder("cut");
        let old = |name: &str| format!("the old {name}").into_bytes();
        for name in ["offer.pdf", "offer.png"] {
            std::fs::write(dir.join(name), old(name)).unwrap();
        }
        // The signal of a file over the limit is ignored, so the write fails.
        let out = std::process::Command::new("sh")
            .args(["-c", "trap '' XFSZ; ulimit -f 1; exec \"$0\" \"$@\""])
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", SELF])
            .env(IN, &dir)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(out.status.success() && said.contains("1 passed"), "{said}");
        for name in ["offer.pdf", "offer.png"] {
            let kept = std::fs::read(dir.join(name)).unwrap() == old(name);
            assert!(kept, "{name} was destroyed");
        }
        assert_eq!(names(&dir), ["offer.pdf", "offer.png"], "nothing else");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same on every platform where the file is written and cannot be put
    /// in its place: a folder stands there.
    #[test]
    fn a_plan_that_cannot_take_its_place_leaves_nothing_behind() {
        let dir = folder("place");
        for name in ["a.pdf", "a.png"] {
            std::fs::create_dir(dir.join(name)).unwrap();
            std::fs::write(dir.join(name).join("kept"), "x").unwrap();
        }
        for r in both(&dir, "a") {
            assert!(r.is_err(), "{r:?}");
        }
        assert_eq!(names(&dir), ["a.pdf", "a.png"]);
        for name in ["a.pdf", "a.png"] {
            assert_eq!(names(&dir.join(name)), ["kept"]);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Windows does not move a file over one that is open in another program:
    /// the old one stays and the answer names the lock.
    #[cfg(windows)]
    #[test]
    fn a_plan_open_in_another_program_stays_and_is_told() {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let dir = folder("open");
        for name in ["a.pdf", "a.png"] {
            std::fs::write(dir.join(name), "old").unwrap();
        }
        let open = ["a.pdf", "a.png"].map(|name| {
            let mut o = std::fs::OpenOptions::new();
            o.read(true).share_mode(FILE_SHARE_READ);
            o.open(dir.join(name)).unwrap()
        });
        for r in both(&dir, "a") {
            assert_eq!(r.unwrap_err().code, "permission_denied");
        }
        drop(open);
        assert_eq!(names(&dir), ["a.pdf", "a.png"]);
        for name in ["a.pdf", "a.png"] {
            assert_eq!(std::fs::read(dir.join(name)).unwrap(), b"old");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ERR-05: every failed write was `io`, "try again".
    #[test]
    fn a_plan_for_a_missing_folder_says_so() {
        let dir = folder("missing");
        for r in both(&dir.join("gone"), "a") {
            let e = r.unwrap_err();
            assert_eq!(e.code, "file_not_found", "{e:?}");
            assert!(e.detail.contains("gone"), "{e:?}");
        }
        assert!(names(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_plan_for_a_read_only_folder_says_so() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("read-only");
        let mode = |m| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m)).unwrap();
        mode(0o500);
        // Root writes anyway: then there is nothing to test here.
        let root = std::fs::write(dir.join("probe"), "x").is_ok();
        let answers = (!root).then(|| both(&dir, "a"));
        mode(0o700);
        for r in answers.into_iter().flatten() {
            assert_eq!(r.unwrap_err().code, "permission_denied");
        }
        if root {
            eprintln!("skipped: this user writes into a read-only folder");
        } else {
            assert!(names(&dir).is_empty());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_picture_that_is_too_large_says_so() {
        let dir = folder("large");
        let mut png = PNG.to_vec();
        png.resize(MAX_PNG + 1, 0);
        let e = save_png(&dir.join("a.png"), &png).unwrap_err();
        assert_eq!(e.code, "too_large", "{e:?}");
        assert!(names(&dir).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ERR-06, PLAN-08: every refusal of the plan was `out_of_range`, "over
    /// 100 km".
    #[test]
    fn a_refused_plan_says_why_and_writes_nothing() {
        let dir = folder("refused");
        let code = |p: &Project, name: &str| plan(p, &dir.join(name)).unwrap_err().code;
        for name in ["strecha.txt", "strecha", "Novák 12.5", "a.pdf.png", ".pdf"] {
            let e = plan(&house(), &dir.join(name)).unwrap_err();
            assert_eq!(e.code, "wrong_file_ending", "{name}");
            assert!(e.detail.contains(".pdf or .svg"), "{e:?}");
        }
        // The picture keeps its code, and says what is wrong with the name.
        for name in ["strecha.jpg", "strecha", "Novák 12.5", "a.pdf", ".png"] {
            let e = save_png(&dir.join(name), PNG).unwrap_err();
            assert_eq!(e.code, "invalid_input", "{name}");
            assert!(e.detail.ends_with("must end in .png"), "{e:?}");
        }
        let e = save_png(&dir.join("a.png"), b"no picture").unwrap_err();
        assert_eq!(e.detail, "not a PNG image");
        let mut far = house();
        far.parts[0].edges[0].start.x = 1e9;
        assert_eq!(code(&far, "a.pdf"), "out_of_range");
        let mut many = house();
        many.parts = vec![many.parts[0].clone(); 201];
        assert_eq!(code(&many, "a.pdf"), "too_many");
        for name in ["a.pdf", "a.svg"] {
            let e = crate::work::with_limit(100, || code(&house(), name));
            assert_eq!(e, crate::work::CODE, "{name}");
        }
        assert!(names(&dir).is_empty());
        for name in ["a.PDF", "a.svg", "Novák 12.5.pdf"] {
            assert_eq!(plan(&house(), &dir.join(name)), Ok(()), "{name}");
        }
        assert_eq!(names(&dir).len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
