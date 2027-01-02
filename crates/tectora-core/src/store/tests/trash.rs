//! Delete, trash and restore.

use super::*;

/// HUNTIO-011: a file removed from a job that was then deleted does not
/// go into a new job that took the old id; it comes back with its job.
#[test]
fn a_removed_file_returns_to_its_own_job() {
    let store = temp_store("trash-file");
    let p = examples::find("hip").unwrap().project();
    let mut named = p.clone();
    named.name = "D".into();
    let old = store.save_as(None, &named, USER_ACTOR, "create").unwrap();
    store.add_attachment(&old, "plan.pdf", b"%PDF old").unwrap();
    let file = store
        .remove_attachment(&old, "plan.pdf", USER_ACTOR, "not needed")
        .unwrap();
    let job = store.delete(&old, USER_ACTOR, "done").unwrap();
    let new = store.save_as(None, &named, USER_ACTOR, "create").unwrap();
    assert_eq!(new, old, "the new job takes the free id");
    assert!(store.restore(&file.entry).is_err());
    assert!(store.attachments(&new).is_empty());
    let back = store.restore(&job.entry).unwrap();
    assert_ne!(back, new);
    assert_eq!(store.restore(&file.entry).unwrap(), back);
    assert_eq!(
        fs::read(store.attachment_path(&back, "plan.pdf").unwrap()).unwrap(),
        b"%PDF old"
    );
    assert!(store.attachments(&new).is_empty());
    let _ = fs::remove_dir_all(&store.dir);
}

#[test]
fn deletes_go_to_the_trash_which_forgets_after_a_month() {
    // ARCH-004: a delete is reversible, and the trash does not grow forever.
    let store = temp_store("trash");
    let id = store
        .save_as(
            None,
            &examples::find("gable").unwrap().project(),
            "claude",
            "create",
        )
        .unwrap();
    store.add_attachment(&id, "plan.pdf", b"%PDF").unwrap();
    let old = store.trash_dir().join("1-old");
    fs::create_dir_all(&old).unwrap();
    let stale = TrashEntry {
        entry: "1-old".into(),
        id: "old".into(),
        name: "Old".into(),
        file: None,
        ts_ms: 1,
        actor: USER_ACTOR.into(),
        summary: "long ago".into(),
        job_in_trash: None,
    };
    fs::write(old.join(TRASH_INFO), serde_json::to_string(&stale).unwrap()).unwrap();
    let e = store.delete(&id, "claude", "Old draft").unwrap();
    assert!(!old.exists(), "older than {TRASH_KEEP_DAYS} days");
    assert!(!store.exists(&id) && store.attachments(&id).is_empty());
    assert_eq!(store.trash(), std::slice::from_ref(&e));
    assert_eq!(
        (e.actor.as_str(), e.summary.as_str()),
        ("claude", "Old draft")
    );
    // The id was taken again meanwhile: the job comes back beside it.
    store
        .save(Some(id.clone()), &Project::new("Other"))
        .unwrap();
    let back = store.restore(&e.entry).unwrap();
    assert_ne!(back, id);
    assert_eq!(store.attachments(&back).len(), 1);
    assert_eq!(store.activity(&back).unwrap().len(), 1);
    assert!(store.trash().is_empty());
    assert_eq!(store.restore("nope").unwrap_err().code(), "not_found");
    let _ = fs::remove_dir_all(&store.dir);
}

#[test]
fn a_delete_that_cannot_move_every_file_leaves_the_job_whole() {
    // ERR-005: a drawing open in a viewer on Windows makes the files
    // folder unmovable; the delete must then fail with nothing moved.
    let store = temp_store("delete-fails");
    let id = store
        .save_as(None, &Project::new("Novák"), "claude", "create")
        .unwrap();
    store.add_attachment(&id, "plan.pdf", b"%PDF").unwrap();
    store.mark_reviewed(&id, 7).unwrap();
    let before = fs::read(store.path(&id).unwrap()).unwrap();
    for stuck in [
        store.files_dir(&id).unwrap(),
        store.activity_path(&id).unwrap(),
        store.review_path(&id).unwrap(),
        store.path(&id).unwrap(),
    ] {
        FAIL_MOVE.with(|f| *f.borrow_mut() = vec![stuck.clone()]);
        let e = store.delete(&id, USER_ACTOR, "test").unwrap_err();
        assert_eq!(e.code(), "permission_denied", "{}", stuck.display());
        assert_eq!(fs::read(store.path(&id).unwrap()).unwrap(), before);
        assert_eq!(store.attachments(&id).len(), 1, "{}", stuck.display());
        assert_eq!(store.activity(&id).unwrap().len(), 1, "{}", stuck.display());
        assert_eq!(store.reviewed_at(&id), 7, "{}", stuck.display());
        assert!(store.trash().is_empty(), "{}", stuck.display());
    }
    FAIL_MOVE.with(|f| f.borrow_mut().clear());
    store.delete(&id, USER_ACTOR, "test").unwrap();
    assert!(!store.exists(&id) && store.attachments(&id).is_empty());
    let _ = fs::remove_dir_all(&store.dir);
}

