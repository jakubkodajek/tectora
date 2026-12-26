//! `INP-007`: no edit introduces a value or an outline that cannot be a
//! roof; a job stored with one opens, calculates and stays editable.
//!
//! The house is 10 x 8 m, all walls eaves of 35 degrees at 3 m with 0.5 m of
//! overhang, unless a test says otherwise.

use tectora_core::calc::generate_project;
use tectora_core::check::WarningKind;
use tectora_core::commands::{self, RestoredObjects};
use tectora_core::edit::buildable::{check_buildable, first_unbuildable};
use tectora_core::edit::plain_edge;
use tectora_core::edit::transform::{PlanMap, offset_wall, transform_part};
use tectora_core::geom::Point2;
use tectora_core::model::{MAX_HEIGHT, MAX_WALL_OVERHANG, Project, RoofPart};

#[path = "support/fixture_jobs.rs"]
mod fixture_jobs;

const HOUSE: [(f64, f64); 4] = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)];

fn part(points: &[(f64, f64)]) -> RoofPart {
    let wall = |&(x, y): &(f64, f64)| plain_edge(Point2::new(x, y), 35.0, 3.0, 0.5);
    RoofPart::new("House", points.iter().map(wall).collect())
}

fn job(outlines: &[&[(f64, f64)]]) -> Project {
    let mut p = Project::new("Job");
    p.parts = outlines.iter().map(|o| part(o)).collect();
    p
}

/// The house with corners put into its north wall.
fn north(corners: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = HOUSE.to_vec();
    for (i, c) in corners.iter().enumerate() {
        out.insert(3 + i, *c);
    }
    out
}

fn moved(o: &[(f64, f64)], dx: f64, dy: f64) -> Vec<(f64, f64)> {
    o.iter().map(|(x, y)| (x + dx, y + dy)).collect()
}

/// The rule the write breaks; the app's save must answer the same.
fn code(before: Option<&Project>, after: &Project) -> Option<&'static str> {
    let states: Vec<&Project> = before.into_iter().collect();
    let found = first_unbuildable(&states, None, after);
    let save = commands::check_write(before, after);
    match &found {
        Some(r) => {
            let e = save.expect_err(r.code);
            assert_eq!((e.code, e.detail), ("not_buildable", r.text()));
            assert_eq!(check_buildable(before, after), Err(r.text()));
        }
        None => save.unwrap(),
    }
    found.map(|r| r.code)
}

fn area(p: &Project) -> f64 {
    (generate_project(p).iter().flat_map(|g| &g.faces))
        .map(|f| f.area)
        .sum()
}

/// WALL-02: what the core itself calls no outline is refused, in a new job
/// and in an edit.
#[test]
fn an_outline_that_crosses_itself_or_has_two_walls_is_refused() {
    let was = job(&[&HOUSE]);
    let bow_tie = [(0.0, 0.0), (10.0, 0.0), (0.0, 8.0), (10.0, 8.0)];
    for (o, want) in [
        (&bow_tie[..], "walls_cross"),
        (&HOUSE[..2], "too_few_edges"),
        (&[][..], "too_few_edges"),
    ] {
        let p = job(&[o]);
        assert_eq!(code(Some(&was), &p), Some(want), "{o:?}");
        assert_eq!(code(None, &p), Some(want), "{o:?}");
        // Beside a sound one too, with its own number.
        let two = job(&[&HOUSE, &moved(o, 30.0, 0.0)]);
        let r = first_unbuildable(&[&was], None, &two).unwrap();
        assert_eq!((r.code, r.index), (want, 1));
    }
}

/// WALL-12: values the core cannot take.
#[test]
fn a_negative_value_or_no_pitch_is_refused() {
    let was = job(&[&HOUSE]);
    type Change = fn(&mut tectora_core::EdgeDef);
    let cases: [(Change, &str); 5] = [
        (|e| e.pitch_deg = 0.0, "pitch_range"),
        (|e| e.pitch_deg = -5.0, "pitch_range"),
        (|e| e.pitch_deg = 200.0, "pitch_range"),
        (|e| e.eave_height = -5.0, "eave_negative"),
        (|e| e.overhang = -2.0, "overhang_negative"),
    ];
    for (change, want) in cases {
        let mut p = was.clone();
        change(&mut p.parts[0].edges[2]);
        assert_eq!(code(Some(&was), &p), Some(want));
        assert_eq!(first_unbuildable(&[&was], None, &p).unwrap().edge, Some(2));
        // Stored, it stays editable and may be copied by a split wall.
        let mut edit = p.clone();
        edit.parts[0].edges[0].overhang = 0.7;
        assert_eq!(code(Some(&p), &edit), None, "{want}");
    }
}

