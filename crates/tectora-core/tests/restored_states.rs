//! What Undo and Redo put back excuses only itself, as it was
//! (`commands::RestoredObjects`): a number of a material that had no name in
//! the state put back (`PROD-008`, `INP-007`, issue #128), and two objects on
//! one place where one state held both (`INP-005`, issue #129).
//!
//! The house is 10 x 8 m, eaves over the walls 0 and 2, gables over 1 and 3.

use serde_json::{Value, json};
use tectora_core::commands::{CommandError, RestoredObjects, check_write, check_write_restoring};
use tectora_core::edit::plain_edge;
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, ManualFace, ManualLine, Project, RoofPart, RoofWindow};
use tectora_core::tower::{Tower, TowerTier};

fn house() -> Project {
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, 3.0, 0.5);
    let mut p = Project::new("House");
    p.parts.push(RoofPart::new(
        "House",
        vec![
            e(0.0, 0.0, 35.0),
            e(10.0, 0.0, 90.0),
            e(10.0, 8.0, 35.0),
            e(0.0, 8.0, 90.0),
        ],
    ));
    p
}

/// What the editor sends after Undo or Redo went over `states`, in that
/// order: everything they held, each thing once, and in `states` what each of
/// them held together, with its names of materials.
fn gone_over(states: &[&Project]) -> RestoredObjects {
    const LISTS: [&str; 8] = [
        "parts",
        "windows",
        "chimneys",
        "roof_openings",
        "dormers",
        "towers",
        "manual_lines",
        "manual_faces",
    ];
    let mut all = json!({ "states": [] });
    for s in states {
        let job = serde_json::to_value(s).unwrap();
        let mut one = json!({ "material_names": s.material_names });
        for key in LISTS {
            let list = job.get(key).cloned().unwrap_or(json!([]));
            let seen = all[key].as_array().cloned().unwrap_or_default();
            let more = list.as_array().unwrap().iter();
            let more = more.filter(|v| !seen.contains(v)).cloned();
            all[key] = Value::Array(seen.iter().cloned().chain(more).collect());
            one[key] = list;
        }
        all["states"].as_array_mut().unwrap().push(one);
    }
    serde_json::from_value(all).unwrap()
}

// ---- Issue #128: names of materials ----

fn line(x: f64, material: u8) -> ManualLine {
    ManualLine {
        a: [x, 12.0, 3.0],
        b: [x + 4.0, 12.0, 3.0],
        code: "T".into(),
        length: None,
        label: String::new(),
        material,
    }
}

fn face(x: f64, material: u8) -> ManualFace {
    let at = |dx, dy| Point2::new(x + dx, 9.0 + dy);
    ManualFace {
        points: vec![at(0.0, 0.0), at(3.0, 0.0), at(3.0, 2.0), at(0.0, 2.0)],
        pitch_deg: 20.0,
        label: String::new(),
        material,
    }
}

fn tower(x: f64, material: u8) -> Tower {
    let mut t = Tower::pyramid(Point2::new(x, 4.0), 2.0, 7.5, 2.0);
    t.tiers[0].material = material;
    t
}

/// The house with zinc, a material of the job's own (number 6), on a
/// hand-drawn line, and the job after its building was deleted and saved.
fn with_zinc() -> (Project, Project) {
    let mut stored = house();
    stored.material_names = vec![String::new(); 5];
    stored.material_names.push("Zinc".into());
    stored.manual_lines.push(line(0.0, 6));
    check_write(None, &stored).expect("a sound job");
    let mut bare = stored.clone();
    bare.parts.clear();
    check_write(Some(&stored), &bare).expect("the building deleted");
    check_write_restoring(Some(&bare), &stored, &gone_over(&[&stored])).expect("Undo");
    (stored, bare)
}

