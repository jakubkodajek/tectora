//! The library's trash: deleting, restoring and pruning jobs.

use super::*;

/// A deleted job or a removed attachment, kept in the library's trash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrashEntry {
    /// Folder name in `.trash`; pass it to [`Store::restore`].
    pub entry: String,
    /// The job (deleted, or the one the file was attached to).
    pub id: String,
    /// The job's name when it was deleted.
    pub name: String,
    /// The attachment's name when only a file was removed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    pub ts_ms: u64,
    /// `user` for the desktop app, otherwise the AI client's name.
    pub actor: String,
    /// One sentence on why it was deleted.
    pub summary: String,
    /// For a removed file: the trash entry of its job, while that job is
    /// deleted too. Its id may then be taken by a new job, which must not
    /// receive the file (audit 2026-11-15 HUNTIO-011).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_in_trash: Option<String>,
}

/// What [`Store::restore_reported`] brought back.
#[derive(Debug, Clone, Serialize)]
pub struct Restored {
    /// The job's id, a new one when the old id was taken meanwhile.
    pub id: String,
    /// The note of a file removed from the job earlier could not be updated
    /// in the trash (`DATA-004`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub trash_note_not_written: bool,
    /// The job is back in the library and cannot be opened: why, as the
    /// library lists it under its broken files (`unreadable`, damaged, or
    /// `newer_format`, saved by a newer Tectora).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unreadable: Option<BrokenFile>,
}

/// In the trash folder of a deleted job: the files removed from it earlier
/// that lie in the trash too. Written before the job moves, so whose files
/// they are is known also when their own notes cannot be updated
/// ([`TrashEntry::job_in_trash`]). It stays after the job came back for as
/// long as a note is still wrong; a folder with this file only is no entry.
const REMOVED_FILES: &str = "removed_files.json";

#[derive(Serialize, Deserialize)]
struct RemovedFiles {
    /// When the job was deleted.
    ts_ms: u64,
    /// The files' trash entries.
    entries: Vec<String>,
}

impl Store {
    /// Moves job `id` with its history and attached files to the library's
    /// trash (`.trash/<entry>/`), noting who deleted it and why, so it can
    /// be restored ([`Store::restore`]). Trash older than
    /// [`TRASH_KEEP_DAYS`] is removed for good at the same time.
    pub fn delete(&self, id: &str, actor: &str, summary: &str) -> Result<TrashEntry, StoreError> {
        self.delete_reported(id, actor, summary).map(|(e, _)| e)
    }

