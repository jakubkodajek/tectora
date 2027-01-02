//! Tectora desktop app: Tauri commands over `tectora-core` plus a watcher
//! that tells the UI when project files change on disk (CLI, MCP, AI agents).

/// Prints to stderr and writes the line to the app log, which a bug report
/// carries (a GUI app has no console to read).
macro_rules! log_err {
    ($($arg:tt)*) => {{
        let message = format!($($arg)*);
        eprintln!("{message}");
        tectora_core::applog::line("ERROR", &message);
    }};
}

mod error;
mod folder;
mod menu;
mod updates;

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, RwLock, RwLockReadGuard};
use std::time::Duration;

use notify::{RecursiveMode, Watcher};
use serde::Serialize;
use serde_json::{Value, json};
use tauri::{Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tectora_core::examples::StandardRoof;
use tectora_core::jobcommands::{self, StandardInput};
use tectora_core::settings::{self, Settings};
use tectora_core::store::{self, BrokenFile, LiveStatus, Store, USER_ACTOR};
use tectora_core::{
    Project, assistants, bugreport, bundle, checksession, commands, examples, snapshot,
};

use error::{AppError, guard};

/// What reading a file opened from the system left out of its job.
#[derive(Debug, Clone, serde::Serialize)]
struct OpenWarning {
    /// The job's name.
    name: String,
    warning: AppError,
}

struct AppState {
    /// Replaced when the projects folder is changed in the settings.
    store: RwLock<Store>,
    /// Keeps the file watcher alive; replaced together with the store.
    watcher: Mutex<Option<notify::RecommendedWatcher>>,
    /// A job opened from a file (double-click) before the UI asked for it.
    pending_open: Mutex<Option<String>>,
    /// Files that did not open before the UI asked (start-up arguments);
    /// later ones go to the UI as `open-failed` events.
    open_errors: Mutex<Vec<AppError>>,
    /// What the files that opened lost on their way into the library, until
    /// the UI takes it.
    open_warnings: Mutex<Vec<OpenWarning>>,
    /// Why the folder watcher could not start (AI and CLI edits then do not
    /// show up live).
    watcher_error: Mutex<Option<String>>,
    /// The chosen jobs folder that could not be opened at this start, when
    /// the built-in one was opened instead (HOME-05).
    unreachable: Option<folder::Unreachable>,
    /// Example jobs seeded on this first start (example id, job id), until
    /// the UI names them in its language (`name_seeded_examples`).
    seeded: Mutex<Vec<(String, String)>>,
    /// The bug report file saved last (Save as may name it anything):
    /// "Show in folder" reveals only this one.
    last_report: Mutex<Option<PathBuf>>,
    /// Reports waiting to be sent (shared with the MCP server).
    outbox: tectora_core::outbox::Outbox,
    /// Where reports are sent; `None` = this build cannot send.
    relay: Option<tectora_mcp::reports::Config>,
    /// One drain at a time.
    drain_lock: Mutex<()>,
    /// Wakes the background drain: a report the dialog queued is sent at
    /// once without the command waiting for the network (ERR-2101).
    drain_wake: Mutex<std::sync::mpsc::Sender<()>>,
}

impl AppState {
    fn store(&self) -> RwLockReadGuard<'_, Store> {
        self.store.read().unwrap_or_else(|e| e.into_inner())
    }
}

/// `view` (`Settings::describe`) with the jobs folder in use, also when the
/// chosen one could not be opened.
fn in_view(state: &AppState, view: Value) -> Value {
    match &state.unreachable {
        Some(gone) => gone.shown_in(view, &state.store().dir),
        None => view,
    }
}

/// The chosen folder that could not be opened, while `settings` still name
/// it and the app works elsewhere.
fn unreachable<'a>(state: &'a AppState, settings: &Settings) -> Option<&'a folder::Unreachable> {
    let gone = state.unreachable.as_ref()?;
    gone.stands(settings, &state.store().dir).then_some(gone)
}

type CmdResult<T> = Result<T, AppError>;

#[tauri::command]
fn projects_dir(state: State<AppState>) -> String {
    state.store().dir.display().to_string()
}

#[derive(Serialize)]
struct Library {
    projects: Vec<store::ProjectSummary>,
    /// Project files in the folder that could not be read.
    broken: Vec<BrokenFile>,
    /// What in the library's own folders blocks work, with its `kind`
    /// (UX-601, ARCH-701).
    foreign: Vec<store::ForeignItem>,
}

/// Runs off the main thread: summarising computes every roof, and the
/// window must stay responsive while it does.
#[tauri::command(async)]
fn list_projects(state: State<AppState>) -> CmdResult<Library> {
    guard(|| {
        let (projects, broken) = state.store().scan()?;
        let foreign = state.store().foreign_entries();
        Ok(Library {
            projects,
            broken,
            foreign,
        })
    })
}

/// Problems found at startup that the user should know about: a damaged
/// settings file (the defaults, so another jobs folder, are in use, ERR-005),
/// a drawings inbox that is not used (DATA-007), a chosen jobs folder that
/// could not be opened (HOME-05) and a folder watcher that could not start.
#[tauri::command(async)]
fn startup_warnings(state: State<AppState>) -> Vec<AppError> {
    let folder =
        unreachable(&state, &Settings::load()).map(|gone| gone.warning(&state.store().dir));
    jobcommands::settings_warnings()
        .into_iter()
        .map(AppError::from)
        .chain(folder)
        .chain(
            state
                .watcher_error
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .iter()
                .map(|d| AppError::new("watcher").detail(d.clone())),
        )
        .collect()
}

/// Recorded changes of a project, newest first, as the core maps them
/// (`Store::activity_items`: the engine's recalculation with its figures
/// old -> new).
#[tauri::command(async)]
fn project_activity(state: State<AppState>, id: String) -> CmdResult<Vec<store::ActivityItem>> {
    guard(|| Ok(state.store().activity_items(&id)?))
}

/// The engine's recalculation the job's stored result is, if it still is
/// one (`Store::recalculation`): the result card's "recalculated" line and
/// the history's "put the offer's figures back" show for this alone
/// (audit 2026-11-22 ERR-802, ARCH-802).
#[tauri::command(async)]
fn result_recalculation(
    state: State<AppState>,
    id: String,
) -> CmdResult<Option<store::Recalculation>> {
    guard(|| Ok(state.store().recalculation(&id)?))
}

/// Puts the offer's own stored result back in place of the engine's
/// recalculation logged at `entry_ts_ms`, and nothing else
/// (`Store::restore_offer_result`; `revert_stale` when the stored result
/// is no longer that recalculation).
#[tauri::command(async)]
fn restore_offer_result(
    state: State<AppState>,
    id: String,
    entry_ts_ms: u64,
) -> CmdResult<Project> {
    guard(|| {
        Ok(state
            .store()
            .restore_offer_result(&id, entry_ts_ms, USER_ACTOR, None)?)
    })
}

/// Undoes the latest recorded change. `expect_ts`: the entry the button
/// was drawn on; when another change is the latest by now nothing is
/// undone (`revert_stale`, audit 2026-11-22 ERR-801). Answers as Revert
/// all, with `repaired` when it wrote over a file another program had
/// made unreadable (audit 2026-11-23 ERR-1502).
#[tauri::command(async)]
fn revert_last_change(
    state: State<AppState>,
    id: String,
    expect_ts: Option<u64>,
) -> CmdResult<store::RevertedChanges> {
    guard(|| {
        Ok(state
            .store()
            .revert_last_reported(&id, USER_ACTOR, None, expect_ts)?)
    })
}

/// Undoes the change recorded at `ts_ms` and everything after it, with
/// the number of entries undone (Revert all, audit 2026-11-23 ERR-1002).
/// `seen_ts`: the newest entry the editor has applied (its Undo over an
/// AI's save); `revert_stale` when a newer one is there (ERR-1704).
/// `review`: the banner's Revert all of the review starting at `ts_ms`
/// (its `since_ts_ms`), which writes the review's baseline and answers
/// `revert_stale` when that review is not open any more (ADR 0007,
/// audit 2026-11-24 ERR-1905).
#[tauri::command(async)]
fn revert_changes(
    state: State<AppState>,
    id: String,
    ts_ms: u64,
    seen_ts: Option<u64>,
    review: Option<bool>,
) -> CmdResult<store::RevertedChanges> {
    guard(|| {
        Ok(jobcommands::revert_changes(
            &state.store(),
            &id,
            ts_ms,
            seen_ts,
            review,
        )?)
    })
}

/// Takes back the review revert logged at `revert_ts` (the editor's Undo
/// and Redo of a review's Revert), itself a logged revert, so the review
/// reads it (audit 2026-11-24 UX-1601). `seen_ts`: the newest entry the
/// editor has applied; `revert_stale` when the log ends at another one
/// (ARCH-1703, design B).
#[tauri::command(async)]
fn take_back_revert(
    state: State<AppState>,
    id: String,
    revert_ts: u64,
    seen_ts: u64,
) -> CmdResult<store::RevertedChanges> {
    guard(|| {
        Ok(state
            .store()
            .take_back_revert(&id, revert_ts, seen_ts, USER_ACTOR)?)
    })
}

/// The AI changes of `id` waiting for review, with the version before them
/// and what they did to the figures. Async like every command below that
/// calculates a roof or copies files: a command without it runs on the
/// window's main thread and freezes the window meanwhile (ARCH-003).
#[tauri::command(async)]
fn review_status(state: State<AppState>, id: String) -> CmdResult<Option<store::ReviewStatus>> {
    guard(|| Ok(state.store().review_status(&id)?))
}

/// Accepts every change of `id` recorded at or before `ts_ms`. Off the
/// main thread: it takes the job's lock (`busy` after a short wait,
/// audit 2026-11-23 ARCH-1001).
#[tauri::command(async)]
fn accept_changes(state: State<AppState>, id: String, ts_ms: u64) -> CmdResult<u64> {
    guard(|| Ok(state.store().mark_reviewed(&id, ts_ms)?))
}

#[tauri::command]
fn live_status(state: State<AppState>) -> Option<LiveStatus> {
    state.store().live()
}

/// How to start the MCP server: this executable with the `mcp` argument.
#[tauri::command]
fn mcp_command() -> Value {
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "tectora-app".into());
    json!({ "command": exe, "args": [assistants::MCP_ARG] })
}