/// The save after Undo of the deleted building refuses `edit` made since, as
/// the save of `edit` alone does.
fn refused_after_undo(edit: impl Fn(&mut Project)) {
    let (stored, bare) = with_zinc();
    let mut after = stored.clone();
    edit(&mut after);
    let alone = check_write(Some(&stored), &after).expect_err("without Undo");
    assert_eq!(alone.code, "not_buildable");
    assert!(alone.detail.starts_with("material_unknown"), "{alone:?}");
    let got = check_write_restoring(Some(&bare), &after, &gone_over(&[&stored]));
    assert_eq!(got.map_err(|e| e.code), Err("not_buildable"));
    let e = check_write_restoring(Some(&bare), &after, &gone_over(&[&stored])).unwrap_err();
    assert!(e.detail.starts_with("material_unknown"), "{e:?}");
}

#[test]
fn a_new_hand_drawn_line_after_undo_needs_a_known_material() {
    refused_after_undo(|p| p.manual_lines.push(line(6.0, 99)));
}

#[test]
fn a_new_hand_drawn_face_after_undo_needs_a_known_material() {
    refused_after_undo(|p| p.manual_faces.push(face(0.0, 99)));
}

#[test]
fn a_new_tower_tier_after_undo_needs_a_known_material() {
    refused_after_undo(|p| p.towers.push(tower(20.0, 99)));
}

#[test]
fn names_in_use_dropped_after_undo_are_refused() {
    refused_after_undo(|p| p.material_names.clear());
}

/// A wall put back had its name in the state it comes from: without it now,
/// nothing excuses the wall.
#[test]
fn a_restored_wall_does_not_excuse_the_name_it_had() {
    let mut stored = house();
    stored.material_names = vec![String::new(); 5];
    stored.material_names.push("Zinc".into());
    stored.parts[0].edges[0].material = 6;
    check_write(None, &stored).expect("a sound job");
    let mut bare = stored.clone();
    bare.parts.clear();
    let back = gone_over(&[&stored]);
    check_write_restoring(Some(&bare), &stored, &back).expect("Undo");
    let mut after = stored.clone();
    after.material_names.clear();
    let got = check_write_restoring(Some(&bare), &after, &back);
    assert_eq!(got.map_err(|e| e.code), Err("not_buildable"));
}

/// A number without a name in the state put back comes back with it, on
/// whatever it stood, and also from an older state the Undo went over.
#[test]
fn a_number_unnamed_in_the_state_put_back_is_excused() {
    let mut stored = house();
    stored.parts[0].edges[0].material = 99;
    stored.manual_lines.push(line(0.0, 99));
    stored.manual_faces.push(face(0.0, 98));
    let mut t = tower(20.0, 97);
    let tier = |material| TowerTier {
        material,
        ..t.tiers[0].clone()
    };
    t.tiers = vec![tier(97)];
    stored.towers.push(t);
    let bare = Project {
        parts: vec![],
        manual_lines: vec![],
        manual_faces: vec![],
        towers: vec![],
        ..stored.clone()
    };
    let e = check_write(Some(&bare), &stored).expect_err("as new it is refused");
    assert!(e.detail.starts_with("material_unknown"), "{e:?}");
    let ok = |after: &Project, back: &[&Project]| {
        check_write_restoring(Some(&bare), after, &gone_over(back))
            .unwrap_or_else(|e| panic!("{e:?}"))
    };
    ok(&stored, &[&stored]);
    let mut other = stored.clone();
    other.towers.clear();
    ok(&stored, &[&other, &stored]);
    // And what is edited since beside it.
    let mut later = stored.clone();
    later.parts[0].edges[0].overhang = 0.7;
    later.name = "Other".into();
    ok(&later, &[&stored]);
}

// ---- Issue #129: objects of different states ----

fn chimney(x: f64, y: f64) -> Chimney {
    let at = |dx, dy| Point2::new(x + dx, y + dy);
    Chimney {
        corners: vec![at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)],
        height: 9.0,
    }
}

fn window(x: f64, y: f64) -> RoofWindow {
    RoofWindow {
        x,
        y,
        width: 1.0,
        height: 1.0,
    }
}

