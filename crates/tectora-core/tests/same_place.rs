//! `INP-005`: no edit puts two roof objects in one place; a job stored
//! with such a pair is calculated and names the two.
//!
//! The house is 12 x 8 m with a gable roof of 40 degrees over the long
//! walls, eaves at 3 m, no overhang. All objects stand on the south slope,
//! where one metre up the slope is cos 40 in plan, so every plan here is a
//! rectangle written down by hand.

use tectora_core::calc::{Engine, current_engine, generate_project_with};
use tectora_core::check::{OVERCUT_TOL, WarningKind};
use tectora_core::commands::{self, RestoredObjects};
use tectora_core::edit::carry::carry;
use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
use tectora_core::edit::onroof::misplaced;
use tectora_core::edit::overlap::new_overlap;
use tectora_core::edit::transform::{
    ItemKind, ItemRef, PlanMap, delete_part, item_centre, transform_items, transform_part,
};
use tectora_core::edit::{check_object_write, plain_edge};
use tectora_core::examples::{StandardRoof, standard_roof};
use tectora_core::geom::{Point2, signed_area};
use tectora_core::model::{Chimney, Project, RoofPart, RoofWindow};
use tectora_core::planar::window_outline;
use tectora_core::roof::{OpeningKind, RoofGeometry};
use tectora_core::tower::Tower;

mod support;

const KINDS: [ItemKind; 4] = [
    ItemKind::Chimney,
    ItemKind::Window,
    ItemKind::RoofOpening,
    ItemKind::Tower,
];

fn house() -> Project {
    let mut p = Project::new("House");
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, 3.0, 0.0);
    p.parts.push(RoofPart::new(
        "House",
        vec![
            e(0.0, 0.0, 40.0),
            e(12.0, 0.0, 90.0),
            e(12.0, 8.0, 40.0),
            e(0.0, 8.0, 90.0),
        ],
    ));
    p
}

fn block(x: f64, y: f64, w: f64, d: f64) -> Chimney {
    Chimney {
        corners: vec![
            Point2::new(x, y),
            Point2::new(x + w, y),
            Point2::new(x + w, y + d),
            Point2::new(x, y + d),
        ],
        height: 9.0,
    }
}

/// A window whose plan is `w` x `d` from `(x, y)`.
fn window(x: f64, y: f64, w: f64, d: f64) -> RoofWindow {
    RoofWindow {
        x,
        y,
        width: w,
        height: d / 40f64.to_radians().cos(),
    }
}

/// An object of `kind` whose plan is the square metre from `(x, y)`.
fn put(p: &mut Project, kind: ItemKind, x: f64, y: f64) -> ItemRef {
    let index = match kind {
        ItemKind::Chimney => {
            p.chimneys.push(block(x, y, 1.0, 1.0));
            p.chimneys.len()
        }
        ItemKind::Window => {
            p.windows.push(window(x, y, 1.0, 1.0));
            p.windows.len()
        }
        ItemKind::RoofOpening => {
            p.roof_openings.push(block(x, y, 1.0, 1.0));
            p.roof_openings.len()
        }
        _ => {
            let at = Point2::new(x + 0.5, y + 0.5);
            p.towers.push(Tower::pyramid(at, 1.0, 12.0, 2.0));
            p.towers.len()
        }
    } - 1;
    ItemRef { kind, index }
}

fn name(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Chimney => "chimney",
        ItemKind::Window => "roof window",
        ItemKind::RoofOpening => "roof opening",
        ItemKind::Dormer => "dormer",
        _ => "tower",
    }
}

fn refusal(before: Option<&Project>, after: &Project) -> Option<String> {
    check_object_write(before, after).err()
}

fn on_each_other(before: Option<&Project>, after: &Project) -> bool {
    refusal(before, after).is_some_and(|e| e.starts_with("objects_overlap:"))
}

/// The two objects both engines name in the warning of the roof of `p`, which
/// they give all the same; `None` without a warning.
fn calculation_warns(p: &Project) -> Option<Vec<ItemRef>> {
    let of = |engine| {
        let geos = generate_project_with(p, engine);
        assert_eq!(geos.len(), p.parts.len());
        assert!(
            geos.iter()
                .all(|g| g.error.is_none() && !g.faces.is_empty())
        );
        let mut said = (geos.iter().flat_map(|g| &g.warnings))
            .filter(|w| w.kind == WarningKind::ObjectsOverlap);
        let w = said.next()?;
        assert!(said.next().is_none());
        assert_eq!(w.objects.len(), 2, "{w:?}");
        Some(w.objects.clone())
    };
    let port = of(Engine::Port);
    assert_eq!(port, of(Engine::Own));
    port
}

#[test]
fn every_two_kinds_are_refused_in_either_order() {
    for first in KINDS {
        for second in KINDS {
            let mut before = house();
            put(&mut before, first, 4.0, 1.0);
            let mut after = before.clone();
            let new = put(&mut after, second, 4.5, 1.5);
            let why = refusal(Some(&before), &after).expect("refused");
            // Two names, that of the object there and that of the new one; a
            // shaft and another object have had their own refusals before.
            for n in [
                format!("{} 0", name(first)),
                format!("{} {}", name(second), new.index),
            ] {
                assert!(why.contains(&n), "{first:?} {second:?}: {why}");
            }
            if (first == ItemKind::Tower) == (second == ItemKind::Tower) {
                let start = format!(
                    "objects_overlap: {} {} would lie on",
                    name(second),
                    new.index
                );
                assert!(why.starts_with(&start), "{why}");
                // Half a metre each way.
                assert!(why.contains("(0.250 m²)"), "{why}");
            }
            let two = calculation_warns(&after).expect("warned");
            assert_eq!(two.len(), 2);
            for it in [
                ItemRef {
                    kind: first,
                    index: 0,
                },
                new,
            ] {
                assert!(two.contains(&it), "{two:?}");
            }
        }
    }
}

/// A strip up to 5 mm wide is the rounding of a drawing.
#[test]
fn objects_that_touch_or_overlap_by_4_mm_pass_and_by_6_mm_do_not() {
    for first in KINDS {
        for second in KINDS {
            for (into, refused) in [(-0.1, false), (0.0, false), (0.004, false), (0.006, true)] {
                // Beside each other, and one above the other on the slope.
                for (x, y) in [(5.0 - into, 1.0), (4.0, 2.0 - into)] {
                    let mut before = house();
                    put(&mut before, first, 4.0, 1.0);
                    let mut after = before.clone();
                    put(&mut after, second, x, y);
                    let why = refusal(Some(&before), &after);
                    assert_eq!(
                        why.is_some(),
                        refused,
                        "{first:?} {second:?} {into}: {why:?}"
                    );
                    let calc = calculation_warns(&after);
                    assert_eq!(calc.is_some(), refused, "{first:?} {second:?} {into}");
                }
            }
        }
    }
}

/// The overlap may be narrow one way only: a corner 6 mm into a corner holds
/// a circle of 6 mm, an L of 4 mm round a corner holds none of 5 (its inside
/// corner lets one of `4·(2 + √2)/(1 + √2) = 5.66` through, so 3 mm here:
/// 4.24).
#[test]
fn a_strip_round_a_corner_is_as_wide_as_it_is_not_as_long() {
    let with = |x: f64, y: f64| {
        let mut p = house();
        put(&mut p, ItemKind::Chimney, 4.0, 1.0);
        put(&mut p, ItemKind::Chimney, x, y);
        p
    };
    assert!(on_each_other(None, &with(4.994, 1.994)));
    assert!(!on_each_other(None, &with(4.996, 1.996)));
    // An opening with an inward corner, the chimney 3 mm over both sides.
    let mut p = house();
    p.roof_openings.push(Chimney {
        corners: [
            (4.0, 1.0),
            (6.0, 1.0),
            (6.0, 2.0),
            (5.0, 2.0),
            (5.0, 3.0),
            (4.0, 3.0),
        ]
        .map(|(x, y)| Point2::new(x, y))
        .to_vec(),
        height: 0.0,
    });
    p.chimneys.push(block(4.997, 1.997, 0.8, 0.8));
    assert_eq!(refusal(None, &p), None);
}

/// Two chimneys, the second 10 cm into the first: it may come out, not go in.
#[test]
fn an_overlap_the_job_has_may_shrink_and_not_grow() {
    let at = |x: f64| {
        let mut p = house();
        put(&mut p, ItemKind::Chimney, 4.0, 1.0);
        put(&mut p, ItemKind::Chimney, x, 1.0);
        p
    };
    let job = at(4.9);
    assert!(on_each_other(None, &job), "a new job is judged whole");
    for x in [4.9, 4.95, 5.0, 7.0] {
        assert_eq!(refusal(Some(&job), &at(x)), None, "{x}");
    }
    assert!(on_each_other(Some(&job), &at(4.88)));
    let mut fewer = job.clone();
    fewer.chimneys.remove(0);
    assert_eq!(refusal(Some(&job), &fewer), None);
    // Around it everything stays editable, but for another object on them.
    let mut other = job.clone();
    other.chimneys[0].height = 10.0;
    other.parts[0].name = "Barn".into();
    put(&mut other, ItemKind::Window, 8.0, 1.0);
    assert_eq!(refusal(Some(&job), &other), None);
    put(&mut other, ItemKind::Window, 4.2, 1.2);
    assert!(on_each_other(Some(&job), &other));
    // A third chimney, deleted in one edit with another moved onto a fourth.
    let mut many = job.clone();
    put(&mut many, ItemKind::Chimney, 8.0, 1.0);
    let mut shifted = many.clone();
    shifted.chimneys.remove(0);
    shifted.chimneys[1] = block(5.2, 1.0, 1.0, 1.0);
    assert!(on_each_other(Some(&many), &shifted));
}

