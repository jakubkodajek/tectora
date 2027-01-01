//! What a job file's reader does with numbers of the evidence that no job
//! has, with too many material names, and what it says about a value of a
//! wrong type (`INP-001`, `INP-003`; hunt 2026-12-31-whole-jobs FILES-03,
//! FILES-04, FILES-05).

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::model::MAX_MATERIAL_NAMES;

fn gable() -> Project {
    tectora_core::examples::find("gable").unwrap().project()
}

/// The gable's file with evidence, `field` (a pointer into the evidence)
/// written as the JSON text `number`.
fn file_with(field: &str, number: &str) -> String {
    let mut v = serde_json::to_value(gable()).unwrap();
    v["evidence"] = json!({
        "sheets": [{ "file": "a.pdf", "page": 0, "role": "roof_plan" }],
        "readings": [
            { "id": 1, "kind": "wall_length", "value": 3.0, "sheet": 0, "part": 0, "wall": 0 },
            { "id": 2, "kind": "wall_length", "value": 4.0, "sheet": 0, "part": 0, "wall": 1 },
        ],
        "next_reading_id": 3,
    });
    *v["evidence"].pointer_mut(field).expect(field) = json!("@@");
    v.to_string().replace("\"@@\"", number)
}

const FIELDS: [&str; 6] = [
    "/sheets/0/page",
    "/next_reading_id",
    "/readings/0/id",
    "/readings/0/sheet",
    "/readings/0/part",
    "/readings/0/wall",
];