/// The command AI apps start Tectora's MCP server with.
fn server_command() -> assistants::ServerCommand {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("tectora-app"));
    assistants::ServerCommand::new(&exe)
}

/// The AI apps Tectora can connect itself to, and whether each is connected.
#[tauri::command]
fn ai_assistants() -> Vec<assistants::AssistantInfo> {
    assistants::list(&server_command())
}

/// Adds Tectora's MCP server to an AI app's configuration (the Connect AI
/// dialog's one-click Connect), keeping everything else in the file. The
/// checker agent file's failure comes beside the entry's change
/// (`checker_problem`), never instead of it.
#[tauri::command]
fn connect_ai_assistant(id: assistants::Assistant) -> CmdResult<assistants::Connected> {
    guard(|| {
        id.connect(&server_command())
            .map_err(|e| AppError::new(e.code()).detail(e.to_string()))
    })
}

/// Off the main thread: a job file can be large and its lock can be held
/// by another process's save (audit 2026-11-22 HUNT-703). The stored
/// result is recalculated before, by `refresh_stored_result`.
#[tauri::command(async)]
fn load_project(state: State<AppState>, id: String) -> CmdResult<Project> {
    guard(|| Ok(state.store().load(&id)?))
}

/// What reading the job left out of it, for the editor to say when it
/// opens the job: a stored result with an impossible time (HUNT-802).
/// Empty when the job cannot be read; `load_project` says why.
#[tauri::command(async)]
fn load_warnings(state: State<AppState>, id: String) -> Vec<AppError> {
    state
        .store()
        .load_warnings(&id)
        .map(|ws| {
            ws.into_iter()
                .map(|w| AppError::new(w.code).detail(w.detail))
                .collect()
        })
        .unwrap_or_default()
}

/// Recalculates the job's stored result where an older engine stored it
/// (Jakub's decision 2026-11-21; the change log keeps the old figures),
/// before the editor loads the job. Returns the change-log entry (its time
/// and summary) when it did. Off the main thread: it calculates the roof
/// under the job's lock (HUNT-703), which it takes only when a
/// recalculation is due and waits for a few seconds at most (ERR-803). An
/// error leaves the stored result as it was and is only logged: the job
/// still opens.
#[tauri::command(async)]
fn refresh_stored_result(state: State<AppState>, id: String) -> Option<store::RefreshedEntry> {
    let r = guard(|| Ok(state.store().refresh_entry(&id)?));
    r.unwrap_or_else(|e| {
        log_err!(
            "tectora: stored result of {id} not recalculated: {} {}",
            e.code,
            e.detail.as_deref().unwrap_or_default()
        );
        None
    })
}

/// Off the main thread: it takes the job's lock, which another program
/// may hold while it saves (audit 2026-11-23 ARCH-1001).
#[tauri::command(async)]
fn save_project(
    state: State<AppState>,
    id: Option<String>,
    project: Project,
    restored: Option<commands::RestoredObjects>,
    steps: Option<Vec<Project>>,
) -> CmdResult<String> {
    guard(|| {
        Ok(jobcommands::save_project(
            &state.store(),
            id,
            &project,
            restored,
            steps,
        )?)
    })
}

/// Saves the editor's edits only if the file still holds `base`, the
/// version the editor last read or wrote (`Store::save_checked`); otherwise
/// answers `conflict` with the current file, for the editor to merge its
/// edits onto and save again, so an AI save in between is never lost.
#[tauri::command(async)]
fn save_project_checked(
    state: State<AppState>,
    id: String,
    project: Project,
    base: Project,
    restored: Option<commands::RestoredObjects>,
    steps: Option<Vec<Project>>,
) -> CmdResult<tectora_core::store::CheckedSave> {
    guard(|| {
        Ok(jobcommands::save_project_checked(
            &state.store(),
            &id,
            &project,
            &base,
            restored,
            steps,
        )?)
    })
}

/// The project as the store writes and reads it (defaults, nulls and empty
/// lists dropped), without touching the file. The editor compares file
/// changes with this to tell its own saves from external edits.
#[tauri::command]
fn normalize_project(project: Project) -> Project {
    project
}

/// Moves the job to the library's trash (`Store::delete`); returns the
/// trash entry, which `restore_deleted` (the library's Trash, the toast's
/// Restore) and the MCP `restore_project` tool bring back.
#[tauri::command(async)]
fn delete_project(
    state: State<AppState>,
    id: String,
) -> CmdResult<tectora_core::store::TrashEntry> {
    guard(|| {
        Ok(state
            .store()
            .delete(&id, USER_ACTOR, "Deleted in the app")?)
    })
}

/// Jobs and files in the library's trash, newest first (`Store::try_trash`, the
/// MCP tool `list_deleted`); an error when the trash cannot be read.
#[tauri::command(async)]
fn list_deleted(state: State<AppState>) -> CmdResult<Vec<tectora_core::store::TrashEntry>> {
    guard(|| Ok(state.store().try_trash()?))
}

/// Brings trash entry `entry` back (`Store::restore`, the MCP tool
/// `restore_project`); returns the job's id, a new one when the old id was
/// taken meanwhile. An entry that is not in the trash is `not_found`.
#[tauri::command(async)]
fn restore_deleted(state: State<AppState>, entry: String) -> CmdResult<String> {
    guard(|| Ok(state.store().restore(&entry)?))
}

/// Gives the example jobs seeded on this first start the names `names`
/// (example id to name, in the UI's language), so a German first start does
/// not list Czech names (UX-012). Only jobs seeded in this run whose name
/// is still the built-in one are renamed; the list is used once.
#[tauri::command(async)]
fn name_seeded_examples(
    state: State<AppState>,
    names: std::collections::HashMap<String, String>,
) -> CmdResult<usize> {
    let seeded = std::mem::take(&mut *state.seeded.lock().unwrap_or_else(|e| e.into_inner()));
    guard(|| Ok(examples::rename_seeded(&state.store(), &seeded, &names)?))
}

/// A copy is a new variant: draft, no stored result, the same files. With
/// `job` it starts a new job for another customer from a past roof.
#[tauri::command(async)]
fn duplicate_project(
    state: State<AppState>,
    id: String,
    name: String,
    job: Option<tectora_core::JobInfo>,
    with_files: Option<bool>,
) -> CmdResult<String> {
    guard(|| {
        Ok(jobcommands::duplicate_project(
            &state.store(),
            &id,
            &name,
            job,
            with_files,
        )?)
    })
}

/// The files attached to the job; an error when they cannot be listed, never
/// an empty list then (ERRUI-08).
#[tauri::command]
fn list_attachments(state: State<AppState>, id: String) -> CmdResult<Vec<store::Attachment>> {
    guard(|| Ok(state.store().try_attachments(&id)?))
}

/// What `attach_files` did with the files chosen together.
#[derive(Serialize)]
struct Attached {
    /// The names the files have in the job.
    attached: Vec<String>,
    /// The files that were not attached, and why.
    refused: Vec<RefusedFile>,
}

#[derive(Serialize)]
struct RefusedFile {
    path: String,
    error: AppError,
}

/// Attaches each of `paths` it can: one refused file does not keep the
/// others out (HOME-08).
#[tauri::command(async)]
fn attach_files(state: State<AppState>, id: String, paths: Vec<String>) -> CmdResult<Attached> {
    guard(|| {
        Ok(attach_each(paths, |path| {
            Ok(state.store().attach_file(&id, path)?)
        }))
    })
}

fn attach_each(paths: Vec<String>, attach: impl Fn(&Path) -> CmdResult<String>) -> Attached {
    let (mut attached, mut refused) = (Vec::new(), Vec::new());
    for path in paths {
        match attach(Path::new(&path)) {
            Ok(name) => attached.push(name),
            Err(error) => refused.push(RefusedFile { path, error }),
        }
    }
    Attached { attached, refused }
}

#[tauri::command(async)]
fn remove_attachment(state: State<AppState>, id: String, name: String) -> CmdResult<()> {
    guard(|| {
        state
            .store()
            .remove_attachment(&id, &name, USER_ACTOR, "Removed in the app")?;
        Ok(())
    })
}

/// Opens an attached file in the system's default app; returns false when
/// the file's type is not one that opens directly (`Store::opens_directly`)
/// and its folder was shown instead, so a program that came in a received
/// bundle is never run by one click.
#[tauri::command]
fn open_attachment(
    app: tauri::AppHandle,
    state: State<AppState>,
    id: String,
    name: String,
) -> CmdResult<bool> {
    guard(|| {
        let path = state.store().attachment_path(&id, &name)?;
        if !Store::opens_directly(&name) {
            let dir = path.parent().unwrap_or(&path).to_path_buf();
            show_folder(&dir).map_err(|e| AppError::new("open_failed").detail(e))?;
            return Ok(false);
        }
        app.opener()
            .open_path(path.display().to_string(), None::<&str>)
            .map_err(|e| AppError::new("open_failed").detail(e.to_string()))?;
        Ok(true)
    })
}

