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

/// No captured roof breaks a rule: a bound that one did would be wrong. Only
/// the ban of direction changes is a decision against some (owner,
/// 2026-12-29): these are named, and break no other rule.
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
    let banned = [
        "dacad_cases/C43_zero_wall_step",
        "dacad_cases/C59_gable_markers_raised",
        "dacad_cases/C72_wing_stub_marker_coplanar",
        "dacad_cases/C73_wing_stub_marker_offplane",
        "edit/parity.json/marker",
    ];
    assert_eq!(broken.len(), banned.len(), "{broken:?}");
    for (b, name) in broken.iter().zip(banned) {
        assert!(b.starts_with(&format!("{name}: direction_change: ")), "{b}");
    }
    // Without the walls that say a direction they break none either. (Taking
    // the direction alone away leaves a wall without length.)
    for (name, mut p) in fixture_jobs::known_jobs() {
        for part in &mut p.parts {
            part.edges.retain(|e| e.direction_rad.is_none());
        }
        assert_eq!(check_buildable(None, &p), Ok(()), "{name}");
    }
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

/// The house or `p` as a job stored with a direction change at the start of
/// wall `i`, halfway between the wall before and this one. Built by hand: no
/// tool makes one any more (owner decision 2026-12-29).
fn marked(mut p: Project, i: usize) -> Project {
    mark(&mut p.parts[0], i);
    p
}

fn mark(part: &mut RoofPart, i: usize) {
    use std::f64::consts::{PI, TAU};
    let n = part.edges.len();
    let along = |k: usize| {
        let (a, b) = (part.edges[k].start, part.edges[(k + 1) % n].start);
        (b.y - a.y).atan2(b.x - a.x)
    };
    let before = along((i + n - 1) % n);
    let turn = (along(i) - before + PI).rem_euclid(TAU) - PI;
    let mut wall = part.edges[i].clone();
    wall.direction_rad = Some((before + turn / 2.0).rem_euclid(TAU));
    part.edges.insert(i, wall);
}

/// `p` with a corner put in before corner `i`.
fn corner(mut p: Project, i: usize, x: f64, y: f64) -> Project {
    let mut e = p.parts[0].edges[i - 1].clone();
    e.start = Point2::new(x, y);
    p.parts[0].edges.insert(i, e);
    p
}

fn shifted(mut p: Project, wall: usize, d: f64) -> Project {
    assert!(offset_wall(&mut p.parts[0], wall, d));
    p
}

/// WALL-07: the end is judged whatever became of the corners in the same
/// write.
#[test]
fn a_wall_pushed_through_is_refused_whatever_the_number_of_corners() {
    let past = Some("wall_past_opposite");
    let was = job(&[&HOUSE]);
    for d in [-9.0, -16.0, -20.0] {
        let over = shifted(corner(was.clone(), 3, 5.0, 8.0), 0, d);
        assert_eq!(code(Some(&was), &over), past, "{d}");
        let over = shifted(corner(corner(was.clone(), 3, 5.0, 8.0), 5, 0.0, 4.0), 0, d);
        // The side with a corner on it runs back over itself.
        assert!(code(Some(&was), &over).is_some(), "{d}");
        for i in 0..4 {
            let m = marked(was.clone(), i);
            // One the direction change is not a neighbour of.
            let wall = (i + 2) % 5;
            // Brought in by the same write too: the outline is named first.
            assert_eq!(
                code(Some(&was), &shifted(m.clone(), wall, d - 2.0)),
                past,
                "{i}"
            );
            assert_eq!(
                code(Some(&m), &shifted(m.clone(), wall, d - 2.0)),
                past,
                "{i}"
            );
        }
        // A corner taken away, and one a direction change goes with.
        let five = corner(was.clone(), 3, 5.0, 8.0);
        assert_eq!(code(Some(&five), &shifted(was.clone(), 0, d)), past);
        // Moved as well, and the building before it deleted.
        let mut p = shifted(five.clone(), 0, d);
        transform_part(&mut p, 0, PlanMap::Move { dx: 3.0, dy: 1.0 }, 0);
        assert_eq!(code(Some(&was), &p), past, "moved");
        let two = job(&[&moved(&HOUSE, 30.0, 0.0), &HOUSE]);
        assert_eq!(code(Some(&two), &shifted(five, 0, d)), past, "deleted");
    }
    // The same changes that leave it a building.
    for d in [-7.0, 4.0] {
        assert_eq!(
            code(Some(&was), &shifted(corner(was.clone(), 3, 5.0, 8.0), 0, d)),
            None
        );
        let m = marked(was.clone(), 2);
        assert_eq!(code(Some(&m), &shifted(m.clone(), 0, d)), None);
    }
}