/// The house with these objects.
fn holding(chimneys: &[Chimney], windows: &[RoofWindow]) -> Project {
    Project {
        chimneys: chimneys.to_vec(),
        windows: windows.to_vec(),
        ..house()
    }
}

fn on_each_other(r: Result<(), CommandError>) {
    let e = r.expect_err("two objects on one place");
    assert_eq!(e.code, "out_of_range", "{e:?}");
    assert!(e.detail.starts_with("objects_overlap"), "{e:?}");
}

/// State 0 has a chimney, state 1 a window in its place, state 2 neither.
/// Undo twice, then the window added again: the two were never together.
#[test]
fn objects_of_two_undo_steps_may_not_stand_on_each_other() {
    let s0 = holding(&[chimney(4.0, 2.0)], &[]);
    let s1 = holding(&[], &[window(4.0, 2.0)]);
    let s2 = holding(&[], &[]);
    let steps = [None, Some(&s0), Some(&s1)];
    for (before, after) in steps.into_iter().zip([&s0, &s1, &s2]) {
        check_write(before, after).expect("each edit is saved");
    }
    let both = holding(&s0.chimneys, &s1.windows);
    on_each_other(check_write(Some(&s0), &both));
    let back = gone_over(&[&s1, &s0]);
    check_write_restoring(Some(&s2), &s0, &back).expect("Undo twice");
    check_write_restoring(Some(&s2), &s1, &back).expect("and Redo once");
    on_each_other(check_write_restoring(Some(&s2), &both, &back));
    // Nor in the other order, nor with a state between that has neither.
    on_each_other(check_write_restoring(
        Some(&s2),
        &both,
        &gone_over(&[&s0, &s1]),
    ));
    on_each_other(check_write_restoring(
        Some(&s2),
        &both,
        &gone_over(&[&s1, &s2, &s0]),
    ));
}

/// The same with the building deleted last: Undo brings it back in every
/// state, and still no state held both objects.
#[test]
fn a_building_put_back_does_not_join_the_objects_of_two_states() {
    let s0 = holding(&[chimney(4.0, 2.0)], &[]);
    let s1 = holding(&[], &[window(4.0, 2.0)]);
    let bare = Project {
        parts: vec![],
        ..house()
    };
    let both = holding(&s0.chimneys, &s1.windows);
    let back = gone_over(&[&house(), &s1, &s0]);
    check_write_restoring(Some(&bare), &s0, &back).expect("Undo to the first state");
    on_each_other(check_write_restoring(Some(&bare), &both, &back));
}

/// INP-005: a pair one stored state had comes back with it, whichever step of
/// the Undo it was, and only as deep as it was.
#[test]
fn a_pair_one_state_held_comes_back_with_it() {
    let pair = holding(&[chimney(4.0, 2.0)], &[window(4.5, 2.0)]);
    on_each_other(check_write(None, &pair));
    let alone = holding(&pair.chimneys, &[]);
    let now = holding(&[], &[]);
    let bare = Project {
        parts: vec![],
        ..house()
    };
    let later = holding(&[chimney(7.0, 2.0)], &[window(1.0, 2.0)]);
    for before in [&now, &bare] {
        for states in [
            vec![&pair],
            vec![&alone, &pair],
            vec![&pair, &alone],
            vec![&later, &alone, &pair],
        ] {
            check_write_restoring(Some(before), &pair, &gone_over(&states))
                .unwrap_or_else(|e| panic!("{} states: {e:?}", states.len()));
        }
    }
    // The window pushed further onto the chimney since.
    let deeper = holding(&pair.chimneys, &[window(4.2, 2.0)]);
    let back = gone_over(&[&alone, &pair]);
    on_each_other(check_write_restoring(Some(&now), &deeper, &back));
}

// ---- Walls that say a direction (`MODEL-021`) ----