/// A building keeps its overlap when it is moved or turned (its corners
/// rounded to millimetres); a copy of it would make a second one.
#[test]
fn a_building_moves_with_its_overlap_and_is_not_copied_with_it() {
    let mut job = house();
    put(&mut job, ItemKind::Chimney, 4.0, 1.0);
    put(&mut job, ItemKind::Window, 4.9, 1.0);
    let moved = |map, copies| {
        let mut p = job.clone();
        assert!(!transform_part(&mut p, 0, map, copies).is_empty());
        p
    };
    let shift = PlanMap::Move { dx: 20.0, dy: 0.0 };
    assert_eq!(refusal(Some(&job), &moved(shift, 0)), None);
    for deg in [90.0, 37.0, 11.3] {
        let centre = Point2::new(6.0, 4.0);
        let turned = moved(PlanMap::Rotate { centre, deg }, 0);
        assert_eq!(refusal(Some(&job), &turned), None, "{deg}");
    }
    assert!(on_each_other(Some(&job), &moved(shift, 1)));
}

/// Two windows one above the other, 5 cm apart at 40 degrees: at 20 the
/// lower one is `cos 20 / cos 40 = 1.2267` m long in plan and reaches the
/// upper one.
#[test]
fn a_flatter_wall_that_pushes_one_window_into_another_is_refused() {
    let mut job = house();
    put(&mut job, ItemKind::Window, 4.0, 1.0);
    put(&mut job, ItemKind::Window, 4.0, 2.05);
    assert_eq!(refusal(None, &job), None);
    let mut flat = job.clone();
    for k in [0, 2] {
        flat.parts[0].edges[k].pitch_deg = 20.0;
    }
    assert!(on_each_other(Some(&job), &flat));
    // Nor is the job refused when it was so before.
    let mut lower = flat.clone();
    lower.parts[0].edges[0].eave_height = 2.9;
    lower.parts[0].edges[2].eave_height = 2.9;
    assert_eq!(refusal(Some(&flat), &lower), None);
}

/// Undo brings back a state of the job itself, however its objects lie.
#[test]
fn undo_back_to_an_overlap_is_not_refused() {
    let mut old = house();
    put(&mut old, ItemKind::Chimney, 4.0, 1.0);
    put(&mut old, ItemKind::Window, 4.5, 1.0);
    let mut now = old.clone();
    now.windows[0].x = 7.0;
    let restored = RestoredObjects {
        windows: old.windows.clone(),
        chimneys: old.chimneys.clone(),
        ..RestoredObjects::default()
    };
    commands::check_write_restoring(Some(&now), &old, &restored).expect("undo");
    let e = commands::check_write(Some(&now), &old).unwrap_err();
    assert!(e.detail.starts_with("objects_overlap:"), "{e:?}");
}

/// Everything of `p`, as the editor remembers a state Undo puts back.
fn all_of(p: &Project) -> RestoredObjects {
    RestoredObjects {
        windows: p.windows.clone(),
        chimneys: p.chimneys.clone(),
        roof_openings: p.roof_openings.clone(),
        dormers: p.dormers.clone(),
        towers: p.towers.clone(),
        parts: p.parts.clone(),
    }
}

/// `old` edited to `now` and undone: the edit and its Undo both save.
fn undone(old: &Project, now: &Project) {
    commands::check_write(Some(old), now).expect("the edit");
    commands::check_write_restoring(Some(now), old, &all_of(old)).expect("its undo");
}

/// A stored overlap judged after Undo on the buildings Undo put back, not on
/// the ones it took away.
#[test]
fn undo_of_a_building_edit_with_a_stored_overlap_is_not_refused() {
    let away = PlanMap::Move { dx: 20.0, dy: 0.0 };
    let mut old = house();
    put(&mut old, ItemKind::Chimney, 4.0, 1.0);
    put(&mut old, ItemKind::Window, 4.5, 1.0);
    let mut now = old.clone();
    transform_part(&mut now, 0, away, 0);
    undone(&old, &now);
    let mut now = old.clone();
    delete_part(&mut now, 0).unwrap();
    assert!(now.windows.is_empty() && now.chimneys.is_empty());
    undone(&old, &now);
    // A chimney over the cheek of a dormer.
    let mut old = with_dormer(0.0);
    old.chimneys.push(block(5.5, 1.3, 1.0, 0.5));
    let mut now = old.clone();
    transform_part(&mut now, 0, away, 0);
    undone(&old, &now);
    // Two windows into each other on a flat slope, apart on a steep one.
    let pitched = |deg: f64| {
        let mut p = house();
        p.windows = vec![window(4.0, 1.0, 1.0, 1.0), window(4.0, 2.05, 1.0, 1.0)];
        p.parts[0].edges[0].pitch_deg = deg;
        p.parts[0].edges[2].pitch_deg = deg;
        p
    };
    undone(&pitched(20.0), &pitched(45.0));
}

/// A saved job with an overlap opens unchanged and is calculated, each object
/// deducted whole; the building it is on names the two, and the result can be
/// stored.
#[test]
fn a_saved_job_with_an_overlap_is_calculated_with_a_warning_naming_both() {
    let mut job = house();
    let mut second = house().parts.remove(0);
    for e in &mut second.edges {
        e.start.x += 40.0;
    }
    job.parts.push(second);
    // Left out of the calculation, and still counted in the numbers.
    job.chimneys.push(block(9.0, 1.0, 0.0, 1.0));
    put(&mut job, ItemKind::Chimney, 4.0, 1.0);
    put(&mut job, ItemKind::Window, 4.5, 1.0);
    let text = serde_json::to_string(&job).unwrap();
    let opened: Project = serde_json::from_str(&text).unwrap();
    assert_eq!(opened, job);
    commands::check_input(&opened).expect("opens");
    let v = commands::calc(&opened).expect("calculates");
    let warnings = &v["parts"][0]["geometry"]["warnings"];
    assert_eq!(
        *warnings,
        serde_json::json!([{ "kind": "objects_overlap", "value": 1.0,
            "objects": [{ "kind": "window", "index": 0 }, { "kind": "chimney", "index": 1 }] }])
    );
    assert!(
        v["parts"][1]["geometry"]
            .get("warnings")
            .is_none_or(|w| w == &serde_json::json!([]))
    );
    // Two roofs of 12 x 8 m less a square metre each, on the slope: the
    // standard calculation deducts both in full.
    let area: f64 = (generate_project_with(&opened, Engine::Port).iter())
        .flat_map(|g| &g.faces)
        .map(|f| f.area)
        .sum();
    assert!(
        (area - 190.0 / 40f64.to_radians().cos()).abs() < 0.01,
        "{area}"
    );
    // A chimney with no size is no result to store: without it the overlap
    // stays, and the result can be stored.
    let mut opened = opened;
    opened.chimneys.remove(0);
    commands::take_snapshot(&opened).expect("stored");
}

/// Three on one spot: how many pairs, and the first of them by name.
#[test]
fn the_warning_counts_the_pairs_and_names_the_first() {
    let mut p = house();
    for x in [4.0, 4.2, 4.4] {
        put(&mut p, ItemKind::Chimney, x, 1.0);
    }
    let geos = generate_project_with(&p, Engine::Port);
    let w = &geos[0].warnings[0];
    assert_eq!((w.kind, w.value), (WarningKind::ObjectsOverlap, 3.0));
    let kind = ItemKind::Chimney;
    assert_eq!(w.objects, [0, 1].map(|index| ItemRef { kind, index }));
}

/// The editor's question names both objects as data, the changed one first.
#[test]
fn the_editor_is_told_both_objects() {
    let mut before = house();
    put(&mut before, ItemKind::Chimney, 4.0, 1.0);
    let mut after = before.clone();
    put(&mut after, ItemKind::RoofOpening, 4.5, 1.0);
    let v = commands::object_off_roof(&before, &after).unwrap();
    assert_eq!(v["kind"], "roof_opening");
    assert_eq!(v["index"], 0);
    assert_eq!(
        v["over"],
        serde_json::json!({ "kind": "chimney", "index": 0 })
    );
    assert!((v["area"].as_f64().unwrap() - 0.5).abs() < 1e-6, "{v}");
    assert!(
        commands::object_off_roof(&before, &before)
            .unwrap()
            .is_null()
    );
}

/// The tower dialog's OK: a tower into another one.
#[test]
fn a_tower_set_into_another_is_refused_before_it_is_stored() {
    let mut p = house();
    put(&mut p, ItemKind::Tower, 4.0, 1.0);
    let t = |x| Tower::pyramid(Point2::new(x, 1.5), 1.0, 12.0, 2.0);
    let e = commands::set_tower(&p, None, t(5.0)).unwrap_err();
    assert_eq!(e.code, "objects_overlap");
    assert!(e.detail.contains("tower 1") && e.detail.contains("tower 0"));
    commands::set_tower(&p, None, t(5.5)).expect("wall to wall");
}

/// The gable dormer on the south slope with its front wall from (4, 1) to
/// (6, 1), eaves at 4 m, 45 degrees. The slope is at `3 + y·tan 40`, so the
/// cheeks run back to `y = 1/tan 40 = 1.192` and the ridge (5 m, `x = 5`) to
/// `y = 2.384`: that is its place, a rectangle and a triangle.
fn with_dormer(overhang: f64) -> Project {
    let mut d = default_params(DormerKind::Gable, Point2::new(4.0, 1.0), 0.0, 4.0);
    d.width = 2.0;
    d.pitch_deg = 45.0;
    d.overhang = overhang;
    d.side_overhang = overhang;
    let mut p = house();
    p.dormers.push(build_dormer(&d));
    p
}

fn chimney_by_dormer(overhang: f64, c: Chimney) -> (bool, bool) {
    let before = with_dormer(overhang);
    let mut after = before.clone();
    after.chimneys.push(c);
    let why = refusal(Some(&before), &after);
    if let Some(why) = &why {
        assert!(
            why.starts_with("objects_overlap: chimney 0 would lie on dormer 0"),
            "{why}"
        );
    }
    (why.is_some(), calculation_warns(&after).is_some())
}

