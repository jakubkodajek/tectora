//! `tectora import-job` answers the new job's `name` and, for a bundle
//! whose job (same name and number) the library already has, `copy_of`
//! (owner decision 3 of audit r24; audit r25 TEST-2406: the CLI's answer
//! had no test).

use std::process::Command;

fn import(file: &std::path::Path, dir: &std::path::Path) -> serde_json::Value {
    let out = Command::new(env!("CARGO_BIN_EXE_tectora"))
        .arg("import-job")
        .arg(file)
        .arg("--dir")
        .arg(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn a_bundle_imported_again_is_answered_as_a_named_copy() {
    let dir = std::env::temp_dir().join(format!(
        "tectora-cli-import-{}-{}",
        std::process::id(),
        tectora_core::store::now_ms()
    ));
    let src = tectora_core::store::Store::new(dir.join("src")).unwrap();
    let mut p = tectora_core::examples::find("gable").unwrap().project();
    p.name = "Novák Brno".into();
    p.job.number = "Z-7".into();
    let id = src.save(None, &p).unwrap();
    let file = dir.join("job.tectorajob");
    tectora_core::bundle::export(&src, &id, &file).unwrap();
    let lib = dir.join("lib");
    let first = import(&file, &lib);
    assert_eq!(first["name"], "Novák Brno");
    assert!(first["copy_of"].is_null(), "{first}");
    let second = import(&file, &lib);
    assert_eq!(second["name"], "Novák Brno (2)");
    assert_eq!(second["copy_of"], first["id"]);
    assert_ne!(second["id"], first["id"]);
    let store = tectora_core::store::Store::new(lib).unwrap();
    let copy = store.load(second["id"].as_str().unwrap()).unwrap();
    assert_eq!(
        (copy.name.as_str(), copy.job.number.as_str()),
        ("Novák Brno (2)", "Z-7")
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Hunt 2026-12-31 WR-08: while another program holds the library's lock the
/// import gave no answer; it ends with its text and a code of failure after
/// the store's write wait (10 s, which this test sits out).
#[test]
fn an_import_ends_with_busy_while_another_program_holds_the_librarys_lock() {
    use tectora_core::store::Store;
    let dir = std::env::temp_dir().join(format!(
        "tectora-cli-busy-{}-{}",
        std::process::id(),
        tectora_core::store::now_ms()
    ));
    let src = Store::new(dir.join("src")).unwrap();
    let p = tectora_core::examples::find("gable").unwrap().project();
    let id = src.save(None, &p).unwrap();
    let file = dir.join("job.tectorajob");
    tectora_core::bundle::export(&src, &id, &file).unwrap();
    let lib = Store::new(dir.join("lib")).unwrap();
    std::fs::create_dir_all(lib.activity_dir()).unwrap();
    let held = std::fs::File::create(lib.activity_dir().join(".new.lock")).unwrap();
    held.try_lock().unwrap();
    let mut run = Command::new(env!("CARGO_BIN_EXE_tectora"))
        .arg("import-job")
        .arg(&file)
        .arg("--dir")
        .arg(&lib.dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while run.try_wait().unwrap().is_none() {
        if std::time::Instant::now() > limit {
            run.kill().unwrap();
            panic!("no answer within 60 s");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let out = run.wait_with_output().unwrap();
    assert!(!out.status.success());
    let text = String::from_utf8_lossy(&out.stdout).to_string()
        + &String::from_utf8_lossy(&out.stderr);
    assert!(text.contains("nothing was done, try again"), "{text}");
    assert!(lib.list().is_empty());
    drop(held);
    import(&file, &lib.dir);
    let _ = std::fs::remove_dir_all(dir);
}