/// Shows a folder in Finder / Explorer (the file manager on Linux).
fn show_folder(dir: &std::path::Path) -> Result<(), String> {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(target_os = "windows") {
        "explorer"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Async: the preview in the bundle runs the roof kernel.
#[tauri::command(async)]
fn export_job(state: State<AppState>, id: String, path: String) -> CmdResult<()> {
    guard(|| {
        Ok(jobcommands::export_job(
            &state.store(),
            &id,
            &PathBuf::from(path),
        )?)
    })
}

/// The text list for the price sheet and the plan sheet (SVG) of the open
/// project, for the export dialog.
/// `line_names` (code → name in the UI language) label the sheet's line
/// codes; `summary` is the list as numbers for the dialog to show
/// translated, while `list` stays the price sheet's text.
#[tauri::command(async)]
fn export_preview(
    project: Project,
    title: String,
    stamp: String,
    line_names: Option<std::collections::BTreeMap<String, String>>,
) -> CmdResult<Value> {
    guard(|| {
        let names = line_names.unwrap_or_default();
        Ok(commands::export_preview(&project, title, stamp, &names)?)
    })
}

/// Writes the plan sheet to `path` (from the save dialog) as PDF or SVG,
/// by its extension.
#[tauri::command(async)]
fn export_plan_file(
    project: Project,
    stamp: String,
    path: String,
    line_names: Option<std::collections::BTreeMap<String, String>>,
) -> CmdResult<()> {
    guard(|| {
        let names = line_names.unwrap_or_default();
        Ok(jobcommands::export_plan_file(
            &project,
            &stamp,
            &PathBuf::from(path),
            &names,
        )?)
    })
}

/// Writes the PNG the export dialog rendered to `path` (from the save dialog).
#[tauri::command(async)]
fn save_png(path: String, bytes: Vec<u8>) -> CmdResult<()> {
    guard(|| Ok(jobcommands::save_png(&PathBuf::from(path), &bytes)?))
}

#[tauri::command(async)]
fn import_job(state: State<AppState>, path: String) -> CmdResult<bundle::Imported> {
    guard(|| {
        Ok(bundle::open_path_named(
            &state.store(),
            &PathBuf::from(path),
        )?)
    })
}

/// The current result, to store as the job's result. Async and guarded like
/// `calc`: it runs the whole roof kernel (ERR-008).
#[tauri::command(async)]
fn take_snapshot(project: Project) -> CmdResult<snapshot::ResultSnapshot> {
    guard(|| Ok(commands::take_snapshot(&project)?))
}

/// The roof check of the editor's `project` (`tectora_core::commands::roof_check`)
/// with the files attached to job `id`: the calculation, the evidence the AI
/// recorded and the job's facts. The app reads no drawing, so the drawing
/// items answer "cannot be checked" (ADR 0010). Async: it calculates the
/// whole roof; the check itself never fails (a job too complex is an item).
#[tauri::command(async)]
fn roof_check(state: State<AppState>, id: String, project: Project) -> Value {
    // `None` when the job's files cannot be listed: the check says so
    // instead of calling the sheets "not attached" (ERR-003).
    let attachments = state.store().try_attachments(&id).ok();
    commands::roof_check_listed(&project, attachments.as_deref())
}

/// The state of job `id`'s check for the AI tab's findings panel and the
/// plan marks (`Store::check_status`, what `get_check` answers). Async: it
/// loads the job to resolve the findings' targets.
#[tauri::command(async)]
fn check_status(state: State<AppState>, id: String) -> CmdResult<checksession::CheckStatus> {
    guard(|| Ok(state.store().check_status(&id)?))
}

/// The user's answer to finding `finding` of job `id`: `"confirmed"`,
/// `"dismissed"`, or null to take it back (`Store::decide_finding`; the
/// job's lock briefly, `busy` behind another writer).
#[tauri::command(async)]
fn decide_finding(
    state: State<AppState>,
    id: String,
    finding: u32,
    decision: Option<checksession::DecisionKind>,
) -> CmdResult<checksession::CheckStatus> {
    guard(|| Ok(state.store().decide_finding(&id, finding, decision)?))
}

/// The user confirms the unsure reading `reading` of job `id` as it is, or
/// takes the confirmation back (`Store::confirm_unsure`).
#[tauri::command(async)]
fn confirm_unsure(
    state: State<AppState>,
    id: String,
    reading: u32,
    confirmed: bool,
) -> CmdResult<checksession::CheckStatus> {
    guard(|| Ok(state.store().confirm_unsure(&id, reading, confirmed)?))
}

/// The user's End check of job `id` (`Store::end_check`): the open check
/// is cancelled as the user's; a lost act the lasting notice names is applied.
#[tauri::command(async)]
fn end_check(state: State<AppState>, id: String) -> CmdResult<checksession::CheckStatus> {
    guard(|| Ok(state.store().end_check(&id)?))
}

/// The user allows one more fix round of job `id`'s handed-over check
/// cycle (`Store::allow_fix_round`).
#[tauri::command(async)]
fn allow_fix_round(state: State<AppState>, id: String) -> CmdResult<checksession::CheckStatus> {
    guard(|| Ok(state.store().allow_fix_round(&id)?))
}

/// The job opened from a file at start-up, once.
#[tauri::command]
fn take_pending_open(state: State<AppState>) -> Option<String> {
    state.pending_open.lock().ok()?.take()
}

/// Files that did not open, each once: the UI takes them when it starts
/// and on every `open-failed` event, so none is lost or shown twice.
#[tauri::command]
fn take_open_errors(state: State<AppState>) -> Vec<AppError> {
    state
        .open_errors
        .lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default()
}

/// What the files opened from the system lost (`INP-003`), each once: the UI
/// takes it when it starts and on every `open-project` event, which a file
/// that opened always sends.
#[tauri::command]
fn take_open_warnings(state: State<AppState>) -> Vec<OpenWarning> {
    state
        .open_warnings
        .lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default()
}

// Tauri passes each command argument separately from the UI's object.
#[allow(clippy::too_many_arguments)]
#[tauri::command(async)]
fn create_standard(
    state: State<AppState>,
    name: String,
    kind: StandardRoof,
    length: f64,
    width: f64,
    pitch_deg: f64,
    eave_height: f64,
    overhang: f64,
) -> CmdResult<String> {
    guard(|| {
        let input = StandardInput {
            kind,
            length,
            width,
            pitch_deg,
            eave_height,
            overhang,
        };
        Ok(jobcommands::create_standard(&state.store(), &name, &input)?)
    })
}

/// A standard roof part for the "standard roof" dialog in the editor.
#[tauri::command]
fn standard_part(
    kind: StandardRoof,
    length: f64,
    width: f64,
    pitch_deg: f64,
    eave_height: f64,
    overhang: f64,
) -> CmdResult<tectora_core::RoofPart> {
    guard(|| {
        let input = StandardInput {
            kind,
            length,
            width,
            pitch_deg,
            eave_height,
            overhang,
        };
        Ok(jobcommands::standard_part(&input)?)
    })
}

#[tauri::command(async)]
fn list_examples() -> Vec<jobcommands::ExampleInfo> {
    jobcommands::list_examples()
}

#[tauri::command(async)]
fn create_from_example(
    state: State<AppState>,
    example_id: String,
    name: Option<String>,
) -> CmdResult<String> {
    guard(|| {
        Ok(jobcommands::create_from_example(
            &state.store(),
            &example_id,
            name,
        )?)
    })
}

#[tauri::command(async)]
fn new_project(state: State<AppState>, name: String) -> CmdResult<String> {
    guard(|| Ok(jobcommands::new_project(&state.store(), name)?))
}

/// Roof geometry and quantities for every part, plus totals, what kept
/// parts from being calculated, and the stored result's status.
///
/// Runs off the main thread so a slow roof never freezes the window, and
/// reports out-of-range input (`out_of_range`) or a kernel panic
/// (`internal`) as an error instead of crashing the app (a panic on the
/// main thread aborts it). The body is `tectora_core::commands::calc`,
/// shared with the browser preview and tested there.
#[tauri::command(async)]
fn calc(project: Project) -> CmdResult<Value> {
    guard(|| Ok(commands::calc(&project)?))
}

/// How every face area and line length was calculated, step by step
/// (`tectora_core::breakdown`), with the same guards as `calc`.
#[tauri::command(async)]
fn calc_breakdown(project: Project) -> CmdResult<Value> {
    guard(|| Ok(commands::calc_breakdown(&project)?))
}

/// The first roof window the edit from `before` to `project` makes larger than
/// what is left of its face (`tectora_core::commands::check_window_edit`), or null; the editor refuses such
/// a window, as MCP `set_openings` does.
#[tauri::command(async)]
fn check_windows(before: Project, project: Project) -> CmdResult<Value> {
    guard(|| Ok(commands::check_window_edit(&before, &project)?))
}

/// The first object the edit from `before` to `project` puts off the roof or
/// on another one (`tectora_core::commands::object_off_roof`), or null; the
/// editor refuses such an edit, as every save and MCP write does.
#[tauri::command(async)]
fn object_off_roof(before: Project, project: Project) -> CmdResult<Value> {
    guard(|| Ok(commands::object_off_roof(&before, &project)?))
}

/// The first dormer, chimney or opening the edit from `before` to `project`
/// gives a value no roof has (`tectora_core::commands::object_bad_value`), or
/// null; the editor refuses such an edit, as every save and MCP write does.
#[tauri::command(async)]
fn object_bad_value(before: Project, project: Project) -> CmdResult<Value> {
    guard(|| Ok(commands::object_bad_value(&before, &project)?))
}

/// The edit from `before` to `project` that moved, turned or copied dormer
/// `from` (`to` its number after) with what lies on its own roof taken along
/// (`tectora_core::commands::carry_dormer`, as the MCP tools do it).
#[tauri::command(async)]
fn carry_dormer(before: Project, project: Project, from: usize, to: usize) -> CmdResult<Value> {
    guard(|| Ok(commands::carry_dormer(&before, &project, from, to)?))
}

/// The first wall rule the edit from `before` to `project` newly breaks
/// (`tectora_core::commands::check_wall_rules`: a pitch break on a plain
/// gable, below the eave or the half-hip, two at one height, a half-hip
/// below the eave), as `{owner, index, edge, code}`, or null; the wall
/// bar's "apply to all" refuses such an edit, as every save and MCP write
/// does (audit r25 HUNT-2402).
#[tauri::command(async)]
fn check_wall_rules(before: Project, project: Project) -> CmdResult<Value> {
    guard(|| Ok(commands::check_wall_rules(&before, &project)?))
}

/// Whether the editor's save of `project` over `before` would be taken
/// (`tectora_core::commands::check_write_stepwise`), without writing it: asked
/// before unsaved edits are merged onto an outside version. `restored` and
/// `steps` as in `save_project_checked`; refused with the save's error.
#[tauri::command(async)]
fn check_save(
    before: Project,
    project: Project,
    restored: Option<commands::RestoredObjects>,
    steps: Option<Vec<Project>>,
) -> CmdResult<()> {
    guard(|| {
        Ok(commands::check_write_stepwise(
            Some(&before),
            &steps.unwrap_or_default(),
            &project,
            &restored.unwrap_or_default(),
        )?)
    })
}

/// The roof under dormer `index` for the dormer dialog
/// (`tectora_core::commands::dormer_host`), or null off the roof.
#[tauri::command(async)]
fn dormer_host(project: Project, index: usize) -> CmdResult<Value> {
    guard(|| Ok(commands::dormer_host(&project, index)?))
}

/// Whether dormer `index` can be stored as it is
/// (`tectora_core::commands::check_dormer`): the dormer bar and dialog ask
/// before they store a pitch or eave height (MATH-001, MATH-003).
/// With `before` (the job as it is) a dormer's overlap with a tower's shaft
/// that the job already had is no refusal (audit r23 HUNT-2202).
#[tauri::command(async)]
fn check_dormer(project: Project, index: usize, before: Option<Project>) -> CmdResult<()> {
    guard(|| {
        Ok(commands::check_dormer_edit(
            before.as_ref(),
            &project,
            index,
        )?)
    })
}

/// What the calculation dialog needs to know about wall `edge` of part `part`
/// (`tectora_core::commands::roof_helper_context`): the facing wall, span,
/// parallel walls and, when asked, the roof's corner points.
#[tauri::command(async)]
fn roof_helper_context(
    project: Project,
    part: usize,
    edge: usize,
    with_points: bool,
) -> CmdResult<Value> {
    guard(|| {
        Ok(commands::roof_helper_context(
            &project,
            part,
            edge,
            with_points,
        )?)
    })
}

/// The calculation dialog's live figures for the values typed so far
/// (`tectora_core::commands::roof_helper_preview`, the MCP tool roof_helper
/// without `apply`). Nothing is changed; no solution is `refused`.
#[tauri::command(async)]
fn roof_helper_preview(
    project: Project,
    part: usize,
    edge: usize,
    request: tectora_core::edit::helper::HelperRequest,
) -> CmdResult<Value> {
    guard(|| {
        Ok(commands::roof_helper_preview(
            &project, part, edge, &request,
        )?)
    })
}

/// The calculation dialog's OK: the project with the helper's values applied
/// (`tectora_core::commands::roof_helper_apply`, the MCP tool roof_helper
/// with `apply`).
#[tauri::command(async)]
fn roof_helper_apply(
    project: Project,
    part: usize,
    edge: usize,
    request: tectora_core::edit::helper::HelperRequest,
) -> CmdResult<Project> {
    guard(|| Ok(commands::roof_helper_apply(&project, part, edge, &request)?))
}

/// The round-roof dialog's arc for the typed values and the values it gives
/// both walls (`tectora_core::commands::round_arc`); out of range is `refused`.
#[tauri::command]
fn round_arc(input: tectora_core::edit::round::ArcInput) -> CmdResult<Value> {
    guard(|| Ok(commands::round_arc(&input)?))
}

/// Shape operations of the object bar and the plan tools: reshape a chimney or
/// opening to a new box, a chimney from a rectangle, the area of a hand-drawn
/// face (`tectora_core::commands::item_geometry`, the operations behind the
/// MCP tools `update_opening` and `set_openings`).
#[tauri::command]
fn item_geometry(request: commands::GeometryRequest) -> CmdResult<Value> {
    guard(|| Ok(commands::item_geometry(&request)?))
}

/// The tower dialog's OK: tower `index` replaced or `tower` added
/// (`tectora_core::commands::set_tower`, the MCP tool set_tower). Returns
/// `{project, index}`.
#[tauri::command(async)]
fn set_tower(
    project: Project,
    index: Option<usize>,
    tower: tectora_core::tower::Tower,
) -> CmdResult<Value> {
    guard(|| Ok(commands::set_tower(&project, index, tower)?))
}

/// A new tower from a preset (`tectora_core::commands::tower_preset`).
#[tauri::command]
fn tower_preset(
    kind: tectora_core::edit::towers::TowerPreset,
    center: tectora_core::geom::Point2,
    width: f64,
    base_height: f64,
) -> CmdResult<tectora_core::tower::Tower> {
    guard(|| Ok(commands::tower_preset(kind, center, width, base_height)?))
}

/// The tower dialog's preview: the roof of the tower being edited
/// (`tectora_core::commands::tower_preview`).
#[tauri::command]
fn tower_preview(tower: tectora_core::tower::Tower) -> CmdResult<Value> {
    guard(|| Ok(commands::tower_preview(&tower)?))
}

/// The plan's "Round corner" and "Bend wall into an arc"
/// (`tectora_core::commands::arc_edit`, the MCP tool edit_walls' operations
/// round_corner and bend_wall).
#[tauri::command(async)]
fn arc_edit(project: Project, part: usize, edit: commands::ArcEdit) -> CmdResult<Project> {
    guard(|| Ok(commands::arc_edit(&project, part, edit)?))
}

/// The editor's "Delete building": part `part`, the towers standing on it
/// and the dormers, chimneys, roof windows and openings on its roof removed
/// (`tectora_core::commands::delete_part`, the MCP tool delete_items of a
/// part). Returns `{project, towers_removed, removed}`.
#[tauri::command(async)]
fn delete_part(project: Project, part: usize) -> CmdResult<Value> {
    guard(|| Ok(commands::delete_part(&project, part)?))
}

/// The standard roof's "Replace the selected building": part `part`
/// replaced by `new`, the towers left on no building removed
/// (`tectora_core::commands::replace_part`, the MCP tool
/// create_standard_roof with replace_part). Returns `{project, towers_removed}`.
#[tauri::command(async)]
fn replace_part(
    project: Project,
    part: usize,
    new: tectora_core::model::RoofPart,
) -> CmdResult<Value> {
    guard(|| Ok(commands::replace_part(&project, part, new)?))
}

/// The transform dialog's OK and "Duplicate part": part `part` moved,
/// rotated, mirrored or copied with what lies on it
/// (`tectora_core::commands::transform_part`, the MCP tool transform_part).
/// Returns `{project, parts}`.
#[tauri::command(async)]
fn transform_part(
    project: Project,
    part: usize,
    map: tectora_core::edit::transform::PlanMap,
    copies: u32,
) -> CmdResult<Value> {
    guard(|| Ok(commands::transform_part(&project, part, map, copies)?))
}

/// The transform dialog's wall shift (`tectora_core::commands::offset_wall`).
#[tauri::command(async)]
fn offset_wall(project: Project, part: usize, edge: usize, dist: f64) -> CmdResult<Project> {
    guard(|| Ok(commands::offset_wall(&project, part, edge, dist)?))
}

/// The editor's "Make it a building": hand-drawn face `index` replaced by a
/// part of the same outline (`tectora_core::edit::face_to_part`, the MCP
/// tool's operation).
#[tauri::command]
fn face_to_part(
    project: Project,
    index: usize,
    name: String,
    pitch_deg: f64,
    eave_height: f64,
    overhang: f64,
) -> CmdResult<Project> {
    guard(|| {
        Ok(jobcommands::face_to_part(
            project,
            index,
            &name,
            pitch_deg,
            eave_height,
            overhang,
        )?)
    })
}

/// Where a dormer, chimney, roof window or opening sits on its roof face
/// (`tectora_core::edit::position::placement`): the dormer window asks it
/// for the dormer being edited. Calculates the roof, so bounded and guarded
/// like `calc` (`tectora_core::commands::item_placement`, HUNT-2001).
#[tauri::command(async)]
fn item_placement(
    project: Project,
    kind: tectora_core::edit::transform::ItemKind,
    index: usize,
) -> CmdResult<Option<tectora_core::edit::position::Placement>> {
    let it = tectora_core::edit::transform::ItemRef { kind, index };
    guard(|| Ok(commands::item_placement(&project, it)?))
}

/// The editor's dimension fields of a dormer, chimney, roof window or
/// opening: moves it to `from_eave` (along the slope) and `from_left` or
/// `from_right` on its roof face (`tectora_core::edit::position::place`, the
/// MCP tool place_item). Calculates the roof, so off the main thread,
/// bounded and guarded like `calc` (`tectora_core::commands::place_item`,
/// HUNT-2001).
#[tauri::command(async)]
fn place_item(
    project: Project,
    kind: tectora_core::edit::transform::ItemKind,
    index: usize,
    from_eave: Option<f64>,
    from_left: Option<f64>,
    from_right: Option<f64>,
) -> CmdResult<Project> {
    let it = tectora_core::edit::transform::ItemRef { kind, index };
    guard(|| {
        Ok(commands::place_item(
            &project, it, from_eave, from_left, from_right,
        )?)
    })
}

/// The editor's "Building height": part `part` at `height` (top of the
/// walls), its roof (eaves, breaks, half-hips) and the objects on it moved
/// by the change (`tectora_core::edit::height::set_part_height`, the MCP
/// tool's operation).
#[tauri::command]
fn set_part_height(project: Project, part: usize, height: f64) -> CmdResult<Project> {
    guard(|| Ok(jobcommands::set_part_height(project, part, height)?))
}

/// Settings plus the folders in use (see `Settings::describe`).
#[tauri::command]
fn get_settings(state: State<AppState>) -> Value {
    // On a damaged file: the jobs folder in use, not the defaults' (UX-302).
    in_view(&state, Settings::view_in_use(&state.store().dir))
}

/// Applies a partial update (same keys as the MCP `update_settings` tool),
/// saves it and switches the library when the projects folder changed.
/// Errors are codes the UI translates (`settings.err.<code>`).
#[tauri::command]
fn update_settings(app: tauri::AppHandle, patch: Value) -> Result<Value, String> {
    // Read, changed and written under the settings lock: an AI client's
    // change saved at the same moment is not lost (TEST-307).
    // The user's own save: the one change that may write over a damaged
    // settings file, which the app has said is damaged (audit r3 ERR-301).
    // Over a damaged file a save that names no folder keeps the library in
    // use, not the defaults' (review r4 CODE-001). Its folder is checked
    // before the lock is taken (`DATA-011`).
    let in_use = app.state::<AppState>().store().dir.clone();
    let (_, next) =
        Settings::update_patched(Some(&in_use), &patch).map_err(|e| e.code().to_string())?;
    let chosen = patch.get("projects_dir").is_some();
    follow_settings(&app, &next, chosen).map_err(|_| "not_writable".to_string())?;
    Ok(in_view(&app.state::<AppState>(), next.describe()))
}

/// The user's answer to a folder change an AI client asked for
/// (`Settings::folder_request`, ARCH-052): `allow` moves the folders.
#[tauri::command]
fn answer_folder_request(
    app: tauri::AppHandle,
    changes: serde_json::Map<String, Value>,
    allow: bool,
) -> Result<Value, String> {
    // `changes` is what the dialog showed; a request replaced meanwhile is
    // not answered (ARCH-005).
    let (_, next) =
        Settings::update_folder_answer(&changes, allow).map_err(|e| e.code().to_string())?;
    let chosen = allow && changes.contains_key("projects_dir");
    follow_settings(&app, &next, chosen).map_err(|_| "not_writable".to_string())?;
    Ok(in_view(&app.state::<AppState>(), next.describe()))
}

/// The user's answer to a file outside the job folders an AI client asked
/// to read (`Settings::file_request`, ARCH-002): `allow` lets AI clients
/// read that one file.
#[tauri::command(async)]
fn answer_file_request(
    state: State<AppState>,
    path: std::path::PathBuf,
    allow: bool,
) -> Result<Value, String> {
    // `path` is what the dialog showed; a request replaced meanwhile is not
    // answered (ARCH-005).
    let (_, next) = Settings::update(|s| Ok(s.answer_file_request(&path, allow)))
        .map_err(|e| e.code().to_string())?;
    Ok(in_view(&state, next.describe()))
}

/// The user's answer to a settings change an AI client made
/// (`Settings::ai_changes`, UX-003): `revert` puts the previous values back,
/// otherwise it is accepted. A change answered meanwhile is left alone.
#[tauri::command(async)]
fn answer_ai_change(state: State<AppState>, id: u64, revert: bool) -> Result<Value, String> {
    let (_, next) =
        Settings::update(|s| s.answer_ai_change(id, revert)).map_err(|e| e.code().to_string())?;
    Ok(in_view(&state, next.describe()))
}

/// What a finished bug report is, for the UI's notice. `state`: `sending`
/// (queued, the background drain sends it now), `local` (this build cannot
/// send) or `saved` (Save as, with `path`); the list answers the rest.
#[derive(Serialize)]
struct ReportResult {
    state: &'static str,
    file_name: String,
    size: u64,
    left_out: Vec<bugreport::LeftOut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    issue_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    /// The code of the refusal when `state` is `failed`.
    #[serde(skip_serializing_if = "Option::is_none")]
    last_error: Option<String>,
}

/// The state the UI is told: `sent`, `local`, `failed`, else `waiting`.
fn result_state(state: &str) -> &'static str {
    match state {
        "sent" => "sent",
        "local" => "local",
        "failed" => "failed",
        _ => "waiting",
    }
}

/// The queue's counts for the indicator; also pushed as `report-outbox`.
/// An outbox that cannot be read tells nothing (zeros would hide the
/// waiting reports; the list's own read reports the error).
fn push_outbox(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    if let Ok(counts) = state.outbox.try_counts() {
        let _ = app.emit("report-outbox", counts);
    }
}

/// Makes a bug report. With `path` (Save as) the ZIP is written there;
/// without it the report is queued and the background drain is woken to
/// send it (when this build has a relay): the command answers as soon as
/// the report is safe in the outbox and never waits for the network
/// (ERR-2101). Off the main thread: it calculates the job and copies the
/// drawings.
#[tauri::command(async)]
fn create_bug_report(
    app: tauri::AppHandle,
    state: State<AppState>,
    request: bugreport::Request,
    path: Option<String>,
) -> CmdResult<ReportResult> {
    guard(|| {
        if let Some(p) = path {
            let made = bugreport::create(
                &state.store(),
                &request,
                &bugreport::Dest::File(PathBuf::from(p)),
            )?;
            tectora_core::applog::line("INFO", "bug report saved as a file");
            *state.last_report.lock().unwrap_or_else(|e| e.into_inner()) = Some(made.path.clone());
            return Ok(ReportResult {
                state: "saved",
                file_name: made.file_name,
                size: made.size,
                left_out: made.manifest.left_out,
                issue_url: None,
                path: Some(made.path.display().to_string()),
                last_error: None,
            });
        }
        // The library is only read while the report is built, not while it
        // is sent.
        let queued = state
            .outbox
            .enqueue(&state.store(), &request, state.relay.is_none())?;
        let sending = state.relay.is_some() && queued.state == "waiting";
        if sending {
            let _ = state
                .drain_wake
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .send(());
        }
        push_outbox(&app);
        Ok(ReportResult {
            state: if sending {
                "sending"
            } else {
                result_state(&queued.state)
            },
            file_name: queued.file_name,
            size: queued.size,
            left_out: queued.left_out,
            issue_url: None,
            path: None,
            last_error: None,
        })
    })
}

/// The default file name of a bug report for the Save as dialog.
#[tauri::command]
fn bug_report_name(job_name: Option<String>, stamp: String) -> String {
    bugreport::file_name(job_name.as_deref(), &stamp)
}

/// Shows a report saved with Save as in Finder / Explorer. Only the file
/// just saved is revealed.
#[tauri::command(async)]
fn show_bug_report(app: tauri::AppHandle, state: State<AppState>, path: String) -> CmdResult<()> {
    guard(|| {
        let path = PathBuf::from(path);
        let last = state
            .last_report
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if last.as_ref() != Some(&path) || !path.is_absolute() || !path.is_file() {
            return Err(AppError::new("invalid_input").detail("not a bug report file"));
        }
        app.opener()
            .reveal_item_in_dir(&path)
            .map_err(|e| AppError::new("open_failed").detail(e.to_string()))
    })
}

/// The reports that wait (or failed, or are kept here only), the counts for
/// the indicator, whether this build can send at all, and the names in the
/// sent log (the UI tells "sent" only from them). An unreadable outbox is
/// an error, never an empty queue.
#[tauri::command(async)]
fn bug_report_outbox(state: State<AppState>) -> CmdResult<tectora_core::outbox::QueueView> {
    guard(|| Ok(state.outbox.queue_view(state.relay.is_some())?))
}

/// What one Send now or background pass may take in all.
const SEND_NOW_BUDGET: std::time::Duration = std::time::Duration::from_secs(120);

/// The colleague's Send: the colleague's own reports that wait ("Send
/// now"), or the one report `name` (a row's Send). A report an AI prepared
/// (`held`) is sent only by its row's Send (owner decision 4, round 23).
/// Without a relay nothing is sent.
#[tauri::command(async)]
fn send_bug_reports(
    app: tauri::AppHandle,
    state: State<AppState>,
    name: Option<String>,
) -> CmdResult<Value> {
    guard(|| {
        let result = match &state.relay {
            Some(cfg) => {
                let _one_at_a_time = match state.drain_lock.try_lock() {
                    Ok(g) => g,
                    Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
                    Err(std::sync::TryLockError::WouldBlock) => {
                        return Err(AppError::new("busy"));
                    }
                };
                // The list shows a report as being sent once its upload
                // starts, not only after it.
                let announce = |_: &str| push_outbox(&app);
                match name.as_deref() {
                    Some(one) => tectora_mcp::reports::send_confirmed_announced(
                        &state.outbox,
                        cfg,
                        Some(one),
                        tectora_mcp::reports::APP_TIMEOUTS,
                        Some(SEND_NOW_BUDGET),
                        Some(&announce),
                    ),
                    None => tectora_mcp::reports::drain_announced(
                        &state.outbox,
                        cfg,
                        true,
                        tectora_mcp::reports::APP_TIMEOUTS,
                        Some(SEND_NOW_BUDGET),
                        Some(&announce),
                    ),
                }
            }
            None => state.outbox.idle_result(),
        };
        push_outbox(&app);
        // The run's time did not reach them: not a failure; the background
        // drain is woken (the drain lock is free again) and sends them
        // within seconds.
        if result.not_started > 0 {
            let _ = state
                .drain_wake
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .send(());
        }
        Ok(tectora_core::outbox::send_answer(&result))
    })
}

/// Save as of a queued report: copies it to the file the user chose. The
/// report stays queued.
#[tauri::command(async)]
fn save_queued_bug_report(
    state: State<AppState>,
    name: String,
    path: String,
) -> CmdResult<ReportResult> {
    guard(|| {
        let dest = PathBuf::from(&path);
        state.outbox.export(&name, &dest)?;
        let size = std::fs::metadata(&dest).map_or(0, |m| m.len());
        *state.last_report.lock().unwrap_or_else(|e| e.into_inner()) = Some(dest);
        Ok(ReportResult {
            state: "saved",
            file_name: name,
            size,
            left_out: Vec::new(),
            issue_url: None,
            path: Some(path),
            last_error: None,
        })
    })
}

/// Removes a queued report that was not sent (the UI asked first).
#[tauri::command(async)]
fn discard_bug_report(
    app: tauri::AppHandle,
    state: State<AppState>,
    name: String,
) -> CmdResult<()> {
    guard(|| {
        state.outbox.discard(&name)?;
        push_outbox(&app);
        Ok(())
    })
}

/// Sends due reports in the background: 10 seconds after the start (or
/// at once when woken by a new report), then every minute while something
/// waits (the outbox's own backoff decides which are due), and at once
/// whenever the dialog queues a report or Send now leaves due reports for
/// it. While Send now holds the drain lock (or a pass ran out of time) the
/// next pass follows within seconds, so a fresh report goes right after it.
/// The loop and the pass live in `tectora_mcp::reports` (`drain_loop`,
/// `drain_pass`, tested there); this only wires them. Never on the main
/// thread, never a notice when the network is off. A report an AI prepared
/// is never sent here; a `bad_key` refusal of an older version is
/// (ARCH-2104).
fn start_report_drain(app: tauri::AppHandle, wake: std::sync::mpsc::Receiver<()>) {
    let spawned = std::thread::Builder::new()
        .name("tectora-report-drain".into())
        .spawn(move || {
            let state = app.state::<AppState>();
            // The list shows a report as being sent once its upload starts.
            let announce = |_: &str| push_outbox(&app);
            let emit = |counts: tectora_core::outbox::Counts| {
                let _ = app.emit("report-outbox", counts);
            };
            let mut last = None;
            tectora_mcp::reports::drain_loop(
                &wake,
                std::time::Duration::from_secs(10),
                // One pass; a panic in it is logged by the loop and the
                // thread goes on after the full minute.
                || {
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        tectora_mcp::reports::drain_pass(
                            &state.outbox,
                            state.relay.as_ref(),
                            &state.drain_lock,
                            tectora_mcp::reports::APP_TIMEOUTS,
                            SEND_NOW_BUDGET,
                            Some(&announce),
                            &mut last,
                            &emit,
                        )
                    }))
                },
                || true,
            );
        });
    if let Err(e) = spawned {
        tectora_core::applog::line(
            "ERROR",
            &format!("the report drain thread did not start: {e}"),
        );
    }
}

