//! File names of job bundles: what lies in one, and what one is called
//! (hunt 2026-12-31).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Barrier;

use tectora_core::bundle;
use tectora_core::store::{Store, now_ms};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tectora-bundle-names-{name}-{}-{}",
        std::process::id(),
        now_ms()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn project() -> tectora_core::Project {
    tectora_core::examples::find("gable").unwrap().project()
}

fn bundle_with(path: &Path, entry: &str) {
    let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    zip.start_file("project.tectora", opts).unwrap();
    zip.write_all(project().to_json().unwrap().as_bytes())
        .unwrap();
    zip.start_file(format!("files/{entry}"), opts).unwrap();
    zip.write_all(b"MZ").unwrap();
    zip.finish().unwrap();
}

/// LIB-01: the type of `evil.exe ` was not judged, since it is no valid
/// name, and then it was stored as `evil.exe`.
#[test]
fn a_program_with_blanks_around_its_name_does_not_come_in_with_a_bundle() {
    let dir = folder("program");
    let store = Store::new(dir.join("lib")).unwrap();
    let file = dir.join("job.tectorajob");
    for name in [
        "evil.exe",
        "evil.exe ",
        " evil.exe",
        "evil.exe  ",
        "run.command\n",
        "run.command\r\n",
        "run.command\t",
        "\u{a0}x.bat",
        "a.exe\u{a0}",
        "a.exe\u{3000}",
        "a.exe\u{85}",
        "a.exe\u{2028}",
        "plan.pdf.exe ",
        // Not a document as it is, as "attach a file" says.
        "plan.pdf ",
        "plan.pdf\n",
    ] {
        bundle_with(&file, name);
        let e = bundle::import(&store, &file).expect_err(name);
        assert_eq!(e.code, "unsupported_type", "{name:?}: {e}");
    }
    // No name of a file at all, trimmed or not.
    for name in [
        "a.lnk.",
        "a.exe. ",
        "a.exe\u{200b}",
        "a.exe\u{0}",
        "a.exe\u{7f}",
        "plan.pdf.",
        " .pdf",
    ] {
        bundle_with(&file, name);
        assert!(bundle::import(&store, &file).is_err(), "{name:?} came in");
    }
    assert!(store.list().is_empty(), "a refused bundle left a job");
    let left = fs::read_dir(store.dir.join(".files")).map_or(0, |d| d.count());
    assert_eq!(left, 0, "a refused bundle left files");
    for (name, stored) in [
        ("Řez A - A (2).pdf", "Řez A - A (2).pdf"),
        ("foto  dům.JPG", "foto  dům.JPG"),
        (" plan.pdf", "plan.pdf"),
    ] {
        bundle_with(&file, name);
        let id = bundle::import(&store, &file).unwrap();
        let files = store.try_attachments(&id).unwrap();
        assert_eq!(files.len(), 1, "{name:?}");
        assert_eq!(files[0].name, stored);
    }
    let _ = fs::remove_dir_all(dir);
}

/// "Attach a file" judges the same names alike.
#[cfg(unix)]
#[test]
fn attaching_a_file_refuses_the_names_an_import_refuses() {
    let dir = folder("attach");
    let store = Store::new(dir.join("lib")).unwrap();
    let id = store.save(None, &project()).unwrap();
    for name in ["evil.exe ", "run.command\n", "plan.pdf ", "a.lnk."] {
        let src = dir.join(name);
        fs::write(&src, b"x").unwrap();
        let e = store.attach_file(&id, &src).unwrap_err();
        assert_eq!(e.code, "not_attachable", "{name:?}: {e}");
    }
    let src = dir.join(" plan.pdf");
    fs::write(&src, b"x").unwrap();
    assert_eq!(store.attach_file(&id, &src).unwrap(), "plan.pdf");
    let _ = fs::remove_dir_all(dir);
}

/// LIB-12: the part file's name was longer than the bundle's, so a name of
/// 249 to 255 bytes ended in "File name too long (os error 36)".
#[test]
fn every_name_the_file_system_takes_is_exported() {
    let dir = folder("long");
    let store = Store::new(dir.join("lib")).unwrap();
    let id = store.save(None, &project()).unwrap();
    for len in [248, 249, 252, 255] {
        let name = "n".repeat(len - ".tectorajob".len()) + ".tectorajob";
        let dest = dir.join(&name);
        bundle::export(&store, &id, &dest).unwrap_or_else(|e| panic!("{len} bytes: {e}"));
        bundle::import(&store, &dest).unwrap();
    }
    let dest = dir.join("n".repeat(245) + ".tectorajob");
    let e = bundle::export(&store, &id, &dest).unwrap_err();
    assert_eq!(e.code, "invalid_name", "{e}");
    let _ = fs::remove_dir_all(dir);
}