/// An object of the house's roof may not reach into a dormer, but stands
/// beside it, above it and under the eaves it throws over its cheeks.
#[test]
fn an_object_of_the_host_roof_may_not_reach_into_a_dormer() {
    for (c, refused) in [
        // Across the cheek.
        (block(5.5, 1.0, 1.0, 0.5), true),
        (block(5.994, 1.0, 0.5, 0.18), true),
        (block(5.996, 1.0, 0.5, 0.18), false),
        // On the ridge's end, above it, and in front.
        (block(4.8, 2.2, 0.4, 0.4), true),
        (block(4.8, 2.4, 0.4, 0.4), false),
        (block(4.8, 0.5, 0.4, 0.5), false),
        // Beside the valley: the box of the dormer, not the dormer.
        (block(5.6, 2.0, 0.4, 0.4), false),
    ] {
        for overhang in [0.0, 0.3] {
            let got = chimney_by_dormer(overhang, c.clone());
            assert_eq!(got, (refused, refused), "{:?} {overhang}", c.corners[0]);
        }
    }
    // And the other way round: the dormer put on the chimney.
    let mut before = house();
    before.chimneys.push(block(5.5, 1.0, 1.0, 0.5));
    let mut after = before.clone();
    after.dormers = with_dormer(0.0).dormers;
    let why = refusal(Some(&before), &after).expect("refused");
    assert!(
        why.starts_with("objects_overlap: dormer 0 would lie on chimney 0"),
        "{why}"
    );
    let e = commands::check_dormer_edit(Some(&before), &after, 0).unwrap_err();
    assert_eq!(e.code, "objects_overlap");
}

/// An object wholly on the dormer's own roof is the dormer's, a window as a
/// chimney. A window partly on it and partly on the house is on both, also
/// with its middle on the dormer: at `y = 1.5` the dormer's roof begins
/// `1.5·tan 40 - 1 = 0.259` m from its side, so a window from 0.2 m there has a
/// corner on the house, 5.9 x 7.0 cm.
#[test]
fn an_object_on_the_dormers_own_roof_is_no_overlap() {
    let before = with_dormer(0.0);
    let mut after = before.clone();
    for (x, refused) in [(4.3, false), (4.2, true), (3.9, true), (3.6, true)] {
        after.windows = vec![window(x, 1.05, 0.6, 0.45)];
        assert_eq!(on_each_other(Some(&before), &after), refused, "{x}");
        assert_eq!(calculation_warns(&after).is_some(), refused, "{x}");
        // And the dormer put under the window, as its dialog and a drag ask.
        let mut window_first = after.clone();
        window_first.dormers.clear();
        let asked = commands::check_dormer_edit(Some(&window_first), &after, 0);
        let code = asked.err().map(|e| e.code);
        assert_eq!(code, refused.then_some("objects_overlap"), "{x}");
    }
    let inside = chimney_by_dormer(0.0, block(4.7, 1.1, 0.4, 0.4));
    assert_eq!(inside, (false, false));
}

/// A shaft takes the dormer's place whole or in part: no dormer carries it.
/// A stored job that has one calculates (owner decision 2026-11-30).
#[test]
fn a_job_with_a_tower_in_a_dormer_is_warned() {
    let mut p = with_dormer(0.0);
    p.towers
        .push(Tower::pyramid(Point2::new(5.0, 1.6), 0.5, 12.0, 2.0));
    assert!(misplaced(None, &p).is_some());
    let two = calculation_warns(&p).expect("warned");
    assert_eq!(two[0].kind, ItemKind::Tower);
    assert_eq!(two[1].kind, ItemKind::Dormer);
}

/// The dormer of [`with_dormer`] without overhang and with its front at `y`.
/// The house rises by `tan 40 = 0.8391` a metre: at `y = 3` it is 5.517 m high
/// and the dormer, whose ridge is at 5 m, lies wholly below it; at `y = 2` it
/// is 4.678 m high and the dormer comes out of it only within 0.322 m of its
/// middle.
fn sunk_dormer(y: f64) -> Project {
    let mut p = with_dormer(0.0);
    let d = &mut p.dormers[0];
    for e in &mut d.edges {
        e.start.y += y - 1.0;
    }
    d.end.y += y - 1.0;
    p
}

/// A dormer takes the place where it stands out of the roof, not one behind
/// its front wall: a chimney over a part that lies below the roof is on
/// nothing, at an edit and in a stored job.
#[test]
fn a_dormer_below_the_roof_takes_no_place() {
    for y in [3.0, 2.0] {
        let before = sunk_dormer(y);
        let mut after = before.clone();
        after.chimneys.push(block(4.1, y, 0.4, 0.2));
        assert_eq!(refusal(Some(&before), &after), None, "{y}");
        assert_eq!(calculation_warns(&after), None, "{y}");
    }
}

/// Numbers that look random and are the same on every run, from 0 to 1.
struct Dice(u64);

impl Dice {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64
    }

    /// To the centimetre.
    fn range(&mut self, a: f64, b: f64) -> f64 {
        ((a + (b - a) * self.unit()) * 100.0).round() / 100.0
    }

    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[(self.unit() * of.len() as f64) as usize]
    }

    fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }
}

/// A house, some with a wing, with up to two dormers of every kind, buried
/// ones too, and windows, chimneys and openings strewn over it.
fn strewn(seed: u64) -> Project {
    let mut r = Dice(seed.wrapping_mul(7919));
    let mut p = Project::new("Strewn");
    let kind = r.pick(&[
        StandardRoof::Gable,
        StandardRoof::Hip,
        StandardRoof::HalfHip,
        StandardRoof::Shed,
        StandardRoof::Pyramid,
    ]);
    let overhang = r.pick(&[0.0, 0.5]);
    let pitch = r.range(20.0, 50.0).round();
    let house = standard_roof(kind, 12.0, 8.0, pitch, 3.0, overhang);
    p.parts.push(house);
    if r.chance(0.3) {
        let mut wing = standard_roof(StandardRoof::Gable, 6.0, 4.0, 35.0, 3.0, overhang);
        for e in &mut wing.edges {
            e.start = Point2::new(8.0 - e.start.y, e.start.x + 6.0);
        }
        p.parts.push(wing);
    }
    for k in 0..(r.unit() * 2.5) as usize {
        let kind = r.pick(&[DormerKind::Gable, DormerKind::Shed, DormerKind::Hip]);
        let at = Point2::new(r.range(1.0, 4.0) + 5.0 * k as f64, r.range(0.5, 2.0));
        let mut d = default_params(kind, at, 0.0, r.range(4.0, 5.0));
        d.width = r.range(1.5, 2.5);
        d.overhang = r.pick(&[0.0, 0.3]);
        d.side_overhang = d.overhang;
        p.dormers.push(build_dormer(&d));
    }
    for _ in 0..1 + (r.unit() * 3.0) as usize {
        p.windows.push(RoofWindow {
            width: r.range(0.3, 1.2),
            height: r.range(0.3, 1.5),
            x: r.range(0.0, 11.0),
            y: r.range(0.0, 4.0),
        });
    }
    for i in 0..(r.unit() * 4.0) as usize {
        let at = (r.range(0.0, 11.0), r.range(0.0, 5.0));
        let c = block(at.0, at.1, r.range(0.3, 1.5), r.range(0.3, 1.5));
        if i % 2 == 0 {
            p.chimneys.push(c);
        } else {
            p.roof_openings.push(c);
        }
    }
    p
}

/// The [`strewn`] jobs that calculate, with their roofs.
fn strewn_jobs() -> impl Iterator<Item = (u64, Project, Vec<RoofGeometry>)> {
    (1..=800).filter_map(|seed| {
        let p = strewn(seed);
        let geos = generate_project_with(&p, current_engine());
        let fine = p.problems().is_empty() && geos.iter().all(|g| g.error.is_none());
        fine.then_some((seed, p, geos))
    })
}

fn warned(geos: &[RoofGeometry]) -> bool {
    (geos.iter().flat_map(|g| &g.warnings)).any(|w| w.kind == WarningKind::ObjectsOverlap)
}

/// Warning and refusal are one rule: a stored job is warned exactly where
/// it would be refused as a new one.
#[test]
fn a_job_is_warned_exactly_when_it_would_be_refused() {
    let (mut both, mut neither, mut apart) = (0, 0, Vec::new());
    for (seed, p, geos) in strewn_jobs() {
        match (new_overlap(None, &p), warned(&geos)) {
            (Some(_), true) => both += 1,
            (None, false) => neither += 1,
            (refused, _) => apart.push((seed, refused)),
        }
    }
    assert!(both > 100 && neither > 100, "{both} {neither}");
    assert!(apart.is_empty(), "{} jobs: {apart:?}", apart.len());
}

/// The rule holds as well where dormers run into each other. Each is asked by
/// itself, whatever the other takes of it or hides of it, by the refusal and
/// by the warning. Only a pair of dormers is warned of and not refused
/// (`OPEN-009`: their front walls lie on each other).
#[test]
fn a_job_with_dormers_in_each_other_is_warned_when_it_would_be_refused() {
    let (mut both, mut apart) = (0, Vec::new());
    for seed in 1301..=2100 {
        let mut dice = Dice(seed);
        let mut p = strewn(seed);
        for d in &mut p.dormers {
            let dx = dice.range(-2.5, 2.5);
            d.edges.iter_mut().for_each(|e| e.start.x += dx);
            d.end.x += dx;
        }
        let geos = generate_project_with(&p, current_engine());
        if !p.problems().is_empty() || geos.iter().any(|g| g.error.is_some()) {
            continue;
        }
        let refused = new_overlap(None, &p).is_some();
        let of_dormers = (geos.iter().flat_map(|g| &g.warnings))
            .filter(|w| w.kind == WarningKind::ObjectsOverlap)
            .all(|w| w.objects.iter().all(|o| o.kind == ItemKind::Dormer));
        both += usize::from(refused && warned(&geos));
        if refused && !warned(&geos) || !refused && !of_dormers {
            apart.push(seed);
        }
    }
    assert!(both > 100, "{both}");
    assert!(apart.is_empty(), "{} jobs: {apart:?}", apart.len());
}