/// WALL-01, WALL-05: a spike or a slit narrower than 5 cm.
#[test]
fn a_spike_or_a_slit_under_five_centimetres_is_refused() {
    let was = job(&[&HOUSE]);
    let spike = |w: f64, to: f64| north(&[(5.0 + w, 8.0), (5.0 + w / 2.0, to), (5.0, 8.0)]);
    let arm = |w: f64, to: f64| north(&[(5.0 + w, 8.0), (5.0 + w, to), (5.0, to), (5.0, 8.0)]);
    for (o, thin) in [
        (spike(0.02, 48.0), true),
        (spike(0.04, 48.0), true),
        (spike(0.02, 9.0), true),
        (spike(0.004, 0.002), true),
        (arm(0.04, 20.0), true),
        (arm(0.04, 3.0), true),
        // A wing or a gap of a hand's width is odd, not nothing.
        (arm(0.06, 20.0), false),
        (arm(0.06, 3.0), false),
        // A sharp corner is thin at its point like any other.
        (spike(0.5, 48.0), false),
        // Not over more than 5 cm of length: a jog.
        (arm(0.04, 8.03), false),
    ] {
        let p = job(&[&o]);
        let want = thin.then_some("outline_too_thin");
        assert_eq!(code(Some(&was), &p), want, "{o:?}");
        assert_eq!(code(None, &p), want, "{o:?}");
    }
}

/// A wall that steps by a few centimetres runs on the same way: allowed.
#[test]
fn a_small_step_between_two_walls_in_one_direction_is_fine() {
    for step in [0.02, 0.05] {
        let o = [
            (0.0, 0.0),
            (5.0, 0.0),
            (5.0, step),
            (10.0, step),
            (10.0, 8.0),
            (0.0, 8.0),
        ];
        assert_eq!(code(None, &job(&[&o])), None, "{step}");
    }
}

/// WALL-06: the whole building, and one with all corners in a line.
#[test]
fn a_building_of_a_few_centimetres_is_refused() {
    let size = |a: f64, b: f64| [(0.0, 0.0), (a, 0.0), (a, b), (0.0, b)];
    for (o, thin) in [
        (size(0.02, 0.02), true),
        (size(10.0, 0.02), true),
        (size(0.049, 10.0), true),
        (size(0.06, 0.06), false),
        ([(0.0, 0.0), (4.0, 4.0), (8.0, 8.0), (6.0, 6.0)], true),
    ] {
        let want = thin.then_some("outline_too_thin");
        assert_eq!(code(None, &job(&[&o])), want, "{o:?}");
    }
}

/// WALL-03, SEQ-12: from 70 % a near copy is told, on the copy.
#[test]
fn a_copy_that_mostly_covers_its_original_is_warned_about() {
    let said = |p: &Project| -> Vec<(usize, f64)> {
        (generate_project(p).iter().enumerate())
            .flat_map(|(i, g)| g.warnings.iter().map(move |w| (i, w)))
            .filter(|(_, w)| w.kind == WarningKind::BuildingsCoincide)
            .map(|(i, w)| (i, w.value))
            .collect()
    };
    // (10 - s)(8 - s) / 80 of each: 84.7 % at 0.7 m, 65.6 % at 1.7 m.
    for (s, share) in [(0.7, Some(84.86)), (1.7, None), (0.1, Some(97.76))] {
        let p = job(&[&HOUSE, &moved(&HOUSE, s, s)]);
        let got = said(&p);
        match share {
            Some(v) => {
                assert_eq!(got.len(), 1, "{s}: {got:?}");
                assert_eq!(got[0].0, 1);
                assert!((got[0].1 - v).abs() < 0.02, "{s}: {got:?}");
            }
            None => assert_eq!(got, [], "{s}"),
        }
    }
    // A wing across the house, and a part inside it, are roofs.
    let across = [(1.0, -1.0), (9.0, -1.0), (9.0, 9.0), (1.0, 9.0)];
    assert_eq!(said(&job(&[&HOUSE, &across])).len(), 1, "80 % is a copy");
    let wing = [(3.0, -3.0), (9.0, -3.0), (9.0, 11.0), (3.0, 11.0)];
    assert_eq!(said(&job(&[&HOUSE, &wing])), []);
}

