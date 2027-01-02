//! Job files, bundles and attached files the command line and the MCP
//! server refuse or keep (hunt 2026-12-31), run as a program of its own.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tectora_core::store::{Store, now_ms};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tectora-cli-files-{name}-{}-{}",
        std::process::id(),
        now_ms()
    ));
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    dir
}

fn tectora(dir: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_tectora"));
    c.env("TECTORA_CONFIG_DIR", dir.join("config"));
    c.current_dir(dir);
    c
}

/// The answers of `tectora mcp` on `<dir>/lib` to `calls`, each the
/// structured answer or the error's text; `command` is `tectora(dir)`,
/// changed as the test needs.
fn mcp(mut command: Command, dir: &Path, calls: &[(&str, Value)]) -> Vec<Result<Value, String>> {
    let mut child = command
        .arg("mcp")
        .arg("--dir")
        .arg(dir.join("lib"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut lines = vec![
        json!({ "jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
            "protocolVersion": "2025-06-18", "capabilities": {},
            "clientInfo": { "name": "test", "version": "1" } } }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
    ];
    for (i, (tool, args)) in calls.iter().enumerate() {
        lines.push(
            json!({ "jsonrpc": "2.0", "id": i + 1, "method": "tools/call",
            "params": { "name": tool, "arguments": args } }),
        );
    }
    let mut stdin = child.stdin.take().unwrap();
    for l in lines {
        writeln!(stdin, "{l}").unwrap();
    }
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    let answers: Vec<Value> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    (1..=calls.len())
        .map(|id| {
            let a = (answers.iter().find(|a| a["id"] == id))
                .unwrap_or_else(|| panic!("no answer {id}: {answers:?}"));
            let text = a["result"]["content"][0]["text"].as_str().unwrap();
            match a["result"]["isError"] == true {
                true => Err(text.to_string()),
                false => Ok(serde_json::from_str(text).unwrap()),
            }
        })
        .collect()
}

fn refused(out: Output, why: &str) {
    let err = String::from_utf8_lossy(&out.stderr) + String::from_utf8_lossy(&out.stdout);
    assert!(!out.status.success(), "{err}");
    assert!(err.contains(why), "{err}");
}

fn project() -> tectora_core::Project {
    tectora_core::examples::find("gable").unwrap().project()
}

/// A ZIP with the job and one attached file, stored without compression
/// (this crate has no ZIP writer).
fn bundle_with(path: &Path, entry: &str) {
    let job = project().to_json().unwrap();
    let files = [
        ("project.tectora".to_string(), job.as_bytes()),
        (format!("files/{entry}"), b"MZ".as_slice()),
    ];
    let (mut zip, mut central) = (Vec::new(), Vec::new());
    for (name, bytes) in &files {
        let at = zip.len() as u32;
        let mut crc = flate2::Crc::new();
        crc.update(bytes);
        let mut head = Vec::new();
        // Version 2.0, names in UTF-8, stored, no time.
        for n in [20u16, 0x800, 0, 0, 0] {
            head.extend(n.to_le_bytes());
        }
        for n in [crc.sum(), bytes.len() as u32, bytes.len() as u32] {
            head.extend(n.to_le_bytes());
        }
        head.extend((name.len() as u16).to_le_bytes());
        head.extend(0u16.to_le_bytes());
        zip.extend(b"PK\x03\x04");
        zip.extend(&head);
        zip.extend(name.as_bytes());
        zip.extend(*bytes);
        central.extend(b"PK\x01\x02");
        central.extend(20u16.to_le_bytes());
        central.extend(&head);
        central.extend([0; 10]);
        central.extend(at.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let at = zip.len() as u32;
    zip.extend(&central);
    zip.extend(b"PK\x05\x06");
    zip.extend([0; 4]);
    for _ in 0..2 {
        zip.extend((files.len() as u16).to_le_bytes());
    }
    zip.extend((central.len() as u32).to_le_bytes());
    zip.extend(at.to_le_bytes());
    zip.extend([0; 2]);
    std::fs::write(path, zip).unwrap();
}

/// LIB-01 on the command line and over MCP.
#[test]
fn import_job_refuses_a_program_with_a_blank_after_its_name() {
    let dir = folder("program");
    let exports = dir.join("lib").join("exports");
    std::fs::create_dir_all(&exports).unwrap();
    let file = exports.join("job.tectorajob");
    let import = || {
        tectora(&dir)
            .arg("import-job")
            .arg(&file)
            .arg("--dir")
            .arg(dir.join("lib"))
            .output()
            .unwrap()
    };
    let store = Store::new(dir.join("lib")).unwrap();
    for name in ["evil.exe ", "run.command\n", "a.exe\u{3000}"] {
        bundle_with(&file, name);
        refused(import(), "not a file type Tectora attaches");
        let args = json!({ "path": file, "summary": "Import" });
        let e = mcp(tectora(&dir), &dir, &[("import_job", args)])
            .remove(0)
            .unwrap_err();
        assert!(e.contains("not a file type Tectora attaches"), "{e}");
    }
    assert!(store.list().is_empty());
    bundle_with(&file, "Řez A - A.pdf");
    let out = import();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let id = store.list().remove(0).id;
    assert_eq!(store.try_attachments(&id).unwrap()[0].name, "Řez A - A.pdf");
    let _ = std::fs::remove_dir_all(dir);
}

/// ERRJ-04, LIB-13 on the command line and over MCP.
#[test]
fn import_job_of_a_damaged_job_in_the_library_is_refused() {
    let dir = folder("damaged");
    let whole = project().to_json().unwrap();
    let file = dir.join("lib").join("cut.tectora");
    std::fs::write(&file, &whole[..300]).unwrap();
    let import = |file: &Path| {
        tectora(&dir)
            .arg("import-job")
            .arg(file)
            .arg("--dir")
            .arg(dir.join("lib"))
            .output()
            .unwrap()
    };
    refused(import(&file), "damaged");
    let args = json!({ "path": file, "summary": "Import" });
    let e = mcp(tectora(&dir), &dir, &[("import_job", args)])
        .remove(0)
        .unwrap_err();
    assert!(e.contains("damaged"), "{e}");
    std::fs::write(&file, &whole).unwrap();
    let out = import(&file);
    assert!(out.status.success());
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        (&v["id"], &v["name"]),
        (&json!("cut"), &json!(project().name))
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// LIB-12 on the command line.
#[test]
fn export_job_takes_a_file_name_as_long_as_the_file_system_does() {
    let dir = folder("long");
    let store = Store::new(dir.join("lib")).unwrap();
    let id = store.save(None, &project()).unwrap();
    let export = |len: usize| {
        tectora(&dir)
            .args(["export-job", &id])
            .arg(dir.join("n".repeat(len - ".tectorajob".len())))
            .arg("--dir")
            .arg(dir.join("lib"))
            .output()
            .unwrap()
    };
    for len in [249, 255] {
        let out = export(len);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{len}: {err}");
    }
    refused(export(256), "plain file name");
    let _ = std::fs::remove_dir_all(dir);
}

/// ERRJ-02, LIB-03 on the command line and over MCP, with a folder the
/// system refuses to list. Root reads every folder, so the program runs as
/// "nobody" there.
#[cfg(unix)]
#[test]
fn an_unreadable_files_folder_stops_an_export_a_copy_and_the_listing() {
    use std::os::unix::fs::{PermissionsExt, chown};
    use std::os::unix::process::CommandExt;
    const NOBODY: u32 = 65534;
    let dir = folder("unread");
    let store = Store::new(dir.join("lib")).unwrap();
    let id = store.save(None, &project()).unwrap();
    store.add_attachment(&id, "plan.pdf", b"%PDF").unwrap();
    std::fs::create_dir_all(dir.join("config")).unwrap();
    let files = store.files_dir(&id).unwrap();
    let mode = |m| std::fs::set_permissions(&files, PermissionsExt::from_mode(m)).unwrap();
    mode(0o000);
    let root = std::fs::read_dir(&files).is_ok();
    if root {
        let mut folders = vec![dir.clone()];
        while let Some(f) = folders.pop() {
            chown(&f, Some(NOBODY), Some(NOBODY)).unwrap();
            if f.is_dir() {
                folders.extend(std::fs::read_dir(&f).unwrap().map(|e| e.unwrap().path()));
            }
        }
    }
    let run = || {
        let mut c = tectora(&dir);
        if root {
            c.uid(NOBODY).gid(NOBODY);
        }
        c
    };
    let out = dir.join("out");
    let export = run()
        .args(["export-job", &id])
        .arg(&out)
        .arg("--dir")
        .arg(dir.join("lib"))
        .output()
        .unwrap();
    refused(export, "Permission denied");
    let calls = [
        ("export_job", json!({ "id": id, "summary": "Export" })),
        (
            "duplicate_project",
            json!({ "id": id, "name": "Copy", "with_files": true, "summary": "Copy" }),
        ),
        ("list_files", json!({ "id": id })),
        ("get_project", json!({ "id": id })),
    ];
    let mut answers = mcp(run(), &dir, &calls);
    let job = answers.pop().unwrap().expect("the job is there to read");
    assert_eq!(job["files_unreadable"], true, "{job}");
    assert!(
        job["note"].as_str().unwrap().contains("Permission denied"),
        "{job}"
    );
    for ((tool, _), a) in calls.iter().zip(answers) {
        match a {
            Ok(v) => panic!("{tool} answers without a word: {v}"),
            Err(e) => assert!(e.contains("Permission denied"), "{tool}: {e}"),
        }
    }
    mode(0o755);
    assert!(!dir.join("out.tectorajob").exists());
    let bundles = std::fs::read_dir(dir.join("lib").join("exports")).map_or(0, |d| d.count());
    assert_eq!(bundles, 0, "a bundle is left");
    assert_eq!(store.list().len(), 1, "a refused copy left a job");
    let _ = std::fs::remove_dir_all(dir);
}