/// Opens the jobs folder in use or one of the other configured folders in
/// Finder / Explorer (`folder::to_show`).
#[tauri::command(async)]
fn open_folder(state: State<AppState>, which: String) -> Result<(), String> {
    let library = state.store().dir.clone();
    let dir = folder::to_show(&which, &library, &Settings::load())?;
    show_folder(&dir).map_err(|_| "io".to_string())
}

/// [`switch_library`] after the settings changed. Not back to the chosen
/// folder that could not be opened at start, unless this change `chosen` a
/// folder: every other setting would then fail, or close the open job once
/// the disk is back (HOME-05).
fn follow_settings(
    app: &tauri::AppHandle,
    settings: &Settings,
    chosen: bool,
) -> std::io::Result<()> {
    if !chosen && unreachable(&app.state::<AppState>(), settings).is_some() {
        return Ok(());
    }
    switch_library(app, settings)
}

/// Names the app's menu in the UI's language: at start, and when the
/// language changes (MENU-01).
#[tauri::command]
fn set_menu_texts(app: tauri::AppHandle, texts: menu::MenuTexts) -> CmdResult<()> {
    Ok(menu::rename(&app, &texts)?)
}

/// Points the app at the projects folder from `settings` if it differs from
/// the current one: new store, new watcher, and the UI reloads the library.
fn switch_library(app: &tauri::AppHandle, settings: &Settings) -> std::io::Result<()> {
    let dir = settings.projects_dir();
    let state = app.state::<AppState>();
    if state.store().dir == dir {
        return Ok(());
    }
    let next = Store::new(dir.clone())?;
    *state.store.write().unwrap_or_else(|e| e.into_inner()) = next;
    set_watcher(app, dir);
    let _ = app.emit("projects-changed", Vec::<String>::new());
    Ok(())
}