/// NEW-WALL-01: past the opposite corner, and a job stored clockwise.
#[test]
fn a_wall_pushed_through_the_opposite_corner_is_refused() {
    let past = Some("wall_past_opposite");
    let was = job(&[&[(0.0, 0.0), (10.0, 0.0), (5.0, 8.0)]]);
    for d in [-8.5, -9.0, -20.0] {
        assert_eq!(code(Some(&was), &shifted(was.clone(), 0, d)), past, "{d}");
        let m = marked(was.clone(), 2);
        assert_eq!(code(Some(&m), &shifted(m.clone(), 0, d)), past, "{d}");
        let more = corner(shifted(was.clone(), 0, d), 1, 5.0, -d);
        assert_eq!(code(Some(&was), &more), past, "{d}, a corner on the wall");
        assert!(commands::offset_wall(&was, 0, 0, d).is_err());
    }
    // By just its height it is the triangle turned about its top: the shift
    // knows better.
    let e = commands::offset_wall(&was, 0, 0, -16.0).unwrap_err();
    assert!(e.detail.starts_with("wall_past_opposite: part 0"));
    for d in [-7.0, 5.0] {
        assert_eq!(code(Some(&was), &shifted(was.clone(), 0, d)), None);
    }
    // Turned about any point, a corner too, or mirrored it is a building.
    for centre in [(5.0, 8.0), (5.0, 0.0), (0.0, 0.0), (3.0, 3.0)] {
        let centre = Point2::new(centre.0, centre.1);
        for o in [&was, &job(&[&HOUSE])] {
            for map in [
                PlanMap::Rotate { centre, deg: 180.0 },
                PlanMap::Mirror { centre, deg: 0.0 },
                PlanMap::Mirror { centre, deg: 90.0 },
            ] {
                let mut p = o.clone();
                transform_part(&mut p, 0, map, 0);
                assert_eq!(code(Some(o), &p), None, "{centre:?}");
            }
        }
    }
    // Its top corner dragged over the wall below is a drawn triangle.
    let mut drag = was.clone();
    drag.parts[0].edges[2].start = Point2::new(5.0, -8.0);
    assert_eq!(code(Some(&was), &drag), None);
    // Stored clockwise it may be one turned over that is put right.
    let mut round: Vec<(f64, f64)> = HOUSE.to_vec();
    round.reverse();
    let cw = job(&[&round]);
    for d in [-3.0, -11.0] {
        assert_eq!(code(Some(&cw), &shifted(cw.clone(), 0, d)), None);
    }
    let mut p = cw.clone();
    p.parts[0].normalize_ccw();
    assert_eq!(code(Some(&cw), &p), None, "drawn the other way round");
}

/// The other buildings of a job are no measure for one: added, deleted and
/// moved walls beside each other.
#[test]
fn a_building_beside_another_is_not_taken_for_it_turned_over() {
    let east = moved(&HOUSE, 10.0, 0.0);
    let was = job(&[&HOUSE]);
    assert_eq!(code(Some(&was), &job(&[&HOUSE, &east])), None);
    assert_eq!(code(Some(&was), &job(&[&east])), None, "moved");
    let both = job(&[&HOUSE, &east]);
    assert_eq!(code(Some(&both), &job(&[&east])), None);
    let narrower = shifted(job(&[&east]), 1, -2.0);
    assert_eq!(code(Some(&both), &narrower), None, "deleted and edited");
    // One wall out, then the other in: it never turned over.
    let out = shifted(shifted(was.clone(), 1, 10.0), 3, -10.0);
    assert_eq!(code(Some(&was), &out), None);
}

/// WALL-02, WALL-05, WALL-06: a direction change does not hide what the
/// calculation takes, in a job stored with one.
#[test]
fn an_outline_with_a_direction_change_is_judged_too() {
    let was = marked(job(&[&HOUSE]), 2);
    assert_eq!(code(None, &was), Some("direction_change"));
    let thin = Some("outline_too_thin");
    for i in 0..=7 {
        let spike = job(&[&north(&[(5.04, 8.0), (5.02, 48.0), (5.0, 8.0)])]);
        let n = spike.parts[0].edges.len();
        let p = marked(spike, i % n);
        assert_eq!(code(Some(&was), &p), thin, "{i}");
        // New, it breaks two rules: the outline is named before the decision.
        assert_eq!(code(None, &p), thin, "{i}");
    }
    assert_eq!(code(Some(&was), &shifted(was.clone(), 0, -7.97)), thin);
    assert_eq!(code(Some(&was), &shifted(was.clone(), 0, -7.9)), None);
    let bow_tie = job(&[&[(0.0, 0.0), (10.0, 0.0), (0.0, 8.0), (10.0, 8.0)]]);
    for i in 0..4 {
        let p = marked(bow_tie.clone(), i);
        assert_eq!(code(Some(&was), &p), Some("walls_cross"), "{i}");
    }
    // A direction change drawn a few millimetres long is a point too.
    let mut p = was.clone();
    p.parts[0].edges[3].start.x += 0.004;
    assert_eq!(code(Some(&was), &p), None);
    // The step it was made for.
    let step = [
        (0.0, 0.0),
        (5.0, 0.0),
        (5.0, 0.02),
        (10.0, 0.02),
        (10.0, 8.0),
        (0.0, 8.0),
    ];
    assert_eq!(code(Some(&was), &marked(job(&[&step]), 1)), None);
}

