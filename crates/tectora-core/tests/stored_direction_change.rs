//! `INP-007`, `MODEL-021`: a wall without length that says a direction is
//! forbidden in a building since 2026-12-29 (owner decision). The routes that
//! write a job through the store refuse one; a job stored with one opens,
//! calculates what it did and goes through every route that carries it as it
//! is. The rule itself is judged in `buildable.rs`.

use std::fs;
use std::path::PathBuf;

use tectora_core::bundle;
use tectora_core::calc::generate_project;
use tectora_core::edit::plain_edge;
use tectora_core::geom::Point2;
use tectora_core::jobcommands::{duplicate_project, save_project, save_project_checked};
use tectora_core::model::{EdgeDef, Project, RoofPart};
use tectora_core::store::{Store, USER_ACTOR, now_ms};

#[path = "support/fixture_jobs.rs"]
mod fixture_jobs;

/// Scratch folder of one test.
fn scratch(tag: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "tectora-direction-{tag}-{}-{}-{n}",
        now_ms(),
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn wall(x: f64, y: f64) -> EdgeDef {
    plain_edge(Point2::new(x, y), 35.0, 3.0, 0.5)
}

/// The 10 x 8 m hip house of 35 degrees, 0.5 m of overhang.
fn house() -> Project {
    let mut p = Project::new("House");
    let corners = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)];
    let walls = corners.iter().map(|&(x, y)| wall(x, y)).collect();
    p.parts.push(RoofPart::new("House", walls));
    p
}

/// The house with a direction change in its corner at (10, 0), halfway
/// between the walls east and north.
fn marked() -> Project {
    let mut p = house();
    p.parts[0].edges.insert(
        1,
        EdgeDef {
            direction_rad: Some(std::f64::consts::FRAC_PI_4),
            ..wall(10.0, 0.0)
        },
    );
    p
}

fn area(p: &Project) -> f64 {
    let geos = generate_project(p);
    assert!(geos.iter().all(|g| g.error.is_none()), "{:?}", geos);
    geos.iter().flat_map(|g| &g.faces).map(|f| f.area).sum()
}

/// By hand. All planes have one pitch, so the roof is its plan over its
/// cosine: 11 x 9 m. The plane of the point keeps the overhang of 0.5 m from
/// the corner itself, where the eaves of the two walls meet at 0.5 √2 m from
/// it: it takes off a right-angled corner of that height, (0.5 √2 - 0.5)² m².
fn marked_area() -> f64 {
    let corner = (0.5 * 2f64.sqrt() - 0.5).powi(2);
    (11.0 * 9.0 - corner) / 35f64.to_radians().cos()
}

#[test]
fn a_stored_direction_change_calculates_its_roof() {
    assert!((area(&marked()) - marked_area()).abs() < 1e-6);
    let plain = 11.0 * 9.0 / 35f64.to_radians().cos();
    assert!((area(&house()) - plain).abs() < 1e-6);
}

/// DACAD's cases with such walls in a building are read, stored as a file and
/// calculated. The areas are DACAD's own (`dacad_results`); `dacad_cases.rs`
/// judges the lines.
#[test]
fn dacads_cases_with_a_direction_change_still_open_and_calculate() {
    let dir = scratch("dacad");
    let store = Store::new(dir.join("lib")).unwrap();
    let cases = fixture_jobs::fixtures_in("dacad_cases");
    let mut found = Vec::new();
    for (name, case) in &cases {
        let job = fixture_jobs::project(name, case);
        let walls = job.parts.iter().flat_map(|p| &p.edges);
        if walls.filter(|e| e.direction_rad.is_some()).count() == 0 {
            continue;
        }
        found.push(name.split('_').next().unwrap());
        let file = dir.join(format!("{name}.tectora"));
        fs::write(&file, job.to_json().unwrap()).unwrap();
        let opened = bundle::open_paths(&store, [file]);
        assert!(opened.failed.is_empty(), "{name}: {:?}", opened.failed);
        let stored = store.load(&opened.last.unwrap()).unwrap();
        assert_eq!(stored.parts, job.parts, "{name}");
        let groups = case["dacad_results"]["area_groups"].as_object().unwrap();
        let dacad: f64 = (groups.iter())
            .filter(|(k, _)| !k.starts_with("Stena"))
            .map(|(_, v)| v.as_f64().unwrap())
            .sum();
        let ours = area(&stored);
        assert!((ours - dacad).abs() < 1e-2, "{name}: {ours} for {dacad}");
    }
    assert_eq!(found, ["C43", "C59", "C72", "C73"]);
    let _ = fs::remove_dir_all(&dir);
}

