//! `DATA-006`: a job becomes an offer or an export only with a whole roof,
//! and a save brings in no job data that contradicts it; `PAR-005` for the
//! readings.

use tectora_core::commands::{self, RestoredObjects};
use tectora_core::edit::evidence::{EvidenceInput, set_evidence};
use tectora_core::examples::{StandardRoof, standard_roof};
use tectora_core::model::{JobStatus, ManualFace, RoofWindow};
use tectora_core::quantities::{RoofCoverage, parts_without_roof};
use tectora_core::store::jobrules::JobState;
use tectora_core::tower::Tower;
use tectora_core::{Project, export};

/// The 10 x 8 m gable house, 40 degrees, 0.5 m overhang.
fn house() -> Project {
    let mut p = Project::new("House");
    let part = standard_roof(StandardRoof::Gable, 10.0, 8.0, 40.0, 3.0, 0.5);
    p.parts.push(part);
    p
}

fn window(p: &mut Project, size: f64) {
    p.windows.push(RoofWindow {
        x: 5.0,
        y: 1.0,
        width: size,
        height: size,
    });
}

fn crossed() -> Project {
    let mut p = house();
    p.parts[0].edges.swap(1, 2);
    p
}

/// The codes the app's price list and its stored result answer with: the same.
fn codes(p: &Project) -> Vec<&'static str> {
    let names = Default::default();
    let out = vec![
        commands::export_preview(p, "t".into(), "s".into(), &names).map(|_| ()),
        commands::take_snapshot(p).map(|_| ()),
    ];
    out.into_iter()
        .map(|r| r.map_or_else(|e| e.code, |()| "ok"))
        .collect()
}

#[test]
fn a_job_without_whole_figures_gives_neither_a_price_list_nor_an_offer() {
    let mut big = house();
    window(&mut big, 30.0);
    for (p, want) in [
        (house(), "ok"),
        (big, "cut_exceeds_face"),
        (Project::new("Empty"), "no_building"),
        (crossed(), "not_calculated"),
    ] {
        assert_eq!(codes(&p), [want; 2], "{}", p.name);
        // Only the list and the offer are refused: the plan of an unfinished
        // job may still be drawn.
        let plan = export::checked_sheet_file_named(&p, "s", "svg", &Default::default());
        assert!(plan.is_ok(), "{plan:?}");
    }
}

/// A warning is the user's to weigh: a face drawn twice is still exported,
/// with the text the core's list gives.
#[test]
fn a_warned_roof_is_exported_with_the_same_text() {
    let mut p = house();
    window(&mut p, 1.0);
    for e in &mut p.parts[0].edges {
        e.overhang = 19.0;
    }
    let v = commands::export_preview(&p, "t".into(), "s".into(), &Default::default()).unwrap();
    let opts = export::ListOptions::new("t", "s");
    assert_eq!(v["list"], export::checked_list(&p, &opts).unwrap());
}

fn with(p: &Project, change: impl FnOnce(&mut Project)) -> Project {
    let mut q = p.clone();
    change(&mut q);
    q
}

#[test]
fn a_save_brings_in_no_blank_name_no_empty_order_and_no_negative_result() {
    let result = commands::take_snapshot(&house()).unwrap();
    let negative = |p: &mut Project| {
        let mut r = result.clone();
        r.roof_area = -5.0;
        p.result_snapshot = Some(r);
    };
    let empty = Project::new("Empty");
    let cases = [
        (
            house(),
            with(&house(), |p| p.name = "  ".into()),
            "invalid_input",
        ),
        (
            empty.clone(),
            with(&empty, |p| p.job.status = JobStatus::Ordered),
            "no_building",
        ),
        (house(), with(&house(), negative), "not_calculated"),
    ];
    for (before, after, code) in cases {
        for from in [Some(&before), None] {
            assert_eq!(commands::check_write(from, &after).unwrap_err().code, code);
        }
        // Stored so, it stays editable, and Undo back to it saves.
        let later = with(&after, |p| p.notes = "x".into());
        commands::check_write(Some(&after), &later).unwrap();
        commands::check_write(Some(&after), &before).unwrap();
        let undo = RestoredObjects {
            jobs: vec![JobState::of(&after)],
            ..Default::default()
        };
        commands::check_write_restoring(Some(&before), &after, &undo).unwrap();
    }
    // An order with its stored result stays one when its roof is cleared.
    let ordered = with(&house(), |p| {
        p.job.status = JobStatus::Ordered;
        p.result_snapshot = Some(result.clone());
    });
    commands::check_write(Some(&house()), &ordered).unwrap();
    commands::check_write(Some(&ordered), &with(&ordered, |p| p.parts.clear())).unwrap();
}