/// Walls cut into short pieces are the walls they lie along.
#[test]
fn a_spike_of_short_walls_is_refused() {
    let up = (0..=60).map(|k| (5.03, 8.0 + 0.04 * f64::from(k)));
    let down = (0..=60).map(|k| (5.0, 10.4 - 0.04 * f64::from(k)));
    let o = north(&up.chain(down).collect::<Vec<_>>());
    assert_eq!(code(None, &job(&[&o])), Some("outline_too_thin"));
}

/// Imported wall records do not switch a rule off: the calculation does not
/// read them.
#[test]
fn an_outline_with_imported_wall_records_is_judged_too() {
    let record = |mut p: Project| {
        let start = p.parts[0].edges[0].start;
        p.parts[0].edges[0].source = Some(tectora_core::model::WallSource {
            id: 1,
            roof: 1,
            start,
            length: 10.0,
            angle_deg: 0.0,
        });
        p
    };
    let bow_tie = [(0.0, 0.0), (10.0, 0.0), (0.0, 8.0), (10.0, 8.0)];
    assert_eq!(code(None, &record(job(&[&bow_tie]))), Some("walls_cross"));
    let slab = [(0.0, 0.0), (10.0, 0.0), (10.0, 0.03), (0.0, 0.03)];
    assert_eq!(code(None, &record(job(&[&slab]))), Some("outline_too_thin"));
}

/// NEW-WALL-03: a stored violation is its own wall's; no other wall gets one
/// for it.
#[test]
fn a_stored_violation_licenses_no_other_wall() {
    type Set = fn(&mut tectora_core::EdgeDef, f64);
    let cases: [(Set, f64, f64, &str); 7] = [
        (|e, v| e.eave_height = v, 1500.0, 1400.0, "eave_range"),
        (|e, v| e.overhang = v, 500.0, 400.0, "overhang_range"),
        (|e, v| e.pitch_deg = v, 0.0, 0.0, "pitch_range"),
        (|e, v| e.overhang = v, -2.0, -1.0, "overhang_negative"),
        (|e, v| e.eave_height = v, -5.0, -4.0, "eave_negative"),
        (|e, v| e.material = v as u8, 99.0, 99.0, "material_unknown"),
        (|e, v| e.priority = v as u8, 7.0, 7.0, "priority_range"),
    ];
    for (set, stored, other, want) in cases {
        let mut was = job(&[&HOUSE]);
        set(&mut was.parts[0].edges[0], stored);
        for v in [stored, other] {
            let mut p = was.clone();
            set(&mut p.parts[0].edges[3], v);
            let r = first_unbuildable(&[&was], None, &p).expect(want);
            assert_eq!((r.code, r.edge), (want, Some(3)));
            // With a corner put in as well, and in another building.
            assert_eq!(
                code(Some(&was), &corner(p, 2, 10.0, 4.0)).is_some(),
                v != stored
            );
            let mut p = was.clone();
            let mut two = part(&moved(&HOUSE, 30.0, 0.0));
            set(&mut two.edges[0], v);
            set(&mut two.edges[1], other);
            p.parts.push(part(&moved(&HOUSE, 60.0, 0.0)));
            let before = p.clone();
            p.parts[1] = two;
            assert_eq!(code(Some(&before), &p), Some(want));
        }
        // It stays with its wall: another edited, a corner before it, the
        // building turned, copied and put right.
        let mut p = was.clone();
        p.parts[0].edges[2].pitch_deg = 40.0;
        assert_eq!(code(Some(&was), &p), None, "{want}");
        assert_eq!(code(Some(&was), &corner(p, 1, 5.0, 0.0)), None, "{want}");
        let mut p = was.clone();
        let centre = Point2::new(3.0, 2.0);
        transform_part(&mut p, 0, PlanMap::Rotate { centre, deg: 33.0 }, 2);
        assert_eq!(code(Some(&was), &p), None, "{want}");
        assert_eq!(code(Some(&was), &job(&[&HOUSE])), None, "{want}");
        // One corner in, the next one out.
        let mut p = corner(was.clone(), 2, 10.0, 4.0);
        p.parts[0].edges.remove(4);
        assert_eq!(code(Some(&was), &p), None, "{want}");
    }
}

/// NEW-WALL-04: the name that gives a number a meaning stays while a wall, a
/// dormer or a tower has it.
#[test]
fn a_material_name_in_use_is_not_taken_away() {
    let mut was = job(&[&HOUSE]);
    was.material_names = vec![String::new(); 5];
    was.material_names.push("Zinc".into());
    let cut = |was: &Project| {
        let mut p = was.clone();
        p.material_names.clear();
        code(Some(was), &p)
    };
    assert_eq!(cut(&was), None, "no wall has it");
    let mut wall = was.clone();
    wall.parts[0].edges[2].material = 6;
    assert_eq!(cut(&wall), Some("material_unknown"));
    let mut renamed = wall.clone();
    renamed.material_names[5] = "Copper".into();
    assert_eq!(code(Some(&wall), &renamed), None);
    let mut both = wall.clone();
    both.material_names.clear();
    both.parts[0].edges[2].material = 2;
    assert_eq!(
        code(Some(&wall), &both),
        None,
        "another one in the same write"
    );
    let mut tower = was.clone();
    tower.towers = serde_json::from_value(serde_json::json!([{
        "center": { "x": 30.0, "y": 0.0 }, "width": 2.0, "base_height": 3.0,
        "tiers": [{ "rise": 2.0, "top_width": 0.0, "material": 6 }] }]))
    .unwrap();
    assert_eq!(cut(&tower), Some("material_unknown"));
    // One stored without its name is told, not a hindrance.
    let mut stored = wall.clone();
    stored.material_names.clear();
    let mut p = stored.clone();
    p.material_names = vec!["Bramac".into()];
    assert_eq!(code(Some(&stored), &p), None);
}