/// Starts watching `dir`, replacing the previous watcher, and records why
/// it failed if it did (shown by `startup_warnings`).
fn set_watcher(app: &tauri::AppHandle, dir: PathBuf) {
    let state = app.state::<AppState>();
    let (watcher, error) = match start_watcher(app, dir) {
        Ok(w) => (Some(w), None),
        Err(e) => {
            log_err!("tectora: cannot watch the project folder: {e}");
            (None, Some(e.to_string()))
        }
    };
    *state.watcher.lock().unwrap_or_else(|e| e.into_inner()) = watcher;
    *state
        .watcher_error
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = error;
}

fn start_watcher(
    app: &tauri::AppHandle,
    dir: PathBuf,
) -> notify::Result<notify::RecommendedWatcher> {
    let handle = app.clone();
    let (tx, rx) = std::sync::mpsc::channel::<notify::Result<notify::Event>>();
    let mut watcher = notify::recommended_watcher(tx)?;
    watcher.watch(&dir, RecursiveMode::NonRecursive)?;
    let activity = dir.join(store::ACTIVITY_DIR);
    std::fs::create_dir_all(&activity).map_err(notify::Error::io)?;
    watcher.watch(&activity, RecursiveMode::NonRecursive)?;
    // Settings changed by the MCP server or another app window.
    let config = settings::config_dir();
    if std::fs::create_dir_all(&config).is_ok() && config != dir {
        let _ = watcher.watch(&config, RecursiveMode::NonRecursive);
    }
    std::thread::spawn(move || {
        // Debounce bursts (atomic save = create + rename) into one UI event.
        while let Ok(first) = rx.recv() {
            let mut ids: Vec<String> = Vec::new();
            // Jobs whose check file (or its lasting notice) changed: the
            // findings panel reads their check again.
            let mut checks: Vec<String> = Vec::new();
            let mut live = false;
            let mut settings_changed = false;
            let mut collect = |res: notify::Result<notify::Event>| {
                if let Ok(event) = res {
                    for p in event.paths {
                        let name = p.file_name().and_then(|n| n.to_str());
                        if name == Some(store::LIVE_FILE) {
                            live = true;
                        } else if name == Some(settings::SETTINGS_FILE) {
                            settings_changed = true;
                        } else if let Some(id) = name.and_then(|n| {
                            n.strip_suffix(".check.json")
                                .or_else(|| n.strip_suffix(".check.notice.json"))
                        }) {
                            if !checks.iter().any(|i| i == id) {
                                checks.push(id.to_string());
                            }
                        } else if p.extension().and_then(|e| e.to_str()) == Some(store::EXTENSION)
                            && let Some(id) = p.file_stem().and_then(|s| s.to_str())
                            && !ids.iter().any(|i| i == id)
                        {
                            ids.push(id.to_string());
                        }
                    }
                }
            };
            collect(first);
            while let Ok(more) = rx.recv_timeout(Duration::from_millis(150)) {
                collect(more);
            }
            if !ids.is_empty() {
                let _ = handle.emit("projects-changed", ids);
            }
            if !checks.is_empty() {
                let _ = handle.emit("check-changed", checks);
            }
            if settings_changed {
                // A damaged file keeps the library in use and is said; the
                // defaults' folder is never switched to (round 4 ERR-401).
                let library = handle.state::<AppState>().store().dir.clone();
                let change = Settings::after_file_change(&library);
                let view = in_view(&handle.state::<AppState>(), change.view(&library));
                let _ = handle.emit("settings-changed", view);
                if let Some(d) = &change.error {
                    let _ = handle.emit(
                        "app-warning",
                        AppError::new("settings_unreadable").detail(d.clone()),
                    );
                }
                if change.switch_to.is_some() {
                    // May replace this watcher; this thread then ends on
                    // its own. A folder that cannot be opened is said.
                    if let Err(e) = follow_settings(&handle, &change.settings, false) {
                        let _ =
                            handle.emit("app-warning", AppError::new("io").detail(e.to_string()));
                    }
                }
            }
            if live && let Some(status) = handle.state::<AppState>().store().live() {
                let _ = handle.emit("live-status", status);
            }
        }
    });
    Ok(watcher)
}