/// The area `plan` shares with the convex `cutter`, both in plan, m²: `plan`
/// cut along each side of `cutter` in turn.
fn shared_area(plan: &[Point2], cutter: &[Point2]) -> f64 {
    let ccw = signed_area(cutter).signum();
    let mut left = plan.to_vec();
    for (k, a) in cutter.iter().enumerate() {
        let b = cutter[(k + 1) % cutter.len()];
        let side = |q: &Point2| ccw * ((b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x));
        let mut kept = Vec::new();
        for (i, q) in left.iter().enumerate() {
            let r = left[(i + 1) % left.len()];
            let (sq, sr) = (side(q), side(&r));
            if sq >= 0.0 {
                kept.push(*q);
            }
            if (sq >= 0.0) != (sr >= 0.0) {
                let t = sq / (sq - sr);
                kept.push(Point2::new(q.x + t * (r.x - q.x), q.y + t * (r.y - q.y)));
            }
        }
        left = kept;
    }
    signed_area(&left).abs()
}

/// The plan of `window` that lies on the dormers' faces of `geos`, m².
fn on_dormer_faces(geos: &[RoofGeometry], window: &[Point2]) -> f64 {
    (geos.iter().flat_map(|g| &g.faces))
        .filter(|f| f.edge == usize::MAX)
        .map(|f| {
            let plan: Vec<Point2> = (f.polygon.iter())
                .map(|q| Point2::new(q[0], q[1]))
                .collect();
            shared_area(&plan, window)
        })
        .sum()
}

/// MODEL-019: what a window shares with a dormer, a chimney or an opening is
/// deducted twice. Only a job with the warning has such a window; in all
/// others each is clear of them or lies wholly on a dormer.
#[test]
fn no_window_is_deducted_twice_without_a_warning() {
    let (mut twice, mut silent) = (0, Vec::new());
    for (seed, p, geos) in strewn_jobs() {
        // The place of a dormer ends at its walls.
        let mut to_its_walls = p.clone();
        for e in to_its_walls.dormers.iter_mut().flat_map(|d| &mut d.edges) {
            e.overhang = 0.0;
        }
        let places = generate_project_with(&to_its_walls, current_engine());
        for w in &p.windows {
            let plan = window_outline(&geos, w);
            // A strip of 5 mm round it is the rounding of a drawing.
            let strip = 0.005 * 2.0 * (w.width + w.height);
            let whole = signed_area(&plan).abs();
            let on_a_dormer = on_dormer_faces(&geos, &plan) > whole - strip;
            let objects = p.chimneys.iter().chain(&p.roof_openings);
            let doubled = objects.map(|c| shared_area(&c.corners, &plan)).sum::<f64>() > strip
                || !on_a_dormer && on_dormer_faces(&places, &plan) > strip;
            twice += usize::from(doubled);
            if doubled && !warned(&geos) {
                silent.push(seed);
            }
        }
    }
    assert!(twice > 100, "{twice}");
    assert!(silent.is_empty(), "{} windows: {silent:?}", silent.len());
}

/// What the windows of `geos` take, m² of roof and of plan.
fn windows_take(geos: &[RoofGeometry]) -> (f64, f64) {
    (geos.iter().flat_map(|g| &g.openings))
        .filter(|o| o.kind == OpeningKind::Window)
        .fold((0.0, 0.0), |(a, b), o| (a + o.area, b + o.plan_area))
}

/// MODEL-019: the own core deducts a window where the editor draws it and the
/// overlap rule judges it: of every window that may stand where it does and
/// lies on a dormer, or within one face of the house, the plan taken off the
/// roof is the plan drawn, and the roof taken off its `width x height`. The
/// windows are those of the generated jobs and three more about each dormer.
/// One that reaches over a line or an edge of the house's own roof is taken off
/// the face it lies on only, as far as it lies on it (`GEO-005`). What a face
/// is short of stays on it and is told. No window, accepted or stored, takes
/// more than its size. By the own
/// core whichever the other tests run by, so not in the list for the port.
#[test]
fn an_accepted_window_is_deducted_as_it_is_drawn() {
    const CLOSE: f64 = 1e-6;
    let (mut on_dormers, mut on_houses, mut over_a_line, mut too_large) = (0, 0, 0, 0);
    for (seed, job, _) in strewn_jobs() {
        let mut dice = Dice(seed);
        let mut windows = job.windows.clone();
        for d in &job.dormers {
            let front = d.edges[1].start;
            windows.extend((0..3).map(|_| RoofWindow {
                x: front.x + dice.range(0.0, 1.5),
                y: front.y + dice.range(0.0, 1.0),
                width: dice.range(0.1, 0.5),
                height: dice.range(0.1, 0.5),
            }));
        }
        let mut bare = job.clone();
        bare.windows.clear();
        let bare_geos = generate_project_with(&bare, Engine::Own);
        for w in windows {
            let mut p = bare.clone();
            p.windows.push(w.clone());
            let geos = generate_project_with(&p, Engine::Own);
            // Accepted or stored, it takes no more than its size, once, and no
            // more off a face than the face has (GEO-005).
            let (area, plan) = windows_take(&geos);
            let size = w.width * w.height;
            assert!(area < size + CLOSE, "{seed} {w:?}: {area} of {size}");
            let lost: f64 = (geos.iter().flat_map(|g| &g.faces))
                .zip(bare_geos.iter().flat_map(|g| &g.faces))
                .map(|(f, bare)| {
                    let least = bare.area.min(0.0) - CLOSE;
                    assert!(f.area >= least, "{seed} {w:?}: {f:?}");
                    bare.area - f.area
                })
                .sum();
            assert!((lost - area).abs() < CLOSE, "{seed} {w:?}: {lost} {area}");
            if new_overlap(Some(&bare), &p).is_some() {
                continue;
            }
            let drawn = window_outline(&geos, &w);
            let whole = signed_area(&drawn).abs();
            if whole == 0.0 {
                continue;
            }
            // Laid on the face it lies in: with its corner on a ridge it is
            // drawn over the ridge, away from the face it is laid on.
            let in_one_face = (geos.iter().flat_map(|g| &g.faces))
                .filter(|f| f.edge != usize::MAX)
                .any(|f| {
                    let plan: Vec<Point2> = (f.polygon.iter())
                        .map(|q| Point2::new(q[0], q[1]))
                        .collect();
                    let alone = RoofGeometry {
                        faces: vec![f.clone()],
                        ..RoofGeometry::default()
                    };
                    window_outline(&[alone], &w) == drawn
                        && shared_area(&plan, &drawn) > whole - CLOSE
                });
            assert!(plan < whole + CLOSE, "{seed} {w:?}: {plan} {whole}");
            if on_dormer_faces(&geos, &drawn) > whole - CLOSE {
                on_dormers += 1;
            } else if in_one_face {
                on_houses += 1;
            } else {
                over_a_line += 1;
                continue;
            }
            let cuts = geos.iter().flat_map(|g| &g.window_cuts);
            let short: f64 = cuts.flat_map(|c| &c.short).map(|(_, a)| a).sum();
            too_large += usize::from(short > CLOSE);
            let fits = size - short;
            assert!((area - fits).abs() < CLOSE, "{seed} {w:?}: {area} {fits}");
            let drawn = whole * fits / size;
            assert!((plan - drawn).abs() < CLOSE, "{seed} {w:?}: {plan} {drawn}");
            // The warning is there exactly where a face was short.
            let told: f64 = (geos.iter().flat_map(|g| &g.warnings))
                .filter(|w| w.kind == WarningKind::CutExceedsFace)
                .map(|w| w.value)
                .sum();
            let want = if short > OVERCUT_TOL { short } else { 0.0 };
            assert!((told - want).abs() < CLOSE, "{seed} {w:?}: {told} {want}");
        }
    }
    let counts = (on_dormers, on_houses, over_a_line, too_large);
    assert!(on_dormers > 500 && on_houses > 500, "{counts:?}");
}

/// A turned dormer takes its window along, and the window's plan stays along
/// the house's eave (MODEL-019), so its corners reach elsewhere on the dormer:
/// the turn is refused exactly where one leaves the dormer's own roof. The
/// window of 0.3 x 0.3 m in plan from (5.1, 1.3) may be turned with it by any
/// of these angles; one from (5.1, 1.6), near the dormer's side, only the way
/// that brings that side no nearer.
#[test]
fn a_turned_dormer_keeps_a_window_that_stays_on_its_roof() {
    let mut refused = Vec::new();
    for y in [1.3, 1.6] {
        let mut p = with_dormer(0.0);
        p.windows.push(window(5.1, y, 0.3, 0.3));
        assert_eq!(refusal(None, &p), None, "{y}");
        let centre = item_centre(&p, item(ItemKind::Dormer, 0)).unwrap();
        for deg in (-9..=9).map(|k| 5.0 * f64::from(k)) {
            let mut q = p.clone();
            let turn = PlanMap::Rotate { centre, deg };
            transform_items(&mut q, &[item(ItemKind::Dormer, 0)], turn, 0).unwrap();
            carry(&p, &mut q, &[(0, 0)], &[]);
            let geos = generate_project_with(&q, current_engine());
            let drawn = window_outline(&geos, &q.windows[0]);
            let off = 0.09 - on_dormer_faces(&geos, &drawn);
            let why = refusal(Some(&p), &q);
            if !geos[0].faces.iter().any(|f| f.edge == usize::MAX) {
                // The port leaves some turned dormers out.
                assert_eq!(current_engine(), Engine::Port, "{y} {deg}");
                continue;
            }
            // To the port's float32 corners.
            assert_eq!(why.is_some(), off > 1e-5, "{y} {deg}: {off} {why:?}");
            if why.is_some() {
                refused.push((y, deg));
            }
        }
    }
    assert!(!refused.is_empty() && refused.iter().all(|&(y, deg)| y == 1.6 && deg > 0.0));
}