/// NEW-WALL-02: an eave no building has does not become its height.
#[test]
fn a_stored_eave_out_of_range_can_be_put_right() {
    for bad in [-5.0, 1500.0] {
        for every in [false, true] {
            let mut was = job(&[&HOUSE]);
            for e in &mut was.parts[0].edges {
                if every || e.start == Point2::new(0.0, 0.0) {
                    e.eave_height = bad;
                }
            }
            let mut p = was.clone();
            p.parts[0].freeze_height();
            p.parts[0]
                .edges
                .iter_mut()
                .for_each(|e| e.eave_height = 3.0);
            p.check_limits().unwrap();
            assert_eq!(code(Some(&was), &p), None, "{bad}");
            let mut p = was.clone();
            assert!(tectora_core::edit::height::set_part_eave_height(&mut p, 0, 3.0).unwrap());
            p.check_limits().unwrap();
            assert_eq!(code(Some(&was), &p), None, "{bad}");
        }
    }
    let mut p = job(&[&HOUSE]);
    p.parts[0].freeze_height();
    assert_eq!(p.parts[0].height, Some(3.0));
}

/// An outline that crosses itself at one of its corners is no building; one
/// whose two rooms meet there is (`MODEL-002`); one that touches itself
/// anywhere else has no roof and is refused by that name. In every pose,
/// drawn either way round and from every corner.
#[test]
fn an_outline_that_crosses_or_touches_itself_is_refused_but_for_two_rooms() {
    let crossing: [&[(f64, f64)]; 5] = [
        // Bow ties with the crossing as a corner of both walls and of one.
        &[(0., 0.), (10., 0.), (5., 4.), (0., 8.), (10., 8.), (5., 4.)],
        &[(0., 0.), (10., 0.), (5., 4.), (0., 8.), (10., 8.)],
        // A lobe much smaller than the building.
        &[
            (0., 0.),
            (10., 0.),
            (10., 8.),
            (5., 8.),
            (4.5, 9.),
            (5.5, 9.),
            (5., 8.),
            (0., 8.),
        ],
        // A U whose outer wall is shifted onto a corner in its notch.
        &[
            (0., 0.),
            (6., 0.),
            (6., 9.),
            (8., 9.),
            (8., 4.),
            (6., 4.),
            (4., 4.),
            (4., 9.),
            (0., 9.),
        ],
        // The corners a hair apart.
        &[
            (0., 0.),
            (10., 0.),
            (5., 4.),
            (0., 8.),
            (10., 8.),
            (5.0008, 4.0004),
        ],
    ];
    let rooms: [&[(f64, f64)]; 3] = [
        // Two rooms that meet at a corner, exactly and 0.9 mm over.
        &[
            (0., 0.),
            (5., 0.),
            (5., 5.),
            (10., 5.),
            (10., 10.),
            (5., 10.),
            (5., 5.),
            (0., 5.),
        ],
        &[
            (0., 0.),
            (5., 0.),
            (5., 5.),
            (10., 5.),
            (10., 10.),
            (5., 10.),
            (5.0009, 4.9991),
            (0., 5.),
        ],
        // Two triangles, point to point, one outline round both.
        &[(0., 0.), (5., 4.), (10., 0.), (10., 8.), (5., 4.), (0., 8.)],
    ];
    let touching: [&[(f64, f64)]; 2] = [
        // A courtyard whose corner lies on the corner of the building.
        &[
            (0., 0.),
            (10., 0.),
            (10., 10.),
            (0., 10.),
            (0., 0.),
            (2., 6.),
            (6., 6.),
            (6., 2.),
        ],
        // A corner on the middle of a wall.
        &[
            (0., 0.),
            (12., 0.),
            (12., 8.),
            (8., 8.),
            (6., 0.),
            (4., 8.),
            (0., 8.),
        ],
    ];
    let poses = |o: &[(f64, f64)], check: &dyn Fn(&Project, &str)| {
        for deg in [0.0f64, 37.0, 90.0, 180.0, 211.0] {
            for flip in [1.0, -1.0] {
                for back in [false, true] {
                    for first in 0..o.len() {
                        let (s, c) = deg.to_radians().sin_cos();
                        let turn = |&(x, y): &(f64, f64)| {
                            let x = x * flip;
                            (x * c - y * s + 20.0, x * s + y * c - 7.0)
                        };
                        let mut o: Vec<(f64, f64)> = o.iter().map(turn).collect();
                        if back {
                            o.reverse();
                        }
                        o.rotate_left(first);
                        check(&job(&[&o]), &format!("{deg} {flip} {back} {first}"));
                    }
                }
            }
        }
    };
    let was = job(&[&HOUSE]);
    for (k, o) in crossing.iter().enumerate() {
        poses(o, &|p, pose| {
            assert_eq!(code(None, p), Some("walls_cross"), "{k}: {pose}");
            assert_eq!(code(Some(&was), p), Some("walls_cross"), "{k}: {pose}");
        });
    }
    for (k, o) in touching.iter().enumerate() {
        poses(o, &|p, pose| {
            // It opens: a job stored with it is named by the calculation.
            assert!(p.validate().is_ok(), "{k}: {pose}: {:?}", p.validate());
            assert_eq!(code(None, p), Some("walls_touch"), "{k}: {pose}");
            assert_eq!(code(Some(&was), p), Some("walls_touch"), "{k}: {pose}");
            assert!(generate_project(p)[0].error.is_some(), "{k}: {pose}");
        });
    }
    for (k, o) in rooms.iter().enumerate() {
        poses(o, &|p, pose| {
            assert!(p.validate().is_ok(), "{k}: {pose}: {:?}", p.validate());
            let found = first_unbuildable(&[], None, p).map(|r| r.code);
            assert_eq!(found, None, "{k}: {pose}");
        });
    }
    // The two rooms are calculated: 71 m2 of plan (MODEL-002).
    let rooms = area(&job(&[rooms[0]]));
    assert!((rooms - 71.0 / 35f64.to_radians().cos()).abs() < 1e-6);
    // The shift that gets there, by the editor's own command and the save.
    let u = [
        (0., 0.),
        (12., 0.),
        (12., 9.),
        (8., 9.),
        (8., 4.),
        (6., 4.),
        (4., 4.),
        (4., 9.),
        (0., 9.),
    ];
    let u = job(&[&u]);
    assert_eq!(code(None, &u), None);
    let e = commands::offset_wall(&u, 0, 1, -6.0).unwrap_err();
    assert!(e.detail.starts_with("walls_cross"), "{}", e.detail);
    assert_eq!(
        code(Some(&u), &shifted(u.clone(), 1, -6.0)),
        Some("walls_cross")
    );
}