/// WALL-08, SPEC-13: one bound for heights and one for overhangs.
#[test]
fn heights_and_overhangs_beyond_the_fields_bounds_are_refused() {
    let was = job(&[&HOUSE]);
    let with = |f: &dyn Fn(&mut Project)| {
        let mut p = was.clone();
        f(&mut p);
        code(Some(&was), &p)
    };
    let eave = |h: f64| with(&|p| p.parts[0].edges[1].eave_height = h);
    let overhang = |o: f64| with(&|p| p.parts[0].edges[1].overhang = o);
    let height = |h: f64| with(&|p| p.parts[0].height = Some(h));
    assert_eq!(eave(MAX_HEIGHT), None);
    assert_eq!(eave(1000.5), Some("eave_range"));
    assert_eq!(overhang(MAX_WALL_OVERHANG), None);
    assert_eq!(overhang(20.5), Some("overhang_range"));
    assert_eq!(height(MAX_HEIGHT), None);
    assert_eq!(height(1000.5), Some("height_range"));
    let tower = |h: f64| {
        with(&|p| {
            p.towers = serde_json::from_value(serde_json::json!([{
                "center": { "x": 30.0, "y": 0.0 }, "width": 2.0, "base_height": h,
                "tiers": [{ "rise": 2.0, "top_width": 0.0 }] }]))
            .unwrap()
        })
    };
    assert_eq!(tower(MAX_HEIGHT), None);
    assert_eq!(tower(1000.5), Some("height_range"));
    // The form of a new roof asks the same.
    assert!(tectora_core::edit::check_new_wall(35.0, 1000.0, 20.0).is_ok());
    assert!(tectora_core::edit::check_new_wall(35.0, 1000.5, 0.5).is_err());
    assert!(tectora_core::edit::check_new_wall(35.0, 3.0, 20.5).is_err());
}

/// WALL-13, SPEC-17: a number no material has; one the job names is fine.
#[test]
fn an_unknown_material_or_priority_is_refused() {
    let was = job(&[&HOUSE]);
    let with = |m: u8, names: usize| {
        let mut p = was.clone();
        p.parts[0].edges[3].material = m;
        p.material_names = vec!["Zinc".into(); names];
        code(Some(&was), &p)
    };
    assert_eq!(with(5, 0), None);
    assert_eq!(with(0, 0), Some("material_unknown"));
    assert_eq!(with(6, 5), Some("material_unknown"));
    assert_eq!(with(6, 6), None);
    assert_eq!(with(200, 0), Some("material_unknown"));
    let mut p = was.clone();
    p.parts[0].edges[3].priority = 7;
    assert_eq!(code(Some(&was), &p), Some("priority_range"));
}