/// OPEN-009: two dormers are not judged.
#[test]
fn two_dormers_in_one_place_are_left_as_they_were() {
    let before = with_dormer(0.0);
    let mut after = before.clone();
    after.dormers.push(before.dormers[0].clone());
    assert_eq!(refusal(Some(&before), &after), None);
    let kind = ItemKind::Dormer;
    assert_eq!(
        calculation_warns(&after),
        Some([0, 1].map(|index| ItemRef { kind, index }).to_vec())
    );
}

/// What is no input for the calculation claims no place.
#[test]
fn objects_without_a_plan_claim_no_place() {
    let mut p = house();
    put(&mut p, ItemKind::Chimney, 4.0, 1.0);
    p.chimneys.push(block(4.2, 1.2, 0.0, 0.5));
    let c = [(4.0, 1.0), (5.0, 2.0), (5.0, 1.0), (4.0, 2.0)];
    p.chimneys.push(Chimney {
        corners: c.map(|(x, y)| Point2::new(x, y)).to_vec(),
        height: 9.0,
    });
    assert_eq!(calculation_warns(&p), None);
    p.windows.push(window(40.0, 40.0, 1.0, 1.0));
    p.windows.push(window(40.0, 40.0, 1.0, 1.0));
    assert_eq!(tectora_core::edit::overlap::new_overlap(None, &p), None);
}

/// As many objects as a job takes, side by side in a field of 0.5 m steps:
/// the pairs are looked for along x, not all of the 1.1 million compared,
/// and a stack of 500 on one spot is refused at its first pair.
#[test]
fn hundreds_of_objects_are_judged_in_few_steps() {
    let mut p = house();
    for e in &mut p.parts[0].edges {
        e.start.x *= 10.0;
        e.start.y *= 10.0;
    }
    for i in 0..500 {
        let (x, y) = (1.0 + 0.5 * f64::from(i % 200), 1.0 + f64::from(i / 200));
        p.chimneys.push(block(x, y, 0.4, 0.2));
        p.roof_openings.push(block(x, y + 4.0, 0.4, 0.2));
        p.windows.push(window(x, y + 8.0, 0.4, 0.2));
    }
    let (r, steps) = tectora_core::work::bounded_by(tectora_core::work::LIMIT, || {
        tectora_core::edit::overlap::new_overlap(None, &p)
    });
    assert_eq!(r, Ok(None));
    assert!(steps < 3_000_000, "{steps}");
    let mut stack = house();
    stack.chimneys = vec![block(4.0, 1.0, 1.0, 1.0); 500];
    let (r, steps) = tectora_core::work::bounded_by(tectora_core::work::LIMIT, || {
        tectora_core::edit::overlap::new_overlap(None, &stack)
    });
    assert!(r.unwrap().is_some());
    assert!(steps < 200_000, "{steps}");
    // The same stack stored: an edit beside it does not ask each pair.
    let mut edit = stack.clone();
    put(&mut edit, ItemKind::Window, 8.0, 1.0);
    let (r, steps) = tectora_core::work::bounded_by(tectora_core::work::LIMIT, || {
        tectora_core::edit::overlap::new_overlap(Some(&stack), &edit)
    });
    assert_eq!(r, Ok(None));
    assert!(steps < 3_000_000, "{steps}");
}

/// The roof the objects are measured on is there for a job that holds an
/// overlap: two towers in one place leave the rules for a window, the walls'
/// figures and a dormer's host as they were.
#[test]
fn a_stored_overlap_keeps_the_roof_edits_are_measured_on() {
    let mut p = house();
    for x in [2.0, 2.4] {
        p.towers
            .push(Tower::pyramid(Point2::new(x, 6.0), 1.0, 12.0, 2.0));
    }
    assert!(calculation_warns(&p).is_some());
    assert!(
        !tectora_core::edit::position::bare_roof(&p)[0]
            .faces
            .is_empty()
    );
    assert!(
        !tectora_core::edit::dormers::host_roof(&p)[0]
            .faces
            .is_empty()
    );
    p.windows.push(window(8.0, 1.0, 50.0, 50.0));
    assert!(tectora_core::edit::check_windows(&p).is_err());
}

/// The rule that a dormer may be set into a job with an overlap of others.
#[test]
fn a_new_dormer_is_judged_alone_in_a_job_with_another_overlap() {
    let mut before = house();
    put(&mut before, ItemKind::Chimney, 9.0, 1.0);
    put(&mut before, ItemKind::Window, 9.2, 1.2);
    let mut after = before.clone();
    after.dormers = with_dormer(0.0).dormers;
    assert_eq!(refusal(Some(&before), &after), None);
}

/// Two shafts of eight sides, 1 m across, side to side: the core cuts each
/// as a polygon of fewer corners that reaches past the drawn side, which is
/// no overlap. 6 mm nearer is one.
#[test]
fn towers_are_judged_as_they_are_drawn() {
    let two = |apart: f64| {
        let mut p = house();
        for x in [2.0, 2.0 + apart] {
            let mut t = Tower::pyramid(Point2::new(x, 6.0), 1.0, 12.0, 2.0);
            t.shape = tectora_core::tower::TowerShape::Polygon;
            t.sides = 8;
            p.towers.push(t);
        }
        p
    };
    assert_eq!(calculation_warns(&two(1.0)), None);
    assert!(calculation_warns(&two(0.994)).is_some());
}

/// Overlaps 4.5 and 5.5 mm deep, of 5 mm allowed, in every direction.
#[test]
fn how_deep_two_objects_overlap_does_not_depend_on_the_direction() {
    let turned = |c: &Chimney, deg: f64| {
        let (sin, cos) = deg.to_radians().sin_cos();
        let mut c = c.clone();
        for q in &mut c.corners {
            let (x, y) = (q.x - 6.0, q.y - 4.0);
            *q = Point2::new(6.0 + x * cos - y * sin, 4.0 + x * sin + y * cos);
        }
        c
    };
    let mut flat = house();
    flat.flat_roof = true;
    for deg in 0..180 {
        for (into, refused) in [
            (0.0045, false),
            (0.004_999_9, false),
            (0.005_000_1, true),
            (0.0055, true),
        ] {
            let mut p = flat.clone();
            p.chimneys = [block(5.0, 3.0, 1.0, 1.0), block(5.0, 4.0 - into, 1.0, 1.0)]
                .iter()
                .map(|c| turned(c, f64::from(deg)))
                .collect();
            assert_eq!(on_each_other(None, &p), refused, "{into} m at {deg}");
        }
    }
}

/// A building turned with two objects a strip under 5 mm into each other: the
/// corners are rounded to millimetres, and that is no edit of the two.
#[test]
fn a_building_turns_with_its_allowed_overlap_by_any_angle() {
    let mut jobs = Vec::new();
    for into in [0.0045, 0.005] {
        let mut p = house();
        p.chimneys = vec![block(4.0, 1.0, 1.0, 1.0), block(4.0, 2.0 - into, 1.0, 1.0)];
        jobs.push(p);
        let mut p = house();
        p.chimneys = vec![block(4.0, 1.0, 1.0, 1.0)];
        p.windows = vec![window(5.0 - into, 1.0, 1.0, 1.0)];
        jobs.push(p);
        let mut p = with_dormer(0.0);
        p.chimneys = vec![block(6.0 - into, 1.3, 0.5, 0.5)];
        jobs.push(p);
    }
    for (k, job) in jobs.iter().enumerate() {
        assert_eq!(refusal(None, job), None, "{k}");
        for deg in 1..180 {
            let mut p = job.clone();
            let centre = Point2::new(6.0, 4.0);
            let deg = f64::from(deg);
            transform_part(&mut p, 0, PlanMap::Rotate { centre, deg }, 0);
            assert_eq!(refusal(Some(job), &p), None, "{k} at {deg}");
        }
    }
    // One of the two moved alone has no such allowance.
    let mut p = jobs[3].clone();
    for q in &mut p.chimneys[0].corners {
        q.y += 0.001;
    }
    assert!(on_each_other(Some(&jobs[3]), &p));
}

/// The dormer of [`with_dormer`] `n` times, one every 6 m along a longer
/// house.
fn dormers_in_a_row(n: usize) -> Project {
    let mut p = with_dormer(0.3);
    let one = p.dormers.remove(0);
    for k in [1, 2] {
        p.parts[0].edges[k].start.x = 6.0 * n as f64 + 2.0;
    }
    for k in 0..n {
        let mut d = one.clone();
        let dx = 6.0 * k as f64 - 2.0;
        for e in &mut d.edges {
            e.start.x += dx;
        }
        d.end.x += dx;
        p.dormers.push(d);
    }
    p
}