/// The outline being drawn is marked where it passes through one of its own
/// corners, not where it turns back there.
#[test]
fn a_footprint_drawn_through_its_own_corner_is_marked() {
    let faults = |pts: &[(f64, f64)]| {
        let pts: Vec<Point2> = pts.iter().map(|&(x, y)| Point2::new(x, y)).collect();
        tectora_core::model::draft_faults(&pts)
    };
    let bow = [(0., 0.), (10., 0.), (5., 4.), (0., 8.), (10., 8.), (5., 4.)];
    assert_eq!(faults(&bow), [(5, "walls_cross")]);
    let rooms = [
        (0., 0.),
        (5., 0.),
        (5., 5.),
        (10., 5.),
        (10., 10.),
        (5., 10.),
        (5., 5.),
        (0., 5.),
    ];
    assert_eq!(faults(&rooms), []);
}

/// NEW-WALL-03: a stored value goes along with its wall, to its pieces and
/// to a copy of its building, and to nothing typed anew.
#[test]
fn a_new_building_or_wall_has_no_excuse_in_a_stored_value() {
    type Set = fn(&mut tectora_core::EdgeDef);
    let cases: [(Set, &str); 5] = [
        (|e| e.overhang = 500.0, "overhang_range"),
        (|e| e.eave_height = 5000.0, "eave_range"),
        (|e| e.material = 99, "material_unknown"),
        (|e| e.pitch_deg = 0.0, "pitch_range"),
        (|e| e.priority = 7, "priority_range"),
    ];
    for (set, want) in cases {
        let want = Some(want);
        let mut was = job(&[&HOUSE]);
        set(&mut was.parts[0].edges[0]);
        let with = |new: RoofPart| {
            let mut p = was.clone();
            p.parts.push(new);
            code(Some(&was), &p)
        };
        let at = moved(&HOUSE, 30.0, 0.0);
        let mut all = part(&at);
        all.edges.iter_mut().for_each(set);
        assert_eq!(with(all.clone()), want, "on every wall");
        let mut larger = part(&[(30.0, 0.0), (45.0, 0.0), (45.0, 9.0), (30.0, 9.0)]);
        set(&mut larger.edges[2]);
        assert_eq!(with(larger), want, "on one wall of another building");
        let mut other = part(&at);
        set(&mut other.edges[1]);
        assert_eq!(with(other), want, "as large, on another wall");
        // In the same write that mends the stored one.
        let mut p = job(&[&HOUSE]);
        p.parts.push(all);
        assert_eq!(code(Some(&was), &p), want);
        // A new wall in the building, not next to the one that has it.
        let mut p = corner(was.clone(), 3, 5.0, 8.0);
        assert_eq!(code(Some(&was), &p), None);
        set(&mut p.parts[0].edges[3]);
        assert_eq!(code(Some(&was), &p), want, "a new wall");

        // The wall split in three, a corner of it dragged, the house turned.
        let mut p = corner(corner(was.clone(), 1, 3.0, 0.0), 2, 7.0, 0.0);
        assert_eq!(code(Some(&was), &p), None, "split");
        p.parts[0].edges[1].start.y = -2.0;
        let centre = Point2::new(3.0, 2.0);
        transform_part(&mut p, 0, PlanMap::Rotate { centre, deg: 33.0 }, 0);
        assert_eq!(code(Some(&was), &p), None, "split and dragged");
        // Copied, turned, mirrored, and a corner of the copy dragged.
        for map in [
            PlanMap::Move { dx: 40.0, dy: 3.0 },
            PlanMap::Rotate { centre, deg: 33.0 },
            PlanMap::Mirror { centre, deg: 20.0 },
        ] {
            let mut p = was.clone();
            transform_part(&mut p, 0, map, 2);
            assert_eq!(code(Some(&was), &p), None, "copied");
            p.parts[1].edges[2].start.x += 0.5;
            assert_eq!(code(Some(&was), &p), None, "copied and dragged");
            set(&mut p.parts[1].edges[2]);
            assert_eq!(code(Some(&was), &p), want, "one wall more");
        }
    }
}