#[test]
fn a_restore_that_cannot_move_every_file_keeps_the_trash_entry() {
    let store = temp_store("restore-fails");
    let id = store
        .save_as(None, &Project::new("Novák"), "claude", "create")
        .unwrap();
    store.add_attachment(&id, "plan.pdf", b"%PDF").unwrap();
    let e = store.delete(&id, USER_ACTOR, "test").unwrap();
    let folder = store.trash_dir().join(&e.entry);
    FAIL_MOVE.with(|f| *f.borrow_mut() = vec![folder.join("files")]);
    assert_eq!(
        store.restore(&e.entry).unwrap_err().code(),
        "permission_denied"
    );
    assert!(!store.exists(&id));
    assert!(store.activity(&id).unwrap().is_empty());
    assert_eq!(store.trash().len(), 1);
    FAIL_MOVE.with(|f| f.borrow_mut().clear());
    assert_eq!(store.restore(&e.entry).unwrap(), id);
    assert_eq!(store.attachments(&id).len(), 1);
    assert_eq!(store.activity(&id).unwrap().len(), 1);
    let _ = fs::remove_dir_all(&store.dir);
}

/// Runs `act` between the next look and the lock of a delete or a restore on
/// this thread, as another program's act that lands there.
fn meanwhile(store: &Store, act: impl FnOnce(&Store) + 'static) {
    let other = Store::at(store.dir.clone());
    BEFORE_LOCK.with(|b| *b.borrow_mut() = Some(Box::new(move || act(&other))));
}

fn while_notes_fail<T>(entries: &[&str], f: impl FnOnce() -> T) -> T {
    let entries = entries.iter().map(|e| e.to_string()).collect();
    FAIL_TRASH_NOTE.with(|n| *n.borrow_mut() = entries);
    let out = f();
    FAIL_TRASH_NOTE.with(|n| n.borrow_mut().clear());
    out
}

fn folders(store: &Store) -> usize {
    fs::read_dir(store.trash_dir()).unwrap().count()
}

/// The user's job `name` with the drawing `plan.pdf` removed from it: the
/// job's id and the drawing's trash entry.
fn job_with_a_removed_file(store: &Store, name: &str) -> (String, String) {
    let id = named_job(store, name);
    store.add_attachment(&id, "plan.pdf", b"%PDF old").unwrap();
    let file = store
        .remove_attachment(&id, "plan.pdf", USER_ACTOR, "not needed")
        .unwrap();
    (id, file.entry)
}

fn named_job(store: &Store, name: &str) -> String {
    let mut p = examples::find("hip").unwrap().project();
    p.name = name.into();
    store.save_as(None, &p, USER_ACTOR, "create").unwrap()
}

/// The live line names the note of trash entry `entry`.
fn note_told(store: &Store, entry: &str) -> bool {
    store.live().is_some_and(|l| {
        l.kind.as_deref() == Some("trash_note_not_written")
            && l.name.as_deref() == Some(format!(".trash/{entry}/{TRASH_INFO}").as_str())
    })
}

/// `DATA-003` (hunt 2026-12-31 LIB-04, WR-05): both answered `deleted`, and an
/// entry with nothing but its note stayed in the trash.
#[test]
fn of_two_deletes_at_once_the_second_finds_no_job() {
    let store = temp_store("delete-twice");
    let id = named_job(&store, "D");
    let job = id.clone();
    meanwhile(&store, move |other| {
        other.delete(&job, "claude", "first").unwrap();
    });
    let e = store.delete(&id, USER_ACTOR, "second").unwrap_err();
    assert_eq!(e, StoreError::NotFound(id.clone()));
    let left = store.trash();
    assert_eq!((left.len(), folders(&store)), (1, 1), "{left:?}");
    assert_eq!(left[0].summary, "first");
    assert_eq!(store.restore(&left[0].entry).unwrap(), id);
    let _ = fs::remove_dir_all(&store.dir);
}