/// The warning counts the overlaps the edit rule refuses, however many
/// dormers the job has and however many chimneys only stand under an eave.
#[test]
fn every_dormer_is_asked_for_the_warning() {
    // Dormer `k` stands at x = 2 + 6 k .. 4 + 6 k. Behind the front strip:
    // across the cheek, or beside it under the overhang.
    let over = |k: usize| block(3.7 + 6.0 * k as f64, 1.4, 0.5, 0.5);
    let under = |k: usize| block(4.02 + 6.0 * k as f64, 1.4, 0.5, 0.5);
    for harmless in [0, 4, 6] {
        let mut p = dormers_in_a_row(6);
        p.chimneys = (0..6)
            .map(|k| if k < harmless { under(k) } else { over(k) })
            .collect();
        for engine in [Engine::Port, Engine::Own] {
            let geos = generate_project_with(&p, engine);
            let said: Vec<_> = (geos[0].warnings.iter())
                .filter(|w| w.kind == WarningKind::ObjectsOverlap)
                .map(|w| (w.value as usize, w.objects[0].index, w.objects[1].index))
                .collect();
            let want = [(6 - harmless, harmless, harmless)];
            assert_eq!(said, want[..usize::from(harmless < 6)], "{engine:?}");
        }
        assert_eq!(on_each_other(None, &p), harmless < 6);
    }
}

/// A window an AI put where the restored chimney stood is in no state Undo
/// goes back to: the two were never there together.
#[test]
fn undo_puts_nothing_on_what_came_since() {
    let mut old = house();
    put(&mut old, ItemKind::Chimney, 4.0, 1.0);
    let mut now = house();
    put(&mut now, ItemKind::Window, 4.5, 1.0);
    commands::check_write(None, &now).unwrap();
    let mut after = now.clone();
    after.chimneys = old.chimneys.clone();
    let e = commands::check_write_restoring(Some(&now), &after, &all_of(&old)).unwrap_err();
    assert!(e.detail.starts_with("objects_overlap:"), "{e:?}");
}

/// [`with_dormer`] with a chimney, a window and an opening on the dormer's
/// own roof and a chimney of the house's roof beside it, in one list. The
/// window's plan runs with the house's eave whichever way the dormer is
/// turned, so it lies where it stays on the dormer all the same.
fn furnished() -> Project {
    let mut p = with_dormer(0.0);
    p.chimneys.push(block(9.0, 1.0, 0.5, 0.5));
    p.chimneys.push(block(4.4, 1.1, 0.4, 0.4));
    p.windows.push(window(5.1, 1.3, 0.3, 0.3));
    p.roof_openings.push(block(4.75, 1.6, 0.3, 0.3));
    assert_eq!(calculation_warns(&p), None);
    p
}

const fn item(kind: ItemKind, index: usize) -> ItemRef {
    ItemRef { kind, index }
}

const ON_THE_DORMER: [ItemRef; 3] = [
    item(ItemKind::Chimney, 1),
    item(ItemKind::Window, 0),
    item(ItemKind::RoofOpening, 0),
];

/// Where `it` stands seen from the front of dormer `k`: along it and back.
fn seen_from(p: &Project, k: usize, it: ItemRef) -> (f64, f64) {
    let (d, at) = (&p.dormers[k], item_centre(p, it).unwrap());
    let s = d.edges[0].start;
    let (rx, ry) = (d.end.x - s.x, d.end.y - s.y);
    let len = rx.hypot(ry);
    let (x, y) = (at.x - s.x, at.y - s.y);
    ((x * rx + y * ry) / len, (rx * y - ry * x) / len)
}

fn stands_as_before(p: &Project, q: &Project, k: usize, pairs: &[(ItemRef, ItemRef)]) {
    for &(old, new) in pairs {
        let (a, b) = (seen_from(p, 0, old), seen_from(q, k, new));
        assert!(
            (a.0 - b.0).abs() < 3e-3 && (a.1 - b.1).abs() < 3e-3,
            "{new:?} stands at {b:?}, not {a:?}"
        );
    }
}

/// A dormer moved, nudged up the slope or turned takes what lies on its own
/// roof along, so its own chimney does not refuse the edit; what stands on
/// the house's roof stays.
///
/// Half a metre up the slope the dormer's eave at 4 m lies under the house's
/// roof (`3 + 1.5·tan 40 = 4.26`), so its own roof starts where it comes out:
/// at `y = 2` 0.678 m from its side, and the chimney from 0.4 to 0.8 m there
/// stands half on the house's roof. The own core refuses that: of the
/// chimney's 0.16 m² a triangle of `0.278 x 0.331 / 2 = 0.046` is off the
/// dormer. The port leaves that dormer out, so there is nothing to stand on.
#[test]
fn a_dormer_takes_the_objects_on_its_own_roof_along() {
    let p = furnished();
    let same = ON_THE_DORMER.map(|it| (it, it));
    let about = item_centre(&p, item(ItemKind::Dormer, 0)).unwrap();
    for map in [
        PlanMap::Move { dx: 1.5, dy: 0.0 },
        PlanMap::Move { dx: 0.05, dy: 0.0 },
        PlanMap::Move { dx: 0.0, dy: 0.5 },
        PlanMap::Rotate {
            centre: about,
            deg: 7.0,
        },
        PlanMap::Rotate {
            centre: about,
            deg: 15.25,
        },
        PlanMap::Rotate {
            centre: Point2::new(6.0, 4.0),
            deg: 180.0,
        },
    ] {
        let mut q = p.clone();
        transform_items(&mut q, &[item(ItemKind::Dormer, 0)], map, 0).unwrap();
        assert_eq!(carry(&p, &mut q, &[(0, 0)], &[]), ON_THE_DORMER, "{map:?}");
        let under_the_house = matches!(map, PlanMap::Move { dy: 0.5, .. });
        let off = under_the_house && current_engine() == Engine::Own;
        let why = "objects_overlap: chimney 1 would lie on dormer 0 (0.114 m²); \
                   delete or move one of them first";
        assert_eq!(
            refusal(Some(&p), &q).as_deref(),
            off.then_some(why),
            "{map:?}"
        );
        assert_eq!(q.chimneys[0], p.chimneys[0]);
        stands_as_before(&p, &q, 0, &same);
    }
}

/// A turned object stays a true square: its sides turn by the angle asked
/// for, not by one read off millimetres.
#[test]
fn what_a_turned_dormer_carries_is_turned_by_the_same_angle() {
    let p = furnished();
    let mut q = p.clone();
    let centre = Point2::new(6.0, 4.0);
    let half = PlanMap::Rotate { centre, deg: 180.0 };
    transform_items(&mut q, &[item(ItemKind::Dormer, 0)], half, 0).unwrap();
    carry(&p, &mut q, &[(0, 0)], &[]);
    for (a, b) in p.chimneys[1].corners.iter().zip(&q.chimneys[1].corners) {
        assert!((a.x + b.x - 12.0).abs() < 2e-3 && (a.y + b.y - 8.0).abs() < 2e-3);
    }
    let side = &q.chimneys[1].corners;
    assert!((side[0].y - side[1].y).abs() < 1e-9);
}

/// Turned a little many times, a dormer's objects stand on it as after one
/// turn: at its angle and in their place.
#[test]
fn many_small_turns_of_a_dormer_leave_its_objects_in_their_place() {
    // A corner of an object as the dormer sees it: from the start of its
    // front wall, along it and square to it.
    let seen = |p: &Project, c: Point2| {
        let (s, e) = (p.dormers[0].edges[0].start, p.dormers[0].end);
        let l = s.distance(e);
        let (ux, uy) = ((e.x - s.x) / l, (e.y - s.y) / l);
        let (x, y) = (c.x - s.x, c.y - s.y);
        [x * ux + y * uy, y * ux - x * uy]
    };
    let on_it = |p: &Project| {
        let chimney = p.chimneys[1].corners.iter().map(|c| seen(p, *c));
        let window = seen(p, Point2::new(p.windows[0].x, p.windows[0].y));
        let hole = p.roof_openings[0].corners.iter().map(|c| seen(p, *c));
        (chimney.chain([window]).chain(hole)).collect::<Vec<_>>()
    };
    let start = furnished();
    let centre = item_centre(&start, item(ItemKind::Dormer, 0)).unwrap();
    let turned = |times: usize, deg: f64| {
        let mut p = start.clone();
        for k in 0..times {
            let mut q = p.clone();
            let turn = PlanMap::Rotate { centre, deg };
            transform_items(&mut q, &[item(ItemKind::Dormer, 0)], turn, 0).unwrap();
            assert_eq!(carry(&p, &mut q, &[(0, 0)], &[]), ON_THE_DORMER, "turn {k}");
            assert_eq!(refusal(Some(&p), &q), None, "turn {k}");
            p = q;
        }
        p
    };
    let was = on_it(&start);
    // Not 100 times 0.1 degrees: after 86 the port calculates no roof for the
    // dormer (`DormerNotCalculated`), and then nothing lies on it.
    for (times, deg) in [(1, 10.0), (50, 0.2), (80, 0.1)] {
        for (a, b) in was.iter().zip(on_it(&turned(times, deg))) {
            let off = (a[0] - b[0]).hypot(a[1] - b[1]);
            assert!(off < 1e-3, "{times} x {deg}: {a:?} {b:?}");
        }
    }
}

/// A copied dormer gets copies of them; the first dormer keeps its own.
#[test]
fn a_copied_dormer_has_its_own_objects() {
    let p = furnished();
    let mut q = p.clone();
    let map = PlanMap::Move { dx: 2.3, dy: 0.0 };
    transform_items(&mut q, &[item(ItemKind::Dormer, 0)], map, 1).unwrap();
    let copies = [
        item(ItemKind::Chimney, 2),
        item(ItemKind::Window, 1),
        item(ItemKind::RoofOpening, 1),
    ];
    assert_eq!(carry(&p, &mut q, &[(0, 1)], &[]), copies);
    assert_eq!(refusal(Some(&p), &q), None);
    assert_eq!(q.chimneys[..2], p.chimneys[..]);
    let pairs: Vec<_> = ON_THE_DORMER.into_iter().zip(copies).collect();
    stands_as_before(&p, &q, 1, &pairs);
}