#[test]
fn a_reading_no_drawing_can_have_is_refused() {
    let read = |kind: &str, value: f64| {
        let mut r = serde_json::json!({ "kind": kind, "value": value });
        if !kind.contains("area") && !kind.contains("extent") {
            r["part"] = 0.into();
            r["wall"] = 0.into();
        }
        let input: EvidenceInput =
            serde_json::from_value(serde_json::json!({ "readings": [r] })).unwrap();
        set_evidence(&mut house(), &input)
    };
    for (kind, value) in [
        ("pitch", 500.0),
        ("pitch", -3.0),
        ("wall_length", -5.0),
        ("wall_length", 0.0),
        ("extent_x", 0.0),
        ("overhang", -1.0),
        ("roof_area", -10.0),
        ("roof_area", 0.0),
        ("plan_area", 0.0),
    ] {
        let e = read(kind, value).unwrap_err();
        assert!(e.ends_with("(out_of_range)"), "{kind} {value}: {e}");
    }
    for (kind, value) in [
        ("pitch", 90.0),
        ("pitch", 0.0),
        ("overhang", 0.0),
        ("eave_height", -2.5),
        ("roof_area", 0.1),
    ] {
        read(kind, value).unwrap_or_else(|e| panic!("{kind} {value}: {e}"));
    }
}

fn face(corners: &[(f64, f64)], pitch_deg: f64) -> ManualFace {
    serde_json::from_value(serde_json::json!({
        "points": corners.iter().map(|&(x, y)| serde_json::json!({ "x": x, "y": y })).collect::<Vec<_>>(),
        "pitch_deg": pitch_deg,
    }))
    .unwrap()
}

/// A tower 2 m wide beside the house; of width 0 the calculation leaves it
/// out (`tower_size`).
fn tower(width: f64) -> Tower {
    serde_json::from_value(serde_json::json!({
        "center": { "x": 30.0, "y": 4.0 }, "shape": "rectangle", "width": width,
        "base_height": 5.0, "tiers": [{ "rise": 2.0, "top_width": 0.0 }],
    }))
    .unwrap()
}

/// `DATA-006`, what the calculation leaves out is no roof (CLI-02, READY-01):
/// a hand-drawn face of two corners and a tower that is left out give a job no
/// figures, and beside a roof they keep its figures from being whole.
#[test]
fn what_the_calculation_leaves_out_is_no_roof() {
    use RoofCoverage::{Complete, NoBuilding, None, Partial};
    let line = || face(&[(0.0, 20.0), (5.0, 20.0)], 30.0);
    let corners = [(0.0, 20.0), (5.0, 20.0), (5.0, 24.0), (0.0, 24.0)];
    let bad = tower(0.0);
    assert_eq!(bad.problems()[0].0, "tower_size");
    let empty = || Project::new("Empty");
    let cases = [
        ("nothing", empty(), NoBuilding, "no_building"),
        (
            "left-out tower",
            with(&empty(), |p| p.towers.push(bad.clone())),
            None,
            "no_building",
        ),
        (
            "good tower",
            with(&empty(), |p| p.towers.push(tower(2.0))),
            Complete,
            "ok",
        ),
        (
            "good and left-out tower",
            with(&empty(), |p| p.towers = vec![tower(2.0), bad.clone()]),
            Partial,
            "not_calculated",
        ),
        ("crossed house", crossed(), None, "not_calculated"),
        (
            "crossed house, left-out tower",
            with(&crossed(), |p| p.towers.push(bad.clone())),
            None,
            "not_calculated",
        ),
        (
            "crossed house, good tower",
            with(&crossed(), |p| p.towers.push(tower(2.0))),
            Partial,
            "not_calculated",
        ),
        (
            "two corners",
            with(&empty(), |p| p.manual_faces.push(line())),
            NoBuilding,
            "no_building",
        ),
        (
            "two corners, left-out tower",
            with(&empty(), |p| {
                p.manual_faces.push(line());
                p.towers.push(bad.clone());
            }),
            None,
            "no_building",
        ),
        (
            "face, two corners",
            with(&empty(), |p| {
                p.manual_faces = vec![face(&corners, 30.0), line()]
            }),
            Partial,
            "not_calculated",
        ),
        (
            "house, two corners",
            with(&house(), |p| p.manual_faces.push(line())),
            Partial,
            "not_calculated",
        ),
        (
            "house, left-out tower",
            with(&house(), |p| p.towers.push(bad.clone())),
            Partial,
            "not_calculated",
        ),
        // `INP-007`: a value no face has is a problem of the job, as before.
        (
            "90 degrees",
            with(&empty(), |p| p.manual_faces.push(face(&corners, 90.0))),
            Partial,
            "not_calculated",
        ),
    ];
    for (name, p, state, code) in cases {
        let geos = tectora_core::calc::generate_project(&p);
        let failed = parts_without_roof(&geos, &p);
        assert_eq!(RoofCoverage::of(&p, failed), state, "{name}");
        assert_eq!(codes(&p), [code; 2], "{name}");
        let ready = export::ready::check(&geos, &p);
        assert_eq!(ready.is_ok(), code == "ok", "{name}: {ready:?}");
        assert_eq!(export::ready::is_empty(&p), code == "no_building", "{name}");
    }
    // The refusal names the face by its index from 0.
    let p = with(&house(), |p| {
        p.manual_faces = vec![face(&corners, 30.0), line()]
    });
    let said = export::ready::check_input(&p).unwrap_err().to_string();
    assert!(said.contains("ManualFace index 1 "), "{said}");
    assert!(said.contains("manual_face_too_few_corners"), "{said}");
}