/// The same for a tier: typed anew it needs a name, a tower copied does not.
#[test]
fn a_new_tower_has_no_excuse_in_a_stored_material() {
    let tower = |x: f64, material: u8, rise: f64| {
        serde_json::from_value(serde_json::json!({
            "center": { "x": x, "y": 30.0 }, "width": 2.0, "base_height": 3.0,
            "tiers": [{ "rise": rise, "top_width": 0.0, "material": material }] }))
        .unwrap()
    };
    let mut was = job(&[&HOUSE]);
    was.towers = vec![tower(0.0, 99, 2.0)];
    let with = |t| {
        let mut p = was.clone();
        p.towers.push(t);
        code(Some(&was), &p)
    };
    assert_eq!(with(tower(20.0, 99, 2.0)), None, "copied");
    assert_eq!(with(tower(20.0, 99, 5.0)), Some("material_unknown"));
    let mut p = was.clone();
    p.towers[0].width = 3.0;
    p.towers[0].tiers[0].rise = 4.0;
    assert_eq!(code(Some(&was), &p), None, "its own");
}

/// NEW2-WALL-01: the wall named is the one that was moved, whatever the pose.
#[test]
fn a_wall_pushed_through_is_named_itself() {
    let l = [
        (0., 0.),
        (10., 0.),
        (10., 4.),
        (4., 4.),
        (4., 10.),
        (0., 10.),
    ];
    let triangle = [(0., 0.), (10., 0.), (5., 8.)];
    let edge = |before: &Project, after: &Project| {
        let r = first_unbuildable(&[before], None, after).expect("refused");
        assert_eq!(r.code, "wall_past_opposite");
        r.edge
    };
    for deg in [0.0, 37.0, 90.0, 211.0] {
        for (o, shifts) in [
            (
                &HOUSE[..],
                &[(0, -9.0), (1, -11.0), (2, -9.0), (3, -11.0), (0, -30.0)][..],
            ),
            (&l, &[(0, -11.0), (5, -11.0)]),
            (&triangle, &[(0, -9.0), (1, -20.0), (2, -20.0)]),
        ] {
            let mut was = job(&[o]);
            let centre = Point2::new(1.0, 2.0);
            transform_part(&mut was, 0, PlanMap::Rotate { centre, deg }, 0);
            for &(wall, d) in shifts {
                let e = commands::offset_wall(&was, 0, wall, d).unwrap_err();
                let want = format!("wall_past_opposite: part 0, edge {wall}:");
                assert!(e.detail.starts_with(&want), "{deg}: {}", e.detail);
                let over = shifted(was.clone(), wall, d);
                assert_eq!(edge(&was, &over), Some(wall), "{deg}");
            }
        }
    }
    // With a corner put in on the way: the wall by its number at the end.
    let was = job(&[&HOUSE]);
    let over = shifted(corner(was.clone(), 1, 5.0, 0.0), 3, -9.0);
    assert_eq!(edge(&was, &over), Some(3));
    let was = marked(was, 0);
    let over = shifted(was.clone(), 3, -9.0);
    assert_eq!(edge(&was, &over), Some(3));
}

/// The refusals of the walls that say a direction, with the text of each.
fn direction_change(before: Option<&Project>, after: &Project) -> (usize, usize) {
    assert_eq!(code(before, after), Some("direction_change"));
    let states: Vec<&Project> = before.into_iter().collect();
    let r = first_unbuildable(&states, None, after).unwrap();
    let edge = r.edge.expect("the wall is named");
    let named = format!("direction_change: part {}, edge {edge}: ", r.index);
    assert!(r.text().starts_with(&named), "{}", r.text());
    assert!(after.parts[r.index].edges[edge].direction_rad.is_some());
    (r.index, edge)
}