fn plain_house(x: f64, y: f64, w: f64, d: f64) -> RoofPart {
    let corners = [(0.0, 0.0), (w, 0.0), (w, d), (0.0, d)];
    let e = |(dx, dy)| plain_edge(Point2::new(x + dx, y + dy), 35.0, 3.0, 0.5);
    RoofPart::new("House", corners.into_iter().map(e).collect())
}

/// `part` with a wall that says a direction at its second corner.
fn marked(part: &RoofPart) -> RoofPart {
    let mut part = part.clone();
    let mut e = part.edges[1].clone();
    e.direction_rad = Some(std::f64::consts::FRAC_PI_4);
    part.edges.insert(1, e);
    part
}

fn job_of(parts: &[RoofPart]) -> Project {
    Project {
        parts: parts.to_vec(),
        ..Project::new("Job")
    }
}

/// The states of one file under which Undo put the marked house back: the
/// file never had it, or still has it, as it is or with another eave.
fn files_under_undo(m: &RoofPart) -> [(&'static str, RoofPart); 3] {
    let mut eave = m.clone();
    eave.edges[3].eave_height = 3.5;
    [
        ("the wall was deleted", plain_house(0.0, 0.0, 10.0, 8.0)),
        ("the eave was raised", eave),
        ("the edit was not saved", m.clone()),
    ]
}

fn refused_as_direction_change(what: &str, r: Result<(), CommandError>) {
    let e = r.expect_err(what);
    assert!(e.detail.contains("direction_change"), "{what}: {e:?}");
}

/// INP-007: a state put back excuses one building. While the building it
/// belongs to is there, it excuses no second one: not a copy, not a new one
/// drawn with such a wall, not an equal plain one that gets it (check of the
/// ban on such walls, BAN-04).
#[test]
fn a_building_put_back_excuses_no_second_one() {
    let m = marked(&plain_house(0.0, 0.0, 10.0, 8.0));
    let plain = plain_house(30.0, 0.0, 10.0, 8.0);
    let copy = marked(&plain_house(0.0, 30.0, 10.0, 8.0));
    let drawn = marked(&plain_house(10.0, 8.0, 6.0, 5.0));
    for (file, stored) in files_under_undo(&m) {
        let before = job_of(&[stored, plain.clone()]);
        let undone = job_of(&[m.clone(), plain.clone()]);
        let back = gone_over(&[&undone]);
        check_write_restoring(Some(&before), &undone, &back).expect("Undo alone");
        for (what, parts) in [
            ("a copy", vec![m.clone(), plain.clone(), copy.clone()]),
            (
                "a copy, first in the list",
                vec![copy.clone(), m.clone(), plain.clone()],
            ),
            ("a new one", vec![m.clone(), plain.clone(), drawn.clone()]),
            ("the plain one gets it", vec![m.clone(), marked(&plain)]),
        ] {
            refused_as_direction_change(
                &format!("{file}, {what}"),
                check_write_restoring(Some(&before), &job_of(&parts), &back),
            );
        }
    }
}

/// And the one it belongs to keeps its wall, moved or cut since.
#[test]
fn a_building_put_back_keeps_its_wall_when_edited_since() {
    let m = marked(&plain_house(0.0, 0.0, 10.0, 8.0));
    let away = marked(&plain_house(40.0, 40.0, 10.0, 8.0));
    let mut cut = m.clone();
    cut.edges[4].start.x -= 1.0;
    for (file, stored) in files_under_undo(&m) {
        let before = job_of(&[stored]);
        let back = gone_over(&[&job_of(std::slice::from_ref(&m))]);
        for now in [&m, &away, &cut] {
            check_write_restoring(Some(&before), &job_of(std::slice::from_ref(now)), &back)
                .unwrap_or_else(|e| panic!("{file}: {e:?}"));
        }
    }
}

// ---- The states themselves ----

/// The list comes from outside the core: at most 32 states, as of the steps
/// (`MAX_SAVE_STEPS`), counted before any work.
#[test]
fn more_than_32_states_put_back_are_refused() {
    let p = house();
    let back = |n: usize| gone_over(&vec![&p; n]);
    assert_eq!(back(32).states.len(), 32);
    assert_eq!(check_write_restoring(Some(&p), &p, &back(32)), Ok(()));
    let e = check_write_restoring(Some(&p), &p, &back(33)).unwrap_err();
    assert_eq!(e.code, "too_many", "{e:?}");
}

/// A state over the limits (`INP-001`) was none of the job's: the two windows
/// on each other that it holds are not excused by it.
#[test]
fn a_state_over_the_limits_excuses_nothing() {
    let file = house();
    let pair = holding(&[], &[window(4.0, 1.0), window(4.4, 1.0)]);
    on_each_other(check_write(Some(&file), &pair));
    check_write_restoring(Some(&file), &pair, &gone_over(&[&pair, &file]))
        .expect("a sound state excuses its pair");
    let mut far = pair.clone();
    let mut part = file.parts[0].clone();
    part.edges[0].start.x = 1e300;
    far.parts.push(part);
    let mut back = gone_over(&[&pair, &file]);
    back.states[0].parts = far.parts;
    on_each_other(check_write_restoring(Some(&file), &pair, &back));
}

/// Two buildings of 35 and 40 degrees on one place, with a window larger than
/// its face on the joined roof, stored so: one of them deleted and put back
/// with its states, also when a third one was drawn since, and also when the
/// state put back held that building alone.
#[test]
fn a_window_comes_back_on_the_roof_of_two_buildings_with_its_states() {
    let box_of = |x: f64, w: f64, pitch: f64, eave: f64| {
        let e = |x, y| plain_edge(Point2::new(x, y), pitch, eave, 0.5);
        let corners = vec![e(x, 0.0), e(x + w, 0.0), e(x + w, 8.0), e(x, 8.0)];
        RoofPart::new("House", corners)
    };
    let mut stored = job_of(&[box_of(0.0, 12.0, 35.0, 3.0), box_of(2.5, 9.5, 40.0, 6.0)]);
    stored.windows.push(RoofWindow {
        x: 0.2,
        y: 0.2,
        width: 1.7,
        height: 7.5,
    });
    check_write(None, &stored).expect_err("no new job may have it");
    let mut more = stored.clone();
    more.parts.push(box_of(60.0, 10.0, 35.0, 3.0));
    for gone in [0, 1] {
        let mut bare = stored.clone();
        bare.parts.remove(gone);
        let mut alone = stored.clone();
        alone.parts = vec![stored.parts[gone].clone()];
        for (what, after, state) in [
            ("put back", &stored, &stored),
            ("and one more drawn", &more, &stored),
            ("put back alone", &stored, &alone),
        ] {
            let got = check_write_restoring(Some(&bare), after, &gone_over(&[state]));
            assert_eq!(got, Ok(()), "{what}, building {gone}");
        }
    }
}

/// A window stored beside the roof, a wall edited and the window deleted, both
/// in one save, then Undo of the deletion alone: the state it goes back to was
/// never stored, but the window in it was. The stored state it came from
/// excuses the window; nothing at all would refuse the Undo (`INP-005`, Undo
/// is never refused).
#[test]
fn undo_to_a_step_between_two_saves_is_excused_by_the_stored_state_before_it() {
    let stored = holding(&[], &[window(40.0, 1.0)]);
    let mut between = stored.clone();
    between.parts[0].edges[1].overhang = 0.8;
    check_write(Some(&stored), &between).expect("a stored window may stay there");
    let mut file = between.clone();
    file.windows.clear();
    check_write(Some(&stored), &file).expect("both in one save");
    let none = RestoredObjects::default();
    let e = check_write_restoring(Some(&file), &between, &none).unwrap_err();
    assert!(e.detail.contains("object_off_roof"), "{e:?}");
    let back = gone_over(&[&stored]);
    assert_eq!(check_write_restoring(Some(&file), &between, &back), Ok(()));
}