    /// [`Store::delete`] that also says whether the note of a file removed
    /// from the job earlier could not be updated (`DATA-004`).
    pub fn delete_reported(
        &self,
        id: &str,
        actor: &str,
        summary: &str,
    ) -> Result<(TrashEntry, bool), StoreError> {
        let path = self.path(id)?;
        if !path.is_file() {
            return Err(StoreError::NotFound(id.to_string()));
        }
        let io = |e| StoreError::io(Some(id), e);
        #[cfg(test)]
        before_lock();
        // No save of this job lands while it is moved.
        let _lock = self.lock(id)?;
        // Again under the lock: another delete may have moved it meanwhile.
        if !path.is_file() {
            return Err(StoreError::NotFound(id.to_string()));
        }
        // A damaged job can be deleted too, it just has no name to show.
        let name = self.load(id).map(|p| p.name).unwrap_or_default();
        // An AI may not delete a job while it is checked (ADR 0011).
        self.gate_locked(id, actor)?;
        // Its files are moved only from the library's own folder (ARCH-602).
        self.own_files_folders(id).map_err(io)?;
        let (entry, folder) = self.new_trash_folder(id).map_err(io)?;
        // Everything or nothing: the attached files first (on Windows a
        // drawing open in a viewer keeps its folder from moving), the
        // project file last. A part left behind would show up on the next
        // job of the same name, or be missing when the job is restored
        // (ERR-005).
        let mut moves = vec![
            (self.files_dir(id)?, folder.join("files")),
            (self.activity_path(id)?, folder.join("activity.jsonl")),
            (self.review_path(id)?, folder.join("review.json")),
            (self.result_origin_path(id)?, folder.join("result.json")),
            (self.baseline_path(id)?, folder.join("baseline.json")),
            (self.check_path(id)?, folder.join("check.json")),
            (
                self.check_notice_path(id)?,
                folder.join("check.notice.json"),
            ),
        ];
        // The kept copies of damaged check files (fix-m1 BUG-6).
        let prefix = format!("{id}.");
        for n in self.damaged_check_copies(id) {
            let short = n.strip_prefix(&prefix).unwrap_or(&n).to_string();
            moves.push((self.activity_dir().join(&n), folder.join(short)));
        }
        moves.push((path, folder.join(format!("{id}.{EXTENSION}"))));
        let info = TrashEntry {
            entry,
            id: id.to_string(),
            name,
            file: None,
            ts_ms: now_ms(),
            actor: actor.to_string(),
            summary: summary.to_string(),
            job_in_trash: None,
        };
        // Files removed from this job earlier now belong to the deleted job.
        let removed = self.removed_files_of(id);
        let listed = if removed.is_empty() {
            Ok(())
        } else {
            write_removed_files(&folder, info.ts_ms, &removed)
        };
        // The note first: a job moved to the trash can always be restored.
        let noted = listed.and_then(|()| self.write_trash_info(&folder, &info));
        if let Err(e) = noted.and_then(|()| move_all(&moves)) {
            let _ = fs::remove_file(folder.join(TRASH_INFO));
            let _ = fs::remove_file(folder.join(REMOVED_FILES));
            // Only an empty folder goes: whatever could not be moved back
            // stays there rather than being lost.
            let _ = fs::remove_dir(&folder);
            return Err(io(e));
        }
        let failed = self.update_notes(removed, |e| e.job_in_trash = Some(info.entry.clone()));
        if failed.is_empty() {
            // Each note says it itself.
            let _ = fs::remove_file(folder.join(REMOVED_FILES));
        }
        self.prune_trash();
        Ok((info, self.notes_or_notice(id, &failed)))
    }

    /// The files in the trash that were removed from the job that has `id`
    /// now: not those of a job deleted earlier, whatever their note says.
    fn removed_files_of(&self, id: &str) -> Vec<TrashEntry> {
        let mut files = self.trash();
        files.retain(|e| e.file.is_some() && e.id == id && e.job_in_trash.is_none());
        if !files.is_empty() {
            let others = self.removed_lists();
            files.retain(|e| !others.iter().any(|(_, l)| l.entries.contains(&e.entry)));
        }
        files
    }