/// The tops of its chimneys rise with the dormer's eave.
#[test]
fn a_carried_chimney_keeps_its_height_above_the_dormer() {
    let p = furnished();
    let mut q = p.clone();
    let up = PlanMap::Move { dx: 0.0, dy: 0.5 };
    transform_items(&mut q, &[item(ItemKind::Dormer, 0)], up, 0).unwrap();
    for e in &mut q.dormers[0].edges {
        e.eave_height += 0.42;
    }
    carry(&p, &mut q, &[(0, 0)], &[]);
    assert!((q.chimneys[1].height - p.chimneys[1].height - 0.42).abs() < 1e-9);
    assert_eq!(q.chimneys[0].height, p.chimneys[0].height);
}

/// What the edit moves by itself is not moved twice, and a dormer that
/// stands where it stood, or was made another size, carries nothing.
#[test]
fn a_dormer_carries_nothing_twice_nor_without_a_move() {
    let p = furnished();
    let mut q = p.clone();
    let both = [item(ItemKind::Dormer, 0), item(ItemKind::Chimney, 1)];
    transform_items(&mut q, &both, PlanMap::Move { dx: 1.5, dy: 0.0 }, 0).unwrap();
    assert_eq!(carry(&p, &mut q, &[(0, 0)], &both), ON_THE_DORMER[1..]);
    stands_as_before(&p, &q, 0, &ON_THE_DORMER.map(|it| (it, it)));

    let mut q = p.clone();
    assert_eq!(carry(&p, &mut q, &[(0, 0)], &[]), []);
    q.dormers[0].end.x += 0.3;
    let wider = q.clone();
    assert_eq!(carry(&p, &mut q, &[(0, 0)], &[]), []);
    assert_eq!(q, wider);
}

/// The distance fields of the editor and MCP `place_item`.
#[test]
fn a_dormer_placed_by_its_distances_takes_its_objects_along() {
    let p = furnished();
    let it = item(ItemKind::Dormer, 0);
    let at = commands::item_placement(&p, it).unwrap().unwrap();
    let q = commands::place_item(&p, it, None, Some(at.from_left + 1.5), None).unwrap();
    assert!((q.chimneys[1].corners[0].x - p.chimneys[1].corners[0].x - 1.5).abs() < 2e-3);
    assert_eq!(q.chimneys[0], p.chimneys[0]);
    assert_eq!(refusal(Some(&p), &q), None);
}

/// The editor's command: the job with the objects carried, and which.
#[test]
fn the_carry_command_answers_with_the_job_and_the_items() {
    let p = furnished();
    let mut q = p.clone();
    let map = PlanMap::Move { dx: 1.5, dy: 0.0 };
    transform_items(&mut q, &[item(ItemKind::Dormer, 0)], map, 0).unwrap();
    let r = commands::carry_dormer(&p, &q, 0, 0).unwrap();
    assert_eq!(
        r["carried"][0],
        serde_json::json!({ "kind": "chimney", "index": 1 })
    );
    let moved: Project = serde_json::from_value(r["project"].clone()).unwrap();
    assert_eq!(refusal(Some(&p), &moved), None);
    assert_eq!(
        commands::carry_dormer(&p, &q, 1, 0).unwrap_err().code,
        "out_of_range"
    );
}

/// The dormer's bar and window ask one question before they store: whether
/// the save would take the edit, with all the dormer carries.
#[test]
fn a_dormer_edit_is_judged_with_what_it_carries() {
    let edited = |own: Chimney, x: f64| {
        let mut p = with_dormer(0.0);
        p.chimneys = vec![own, block(8.4, 1.1, 0.4, 0.4)];
        let mut q = p.clone();
        for e in &mut q.dormers[0].edges {
            e.start.x += x - 4.0;
        }
        q.dormers[0].end.x += x - 4.0;
        assert_eq!(carry(&p, &mut q, &[(0, 0)], &[]).len(), 1);
        let asked = commands::check_dormer_edit(Some(&p), &q, 0);
        assert_eq!(asked.is_ok(), commands::check_write(Some(&p), &q).is_ok());
        asked.err().map(|e| (e.code, e.detail))
    };
    let (code, detail) = edited(block(4.4, 1.1, 0.4, 0.4), 8.0).expect("onto the other chimney");
    assert_eq!(code, "objects_overlap");
    assert!(
        detail.contains("chimney 1 would lie on chimney 0 (0.160 m²)")
            || detail.contains("chimney 0 would lie on chimney 1 (0.160 m²)"),
        "{detail}"
    );
    // The front reaches from 10.8 past the verge at 12.
    let (code, detail) = edited(block(5.0, 1.1, 0.4, 0.4), 10.8).expect("past the verge");
    assert_eq!(code, "object_off_roof");
    assert!(detail.contains("chimney 0 would lie"), "{detail}");
    assert_eq!(edited(block(4.4, 1.1, 0.4, 0.4), 6.0), None);
}

/// `p` with chimney `i` moved by `dx`, `dy` m.
fn nudged(p: &Project, i: usize, dx: f64, dy: f64) -> Project {
    let mut q = p.clone();
    for c in &mut q.chimneys[i].corners {
        *c = Point2::new(
            ((c.x + dx) * 1e3).round() / 1e3,
            ((c.y + dy) * 1e3).round() / 1e3,
        );
    }
    q
}

/// How far chimney 1 reaches over chimney 0 along x, m.
fn reach(p: &Project) -> f64 {
    p.chimneys[0].corners[1].x - p.chimneys[1].corners[0].x
}

/// Many small edits do not add up: each is refused from the depth on that
/// one edit would be, whichever of the two is moved, or both.
#[test]
fn small_edits_do_not_push_two_objects_into_each_other() {
    let closer: [fn(&Project) -> Project; 5] = [
        |p| nudged(p, 1, -0.001, 0.0),
        |p| nudged(&nudged(p, 1, -0.001, 0.0), 0, 0.001, 0.0),
        |p| nudged(&nudged(p, 1, 0.001, 0.0), 0, 0.002, 0.0),
        |p| nudged(&nudged(p, 1, -0.001, 0.0), 0, 0.0, 0.001),
        |p| nudged(&nudged(p, 1, 0.1, 0.0), 0, 0.101, 0.0),
    ];
    for (k, step) in closer.iter().enumerate() {
        for stored in [0.0, 0.007] {
            let mut p = house();
            p.chimneys = vec![
                block(4.0, 1.0, 1.0, 1.0),
                block(5.0 - stored, 1.0, 1.0, 1.0),
            ];
            for _ in 0..12 {
                let q = step(&p);
                if refusal(Some(&p), &q).is_some() {
                    break;
                }
                p = q;
            }
            let most = stored.max(0.005) + 1e-6;
            assert!(reach(&p) < most, "{k} from {stored}: {}", reach(&p));
        }
    }
}

/// A pair of a stored job slides along itself and comes apart, but goes no
/// deeper, a window and a dormer like a chimney.
#[test]
fn a_stored_pair_goes_no_deeper() {
    let mut p = house();
    p.chimneys = vec![block(4.0, 1.0, 1.0, 1.0), block(4.8, 1.0, 1.0, 1.0)];
    assert_eq!(refusal(Some(&p), &nudged(&p, 1, 0.0, 0.3)), None);
    assert_eq!(refusal(Some(&p), &nudged(&p, 1, 0.1, 0.0)), None);
    assert!(on_each_other(Some(&p), &nudged(&p, 1, -0.001, 0.0)));
    let mut p = house();
    p.windows = vec![window(4.0, 1.0, 1.0, 1.0), window(4.0, 1.9, 1.0, 1.0)];
    let mut q = p.clone();
    q.windows[1].y -= 0.001;
    assert!(on_each_other(Some(&p), &q));
    // Off to the side: a millimetre there is almost a turn of the two.
    p.windows[1] = window(4.5, 1.9, 1.0, 1.0);
    let mut q = p.clone();
    q.windows[1].y -= 0.001;
    assert!(on_each_other(Some(&p), &q));
    let mut p = with_dormer(0.0);
    p.chimneys = vec![block(5.8, 1.3, 0.5, 0.5)];
    assert!(on_each_other(Some(&p), &nudged(&p, 0, -0.001, 0.0)));
    assert_eq!(refusal(Some(&p), &nudged(&p, 0, 0.01, 0.0)), None);
}

/// Turned, mirrored or lifted again and again, a building keeps what its
/// objects share: nothing is refused and nothing drifts.
#[test]
fn a_building_edited_many_times_keeps_its_pairs() {
    let mut jobs = Vec::new();
    for x in [5.0, 4.996, 4.8] {
        let mut p = house();
        p.chimneys = vec![block(4.0, 1.0, 1.0, 1.0), block(x, 1.0, 1.0, 1.0)];
        jobs.push(p);
    }
    let mut p = house();
    p.windows = vec![window(4.0, 1.0, 1.0, 1.0), window(4.9, 1.1, 1.0, 1.0)];
    p.chimneys = vec![block(4.4, 1.9, 1.0, 0.5)];
    jobs.push(p);
    let mut p = with_dormer(0.0);
    p.chimneys = vec![block(5.8, 1.3, 0.5, 0.5)];
    put(&mut p, ItemKind::Tower, 5.5, 2.4);
    jobs.push(p);
    let centre = Point2::new(6.0, 4.0);
    for (k, job) in jobs.iter().enumerate() {
        for map in [
            PlanMap::Rotate { centre, deg: 37.0 },
            PlanMap::Rotate { centre, deg: 0.05 },
            PlanMap::Mirror { centre, deg: 20.0 },
            PlanMap::Move {
                dx: 0.123,
                dy: -1.7,
            },
        ] {
            let mut p = job.clone();
            for n in 0..40 {
                let mut q = p.clone();
                transform_part(&mut q, 0, map, 0);
                assert_eq!(refusal(Some(&p), &q), None, "{k} {map:?} edit {n}");
                p = q;
            }
            if k < 3 {
                let d = |i: usize| p.chimneys[i].corners[0];
                let apart = d(0).distance(d(1));
                let was = job.chimneys[1].corners[0].x - 4.0;
                assert!((apart - was).abs() < 0.01, "{k} {map:?}: {apart}");
            }
        }
        let mut p = job.clone();
        for h in [3.5, 2.75, 4.1] {
            let mut q = p.clone();
            tectora_core::edit::height::set_part_height(&mut q, 0, h).unwrap();
            assert_eq!(refusal(Some(&p), &q), None, "{k} height {h}");
            p = q;
        }
    }
}