/// The app's save, as a new job, over one and against the version it edits.
#[test]
fn the_editors_save_refuses_a_new_direction_change_and_writes_nothing() {
    let dir = scratch("save");
    let store = Store::new(dir.clone()).unwrap();
    let e = save_project(&store, None, &marked(), None, None).expect_err("a new job");
    assert_eq!(e.code, "not_buildable");
    assert!(e.detail.starts_with("direction_change: part 0, edge 1: "));
    assert!(store.list().is_empty(), "no job made");
    let id = save_project(&store, None, &house(), None, None).unwrap();
    for e in [
        save_project(&store, Some(id.clone()), &marked(), None, None).map(|_| ()),
        save_project_checked(&store, &id, &marked(), &house(), None, None).map(|_| ()),
    ] {
        let e = e.expect_err("over a job");
        assert_eq!(e.code, "not_buildable");
        assert!(e.detail.starts_with("direction_change: part 0, edge 1: "));
    }
    assert_eq!(store.load(&id).unwrap().parts, house().parts);
    // A stored one is saved with the edit beside it, and without it.
    let id = store.save(None, &marked()).unwrap();
    let mut higher = marked();
    higher.parts[0].edges[3].eave_height = 3.5;
    save_project_checked(&store, &id, &higher, &marked(), None, None).unwrap();
    assert_eq!(store.load(&id).unwrap().parts, higher.parts);
    save_project_checked(&store, &id, &house(), &higher, None, None).unwrap();
    assert_eq!(store.load(&id).unwrap().parts, house().parts);
    let _ = fs::remove_dir_all(&dir);
}

/// The AI deletes the wall; taken back on each way there is, the job is what
/// it was.
#[test]
fn a_revert_to_a_recorded_state_brings_a_direction_change_back() {
    type Back = fn(&Store, &str, u64);
    let ways: [(&str, Back); 3] = [
        ("last", |s, id, _| {
            drop(s.revert_last(id, USER_ACTOR, None).unwrap())
        }),
        ("to", |s, id, ts| {
            drop(s.revert_to(id, ts, USER_ACTOR, None).unwrap())
        }),
        ("review", |s, id, ts| {
            drop(s.revert_review(id, ts, USER_ACTOR, None).unwrap())
        }),
    ];
    for (what, back) in ways {
        let dir = scratch("revert");
        let store = Store::new(dir.clone()).unwrap();
        let id = (store.save_as(None, &marked(), USER_ACTOR, "create")).unwrap();
        (store.save_as(Some(id.clone()), &house(), "claude", "Deleted")).unwrap();
        let step = store.activity(&id).unwrap().last().unwrap().ts_ms;
        back(&store, &id, step);
        assert_eq!(store.load(&id).unwrap(), marked(), "{what}");
        let _ = fs::remove_dir_all(&dir);
    }
}

/// The AI deletes the wall, the user edits the same building, the AI's step
/// is taken back: the state was never recorded, but the building has no more
/// of them than the version before that step, so the wall is back and the
/// user's edit stays.
#[test]
fn a_revert_after_a_later_edit_brings_a_deleted_direction_change_back() {
    let dir = scratch("later");
    let store = Store::new(dir.clone()).unwrap();
    let id = (store.save_as(None, &marked(), USER_ACTOR, "create")).unwrap();
    (store.save_as(Some(id.clone()), &house(), "claude", "Deleted")).unwrap();
    let mut mine = house();
    mine.parts[0].height = Some(6.0);
    save_project_checked(&store, &id, &mine, &house(), None, None).unwrap();
    store.revert_last(&id, USER_ACTOR, None).unwrap();
    let got = store.load(&id).unwrap();
    assert_eq!(got.parts[0].edges, marked().parts[0].edges, "the wall");
    assert_eq!(got.parts[0].height, Some(6.0), "the user's edit");
    assert!((area(&got) - marked_area()).abs() < 1e-6);
    let _ = fs::remove_dir_all(&dir);
}

