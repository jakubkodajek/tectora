//! `tectora calc` on a job file whose evidence holds a number no job has,
//! and on one with more material names than numbers (hunt 2026-12-31-whole-jobs
//! FILES-03, FILES-05).

use std::process::{Command, Output};

fn calc(name: &str, change: impl FnOnce(&mut serde_json::Value)) -> Output {
    let dir = std::env::temp_dir().join(format!("tectora-meta-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let job = tectora_core::examples::find("gable").unwrap().project();
    let mut v = serde_json::to_value(job).unwrap();
    change(&mut v);
    let file = dir.join("job.tectora");
    std::fs::write(&file, v.to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_tectora"))
        .args(["calc", "--summary"])
        .arg(&file)
        .env("TECTORA_PROJECTS_DIR", dir.join("lib"))
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    out
}

#[test]
fn calc_takes_a_job_whose_evidence_has_a_number_out_of_its_type() {
    let plain = calc("plain", |_| ());
    assert!(plain.status.success(), "{plain:?}");
    let odd = calc("odd", |v| {
        v["evidence"] = serde_json::json!({
            "sheets": [{ "file": "a.pdf", "page": -1, "role": "roof_plan" }],
            "readings": [{ "id": 4294967296_u64, "kind": "ridge_height", "value": 5.0, "part": -1 }],
            "next_reading_id": 1e300,
        });
    });
    assert!(odd.status.success(), "{odd:?}");
    assert_eq!(
        String::from_utf8_lossy(&odd.stdout),
        String::from_utf8_lossy(&plain.stdout)
    );
}

#[test]
fn calc_takes_a_stored_job_with_more_material_names_than_numbers() {
    let named = |n: usize| {
        calc(&format!("names{n}"), |v| {
            for (i, m) in [1, 2, 3, 1].into_iter().enumerate() {
                v["parts"][0]["edges"][i]["material"] = serde_json::json!(m);
            }
            let names: Vec<String> = (1..=n).map(|i| format!("n{i}")).collect();
            v["material_names"] = serde_json::json!(names);
        })
    };
    let (most, over) = (named(255), named(300));
    assert!(most.status.success(), "{most:?}");
    assert!(over.status.success(), "{over:?}");
    assert_eq!(
        String::from_utf8_lossy(&over.stdout),
        String::from_utf8_lossy(&most.stdout)
    );
}