/// Owner decision 2026-12-29: no write leaves a building with more walls that
/// say a direction than it had, and a new building has none.
#[test]
fn a_write_that_brings_in_a_direction_change_is_refused() {
    let plain = job(&[&HOUSE]);
    for i in 0..4 {
        let one = marked(plain.clone(), i);
        assert_eq!(direction_change(None, &one), (0, i), "a new job");
        assert_eq!(direction_change(Some(&plain), &one), (0, i), "put in");
        // One more beside the stored one, and two for none.
        let mut two = one.clone();
        mark(&mut two.parts[0], (i + 3) % 5);
        assert_eq!(direction_change(Some(&one), &two).0, 0, "one more");
        assert_eq!(direction_change(Some(&plain), &two).0, 0, "two");
    }
    // A few millimetres long it is the same wall, and so is a long one that
    // says a direction.
    for length in [0.004, 4.0] {
        let mut p = marked(plain.clone(), 1);
        p.parts[0].edges[2].start.y += length;
        assert_eq!(direction_change(Some(&plain), &p), (0, 1), "{length} m");
    }
    // A building that is added, beside a sound one and beside one that has it.
    let mut added = job(&[&HOUSE, &moved(&HOUSE, 30.0, 0.0)]);
    mark(&mut added.parts[1], 2);
    assert_eq!(direction_change(Some(&plain), &added), (1, 2), "added");
    let mut both = added.clone();
    mark(&mut both.parts[0], 0);
    let stored = marked(plain.clone(), 0);
    assert_eq!(direction_change(Some(&stored), &both), (1, 2), "added");
    // Each building counts for itself: the one has no more because the other
    // has one less.
    let mut other = job(&[&HOUSE, &moved(&HOUSE, 30.0, 0.0)]);
    mark(&mut other.parts[0], 3);
    assert_eq!(direction_change(Some(&added), &other), (0, 3), "swapped");
    // Told to the editor before the edit, as every rule here.
    assert_eq!(
        commands::check_wall_rules(&plain, &marked(plain.clone(), 2)).unwrap(),
        serde_json::json!({ "owner": "part", "index": 0, "edge": 2, "code": "direction_change" })
    );
}

/// A-Q4: a copy of a building stored with one is a new building.
#[test]
fn a_copy_of_a_building_with_a_direction_change_is_refused() {
    let stored = marked(job(&[&HOUSE]), 1);
    let centre = Point2::new(20.0, 0.0);
    for map in [
        PlanMap::Move { dx: 30.0, dy: 0.0 },
        PlanMap::Rotate { centre, deg: 90.0 },
        PlanMap::Mirror { centre, deg: 90.0 },
    ] {
        let mut p = stored.clone();
        transform_part(&mut p, 0, map, 1);
        assert_eq!(p.parts.len(), 2);
        assert_eq!(direction_change(Some(&stored), &p).0, 1, "{map:?}");
        // The editor's own copy says so before the job is changed.
        let e = commands::transform_part(&stored, 0, map, 1).unwrap_err();
        assert_eq!(e.code, "not_buildable");
        assert!(e.detail.starts_with("direction_change: part 1"), "{e:?}");
        // Moved and not copied it is the building it was.
        assert!(commands::transform_part(&stored, 0, map, 0).is_ok());
    }
}

/// A-Q1: the cheeks of a dormer are walls without length and stay.
#[test]
fn a_dormer_has_its_cheeks_without_a_word() {
    use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
    for was in [job(&[&HOUSE]), marked(job(&[&HOUSE]), 1)] {
        let mut p = was.clone();
        let front = default_params(DormerKind::Gable, Point2::new(4.0, 1.0), 0.0, 4.5);
        p.dormers.push(build_dormer(&front));
        let cheeks = p.dormers[0].edges.iter();
        assert_eq!(cheeks.filter(|e| e.direction_rad.is_some()).count(), 2);
        assert_eq!(code(Some(&was), &p), None);
    }
}