/// Opens files given on the command line or by the OS (double-click on a
/// `.tectora` or `.tectorajob` file): each becomes a library job, the last
/// one is shown.
///
/// On its own thread: importing a received bundle can take a while, and
/// this runs from the event loop (macOS file open, a second launch), which
/// must never wait for it (audit 2026-11-22 HUNT-401).
fn open_files(app: &tauri::AppHandle, paths: impl IntoIterator<Item = PathBuf>) {
    let paths: Vec<PathBuf> = paths.into_iter().collect();
    if paths.is_empty() {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || open_files_now(&app, paths));
}

/// [`open_files`] on the calling thread.
fn open_files_now(app: &tauri::AppHandle, paths: Vec<PathBuf>) {
    let state = app.state::<AppState>();
    let opened = bundle::open_paths(&state.store(), paths);
    // A file that does not open is told to the user like a failed import
    // (ERR-006), not only written to stderr, which a GUI app has none of.
    for (p, e) in opened.failed {
        log_err!("open {}: {e}", p.display());
        let err = AppError::from(e);
        if let Ok(mut queued) = state.open_errors.lock() {
            queued.push(err.clone());
        }
        let _ = app.emit("open-failed", err);
    }
    // Queued before the event that makes the UI take them.
    if let Ok(mut queued) = state.open_warnings.lock() {
        queued.extend(opened.load_warnings.into_iter().map(|(name, w)| {
            let warning = AppError::new(w.code).detail(w.detail);
            OpenWarning { name, warning }
        }));
    }
    if let Some(id) = opened.last {
        if let Ok(mut pending) = state.pending_open.lock() {
            *pending = Some(id.clone());
        }
        let _ = app.emit("open-project", id);
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    }
}

/// The path argument `arg` of a start of the app, for a start that ran in
/// `folder`: a relative one is read from there, an absolute one as it is
/// (DATA-012). `None` where that is no full path: the start's folder is not
/// known, or `arg` is relative to another drive's folder (`D:job.tectora`
/// on Windows), which a start does not tell.
fn path_given_in(folder: &Path, arg: &Path) -> Option<PathBuf> {
    let drive = |p: &Path| match p.components().next() {
        Some(Component::Prefix(d)) => Some(d.as_os_str().to_ascii_lowercase()),
        _ => None,
    };
    // `C:job.tectora` (Windows): from the folder on that drive. `join` alone
    // takes it for a whole path.
    let path = if drive(arg).is_some() && !arg.has_root() {
        if drive(arg) != drive(folder) {
            return None;
        }
        folder.join(arg.components().skip(1).collect::<PathBuf>())
    } else {
        folder.join(arg)
    };
    path.is_absolute().then_some(path)
}

