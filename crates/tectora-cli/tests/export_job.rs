//! `tectora export-job` never writes over the job file it exports
//! (audit 2026-11-21 HUNTIO-002): `u.tectora` became a ZIP nothing could
//! open.

use std::process::Command;

#[test]
fn an_export_to_the_jobs_own_file_name_keeps_the_job() {
    let dir = std::env::temp_dir().join(format!(
        "tectora-cli-export-{}-{}",
        std::process::id(),
        tectora_core::store::now_ms()
    ));
    let store = tectora_core::store::Store::new(dir.clone()).unwrap();
    let p = tectora_core::examples::find("gable").unwrap().project();
    let id = store.save(None, &p).unwrap();
    let own = store.path(&id).unwrap();
    let before = std::fs::read(&own).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tectora"))
        .args(["export-job", &id])
        .arg(&own)
        .arg("--dir")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let answer: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let written = std::path::PathBuf::from(answer["output"].as_str().unwrap());
    assert_eq!(
        written,
        own.with_file_name(format!("{id}.tectora.tectorajob"))
    );
    assert!(written.is_file());
    assert_eq!(std::fs::read(&own).unwrap(), before, "the job file is kept");
    assert_eq!(store.load(&id).unwrap(), p);
    let _ = std::fs::remove_dir_all(dir);
}

/// The bundle brings the record of a recalculated offer along (`DATA-010`): while
/// it is there and cannot be read there is no bundle, as from the app and over
/// MCP, for one without the offer's figures would say they never changed
/// (review round 3).
#[test]
fn an_export_fails_while_the_record_of_the_offer_cannot_be_read() {
    let ways: &[&str] = if cfg!(unix) {
        &["folder", "dangling link"]
    } else {
        &["folder"]
    };
    for (i, &way) in ways.iter().enumerate() {
        let dir = std::env::temp_dir().join(format!(
            "tectora-cli-export-record-{i}-{}-{}",
            std::process::id(),
            tectora_core::store::now_ms()
        ));
        let store = tectora_core::store::Store::new(dir.join("library")).unwrap();
        let mut p = tectora_core::examples::find("gable").unwrap().project();
        p.job.status = tectora_core::model::JobStatus::Offer;
        p.result_snapshot = Some(tectora_core::snapshot::take(&p));
        let id = store.save(None, &p).unwrap();
        let name = format!("{id}.result.json");
        let record = dir.join("library").join(".activity").join(&name);
        let aside = dir.join("aside.json");
        std::fs::rename(&record, &aside).expect("the save recorded the offer's result");
        match way {
            "folder" => std::fs::create_dir(&record).unwrap(),
            #[cfg(unix)]
            _ => std::os::unix::fs::symlink("/nonexistent/x", &record).unwrap(),
            #[cfg(not(unix))]
            _ => unreachable!("{way}"),
        }
        let out = dir.join("out");
        std::fs::create_dir(&out).unwrap();
        let left = || -> Vec<_> {
            (std::fs::read_dir(&out).unwrap())
                .map(|e| e.unwrap().file_name())
                .collect()
        };
        let export = || {
            Command::new(env!("CARGO_BIN_EXE_tectora"))
                .args(["export-job", &id])
                .arg(out.join("Offer"))
                .arg("--dir")
                .arg(dir.join("library"))
                .output()
                .unwrap()
        };
        let got = export();
        let said = String::from_utf8_lossy(&got.stderr).into_owned()
            + &String::from_utf8_lossy(&got.stdout);
        assert!(!got.status.success(), "{way}: exported {:?}", left());
        assert!(left().is_empty(), "{way}: {:?}", left());
        assert!(said.contains(&name), "{way}: {said}");
        // Back in its place, the same command writes the bundle.
        if way == "folder" {
            std::fs::remove_dir(&record).unwrap();
        } else {
            std::fs::remove_file(&record).unwrap();
        }
        std::fs::rename(&aside, &record).unwrap();
        let got = export();
        let said = String::from_utf8_lossy(&got.stderr);
        assert!(got.status.success(), "{way}: {said}");
        assert_eq!(left().len(), 1, "{way}");
        let _ = std::fs::remove_dir_all(dir);
    }
}