/// A-Q2: a job stored with one is edited as before, and can lose it.
#[test]
fn a_stored_direction_change_stays_through_every_edit() {
    let stored = marked(job(&[&HOUSE, &moved(&HOUSE, 30.0, 0.0)]), 1);
    let edit = |what: &str, f: &dyn Fn(&mut Project)| {
        let mut p = stored.clone();
        f(&mut p);
        assert_ne!(p, stored, "{what}");
        assert_eq!(code(Some(&stored), &p), None, "{what}");
        // Saved, the next edit starts from there.
        let mut next = p.clone();
        next.name = "Next".into();
        assert_eq!(code(Some(&p), &next), None, "after {what}");
        p
    };
    let centre = Point2::new(3.0, 2.0);
    let count = |p: &Project, k: usize| {
        let walls = p.parts[k].edges.iter();
        walls.filter(|e| e.direction_rad.is_some()).count()
    };
    for (what, map) in [
        ("moved", PlanMap::Move { dx: 5.0, dy: 20.0 }),
        ("turned", PlanMap::Rotate { centre, deg: 65.0 }),
        ("turned upright", PlanMap::Rotate { centre, deg: 90.0 }),
        ("mirrored", PlanMap::Mirror { centre, deg: 33.0 }),
    ] {
        let p = edit(what, &|p| {
            transform_part(p, 0, map, 0);
        });
        assert_eq!(count(&p, 0), 1, "{what}");
    }
    let dragged = edit("a corner dragged", &|p| {
        let walls = &mut p.parts[0].edges;
        for k in tectora_core::edit::corners::corner_group(walls, 2) {
            walls[k].start = Point2::new(12.0, -1.0);
        }
    });
    assert_eq!(dragged.parts[0].edges[1].start, Point2::new(12.0, -1.0));
    edit("another corner dragged", &|p| {
        p.parts[0].edges[3].start = Point2::new(11.0, 9.0);
    });
    edit("a wall shifted", &|p| {
        assert!(offset_wall(&mut p.parts[0], 3, 1.0));
    });
    edit("a corner put in", &|p| {
        *p = corner(p.clone(), 4, 5.0, 8.0);
    });
    edit("height, overhang and pitch to all", &|p| {
        for e in &mut p.parts[0].edges {
            (e.eave_height, e.overhang, e.pitch_deg) = (3.5, 0.8, 40.0);
        }
    });
    edit("its own pitch", &|p| p.parts[0].edges[1].pitch_deg = 40.0);
    edit("the other building", &|p| {
        p.parts[1].edges[0].overhang = 0.8
    });
    edit("the job's name", &|p| p.name = "New".into());
    // Deleted, it does not come back.
    let gone = edit("deleted", &|p| drop(p.parts[0].edges.remove(1)));
    assert_eq!(count(&gone, 0), 0);
    assert_eq!(code(Some(&gone), &stored), Some("direction_change"));
    // Its place in the list changes with the building before it.
    let second = |p: &mut Project| p.parts.swap(0, 1);
    let mut stored = stored.clone();
    second(&mut stored);
    let mut p = stored.clone();
    p.parts.remove(0);
    assert_eq!(code(Some(&stored), &p), None, "the building before deleted");
    let mut p = stored.clone();
    p.parts.remove(1);
    assert_eq!(code(Some(&stored), &p), None, "its building deleted");
}

/// Undo puts back the building it was stored with, and lends nothing.
#[test]
fn undo_back_to_a_direction_change_is_not_refused() {
    let stored = marked(job(&[&HOUSE]), 1);
    let now = job(&[&HOUSE]);
    assert_eq!(code(Some(&now), &stored), Some("direction_change"));
    let back = RestoredObjects {
        parts: stored.parts.clone(),
        ..Default::default()
    };
    commands::check_write_restoring(Some(&now), &stored, &back).unwrap();
    let mut copied = stored.clone();
    transform_part(&mut copied, 0, PlanMap::Move { dx: 30.0, dy: 0.0 }, 1);
    let e = commands::check_write_restoring(Some(&now), &copied, &back).unwrap_err();
    assert_eq!(e.code, "not_buildable");
    assert!(e.detail.starts_with("direction_change: part 1"), "{e:?}");
}

/// Issue #133, GAP-ARCH-002 (`INP-007`): from 89.999 degrees every wall is a
/// gable, so the face became a building without a roof.
#[test]
fn a_face_becomes_a_building_only_with_walls_a_new_building_takes() {
    use tectora_core::edit::face_to_part;
    let mut p = Project::new("face");
    p.manual_faces.push(tectora_core::model::ManualFace {
        points: [(0.0, 0.0), (12.0, 0.0), (12.0, 8.0), (0.0, 8.0)]
            .map(|(x, y)| Point2::new(x, y))
            .to_vec(),
        // As an older release allowed; it is not the new walls' pitch.
        pitch_deg: 89.9995,
        label: String::new(),
        material: 1,
    });
    let nan = f64::NAN;
    for (pitch, eave, overhang) in [
        (89.999, 3.0, 0.5),
        (90.0, 3.0, 0.5),
        (1.999, 3.0, 0.5),
        (nan, 3.0, 0.5),
        (40.0, -0.1, 0.5),
        (40.0, nan, 0.5),
        (40.0, 1000.5, 0.5),
        (40.0, 3.0, 20.5),
    ] {
        let mut q = p.clone();
        let e = face_to_part(&mut q, 0, "x", pitch, eave, overhang).unwrap_err();
        assert!(e.contains("must be"), "{pitch} {eave} {overhang}: {e}");
        assert_eq!(q, p, "{pitch} {eave} {overhang}");
        // The editor's command, with the code of every refused edit.
        let e = tectora_core::jobcommands::face_to_part(p.clone(), 0, "x", pitch, eave, overhang);
        assert_eq!(e.unwrap_err().code, "refused");
    }
    for pitch in [2.0, 40.0, 89.9] {
        let mut q = p.clone();
        assert_eq!(face_to_part(&mut q, 0, "x", pitch, 3.0, 0.5), Ok(0));
        assert!(q.manual_faces.is_empty());
        assert!(q.parts[0].edges.iter().all(|e| e.pitch_deg == pitch));
    }
    // The stored face still opens and is deleted.
    let mut back = Project::from_json(&p.to_json().unwrap()).unwrap();
    assert_eq!(back.manual_faces, p.manual_faces);
    assert!(tectora_core::edit::clear_roof(&mut back));
}