/// A revert whose merge gives the building more of them than the job and the
/// version it goes back to had: two walls without length, the direction of
/// the one taken away by the AI, that of the other given by another program.
#[test]
fn a_revert_that_adds_up_two_direction_changes_is_refused() {
    let dir = scratch("mixed");
    let store = Store::new(dir.clone()).unwrap();
    let said = |first: Option<f64>, second: Option<f64>| {
        let mut p = marked();
        p.parts[0].edges[1].direction_rad = second;
        p.parts[0].edges.insert(
            0,
            EdgeDef {
                direction_rad: first,
                ..wall(0.0, 0.0)
            },
        );
        p
    };
    let (start, ai, mine) = (
        said(Some(5.5), None),
        said(None, None),
        said(None, Some(0.8)),
    );
    let id = store.save_as(None, &start, USER_ACTOR, "create").unwrap();
    (store.save_as(Some(id.clone()), &ai, "claude", "Taken away")).unwrap();
    let step = store.activity(&id).unwrap().last().unwrap().ts_ms;
    store.save_checked(&id, &mine, &ai).unwrap();
    for (what, answer) in [
        ("last", store.revert_last(&id, "claude", None).map(|_| ())),
        (
            "to",
            store.revert_to(&id, step, USER_ACTOR, None).map(|_| ()),
        ),
        (
            "review",
            store.revert_review(&id, step, USER_ACTOR, None).map(|_| ()),
        ),
    ] {
        let e = answer.expect_err(what);
        assert_eq!((e.code(), e.id()), ("not_buildable", Some(id.as_str())));
        let d = e.detail().unwrap();
        assert!(d.starts_with("direction_change: part 0, edge "), "{d}");
        assert_eq!(store.load(&id).unwrap(), mine, "{what}");
    }
    let _ = fs::remove_dir_all(&dir);
}

/// A job received from somebody else: the bundle carries it as it is stored.
#[test]
fn a_bundle_with_a_direction_change_is_imported() {
    let dir = scratch("bundle");
    let from = Store::new(dir.join("from")).unwrap();
    let id = from.save(None, &marked()).unwrap();
    let file = dir.join("House.tectorajob");
    bundle::export(&from, &id, &file).unwrap();
    let store = Store::new(dir.join("lib")).unwrap();
    let id = bundle::import(&store, &file).unwrap();
    let got = store.load(&id).unwrap();
    assert_eq!(got.parts, marked().parts);
    assert!((area(&got) - marked_area()).abs() < 1e-6);
    let _ = fs::remove_dir_all(&dir);
}

/// A copy of the job is no copy of the building in it.
#[test]
fn a_job_with_a_direction_change_is_duplicated() {
    let dir = scratch("duplicate");
    let store = Store::new(dir.clone()).unwrap();
    let id = store.save(None, &marked()).unwrap();
    let copy = duplicate_project(&store, &id, "Variant", None, None).unwrap();
    assert_ne!(copy, id);
    assert_eq!(store.load(&copy).unwrap().parts, marked().parts);
    // The variant is edited as any stored job.
    let base = store.load(&copy).unwrap();
    let mut next = base.clone();
    next.parts[0].edges[0].overhang = 0.7;
    save_project_checked(&store, &copy, &next, &base, None, None).unwrap();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_deleted_job_with_a_direction_change_is_restored() {
    let dir = scratch("trash");
    let store = Store::new(dir.clone()).unwrap();
    let id = store.save(None, &marked()).unwrap();
    let entry = store.delete(&id, USER_ACTOR, "Old").unwrap().entry;
    assert!(store.list().is_empty());
    let back = store.restore(&entry).unwrap();
    assert_eq!(store.load(&back).unwrap().parts, marked().parts);
    let _ = fs::remove_dir_all(&dir);
}