/// `DATA-003` (hunt 2026-12-31 LIB-04, WR-04): the second answered with an id
/// no job has.
#[test]
fn of_two_restores_at_once_the_second_finds_no_entry() {
    let store = temp_store("restore-twice");
    let (id, file) = job_with_a_removed_file(&store, "D");
    let job = store.delete(&id, USER_ACTOR, "done").unwrap().entry;
    for (entry, what) in [(job, "a job"), (file, "a file")] {
        let first = entry.clone();
        let want = id.clone();
        meanwhile(&store, move |other| {
            assert_eq!(other.restore(&first).unwrap(), want);
        });
        let e = store.restore(&entry).unwrap_err();
        assert_eq!(e, StoreError::NotFound(entry), "{what}");
    }
    let jobs = store.list();
    assert_eq!(jobs.iter().map(|j| &j.id).collect::<Vec<_>>(), [&id]);
    assert_eq!(store.attachments(&id).len(), 1);
    assert_eq!(folders(&store), 0);
    let _ = fs::remove_dir_all(&store.dir);
}

/// The same with real threads, for what the ordered tests cannot see.
#[test]
fn deletes_and_restores_from_two_threads_leave_no_ghost() {
    let store = temp_store("trash-race");
    let id = named_job(&store, "D");
    let both = |act: &(dyn Fn(&Store) -> Result<String, StoreError> + Sync)| {
        let start = std::sync::Barrier::new(2);
        let run = || {
            let s = Store::at(store.dir.clone());
            start.wait();
            act(&s)
        };
        let (a, b) = std::thread::scope(|t| {
            let (a, b) = (t.spawn(run), t.spawn(run));
            (a.join().unwrap(), b.join().unwrap())
        });
        let (won, lost) = if a.is_ok() { (a, b) } else { (b, a) };
        assert_eq!(lost.expect_err("both succeeded").code(), "not_found");
        won.unwrap()
    };
    for round in 0..200 {
        let entry = both(&|s| s.delete(&id, USER_ACTOR, "x").map(|e| e.entry));
        assert_eq!(store.trash().len(), 1, "round {round}");
        assert_eq!(both(&|s| s.restore(&entry)), id, "round {round}");
        assert_eq!(folders(&store), 0, "round {round}");
    }
    assert_eq!(store.list().len(), 1);
    let _ = fs::remove_dir_all(&store.dir);
}

/// `DATA-004`, `DATA-003` (hunt 2026-12-31 ERRJ-05): the note of a removed
/// file could not be updated when its job was deleted. That is told, and the
/// file never goes into the job that took the id: it comes back with its own.
#[test]
fn a_removed_file_whose_note_was_not_updated_never_goes_into_another_job() {
    let store = temp_store("trash-note-delete");
    let (old, file) = job_with_a_removed_file(&store, "D");
    let job = while_notes_fail(&[&file], || {
        store.delete(&old, USER_ACTOR, "done").unwrap().entry
    });
    assert!(note_told(&store, &file), "{:?}", store.live());
    let new = named_job(&store, "D");
    assert_eq!(new, old, "the new job takes the free id");
    let e = store.restore(&file).unwrap_err();
    assert_eq!(e.code(), "file_job_in_trash", "{e}");
    assert!(e.to_string().contains(&job), "names what to restore: {e}");
    assert!(store.attachments(&new).is_empty(), "another job's drawing");
    // The new job is deleted as well: the file is still not its own.
    let second = store.delete(&new, USER_ACTOR, "done").unwrap().entry;
    assert_eq!(store.restore(&second).unwrap(), new);
    let e = store.restore(&file).unwrap_err();
    assert_eq!(e.code(), "file_job_in_trash", "{e}");
    assert!(e.to_string().contains(&job), "names what to restore: {e}");
    assert!(store.attachments(&new).is_empty(), "another job's drawing");

    let back = store.restore(&job).unwrap();
    assert_ne!(back, new);
    assert_eq!(store.restore(&file).unwrap(), back);
    assert_eq!(store.attachments(&back).len(), 1);
    assert!(store.attachments(&new).is_empty());
    assert_eq!(folders(&store), 0);
    let _ = fs::remove_dir_all(&store.dir);
}