/// WALL-07: a wall pushed through the opposite one.
#[test]
fn a_wall_shifted_past_the_opposite_one_is_refused() {
    let was = job(&[&HOUSE]);
    for (d, want) in [
        (-7.0, None),
        (3.0, None),
        (-8.0, Some("outline_too_thin")),
        (-9.0, Some("wall_past_opposite")),
        (-20.0, Some("wall_past_opposite")),
    ] {
        let got = commands::offset_wall(&was, 0, 0, d);
        match want {
            None => {
                got.unwrap();
            }
            Some(c) => {
                let e = got.unwrap_err();
                assert_eq!(e.code, "not_buildable");
                assert!(
                    e.detail.starts_with(&format!("{c}: part 0")),
                    "{}",
                    e.detail
                );
            }
        }
    }
    // The save judges the end of the write, on every route.
    let mut over = was.clone();
    assert!(offset_wall(&mut over.parts[0], 0, -9.0));
    assert_eq!(code(Some(&was), &over), Some("wall_past_opposite"));
    // Two shifts that meet past each other (two writers), and one back.
    let mut both = was.clone();
    assert!(offset_wall(&mut both.parts[0], 0, -5.0));
    assert_eq!(code(Some(&was), &both), None);
    let half = both.clone();
    assert!(offset_wall(&mut both.parts[0], 2, -5.0));
    assert_eq!(code(Some(&half), &both), Some("wall_past_opposite"));
    assert_eq!(code(Some(&over), &was), None, "put right");
    // Mirrored or turned over by a half turn it is a building as before.
    for deg in [0.0, 90.0, 37.0] {
        let centre = Point2::new(5.0, 4.0);
        let mut p = was.clone();
        transform_part(&mut p, 0, PlanMap::Mirror { centre, deg }, 0);
        assert_eq!(code(Some(&was), &p), None, "{deg}");
        transform_part(&mut p, 0, PlanMap::Rotate { centre, deg: 180.0 }, 0);
        assert_eq!(code(Some(&was), &p), None, "{deg}");
    }
}

/// A job stored with every kind of violation: it opens (the limits hold),
/// calculates, is edited elsewhere, towards better, moved and undone; worse
/// or once more is refused.
#[test]
fn a_stored_violation_stays_editable_and_may_not_grow() {
    let thin = north(&[(5.03, 8.0), (5.03, 20.0), (5.0, 20.0), (5.0, 8.0)]);
    let mut stored = job(&[&thin, &moved(&HOUSE, 30.0, 0.0), &moved(&HOUSE, 30.1, 0.1)]);
    stored.parts[1].edges[0].overhang = 25.0;
    stored.parts[1].edges[1].material = 99;
    assert!(stored.check_limits().is_ok());
    generate_project(&stored);
    let edit = |f: &dyn Fn(&mut Project)| {
        let mut p = stored.clone();
        f(&mut p);
        code(Some(&stored), &p)
    };
    assert_eq!(edit(&|p| p.name = "New".into()), None);
    assert_eq!(edit(&|p| p.parts[0].edges[0].overhang = 0.8), None);
    assert_eq!(edit(&|p| p.parts[1].edges[0].overhang = 22.0), None);
    assert_eq!(edit(&|p| p.parts[1].edges[2].overhang = 0.8), None);
    assert_eq!(edit(&|p| drop(p.parts.remove(0))), None);
    assert_eq!(edit(&|p| drop(p.parts.remove(1))), None);
    // A wall split in two keeps its values.
    assert_eq!(
        edit(&|p| {
            let mut e = p.parts[1].edges[0].clone();
            e.start.x += 4.0;
            p.parts[1].edges.insert(1, e);
        }),
        None
    );
    // Turned, its corners rounded to millimetres.
    let turned = |p: &mut Project, k: usize, deg: f64| {
        let centre = Point2::new(3.0, 2.0);
        transform_part(p, k, PlanMap::Rotate { centre, deg }, 0);
    };
    assert_eq!(edit(&|p| turned(p, 0, 33.0)), None);
    // Worse.
    assert_eq!(
        edit(&|p| p.parts[1].edges[0].overhang = 26.0),
        Some("overhang_range")
    );
    assert_eq!(
        edit(&|p| {
            p.parts[0].edges[3].start.x = 5.01;
            p.parts[0].edges[4].start.x = 5.01;
        }),
        Some("outline_too_thin")
    );
    assert_eq!(
        edit(&|p| p.parts[1].edges[1].material = 98),
        Some("material_unknown")
    );
    // The same in a building that was sound.
    assert_eq!(
        edit(&|p| p.parts[2].edges[0].overhang = 24.0),
        Some("overhang_range")
    );
    // A copy of the thin building is one more.
    assert_eq!(
        edit(&|p| {
            transform_part(p, 0, PlanMap::Move { dx: 0.0, dy: 60.0 }, 1);
        }),
        Some("outline_too_thin")
    );
}