/// Command-line arguments of this start that name Tectora files.
fn file_args(args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Vec<PathBuf> {
    file_args_in(&std::env::current_dir().unwrap_or_default(), args)
}

/// Command-line arguments that name Tectora files, of a start that ran in
/// `folder`.
fn file_args_in(folder: &Path, args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Vec<PathBuf> {
    args.into_iter()
        .filter_map(|arg| path_given_in(folder, Path::new(&arg)))
        .filter(|p| {
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            (ext == store::EXTENSION || ext == bundle::EXTENSION) && p.is_file()
        })
        .collect()
}

/// Quit as a window close: the window's close-requested guard saves or asks
/// first, then the last closed window ends the app.
fn quit_through_close_guard<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    let windows = app.webview_windows();
    if windows.is_empty() {
        app.exit(0);
    }
    for w in windows.values() {
        let _ = w.close();
    }
}

pub fn run() {
    tectora_core::applog::init("app");
    tectora_core::applog::install_panic_hook();
    let app = tauri::Builder::default()
        // A second launch (double-click while the app runs) hands its files
        // to this instance instead of opening another window. Its relative
        // paths are read from the folder it ran in, not from this one's.
        .plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
            open_files(app, file_args_in(Path::new(&cwd), argv.into_iter().skip(1)));
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::Updates::default())
        .menu(menu::at_start)
        .on_menu_event(|app, event| {
            if event.id() == menu::QUIT_ID {
                quit_through_close_guard(app);
            }
        })
        .setup(|app| {
            // Same folder as `tectora mcp`, so AI edits show up here.
            // A chosen folder that is gone (e.g. an unplugged network drive)
            // falls back to Documents/Tectora instead of failing to start.
            let builtin = settings::builtin_projects_dir();
            let opened = match folder::open(store::default_dir(), builtin.clone()) {
                Ok(opened) => opened,
                Err((first, e)) => {
                    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                    app.dialog()
                        .message(format!(
                            "Tectora cannot open its project folder:\n{}\n\n{first}\n{e}\n\n\
                             Set TECTORA_PROJECTS_DIR to a folder you can write to.",
                            builtin.display()
                        ))
                        .title("Tectora")
                        .kind(MessageDialogKind::Error)
                        .blocking_show();
                    return Err(e.into());
                }
            };
            if let Some(gone) = &opened.unreachable {
                log_err!("tectora: {}", gone.warning(&opened.store.dir));
            }
            let first_start = opened.first_start(Settings::load_checked().1.is_some());
            let folder::Opened { store, unreachable } = opened;
            let dir = store.dir.clone();
            // The jobs seeded now, by example id: the UI names them in its
            // language once it knows it (`name_seeded_examples`, UX-012).
            let mut seeded: Vec<(String, String)> = Vec::new();
            // First run: seed the library with a couple of examples.
            if first_start {
                for id in ["gable", "l-shape"] {
                    if let Some(ex) = examples::find(id)
                        && let Ok(job) = store.save(None, &ex.project())
                    {
                        seeded.push((id.to_string(), job));
                    }
                }
            }
            let (wake_tx, wake_rx) = std::sync::mpsc::channel();
            app.manage(AppState {
                store: RwLock::new(store),
                watcher: Mutex::new(None),
                pending_open: Mutex::new(None),
                open_errors: Mutex::new(Vec::new()),
                open_warnings: Mutex::new(Vec::new()),
                watcher_error: Mutex::new(None),
                unreachable,
                seeded: Mutex::new(seeded),
                last_report: Mutex::new(None),
                outbox: tectora_core::outbox::Outbox::open_default(),
                relay: tectora_mcp::reports::Config::baked(),
                drain_lock: Mutex::new(()),
                drain_wake: Mutex::new(wake_tx),
            });
            start_report_drain(app.handle().clone(), wake_rx);
            set_watcher(app.handle(), dir);
            open_files(app.handle(), file_args(std::env::args_os().skip(1)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            projects_dir,
            list_projects,
            startup_warnings,
            take_open_errors,
            take_open_warnings,
            load_project,
            load_warnings,
            refresh_stored_result,
            save_project,
            save_project_checked,
            normalize_project,
            delete_project,
            list_deleted,
            restore_deleted,
            name_seeded_examples,
            duplicate_project,
            project_activity,
            result_recalculation,
            restore_offer_result,
            revert_last_change,
            revert_changes,
            take_back_revert,
            review_status,
            accept_changes,
            live_status,
            mcp_command,
            ai_assistants,
            connect_ai_assistant,
            create_standard,
            standard_part,
            list_examples,
            create_from_example,
            new_project,
            calc,
            calc_breakdown,
            check_windows,
            object_off_roof,
            object_bad_value,
            carry_dormer,
            check_wall_rules,
            check_save,
            dormer_host,
            check_dormer,
            roof_helper_context,
            roof_helper_preview,
            roof_helper_apply,
            round_arc,
            item_geometry,
            transform_part,
            offset_wall,
            set_tower,
            tower_preset,
            tower_preview,
            arc_edit,
            delete_part,
            replace_part,
            face_to_part,
            set_part_height,
            place_item,
            item_placement,
            list_attachments,
            attach_files,
            remove_attachment,
            open_attachment,
            export_job,
            export_preview,
            export_plan_file,
            save_png,
            import_job,
            take_snapshot,
            roof_check,
            check_status,
            decide_finding,
            confirm_unsure,
            end_check,
            allow_fix_round,
            take_pending_open,
            get_settings,
            update_settings,
            answer_folder_request,
            answer_file_request,
            answer_ai_change,
            open_folder,
            create_bug_report,
            bug_report_name,
            show_bug_report,
            bug_report_outbox,
            send_bug_reports,
            save_queued_bug_report,
            discard_bug_report,
            updates::update_check,
            updates::update_install,
            updates::update_restart,
            set_menu_texts
        ])
        .build(tauri::generate_context!())
        .expect("error while building Tectora");
    app.run(|_app, _event| {
        // macOS hands double-clicked files to a running app as an event.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = _event {
            open_files(_app, urls.into_iter().filter_map(|u| u.to_file_path().ok()));
        }
    });
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// Commands that calculate a roof (twice for `review_status`) or read and
    /// copy whole files must not run on the window's main thread (ARCH-003).
    #[test]
    fn slow_commands_run_off_the_main_thread() {
        let src = include_str!("lib.rs");
        for name in [
            "list_projects",
            "load_project",
            "refresh_stored_result",
            "project_activity",
            "result_recalculation",
            "restore_offer_result",
            "review_status",
            "revert_last_change",
            "revert_changes",
            "take_back_revert",
            "accept_changes",
            "save_project",
            "duplicate_project",
            "delete_project",
            "attach_files",
            "remove_attachment",
            "import_job",
            "export_job",
            "list_examples",
            "calc",
            "calc_breakdown",
            "take_snapshot",
            "dormer_host",
            "check_dormer",
            "roof_check",
            // The findings panel's read loads the job (plan check-session, PR B).
            "check_status",
            // Its acts wait for the job's lock (fix-b1 TEST-008).
            "decide_finding",
            "confirm_unsure",
            "end_check",
            "allow_fix_round",
        ] {
            assert!(
                src.contains(&format!("#[tauri::command(async)]\nfn {name}(")),
                "`{name}` must be #[tauri::command(async)]"
            );
        }
    }

    /// The name of the function a line declares (`fn`, `pub fn`, `async
    /// fn`, … at the start of the line), if it declares one.
    fn declared_fn(line: &str) -> Option<&str> {
        let mut rest = line.trim_start();
        for q in ["pub(crate) ", "pub ", "async "] {
            rest = rest.strip_prefix(q).unwrap_or(rest);
        }
        let name = rest.strip_prefix("fn ")?;
        name.split(['(', '<']).next().filter(|n| !n.is_empty())
    }

    /// Each function of `src` declared at the start of a line, with the
    /// lines of its attribute block (doc comments and attributes above
    /// it), its signature (up to the line that opens the body) and its
    /// body (up to the `}` that closes it at the same indent).
    fn functions(src: &str) -> Vec<(String, String, String, String)> {
        let lines: Vec<&str> = src.lines().collect();
        let mut out = Vec::new();
        for (i, line) in lines.iter().enumerate() {
            let Some(name) = declared_fn(line) else {
                continue;
            };
            let indent = line.len() - line.trim_start().len();
            let mut start = i;
            while start > 0 {
                let above = lines[start - 1].trim_start();
                if above.starts_with("#[") || above.starts_with("///") || above.starts_with("//") {
                    start -= 1;
                } else {
                    break;
                }
            }
            let attrs = lines[start..i].join("\n");
            let open = (i..lines.len())
                .find(|&j| lines[j].trim_end().ends_with('{') || lines[j].trim_end().ends_with(';'))
                .unwrap_or(i);
            let sig = lines[i..=open].join("\n");
            let close = (open + 1..lines.len())
                .find(|&j| {
                    let l = lines[j];
                    l.trim() == "}" && l.len() - l.trim_start().len() == indent
                })
                .unwrap_or(open);
            let body = lines[open + 1..=close.max(open)].join("\n");
            out.push((name.to_string(), attrs, sig, body));
        }
        out
    }

    /// The sync Tauri commands of `src` (`#[tauri::command]` without
    /// `async` anywhere in the attribute block, whatever else is in it),
    /// and those of them that use the library: `.store()`, `.store.` or
    /// `state.store`, or a call of a helper that reaches it. A helper is a
    /// function that is no command and takes `&AppState` / `State<AppState>`,
    /// gets the state from the app handle (`switch_library`), is a method
    /// of `impl AppState` (other than `store`, called as `.name(`), or
    /// calls a helper itself, however many levels deep (audit 2026-11-23
    /// TEST-1204).
    fn sync_store_users(src: &str) -> (Vec<String>, Vec<String>) {
        let fns = functions(src);
        let is_command = |attrs: &str| {
            attrs
                .lines()
                .any(|l| l.trim_start().starts_with("#[tauri::command"))
        };
        // The methods declared inside `impl AppState { … }` blocks.
        let mut methods: Vec<String> = Vec::new();
        let mut in_impl = false;
        for line in src.lines() {
            if line.starts_with("impl AppState") {
                in_impl = true;
            } else if in_impl && line == "}" {
                in_impl = false;
            } else if in_impl
                && let Some(name) = declared_fn(line)
                && name != "store"
            {
                methods.push(name.to_string());
            }
        }
        // A plain call `h(`, not `x.h(`, `x::h(` or `other_h(`.
        let calls = |body: &str, h: &str| {
            body.match_indices(&format!("{h}(")).any(|(at, _)| {
                !body[..at]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.' || c == ':')
            })
        };
        let reaches = |body: &str, helpers: &[String]| {
            body.contains(".store()")
                || body.contains(".store.")
                || body.contains("state.store")
                || helpers.iter().any(|h| {
                    calls(body, h) || (methods.contains(h) && body.contains(&format!(".{h}(")))
                })
        };
        let mut helpers: Vec<String> = methods.clone();
        helpers.extend(
            fns.iter()
                .filter(|(name, attrs, sig, body)| {
                    !is_command(attrs)
                        && name != "store"
                        && (sig.contains("AppState")
                            || body.contains("state::<AppState>")
                            || name == "switch_library")
                })
                .map(|(name, ..)| name.clone()),
        );
        // Until no function that is no command calls a helper it is not.
        loop {
            let more: Vec<String> = fns
                .iter()
                .filter(|(name, attrs, _, body)| {
                    !is_command(attrs)
                        && name != "store"
                        && !helpers.contains(name)
                        && reaches(body, &helpers)
                })
                .map(|(name, ..)| name.clone())
                .collect();
            if more.is_empty() {
                break;
            }
            helpers.extend(more);
        }
        let mut sync = Vec::new();
        let mut users = Vec::new();
        for (name, attrs, _, body) in &fns {
            let Some(attr) = attrs
                .lines()
                .find(|l| l.trim_start().starts_with("#[tauri::command"))
            else {
                continue;
            };
            if attr.contains("async") {
                continue;
            }
            sync.push(name.clone());
            if reaches(body, &helpers) {
                users.push(name.clone());
            }
        }
        (sync, users)
    }

    /// A command that runs on the window's main thread may only read the
    /// library: anything that writes takes the job's lock, which another
    /// program may hold for seconds (audit 2026-11-23 ARCH-1001). A new
    /// sync command that touches the store fails here until it is made
    /// `#[tauri::command(async)]` or shown to only read. The scan reads
    /// each command's whole attribute block and sees the store through a
    /// helper too (audit 2026-11-23 TEST-1104).
    #[test]
    fn sync_commands_only_read_the_library() {
        let src = include_str!("lib.rs").replace("\r\n", "\n");
        let reads_only = [
            "projects_dir",
            "live_status",
            "list_attachments",
            "open_attachment",
            // Reads only the folder in use (audit r4 UX-302).
            "get_settings",
        ];
        // Reviewed (audit 2026-11-23 TEST-1104): they switch the library
        // through `switch_library`, which writes the store only when the
        // jobs folder changed, a rare press in Settings. Kept sync until a
        // freeze is measured (owner decision 2026-11-23).
        let reviewed = ["update_settings", "answer_folder_request"];
        let (sync, users) = sync_store_users(&src);
        for name in &users {
            assert!(
                reads_only.contains(&name.as_str()) || reviewed.contains(&name.as_str()),
                "`{name}` uses the library on the main thread: make it #[tauri::command(async)]"
            );
        }
        for name in reviewed {
            assert!(
                users.iter().any(|u| u == name),
                "`{name}` no longer uses the library on the main thread: take it off the list"
            );
        }
        assert!(sync.len() > 5, "no sync commands found: the scan is broken");
    }

    /// The scan above on made-up commands: a second attribute between
    /// `#[tauri::command]` and `fn`, a store use through a helper, through
    /// `switch_library`, through a helper of a helper, an `AppState`
    /// method and the `store` field are all seen (TEST-1204); async
    /// commands and commands that do not touch the store are not flagged.
    #[test]
    fn the_sync_command_scan_sees_attributes_and_helpers() {
        // Each line starts with `|`, so the scan of lib.rs itself does not
        // take these for commands.
        let src = r#"
|struct AppState { store: u8 }
|
|fn wipe_all(state: &AppState) {
|    state.store();
|}
|
|fn switch_library(app: &AppHandle) {
|    let state = app.state::<AppState>();
|}
|
|/// Doc.
|#[tauri::command]
|#[allow(clippy::needless_pass_by_value)]
|fn with_allow(state: State<AppState>) {
|    state.store().delete("x");
|}
|
|#[tauri::command]
|fn through_helper(state: State<AppState>) {
|    wipe_all(&state);
|}
|
|#[tauri::command]
|fn through_switch(app: AppHandle) {
|    switch_library(&app).ok();
|}
|
|#[tauri::command(async)]
|fn off_thread(state: State<AppState>) {
|    state.store().save();
|}
|
|#[tauri::command]
|fn no_store(path: String) {
|    Settings::load();
|}
|
|fn helper_a(state: &AppState) {
|    state.store().delete("x");
|}
|
|fn helper_b(id: &str) {
|    helper_a(GLOBAL);
|}
|
|#[tauri::command]
|fn two_levels(id: String) {
|    helper_b(&id);
|}
|
|impl AppState {
|    fn wipe(&self) {
|        self.store().delete("x");
|    }
|}
|
|#[tauri::command]
|fn through_method(state: State<AppState>) {
|    state.wipe();
|}
|
|#[tauri::command]
|fn through_field(state: State<AppState>) {
|    state.inner().store.write().unwrap().delete("x");
|}
|
|#[tauri::command]
|fn other_helper(state: State<AppState>) {
|    other_helper_a(1);
|}
"#
        .replace('|', "");
        let (sync, mut users) = sync_store_users(&src);
        users.sort();
        assert_eq!(
            sync,
            [
                "with_allow",
                "through_helper",
                "through_switch",
                "no_store",
                "two_levels",
                "through_method",
                "through_field",
                "other_helper"
            ]
        );
        assert_eq!(
            users,
            [
                "through_field",
                "through_helper",
                "through_method",
                "through_switch",
                "two_levels",
                "with_allow"
            ]
        );
    }

    /// Double-click open and start-up arguments (TEST-008): Tectora files
    /// in any case of their extension are taken in order; folders that look
    /// like one, missing files, other types and flags are not.
    #[test]
    fn file_args_take_tectora_files_in_any_case_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!(
            "tectora-file-args-{}-{}",
            std::process::id(),
            tectora_core::store::now_ms()
        ));
        std::fs::create_dir_all(dir.join("folder.tectora")).unwrap();
        let file = |name: &str| {
            let p = dir.join(name);
            std::fs::write(&p, "{}").unwrap();
            p.display().to_string()
        };
        let a = file("a.tectora");
        let b = file("B.TECTORA");
        let c = file("Zakázka Nový Dům.TectoraJob");
        let txt = file("notes.txt");
        let no_ext = file("tectora");
        let args = vec![
            "/Applications/Tectora.app/Contents/MacOS/Tectora".to_string(),
            "--flag".to_string(),
            a.clone(),
            dir.join("folder.tectora").display().to_string(),
            b.clone(),
            dir.join("missing.tectora").display().to_string(),
            txt,
            no_ext,
            c.clone(),
        ];
        let got = super::file_args(args);
        let want: Vec<std::path::PathBuf> =
            [a, b, c].iter().map(std::path::PathBuf::from).collect();
        assert_eq!(got, want);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// HOME-08, ERRUI-07: a refused file in the middle keeps neither the
    /// ones before nor the ones after it out, and is named with its reason.
    #[test]
    fn a_refused_file_does_not_keep_the_others_out() {
        let dir = std::env::temp_dir().join(format!(
            "tectora-attach-{}-{}",
            std::process::id(),
            tectora_core::store::now_ms()
        ));
        let store = super::Store::new(dir.join("jobs")).unwrap();
        let example = super::examples::find("gable").unwrap().project();
        let id = store.save(None, &example).unwrap();
        let path = |name: &str| dir.join(name).display().to_string();
        for name in ["a.pdf", "setup.exe", "c.pdf"] {
            std::fs::write(dir.join(name), "x").unwrap();
        }
        let chosen = ["a.pdf", "setup.exe", "gone.pdf", "c.pdf"].map(path);
        let done = super::attach_each(chosen.to_vec(), |p| Ok(store.attach_file(&id, p)?));
        assert_eq!(done.attached, ["a.pdf", "c.pdf"]);
        let refused: Vec<_> = (done.refused.iter())
            .map(|r| (r.path.as_str(), r.error.code))
            .collect();
        let want = [
            (chosen[1].as_str(), "not_attachable"),
            (chosen[2].as_str(), "file_not_found"),
        ];
        assert_eq!(refused, want);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// GAP-ARCH-010: a second start hands over its arguments and the folder
    /// it ran in; the test process stands in for the first instance, whose
    /// folder is another one.
    #[test]
    fn a_second_starts_relative_path_is_read_from_its_own_folder() {
        let dir = std::env::temp_dir().join(format!(
            "tectora-second-start-{}-{}",
            std::process::id(),
            tectora_core::store::now_ms()
        ));
        let here = dir.join("here");
        std::fs::create_dir_all(&here).unwrap();
        std::fs::write(here.join("a.tectora"), "{}").unwrap();
        std::fs::write(dir.join("b.tectora"), "{}").unwrap();
        let up = Path::new("..").join("b.tectora");
        let whole = dir.join("b.tectora");
        let args = ["a.tectora", "missing.tectora", "b.tectora", "--flag", ""]
            .map(String::from)
            .into_iter()
            .chain([up.display().to_string(), whole.display().to_string()]);
        let got = super::file_args_in(&here, args);
        assert_eq!(got, [here.join("a.tectora"), here.join(&up), whole]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file name need not be valid Unicode; `std::env::args` panics on one,
    /// so the app did not start (issue #120, fix round 1).
    #[test]
    fn a_start_with_a_name_that_is_no_unicode_still_opens_its_files() {
        #[cfg(unix)]
        let odd = <std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(
            b"\xff.tectora".to_vec(),
        );
        #[cfg(windows)]
        let odd =
            <std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(&[0xd800, 0x2e]);
        assert!(odd.to_str().is_none());
        let file = std::env::temp_dir().join(format!(
            "tectora-odd-name-{}-{}.tectora",
            std::process::id(),
            tectora_core::store::now_ms()
        ));
        std::fs::write(&file, "{}").unwrap();
        let got = super::file_args([odd, file.clone().into_os_string()]);
        let _ = std::fs::remove_file(&file);
        assert_eq!(got, [file]);
        // Neither the app nor its `mcp` start reads the arguments that way.
        let panics = concat!("env::", "args()");
        for src in [include_str!("lib.rs"), include_str!("main.rs")] {
            assert!(!src.contains(panics));
        }
    }

    #[test]
    fn a_relative_path_of_an_unknown_folder_is_no_path() {
        for folder in ["", "here"] {
            let got = super::path_given_in(Path::new(folder), Path::new("a.tectora"));
            assert_eq!(got, None, "{folder:?}");
        }
        let whole = std::env::temp_dir().join("a.tectora");
        assert_eq!(super::path_given_in(Path::new(""), &whole), Some(whole));
    }

    /// The path forms only Windows has: drives, a rooted path without one,
    /// a path relative to a drive's folder and network shares.
    #[cfg(windows)]
    #[test]
    fn windows_paths_of_a_second_start() {
        let at = |folder: &str, arg: &str| {
            super::path_given_in(Path::new(folder), Path::new(arg)).map(|p| p.display().to_string())
        };
        let jobs = r"C:\Jobs";
        let share = r"\\server\jobs";
        for (folder, arg, want) in [
            (jobs, "a.tectora", Some(r"C:\Jobs\a.tectora")),
            (jobs, r"..\a.tectora", Some(r"C:\Jobs\..\a.tectora")),
            (jobs, r"D:\x\a.tectora", Some(r"D:\x\a.tectora")),
            (jobs, r"\x\a.tectora", Some(r"C:\x\a.tectora")),
            (jobs, r"c:a.tectora", Some(r"C:\Jobs\a.tectora")),
            (jobs, r"D:a.tectora", None),
            (
                jobs,
                r"\\server\jobs\a.tectora",
                Some(r"\\server\jobs\a.tectora"),
            ),
            (share, "a.tectora", Some(r"\\server\jobs\a.tectora")),
            (share, r"C:\x\a.tectora", Some(r"C:\x\a.tectora")),
        ] {
            assert_eq!(at(folder, arg).as_deref(), want, "{arg} in {folder}");
        }
    }
}