/// The same when the note cannot be updated as the job comes back, whether or
/// not it could at the delete: which job the file belongs to is not known any
/// more, so its restore is refused with a reason that says where it lies.
#[test]
fn a_removed_file_whose_job_came_back_without_its_note_is_refused_with_a_reason() {
    for noted_at_the_delete in [true, false] {
        let store = temp_store("trash-note-restore");
        let (old, file) = job_with_a_removed_file(&store, "D");
        let failing: &[&str] = if noted_at_the_delete { &[] } else { &[&file] };
        let job = while_notes_fail(failing, || {
            store.delete(&old, USER_ACTOR, "done").unwrap().entry
        });
        let new = named_job(&store, "D");
        assert_eq!(new, old);
        let back = while_notes_fail(&[&file], || store.restore(&job).unwrap());
        assert_ne!(back, new);
        assert!(note_told(&store, &file), "{:?}", store.live());
        let e = store.restore(&file).unwrap_err();
        assert_eq!(e.code(), "file_not_linked", "{e}");
        assert!(e.to_string().contains(&file), "{e}");
        assert!(store.attachments(&new).is_empty(), "another job's drawing");
        assert!(store.attachments(&back).is_empty());
        // The file is kept and listed, the job that came back is not.
        let listed: Vec<String> = store.trash().into_iter().map(|e| e.entry).collect();
        assert_eq!(listed, [file.as_str()]);
        assert!(
            store
                .trash_dir()
                .join(&file)
                .join("files")
                .join("plan.pdf")
                .is_file()
        );
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// Where the job comes back under its old id the note is right as it is.
#[test]
fn a_removed_file_goes_back_when_its_note_never_had_to_change() {
    let store = temp_store("trash-note-same");
    let (id, file) = job_with_a_removed_file(&store, "D");
    while_notes_fail(&[&file], || {
        let job = store.delete(&id, USER_ACTOR, "done").unwrap().entry;
        assert_eq!(store.restore(&job).unwrap(), id);
    });
    assert_eq!(store.restore(&file).unwrap(), id);
    assert_eq!(store.attachments(&id).len(), 1);
    assert_eq!(folders(&store), 0);
    let _ = fs::remove_dir_all(&store.dir);
}

/// What is kept to tell whose file it was goes after a month, as the trash.
#[test]
fn the_record_of_a_job_that_came_back_is_forgotten_after_a_month() {
    let store = temp_store("trash-note-prune");
    let (old, file) = job_with_a_removed_file(&store, "D");
    let job = while_notes_fail(&[&file], || {
        store.delete(&old, USER_ACTOR, "done").unwrap().entry
    });
    let new = named_job(&store, "D");
    while_notes_fail(&[&file], || store.restore(&job).unwrap());
    let kept = store.trash_dir().join(&job);
    assert!(kept.is_dir());
    let list = kept.join("removed_files.json");
    let mut v: serde_json::Value = serde_json::from_slice(&fs::read(&list).unwrap()).unwrap();
    store.prune_trash();
    assert!(kept.is_dir(), "not before");
    v["ts_ms"] = 1.into();
    fs::write(&list, v.to_string()).unwrap();
    store.delete(&new, USER_ACTOR, "x").unwrap();
    assert!(!kept.exists());
    let _ = fs::remove_dir_all(&store.dir);
}

/// `DATA-010` for the trash (hunt 2026-12-31 ERRJ-06): a trash that cannot be
/// read was listed as an empty one, and a restore from it as "not found".
#[test]
fn a_trash_that_cannot_be_read_is_an_error_and_a_missing_one_is_empty() {
    let store = temp_store("trash-unread");
    assert_eq!(store.try_trash().unwrap(), []);
    let id = named_job(&store, "D");
    let job = store.delete(&id, USER_ACTOR, "done").unwrap();
    FAIL_TRASH_LIST.with(|f| f.set(true));
    let listed = store.try_trash();
    let unknown = store.restore("1-gone").unwrap_err();
    FAIL_TRASH_LIST.with(|f| f.set(false));
    for e in [listed.unwrap_err(), unknown] {
        assert_eq!(e.code(), "permission_denied", "{e}");
        assert!(e.to_string().contains(TRASH_DIR), "{e}");
    }
    assert_eq!(store.try_trash().unwrap(), std::slice::from_ref(&job));
    assert_eq!(store.restore("1-gone").unwrap_err().code(), "not_found");
    // A file or a link in its place is no empty trash either.
    let aside = store.dir.join("aside");
    fs::rename(store.trash_dir(), &aside).unwrap();
    let refused = || {
        for e in [
            store.try_trash().unwrap_err(),
            store.restore(&job.entry).unwrap_err(),
        ] {
            assert_eq!(e.code(), "foreign_entry", "{e}");
        }
    };
    fs::write(store.trash_dir(), "x").unwrap();
    refused();
    fs::remove_file(store.trash_dir()).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&aside, store.trash_dir()).unwrap();
        refused();
        fs::remove_file(store.trash_dir()).unwrap();
    }
    let _ = fs::remove_dir_all(&store.dir);
}