/// ERRJ-04: a file of the library that does not open was "imported" under
/// an empty name.
#[test]
fn a_library_file_that_does_not_open_is_refused_as_one_from_elsewhere() {
    let dir = folder("damaged");
    let store = Store::new(dir.join("lib")).unwrap();
    let whole = project().to_json().unwrap();
    let newer = {
        let mut v: serde_json::Value = serde_json::from_str(&whole).unwrap();
        v["schema_version"] = 99.into();
        v.to_string()
    };
    for (stem, text, code) in [
        ("cut", &whole[..300], "unreadable"),
        ("no-json", "{ not json", "unreadable"),
        ("newer", newer.as_str(), "newer_format"),
    ] {
        for at in [store.dir.clone(), dir.clone()] {
            let file = at.join(format!("{stem}.tectora"));
            fs::write(&file, text).unwrap();
            let e = bundle::open_path_named(&store, &file).expect_err(stem);
            assert_eq!(e.code, code, "{}: {e}", file.display());
            assert_eq!(fs::read(&file).unwrap(), text.as_bytes());
        }
    }
    let id = store.save(None, &project()).unwrap();
    let opened = bundle::open_path_named(&store, &store.path(&id).unwrap()).unwrap();
    assert_eq!((opened.id, opened.name), (id, project().name));
    let _ = fs::remove_dir_all(dir);
}

/// LIB-02: exports under one name at the same moment were told one path,
/// and the last one replaced the others.
#[test]
fn exports_under_one_name_at_once_give_a_file_each() {
    const N: usize = 8;
    let dir = folder("at-once");
    let store = Store::new(dir.join("lib")).unwrap();
    let ids: Vec<String> = (0..N)
        .map(|n| {
            let mut p = project();
            p.name = format!("Job {n}");
            store.save(None, &p).unwrap()
        })
        .collect();
    let exports = store.dir.join(bundle::EXPORTS_DIR);
    for round in 0..5 {
        let name = format!("offer {round}");
        let barrier = Barrier::new(N);
        let mut paths: Vec<PathBuf> = std::thread::scope(|s| {
            let threads: Vec<_> = (ids.iter().enumerate())
                .map(|(n, id)| {
                    let (store, barrier, name) = (&store, &barrier, &name);
                    s.spawn(move || {
                        barrier.wait();
                        let (path, m) = bundle::export_named(store, id, name).unwrap();
                        assert_eq!(m.name, format!("Job {n}"));
                        (n, path)
                    })
                })
                .collect();
            (threads.into_iter())
                .map(|t| t.join().unwrap())
                .map(|(n, path)| {
                    assert_eq!(name_in(&path), format!("Job {n}"), "{}", path.display());
                    path
                })
                .collect()
        });
        paths.sort();
        paths.dedup();
        assert_eq!(paths.len(), N, "round {round}: {paths:?}");
        assert!(paths.contains(&exports.join(format!("offer {round}.tectorajob"))));
        assert!(paths.contains(&exports.join(format!("offer {round} ({N}).tectorajob"))));
    }
    assert_eq!(fs::read_dir(&exports).unwrap().count(), 5 * N);
    // A path the user chose is replaced, as the save dialog asked.
    let chosen = exports.join("offer 0.tectorajob");
    bundle::export(&store, &ids[3], &chosen).unwrap();
    bundle::export(&store, &ids[4], &chosen).unwrap();
    assert_eq!(name_in(&chosen), "Job 4");
    let _ = fs::remove_dir_all(dir);
}

/// The name of the job in the bundle at `path`.
fn name_in(path: &Path) -> String {
    let mut zip = zip::ZipArchive::new(fs::File::open(path).unwrap()).unwrap();
    let v: serde_json::Value =
        serde_json::from_reader(zip.by_name("project.tectora").unwrap()).unwrap();
    v["name"].as_str().unwrap().to_string()
}