    /// Every list of removed files ([`REMOVED_FILES`]) in the trash, with
    /// the entry of the deleted job it belongs to.
    fn removed_lists(&self) -> Vec<(String, RemovedFiles)> {
        self.trash_names()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|name| {
                let folder = self.trash_dir().join(&name);
                if !is_own_folder(&folder) {
                    return None;
                }
                let text = read_regular(&folder.join(REMOVED_FILES), MAX_SMALL_FILE).ok()?;
                Some((name, serde_json::from_slice(&text).ok()?))
            })
            .collect()
    }

    /// Rewrites the notes of the removed `files` that `change` alters;
    /// returns those it could not write, with why.
    fn update_notes(
        &self,
        files: Vec<TrashEntry>,
        change: impl Fn(&mut TrashEntry),
    ) -> Vec<(TrashEntry, std::io::Error)> {
        let mut failed = Vec::new();
        for was in files {
            let mut e = was.clone();
            change(&mut e);
            if e == was {
                continue;
            }
            if let Err(why) = self.write_trash_info(&self.trash_dir().join(&e.entry), &e) {
                failed.push((was, why));
            }
        }
        failed
    }

    /// Tells in the live status that a note was not written
    /// (`trash_note_not_written`, naming the first file), as the review's
    /// baseline ([`Store::baseline_written_or_notice`], `DATA-004`). Whether
    /// it was told.
    fn notes_or_notice(&self, id: &str, failed: &[(TrashEntry, std::io::Error)]) -> bool {
        let Some((first, why)) = failed.first() else {
            return false;
        };
        let file = format!("{TRASH_DIR}/{}/{TRASH_INFO}", first.entry);
        self.set_live(&LiveStatus {
            ts_ms: now_ms(),
            actor: ENGINE_ACTOR.to_string(),
            message: format!(
                "The job `{id}` was moved, but the notes of {} file(s) removed from it earlier could not be updated in the trash ({file}): {why}; such a file is kept there and may not go back into the job",
                failed.len()
            ),
            project_id: Some(id.to_string()),
            follow: false,
            kind: Some("trash_note_not_written".into()),
            name: Some(file),
        });
        true
    }

    /// Removes job `id`, its history and files for good (a half-imported
    /// bundle that never was the user's job).
    pub(crate) fn purge(&self, id: &str) -> Result<(), StoreError> {
        fs::remove_file(self.path(id)?).map_err(|e| StoreError::io(Some(id), e))?;
        let _ = fs::remove_file(self.activity_path(id)?);
        let _ = fs::remove_file(self.review_path(id)?);
        if self.own_files_folders(id).is_ok() {
            let _ = fs::remove_dir_all(self.files_dir(id)?);
        }
        if let Ok(p) = self.result_origin_path(id) {
            let _ = fs::remove_file(p);
        }
        if let Ok(p) = self.baseline_path(id) {
            let _ = fs::remove_file(p);
        }
        if let Ok(p) = self.check_path(id) {
            let _ = fs::remove_file(p);
        }
        if let Ok(p) = self.check_notice_path(id) {
            let _ = fs::remove_file(p);
        }
        for n in self.damaged_check_copies(id) {
            let _ = fs::remove_file(self.activity_dir().join(n));
        }
        // Its lock file too (ARCH-008). Where another process still holds
        // it (Windows), it stays and the next job of that id reuses it.
        let _ = fs::remove_file(self.activity_dir().join(format!("{id}.lock")));
        Ok(())
    }

    pub fn trash_dir(&self) -> PathBuf {
        self.dir.join(TRASH_DIR)
    }

    /// A new, empty folder in the trash for a deletion from job `id`.
    pub(super) fn new_trash_folder(&self, id: &str) -> std::io::Result<(String, PathBuf)> {
        let base = format!("{}-{id}", now_ms());
        for n in 1..1000 {
            let entry = if n == 1 {
                base.clone()
            } else {
                format!("{base}-{n}")
            };
            let folder = self.trash_dir().join(&entry);
            own_folder(&self.trash_dir())?;
            match fs::create_dir(&folder) {
                Ok(()) => return Ok((entry, folder)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(std::io::Error::other("too many deletions at once"))
    }

    pub(super) fn write_trash_info(&self, folder: &Path, info: &TrashEntry) -> std::io::Result<()> {
        #[cfg(test)]
        if FAIL_TRASH_NOTE.with(|f| f.borrow().contains(&info.entry)) {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        let text = serde_json::to_string_pretty(info).map_err(std::io::Error::other)?;
        write_atomic(&folder.join(TRASH_INFO), &text)
    }

    /// The trash folder `entry`, if it is one (a plain name inside `.trash`).
    fn trash_folder(&self, entry: &str) -> Option<(PathBuf, TrashEntry)> {
        if !valid_file_name(entry) {
            return None;
        }
        let folder = self.trash_dir().join(entry);
        // Only real folders in a real trash: a link there would bring files
        // from outside into a job, or let pruning delete them (HUNT-503).
        if !(is_own_folder(&self.trash_dir()) && is_own_folder(&folder)) {
            return None;
        }
        let text = read_regular(&folder.join(TRASH_INFO), MAX_SMALL_FILE).ok()?;
        let mut info: TrashEntry = serde_json::from_slice(&text).ok()?;
        // The folder name is what restores it, whatever the file says.
        info.entry = entry.to_string();
        valid_id(&info.id).then_some((folder, info))
    }

    /// The names in the trash folder: none when there is no such folder, an
    /// error when it cannot be read or is a link or a file.
    fn trash_names(&self) -> Result<Vec<String>, StoreError> {
        let dir = self.trash_dir();
        let io = |e: std::io::Error| {
            let e = if is_foreign(&e) {
                e
            } else {
                std::io::Error::new(e.kind(), format!("{}: {e}", dir.display()))
            };
            StoreError::io(None, e)
        };
        #[cfg(test)]
        if FAIL_TRASH_LIST.with(std::cell::Cell::get) {
            return Err(io(std::io::ErrorKind::PermissionDenied.into()));
        }
        not_foreign(&dir).map_err(io)?;
        let mut out = Vec::new();
        match fs::read_dir(&dir) {
            Ok(entries) => {
                for e in entries {
                    out.extend(e.map_err(io)?.file_name().into_string().ok());
                }
                Ok(out)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(out),
            Err(e) => Err(io(e)),
        }
    }

    /// Deleted jobs and removed files in the trash, newest first; none when
    /// it cannot be read (see [`Store::try_trash`]).
    pub fn trash(&self) -> Vec<TrashEntry> {
        self.try_trash().unwrap_or_default()
    }

    /// [`Store::trash`] for whoever shows it: a trash that cannot be read is
    /// an error, never an empty one (`DATA-003`). A missing one is empty.
    pub fn try_trash(&self) -> Result<Vec<TrashEntry>, StoreError> {
        let mut out: Vec<TrashEntry> = self
            .trash_names()?
            .into_iter()
            .filter_map(|name| self.trash_folder(&name).map(|(_, info)| info))
            .collect();
        out.sort_by(|a, b| b.ts_ms.cmp(&a.ts_ms).then(b.entry.cmp(&a.entry)));
        Ok(out)
    }

    /// Removes trash folders older than [`TRASH_KEEP_DAYS`] for good.
    pub(super) fn prune_trash(&self) {
        let keep_ms = TRASH_KEEP_DAYS * 24 * 3600 * 1000;
        let now = now_ms();
        let old = |ts_ms: u64| now.saturating_sub(ts_ms) > keep_ms;
        for e in self.trash() {
            if old(e.ts_ms) {
                let _ = fs::remove_dir_all(self.trash_dir().join(&e.entry));
            }
        }
        // What is left of a job that came back ([`REMOVED_FILES`]).
        for (entry, list) in self.removed_lists() {
            let folder = self.trash_dir().join(&entry);
            let note = fs::symlink_metadata(folder.join(TRASH_INFO));
            let no_entry = note.is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
            if old(list.ts_ms) && no_entry {
                let _ = fs::remove_dir_all(folder);
            }
        }
    }

    /// Brings a deleted job (with its history and files) or a removed file
    /// back from the trash; returns the job's id. A job whose id was taken
    /// in the meantime comes back under a new id, a file under a free name.
    pub fn restore(&self, entry: &str) -> Result<String, StoreError> {
        self.restore_as(entry, USER_ACTOR)
    }

    /// The deleted job (its trash entry) a removed file belongs to: the one
    /// its note names, else the one that listed it when it was deleted.
    fn deleted_job_of(&self, file: &TrashEntry) -> Option<String> {
        file.job_in_trash.clone().or_else(|| {
            self.removed_lists()
                .into_iter()
                .find(|(_, l)| l.entries.contains(&file.entry))
                .map(|(entry, _)| entry)
        })
    }

    /// The job a removed file of the trash goes back into; `None` for a
    /// deleted job (it comes back as a job of its own) or no such entry.
    pub fn trash_file_job(&self, entry: &str) -> Option<String> {
        self.trash_folder(entry)
            .filter(|(_, info)| info.file.is_some())
            .map(|(_, info)| info.id)
    }

    /// [`Store::restore`] by `actor`: a removed file does not go back into
    /// a job an AI may not change now (`check_open`, `fix_rounds_used`),
    /// decided under the job's lock (ARCH-003). The user is never gated.
    pub fn restore_as(&self, entry: &str, actor: &str) -> Result<String, StoreError> {
        self.restore_reported(entry, actor).map(|r| r.id)
    }

    /// [`Store::restore_as`] that also says what the user has to know of it:
    /// a trash note that could not be updated (`DATA-004`), and a job that is
    /// back but cannot be opened (`DATA-003`, hunt 2026-12-31 JOBS-R4-01).
    pub fn restore_reported(&self, entry: &str, actor: &str) -> Result<Restored, StoreError> {
        let gone = || StoreError::NotFound(entry.to_string());
        let Some((folder, info)) = self.trash_folder(entry) else {
            // A trash that cannot be read may well hold it.
            self.trash_names()?;
            return Err(gone());
        };
        let io = |e| StoreError::io(Some(&info.id), e);
        if let Some(name) = &info.file {
            #[cfg(test)]
            before_lock();
            let _lock = self.lock(&info.id)?;
            self.gate_locked(&info.id, actor)?;
            // Again under the lock: another restore may have taken it, or its
            // job was deleted or came back meanwhile.
            let (_, info) = self
                .trash_folder(entry)
                .filter(|(_, now)| now.id == info.id)
                .ok_or_else(gone)?;
            // Its job is deleted (another job may have its id now): the job
            // has to come back first. Where the job came back and the note
            // still names the deletion, nobody knows its id: refused.
            if let Some(job_entry) = self.deleted_job_of(&info) {
                return Err(if self.trash_folder(&job_entry).is_some() {
                    StoreError::FileJobInTrash {
                        id: info.id,
                        file: name.clone(),
                        job_entry,
                    }
                } else {
                    StoreError::FileNotLinked {
                        id: info.id,
                        detail: format!("{TRASH_DIR}/{entry}/files/{name}"),
                    }
                });
            }
            if !self.exists(&info.id) {
                return Err(StoreError::NotFound(info.id));
            }
            let src = folder.join("files").join(name);
            // The free name is taken by an empty file the move replaces.
            let (reserved, used) =
                self.reserve_attachment_name(&info.id, name)
                    .map_err(|e| StoreError::Io {
                        id: Some(info.id.clone()),
                        kind: if e.code == "foreign_entry" {
                            IoKind::Foreign
                        } else {
                            IoKind::Other
                        },
                        detail: e.detail,
                    })?;
            drop(reserved);
            let dest = self.files_dir(&info.id)?.join(&used);
            if let Err(e) = move_path(&src, &dest) {
                let _ = fs::remove_file(&dest);
                return Err(io(e));
            }
            let _ = fs::remove_dir_all(&folder);
            return Ok(Restored {
                id: info.id,
                trash_note_not_written: false,
                unreadable: None,
            });
        }
        let job_file = folder.join(format!("{}.{EXTENSION}", info.id));
        if !job_file.is_file() {
            return Err(gone());
        }
        #[cfg(test)]
        before_lock();
        // A new id is picked and taken in one step (see `save`).
        let _creating = self.creation_lock()?;
        // Again under the lock: another restore may have taken it meanwhile.
        if !job_file.is_file() {
            return Err(gone());
        }
        not_foreign(&self.dir.join(FILES_DIR)).map_err(io)?;
        let id = if self.id_used(&info.id).map_err(io)? {
            self.free_id(if info.name.is_empty() {
                &info.id
            } else {
                &info.name
            })?
        } else {
            info.id.clone()
        };
        let _lock = self.lock(&id)?;
        // Into the library's own folders, never through a link (HUNT-503).
        own_folder(&self.activity_dir()).map_err(io)?;
        own_folder(&self.dir.join(FILES_DIR)).map_err(io)?;
        // Everything or nothing, the project file last: the app's watcher
        // sees the job when it is whole.
        let mut moves = vec![
            (folder.join("files"), self.files_dir(&id)?),
            (folder.join("activity.jsonl"), self.activity_path(&id)?),
            (folder.join("review.json"), self.review_path(&id)?),
            (folder.join("result.json"), self.result_origin_path(&id)?),
            (folder.join("baseline.json"), self.baseline_path(&id)?),
            (folder.join("check.json"), self.check_path(&id)?),
            (
                folder.join("check.notice.json"),
                self.check_notice_path(&id)?,
            ),
        ];
        // The kept copies of damaged check files (fix-m1 BUG-6), at most
        // as many as are kept.
        let mut copies: Vec<String> = fs::read_dir(&folder)
            .map(|d| {
                d.filter_map(|e| e.ok()?.file_name().into_string().ok())
                    .filter(|n| {
                        n.strip_prefix("check.damaged-")
                            .and_then(|t| t.strip_suffix(".json"))
                            .is_some_and(|t| t.parse::<u64>().is_ok())
                    })
                    .collect()
            })
            .unwrap_or_default();
        copies.sort();
        for n in copies.iter().rev().take(MAX_DAMAGED_KEPT) {
            moves.push((
                folder.join(n),
                self.activity_dir().join(format!("{id}.{n}")),
            ));
        }
        moves.push((job_file, self.path(&id)?));
        move_all(&moves).map_err(io)?;
        // Files removed from the job before it was deleted can come back
        // into it again, under the id it has now.
        let listed = self
            .removed_lists()
            .into_iter()
            .find(|(job, _)| job == entry)
            .map_or_else(Vec::new, |(_, l)| l.entries);
        let mut files = self.trash();
        files.retain(|e| {
            e.file.is_some()
                && (e.job_in_trash.as_deref() == Some(entry)
                    || (e.job_in_trash.is_none() && listed.contains(&e.entry)))
        });
        let failed = self.update_notes(files, |e| {
            e.id = id.clone();
            e.job_in_trash = None;
        });
        // Whose file it is stays known where its note does not say it.
        let unsaid: Vec<TrashEntry> = failed
            .iter()
            .filter(|(e, _)| e.job_in_trash.is_none())
            .map(|(e, _)| e.clone())
            .collect();
        if unsaid.is_empty() {
            let _ = fs::remove_dir_all(&folder);
        } else {
            // Written over with those only; the longer list does as well.
            let _ = write_removed_files(&folder, info.ts_ms, &unsaid);
            for e in fs::read_dir(&folder).into_iter().flatten().flatten() {
                if e.file_name() != REMOVED_FILES {
                    let _ = fs::remove_file(e.path());
                }
            }
        }
        // Back as it was, damaged or too new as well: the file is the user's.
        let unreadable = self.load(&id).err().map(|e| BrokenFile {
            id: id.clone(),
            code: e.code(),
            detail: e.to_string(),
        });
        Ok(Restored {
            trash_note_not_written: self.notes_or_notice(&id, &failed),
            unreadable,
            id,
        })
    }
}

/// Writes the list of `files` into the trash folder of their deleted job.
fn write_removed_files(folder: &Path, ts_ms: u64, files: &[TrashEntry]) -> std::io::Result<()> {
    let list = RemovedFiles {
        ts_ms,
        entries: files.iter().map(|e| e.entry.clone()).collect(),
    };
    let text = serde_json::to_string(&list).map_err(std::io::Error::other)?;
    write_atomic(&folder.join(REMOVED_FILES), &text)
}