/// `DATA-003` (hunt 2026-12-31 SES-06): it answered "project not found", also
/// while another job had that id. The refusal names what to restore first.
#[test]
fn a_file_whose_job_is_in_the_trash_says_to_restore_the_job_first() {
    let store = temp_store("trash-file-first");
    let (id, file) = job_with_a_removed_file(&store, "D");
    let job = store.delete(&id, USER_ACTOR, "done").unwrap().entry;
    for another in [false, true] {
        if another {
            assert_eq!(named_job(&store, "D"), id);
        }
        let e = store.restore(&file).unwrap_err();
        assert_eq!(e.code(), "file_job_in_trash", "{e}");
        assert_eq!(e.id(), Some(id.as_str()));
        let text = e.to_string();
        for part in ["plan.pdf", job.as_str(), "in the trash"] {
            assert!(text.contains(part), "{text}");
        }
        assert!(!text.contains("not found"), "{text}");
    }
    let back = store.restore(&job).unwrap();
    assert_eq!(store.restore(&file).unwrap(), back);
    let _ = fs::remove_dir_all(&store.dir);
}

/// Hunt 2026-12-31 JOBS-R4-01: a job whose file in the trash cannot be opened
/// comes back all the same, and the answer says so with the code the library
/// gives for it.
#[test]
fn a_job_that_comes_back_unreadable_is_restored_and_said() {
    let store = temp_store("trash-damaged");
    let p = examples::find("gable").unwrap().project();
    for (code, text) in [
        ("unreadable", "{ x".to_string()),
        ("newer_format", r#"{"schema_version": 999}"#.to_string()),
    ] {
        let id = store.save_as(None, &p, USER_ACTOR, "Made.").unwrap();
        let entry = store.delete(&id, USER_ACTOR, "Old").unwrap().entry;
        let file = store.trash_dir().join(&entry);
        fs::write(file.join(format!("{id}.{EXTENSION}")), &text).unwrap();
        let back = store.restore_reported(&entry, USER_ACTOR).unwrap();
        assert_eq!(back.id, id);
        let broken = back.unreadable.expect("said");
        assert_eq!((broken.id.as_str(), broken.code), (id.as_str(), code));
        // The file is back as it was, and the library lists it as broken.
        assert_eq!(fs::read_to_string(store.path(&id).unwrap()).unwrap(), text);
        let (_, listed) = store.scan().unwrap();
        assert!(listed.iter().any(|b| b.id == id && b.code == code));
        assert!(store.trash().is_empty());
        fs::remove_file(store.path(&id).unwrap()).unwrap();
    }
    // A job that opens, and a file put back into one, say nothing of it.
    let id = store.save_as(None, &p, USER_ACTOR, "Made.").unwrap();
    store.add_attachment(&id, "plan.pdf", b"%PDF").unwrap();
    let file = store
        .remove_attachment(&id, "plan.pdf", USER_ACTOR, "Wrong")
        .unwrap();
    let back = store.restore_reported(&file.entry, USER_ACTOR).unwrap();
    assert!(back.unreadable.is_none());
    let entry = store.delete(&id, USER_ACTOR, "Old").unwrap().entry;
    let back = store.restore_reported(&entry, USER_ACTOR).unwrap();
    assert!(back.unreadable.is_none() && !back.trash_note_not_written);
    let _ = fs::remove_dir_all(&store.dir);
}