/// Undo puts back what the job was, also what no edit may make.
#[test]
fn undo_back_to_a_violation_is_not_refused() {
    let mut stored = job(&[&HOUSE, &moved(&HOUSE, 0.1, 0.1)]);
    stored.parts[0].edges[0].overhang = 25.0;
    let mut now = job(&[&HOUSE]);
    now.parts[0].edges[0].overhang = 1.0;
    assert_eq!(code(Some(&now), &stored), Some("overhang_range"));
    let back = RestoredObjects {
        parts: stored.parts.clone(),
        ..Default::default()
    };
    commands::check_write_restoring(Some(&now), &stored, &back).unwrap();
}

/// WALL-01: a building sound as drawn and none once its walls are
/// straightened is named, alone and beside another.
#[test]
fn a_building_that_falls_together_is_said_to_be_left_out() {
    let needle = north(&[(5.02, 8.0), (5.01, 48.0), (5.0, 8.0)]);
    let slit = north(&[(5.002, 8.0), (5.0, 0.002), (4.998, 8.0)]);
    for thin in [needle, slit] {
        for (p, k) in [
            (job(&[&thin]), 0),
            (job(&[&HOUSE, &moved(&thin, 30.0, 0.0)]), 1),
        ] {
            assert!(p.validate().is_ok(), "sound as drawn");
            let geos = generate_project(&p);
            let e = geos[k].error.as_ref().expect("an error");
            assert_eq!(serde_json::to_value(e).unwrap()["reason"], "input");
            assert!(geos[k].faces.is_empty());
            if k == 1 {
                assert!(geos[0].error.is_none());
                assert!((area(&p) - 11.0 * 9.0 / 35f64.to_radians().cos()).abs() < 1e-3);
            }
        }
    }
}

/// The app is told before the edit, as `check_wall_rules` tells its wall
/// rules.
#[test]
fn the_editor_is_told_the_rule_before_the_edit() {
    let was = job(&[&HOUSE]);
    let mut p = was.clone();
    p.parts[0].edges[2].overhang = 30.0;
    let r = commands::check_wall_rules(&was, &p).unwrap();
    assert_eq!(
        r,
        serde_json::json!({ "owner": "part", "index": 0, "edge": 2, "code": "overhang_range" })
    );
    assert!(commands::check_wall_rules(&was, &was).unwrap().is_null());
}

/// No captured roof breaks a rule: a bound that one did would be wrong.
#[test]
fn no_captured_roof_breaks_a_rule() {
    let (mut n, mut broken) = (0, Vec::new());
    for (name, p) in fixture_jobs::known_jobs() {
        n += 1;
        broken.extend(
            check_buildable(None, &p)
                .err()
                .map(|e| format!("{name}: {e}")),
        );
    }
    assert_eq!(broken, Vec::<String>::new());
    assert!(n > 50, "{n}");
}

/// An object the calculation can only leave out is refused too, by the save
/// as by every tool; one the job had stays, also when its number changes.
#[test]
fn an_object_that_is_no_input_is_refused_and_a_stored_one_stays() {
    use tectora_core::edit::{EditError, check_written};
    let chimney = |x: f64, crossed: bool| {
        let mut c = [(x, 1.0), (x + 0.6, 1.0), (x + 0.6, 1.6), (x, 1.6)];
        if crossed {
            c.swap(1, 2);
        }
        tectora_core::model::Chimney {
            corners: c.iter().map(|&(x, y)| Point2::new(x, y)).collect(),
            height: 8.0,
        }
    };
    let mut was = job(&[&HOUSE]);
    was.chimneys = vec![chimney(2.0, false)];
    let mut bad = was.clone();
    bad.chimneys.push(chimney(5.0, true));
    let e: EditError = check_written(Some(&was), &bad).unwrap_err();
    assert_eq!(e.code, "not_buildable");
    assert!(e.detail.contains("chimney index 1"), "{e}");
    assert_eq!(
        commands::check_write(Some(&was), &bad).unwrap_err().code,
        "not_buildable"
    );
    // Stored, it is no hindrance: another one goes, another edit is made.
    let mut less = bad.clone();
    less.chimneys.remove(0);
    assert_eq!(check_written(Some(&bad), &less), Ok(()));
    let mut edit = bad.clone();
    edit.parts[0].edges[0].overhang = 0.7;
    assert_eq!(check_written(Some(&bad), &edit), Ok(()));
}