/// A row house with `n` dormers, 3 m apart, with a chimney on each one's own
/// roof.
fn row_of_dormers(n: usize) -> Project {
    let mut p = Project::new("Row");
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, 3.0, 0.0);
    let l = 3.0 * n as f64 + 4.0;
    let walls = vec![
        e(0.0, 0.0, 40.0),
        e(l, 0.0, 90.0),
        e(l, 8.0, 40.0),
        e(0.0, 8.0, 90.0),
    ];
    p.parts.push(RoofPart::new("Row", walls));
    for k in 0..n {
        let x = 1.0 + 3.0 * k as f64;
        let mut d = default_params(DormerKind::Gable, Point2::new(x, 1.0), 0.0, 4.0);
        d.width = 2.0;
        d.pitch_deg = 45.0;
        d.overhang = 0.3;
        d.side_overhang = 0.3;
        p.dormers.push(build_dormer(&d));
        p.chimneys.push(block(x + 0.8, 1.3, 0.4, 0.4));
    }
    p
}

/// What an object costs to be told from the dormers does not grow with all
/// the dormers of the job: 300 of them, each with its own chimney, get their
/// roof, and no warning.
#[test]
fn many_dormers_with_their_own_chimneys_get_their_roof() {
    use tectora_core::check::overlapping_objects;
    use tectora_core::work::{LIMIT, bounded_by};
    for engine in [Engine::Port, Engine::Own] {
        let cost = |n| {
            let p = row_of_dormers(n);
            let (geos, _) = bounded_by(LIMIT, || generate_project_with(&p, engine));
            let geos = geos.unwrap_or_else(|e| panic!("{engine:?} {n}: {e:?}"));
            assert!(geos[0].error.is_none() && !geos[0].faces.is_empty());
            let warnings = &geos[0].warnings;
            assert!(
                !warnings
                    .iter()
                    .any(|w| w.kind == WarningKind::ObjectsOverlap)
            );
            let (told, steps) = bounded_by(LIMIT, || overlapping_objects(&p, &geos));
            assert_eq!(told, Ok(Vec::new()));
            steps
        };
        let (few, many) = (cost(100), cost(300));
        println!("{engine:?}: {few} for 100, {many} for 300");
        // The clipping grows with the objects. What grows with their pairs
        // are comparisons of two boxes, one step each.
        let (each_few, each_many) = (few / 100, many / 300);
        let by_pair = each_many.saturating_sub(each_few) / 200;
        assert!(by_pair < 10, "{engine:?}: {few} for 100, {many} for 300");
        assert!(many < LIMIT / 100, "{engine:?}: {many}");
    }
}

/// Every test of this file once more by the port, but for the one that says it
/// is of the own core.
#[test]
fn every_one_by_the_port() {
    support::every_one_by_the_port(&[
        (
            "every_two_kinds_are_refused_in_either_order",
            every_two_kinds_are_refused_in_either_order,
        ),
        (
            "objects_that_touch_or_overlap_by_4_mm_pass_and_by_6_mm_do_not",
            objects_that_touch_or_overlap_by_4_mm_pass_and_by_6_mm_do_not,
        ),
        (
            "a_strip_round_a_corner_is_as_wide_as_it_is_not_as_long",
            a_strip_round_a_corner_is_as_wide_as_it_is_not_as_long,
        ),
        (
            "an_overlap_the_job_has_may_shrink_and_not_grow",
            an_overlap_the_job_has_may_shrink_and_not_grow,
        ),
        (
            "a_building_moves_with_its_overlap_and_is_not_copied_with_it",
            a_building_moves_with_its_overlap_and_is_not_copied_with_it,
        ),
        (
            "a_flatter_wall_that_pushes_one_window_into_another_is_refused",
            a_flatter_wall_that_pushes_one_window_into_another_is_refused,
        ),
        (
            "undo_back_to_an_overlap_is_not_refused",
            undo_back_to_an_overlap_is_not_refused,
        ),
        (
            "undo_of_a_building_edit_with_a_stored_overlap_is_not_refused",
            undo_of_a_building_edit_with_a_stored_overlap_is_not_refused,
        ),
        (
            "a_saved_job_with_an_overlap_is_calculated_with_a_warning_naming_both",
            a_saved_job_with_an_overlap_is_calculated_with_a_warning_naming_both,
        ),
        (
            "the_warning_counts_the_pairs_and_names_the_first",
            the_warning_counts_the_pairs_and_names_the_first,
        ),
        (
            "the_editor_is_told_both_objects",
            the_editor_is_told_both_objects,
        ),
        (
            "a_tower_set_into_another_is_refused_before_it_is_stored",
            a_tower_set_into_another_is_refused_before_it_is_stored,
        ),
        (
            "an_object_of_the_host_roof_may_not_reach_into_a_dormer",
            an_object_of_the_host_roof_may_not_reach_into_a_dormer,
        ),
        (
            "an_object_on_the_dormers_own_roof_is_no_overlap",
            an_object_on_the_dormers_own_roof_is_no_overlap,
        ),
        (
            "a_job_with_a_tower_in_a_dormer_is_warned",
            a_job_with_a_tower_in_a_dormer_is_warned,
        ),
        (
            "a_dormer_below_the_roof_takes_no_place",
            a_dormer_below_the_roof_takes_no_place,
        ),
        (
            "a_job_is_warned_exactly_when_it_would_be_refused",
            a_job_is_warned_exactly_when_it_would_be_refused,
        ),
        (
            "a_job_with_dormers_in_each_other_is_warned_when_it_would_be_refused",
            a_job_with_dormers_in_each_other_is_warned_when_it_would_be_refused,
        ),
        (
            "no_window_is_deducted_twice_without_a_warning",
            no_window_is_deducted_twice_without_a_warning,
        ),
        (
            "a_turned_dormer_keeps_a_window_that_stays_on_its_roof",
            a_turned_dormer_keeps_a_window_that_stays_on_its_roof,
        ),
        (
            "two_dormers_in_one_place_are_left_as_they_were",
            two_dormers_in_one_place_are_left_as_they_were,
        ),
        (
            "objects_without_a_plan_claim_no_place",
            objects_without_a_plan_claim_no_place,
        ),
        (
            "hundreds_of_objects_are_judged_in_few_steps",
            hundreds_of_objects_are_judged_in_few_steps,
        ),
        (
            "a_stored_overlap_keeps_the_roof_edits_are_measured_on",
            a_stored_overlap_keeps_the_roof_edits_are_measured_on,
        ),
        (
            "a_new_dormer_is_judged_alone_in_a_job_with_another_overlap",
            a_new_dormer_is_judged_alone_in_a_job_with_another_overlap,
        ),
        (
            "towers_are_judged_as_they_are_drawn",
            towers_are_judged_as_they_are_drawn,
        ),
        (
            "how_deep_two_objects_overlap_does_not_depend_on_the_direction",
            how_deep_two_objects_overlap_does_not_depend_on_the_direction,
        ),
        (
            "a_building_turns_with_its_allowed_overlap_by_any_angle",
            a_building_turns_with_its_allowed_overlap_by_any_angle,
        ),
        (
            "every_dormer_is_asked_for_the_warning",
            every_dormer_is_asked_for_the_warning,
        ),
        (
            "undo_puts_nothing_on_what_came_since",
            undo_puts_nothing_on_what_came_since,
        ),
        (
            "a_dormer_takes_the_objects_on_its_own_roof_along",
            a_dormer_takes_the_objects_on_its_own_roof_along,
        ),
        (
            "what_a_turned_dormer_carries_is_turned_by_the_same_angle",
            what_a_turned_dormer_carries_is_turned_by_the_same_angle,
        ),
        (
            "many_small_turns_of_a_dormer_leave_its_objects_in_their_place",
            many_small_turns_of_a_dormer_leave_its_objects_in_their_place,
        ),
        (
            "a_copied_dormer_has_its_own_objects",
            a_copied_dormer_has_its_own_objects,
        ),
        (
            "a_carried_chimney_keeps_its_height_above_the_dormer",
            a_carried_chimney_keeps_its_height_above_the_dormer,
        ),
        (
            "a_dormer_carries_nothing_twice_nor_without_a_move",
            a_dormer_carries_nothing_twice_nor_without_a_move,
        ),
        (
            "a_dormer_placed_by_its_distances_takes_its_objects_along",
            a_dormer_placed_by_its_distances_takes_its_objects_along,
        ),
        (
            "the_carry_command_answers_with_the_job_and_the_items",
            the_carry_command_answers_with_the_job_and_the_items,
        ),
        (
            "a_dormer_edit_is_judged_with_what_it_carries",
            a_dormer_edit_is_judged_with_what_it_carries,
        ),
        (
            "small_edits_do_not_push_two_objects_into_each_other",
            small_edits_do_not_push_two_objects_into_each_other,
        ),
        ("a_stored_pair_goes_no_deeper", a_stored_pair_goes_no_deeper),
        (
            "a_building_edited_many_times_keeps_its_pairs",
            a_building_edited_many_times_keeps_its_pairs,
        ),
        (
            "many_dormers_with_their_own_chimneys_get_their_roof",
            many_dormers_with_their_own_chimneys_get_their_roof,
        ),
    ]);
}