#[test]
fn a_number_no_evidence_field_holds_does_not_stop_the_job() {
    let roof = tectora_core::commands::calc(&gable()).unwrap();
    let roof = serde_json::to_value(roof).unwrap();
    for field in FIELDS {
        for number in [
            "-1",
            "-0.5",
            "1.5",
            "4294967295",
            "4294967296",
            "18446744073709551615",
            "1e15",
            "1e300",
            "-1e300",
        ] {
            let what = format!("{field} = {number}");
            let p = Project::from_json(&file_with(field, number))
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(p.check_input(), Ok(()), "{what}");
            let got = tectora_core::commands::calc(&p).unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(serde_json::to_value(got).unwrap(), roof, "{what}");
            // Only the evidence differs from the job without it.
            let mut bare = p.clone();
            bare.evidence = None;
            assert_eq!(bare, gable(), "{what}");
            // The ids are fresh and distinct, the counter above them.
            let e = p.evidence.as_ref().unwrap();
            let ids: Vec<u32> = e.readings.iter().map(|r| r.id).collect();
            assert!(ids[0] != ids[1] && !ids.contains(&0), "{what}: {ids:?}");
            assert!(ids.iter().all(|&id| id < e.next_reading_id), "{what}");
            // The check says what it cannot compare, as for any reading
            // that points at nothing.
            let items = tectora_core::commands::roof_check(&p, &[]);
            let missing = items["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["reason"] == "target_missing");
            let target = ["/readings/0/sheet", "/readings/0/part", "/readings/0/wall"];
            assert_eq!(missing, target.contains(&field), "{what}: {items:#}");
            // Saved, also through the app's JavaScript numbers (f64), it
            // opens again as the same job.
            let saved = p.to_json().unwrap();
            assert_eq!(Project::from_json(&saved).unwrap(), p, "{what}");
            let js = through_f64(serde_json::from_str(&saved).unwrap());
            assert_eq!(Project::from_json(&js.to_string()).unwrap(), p, "{what}");
        }
    }
}

/// Every number as JavaScript holds it.
fn through_f64(v: Value) -> Value {
    match v {
        Value::Number(n) => json!(n.as_f64().unwrap()),
        Value::Array(a) => a.into_iter().map(through_f64).collect(),
        // The format version is read by its own rule.
        Value::Object(o) => (o.into_iter())
            .map(|(k, v)| {
                let v = if k == "material" || k == "priority" || k == "schema_version" {
                    v
                } else {
                    through_f64(v)
                };
                (k, v)
            })
            .collect(),
        v => v,
    }
}

#[test]
fn a_page_no_sheet_has_is_kept_out_of_range_and_not_read_as_a_page() {
    let page = |number: &str| {
        let p = Project::from_json(&file_with("/sheets/0/page", number)).unwrap();
        let s = p.evidence.unwrap().sheets.remove(0);
        (s.in_range(), s.page)
    };
    for number in ["-1", "-0.5", "1.5", "4294967296", "1e300"] {
        assert!(!page(number).0, "{number}: {}", page(number).1);
    }
    // A whole number written as a float is that number.
    assert_eq!(page("2.0"), (true, 2));
    assert_eq!(page("-0.0"), (true, 0));
}

#[test]
fn an_evidence_number_of_another_type_is_still_a_damaged_file() {
    for field in FIELDS {
        for value in ["\"1\"", "true", "[]", "{}", "1e400"] {
            assert!(
                Project::from_json(&file_with(field, value)).is_err(),
                "{field} = {value}"
            );
        }
    }
}

#[test]
fn more_material_names_than_there_are_material_numbers_are_refused() {
    // A material is a `u8` from 1, so the last name is that of 255.
    assert_eq!(MAX_MATERIAL_NAMES, usize::from(u8::MAX));
    let mut p = gable();
    p.material_names = vec![String::new(); MAX_MATERIAL_NAMES - 1];
    p.material_names.push("Zinc".into());
    assert_eq!(p.material_name(u8::MAX), "Zinc");
    assert_eq!(p.check_input(), Ok(()));
    p.material_names.push(String::new());
    let e = p.check_input().unwrap_err();
    assert_eq!(e.code, "too_many");
    assert_eq!(e.message, "too many material names: 256 (at most 255)");
    let e = tectora_core::commands::calc(&p).unwrap_err();
    assert_eq!(e.code, "too_many");
}

#[test]
fn a_value_of_a_wrong_type_is_refused_with_its_line_and_column() {
    let text = gable().to_json().unwrap();
    let at = text.find("\"overhang\": ").expect("an overhang") + "\"overhang\": ".len();
    let end = at + text[at..].find([',', '\n']).unwrap();
    let bad = format!("{}null{}", &text[..at], &text[end..]);
    let line = bad[..at].lines().count();
    let e = Project::from_json(&bad).unwrap_err().to_string();
    assert!(
        e.starts_with(&format!(
            "invalid type: null, expected f64 at line {line} column "
        )),
        "{e}"
    );
}

/// `n` own names: "n1", "n2", …
fn names(n: usize) -> Vec<String> {
    (1..=n).map(|i| format!("n{i}")).collect()
}

/// The gable with walls of the materials 1 to 3 and `n` own names.
fn named(n: usize) -> Project {
    let mut p = gable();
    for (e, m) in p.parts[0].edges.iter_mut().zip([1, 2, 3, 1]) {
        e.material = m;
    }
    p.material_names = names(n);
    p
}

#[test]
fn a_stored_job_with_names_past_the_last_material_number_opens_and_heals() {
    let store = scratch("names");
    let file = store.dir.join("old.tectora");
    std::fs::write(&file, named(300).to_json().unwrap()).unwrap();
    let mut p = store.load("old").unwrap();
    assert_eq!(p, named(255), "only the names of no number are gone");
    let calc = |p: &Project| {
        serde_json::to_value(tectora_core::commands::calc(p).expect("calculates")).unwrap()
    };
    assert_eq!(calc(&p), calc(&named(255)));
    p.notes = "saved".into();
    store.save(Some("old".into()), &p).unwrap();
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(written["material_names"], json!(names(255)));
    // A write that sends more is still refused, and changes nothing.
    let before = std::fs::read(&file).unwrap();
    p.material_names = names(256);
    let e = tectora_core::jobcommands::save_project(&store, Some("old".into()), &p, None, None)
        .unwrap_err();
    assert_eq!(e.code, "too_many", "{e:?}");
    assert_eq!(std::fs::read(&file).unwrap(), before);
    let _ = std::fs::remove_dir_all(&store.dir);
}

/// The change log and the review's baseline keep whole jobs of their own.
#[test]
fn a_revert_goes_past_names_no_material_number_has() {
    for all in [false, true] {
        let store = scratch("names-revert");
        store.save(Some("old".into()), &named(255)).unwrap();
        let mut p = store.load("old").unwrap();
        p.notes = "by the AI".into();
        (store.save_as(Some("old".into()), &p, "claude", "Edit")).unwrap();
        // As an earlier Tectora left it: 300 names in the job, its log and
        // the review's baseline.
        fatten(&store.dir);
        let got = if all {
            let since = store.pending_review("old").unwrap().unwrap().since_ts_ms;
            store
                .revert_review("old", since, "user", None)
                .unwrap()
                .project
        } else {
            store.revert_last("old", "user", None).unwrap()
        };
        assert_eq!(got, named(255), "revert all: {all}");
        assert_eq!(store.load("old").unwrap(), named(255));
        let _ = std::fs::remove_dir_all(&store.dir);
    }
}

/// Gives every job in the files below `dir` 300 names, the job file as
/// Tectora writes it and its digest in the baseline with it.
fn fatten(dir: &std::path::Path) {
    let mut job = Project::from_json(&read(&dir.join("old.tectora"))).unwrap();
    job.material_names = names(300);
    let job = job.to_json().unwrap();
    std::fs::write(dir.join("old.tectora"), &job).unwrap();
    // FNV-1a and the length, as the store keeps it (`baseline::job_digest`).
    let fnv = job.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    let digest = format!("{fnv:016x}-{}", job.len());
    let (mut jobs, mut digests) = (0, 0);
    for path in std::fs::read_dir(dir.join(".activity")).unwrap() {
        let path = path.unwrap().path();
        if !path.is_file() {
            continue;
        }
        // The log has a job per line, the baseline file is one value.
        let text = read(&path);
        let mut out = String::new();
        for v in serde_json::Deserializer::from_str(&text).into_iter::<Value>() {
            let mut v = v.unwrap();
            fatten_value(&mut v, &digest, &mut jobs, &mut digests);
            out += &(v.to_string() + "\n");
        }
        std::fs::write(&path, out).unwrap();
    }
    assert!(jobs >= 3 && digests == 1, "{jobs} jobs, {digests} digests");
}

fn fatten_value(v: &mut Value, digest: &str, jobs: &mut usize, digests: &mut usize) {
    match v {
        Value::Object(o) => {
            for (k, v) in o {
                if k == "material_names" {
                    *v = json!(names(300));
                    *jobs += 1;
                } else if k == "job_digest" {
                    *v = json!(digest);
                    *digests += 1;
                } else {
                    fatten_value(v, digest, jobs, digests);
                }
            }
        }
        Value::Array(a) => {
            for v in a {
                fatten_value(v, digest, jobs, digests);
            }
        }
        _ => {}
    }
}

fn read(path: &std::path::Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// `list_projects` of a folder that cannot be listed (here: gone) answered
/// "No such file or directory" without saying which.
#[test]
fn a_library_folder_that_cannot_be_listed_is_named() {
    let store = scratch("unlisted");
    std::fs::remove_dir_all(&store.dir).unwrap();
    let e = store.scan().unwrap_err().to_string();
    assert!(e.contains(&store.dir.display().to_string()), "{e}");
}

fn scratch(name: &str) -> tectora_core::store::Store {
    let dir = std::env::temp_dir().join(format!(
        "tectora-meta-{name}-{}-{}",
        std::process::id(),
        tectora_core::store::now_ms()
    ));
    tectora_core::store::Store::new(dir).unwrap()
}
