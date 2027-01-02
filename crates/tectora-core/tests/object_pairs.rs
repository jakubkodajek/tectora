//! `INP-005` and `INP-006` for a dormer where two buildings meet, for a
//! stored fault that is healed or repeated, and for a tower at a dormer.
//!
//! The house is 14 x 9 m with a gable roof of 42 degrees over the long
//! walls, eaves at 3 m, no overhang. Its south slope rises from `y = 0` to the
//! ridge at `y = 4.5`.

use tectora_core::calc::generate_project;
use tectora_core::check::WarningKind;
use tectora_core::commands;
use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
use tectora_core::edit::plain_edge;
use tectora_core::edit::transform::{ItemKind, ItemRef, PlanMap, transform_items, transform_part};
use tectora_core::geom::Point2;
use tectora_core::model::{Chimney, Dormer, Project, RoofPart, RoofWindow};
use tectora_core::tower::Tower;

fn building(name: &str, [x, y]: [f64; 2], [w, d]: [f64; 2], pitches: [f64; 2]) -> RoofPart {
    let eave = if name == "Wing" { 2.6 } else { 3.0 };
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, eave, 0.0);
    let [along_x, along_y] = pitches;
    RoofPart::new(
        name,
        vec![
            e(x, y, along_x),
            e(x + w, y, along_y),
            e(x + w, y + d, along_x),
            e(x, y + d, along_y),
        ],
    )
}

fn house() -> Project {
    let mut p = Project::new("House");
    p.parts
        .push(building("House", [0.0, 0.0], [14.0, 9.0], [42.0, 90.0]));
    p
}

/// The house with a wing of 4 m whose right side is at `right`, drawn 1 m
/// into the house from the south, its ridge across the house's.
fn house_and_wing(right: f64) -> Project {
    let mut p = house();
    p.parts.push(building(
        "Wing",
        [right - 4.0, -5.0],
        [4.0, 6.0],
        [90.0, 35.0],
    ));
    p
}

/// A gable dormer 2 m wide whose front runs from `(x, 1.6)` to the right, its
/// eave a metre above the slope.
fn dormer(x: f64) -> Dormer {
    let eave = 3.0 + 1.6 * 42f64.to_radians().tan() + 1.0;
    let mut d = default_params(DormerKind::Gable, Point2::new(x, 1.6), 0.0, eave);
    d.width = 2.0;
    d.overhang = 0.0;
    d.side_overhang = 0.0;
    build_dormer(&d)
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

fn window(x: f64, y: f64) -> RoofWindow {
    RoofWindow {
        x,
        y,
        width: 0.5,
        height: 0.6,
    }
}

fn tower(x: f64, y: f64) -> Tower {
    Tower::pyramid(Point2::new(x, y), 0.8, 14.0, 2.0)
}

/// The refusal of the write, the same whether the app saves it or it goes
/// through the check of every route.
fn refusal(before: &Project, after: &Project) -> Option<String> {
    let every = tectora_core::edit::check_written(Some(before), after)
        .err()
        .map(|e| e.detail);
    let save = commands::check_write(Some(before), after)
        .err()
        .map(|e| e.detail);
    assert_eq!(every, save);
    every
}

fn refused_as(before: &Project, after: &Project, start: &str) {
    let why = refusal(before, after);
    assert!(
        why.as_ref().is_some_and(|w| w.starts_with(start)),
        "{why:?} is not {start}"
    );
}

/// PAIR-01: the start of the dormer lies 1.6 m from its own house's outline
/// and 1.34 m from the wing's when the wing ends at 6.8.
#[test]
fn an_object_half_in_a_dormer_is_refused_beside_a_nearer_wing_too() {
    for right in [None, Some(6.3), Some(6.8), Some(7.5)] {
        let mut before = right.map_or_else(house, house_and_wing);
        before.dormers.push(dormer(8.0));
        let into = |after: Project, what: &str| {
            refused_as(
                &before,
                &after,
                &format!("objects_overlap: {what} 0 would lie on dormer 0"),
            );
            // The dormer put over the object, in the other order.
            let mut first = after.clone();
            first.dormers.clear();
            refused_as(
                &first,
                &after,
                &format!("objects_overlap: dormer 0 would lie on {what} 0"),
            );
        };
        let mut p = before.clone();
        p.chimneys.push(block(7.75, 1.9, 0.5, 0.5));
        into(p, "chimney");
        let mut p = before.clone();
        p.windows.push(window(7.75, 1.9));
        into(p, "roof window");
        let mut p = before.clone();
        p.roof_openings.push(block(7.75, 1.9, 0.5, 0.5));
        into(p, "roof opening");
        // Beside the dormer it is taken.
        let mut p = before.clone();
        p.chimneys.push(block(10.5, 1.9, 0.5, 0.5));
        assert_eq!(refusal(&before, &p), None, "{right:?}");
    }
}

/// PAIR-01, the tower's own rule: over the back of a deep dormer, more than
/// 2 m behind its front.
#[test]
fn a_tower_over_a_dormers_back_is_refused_beside_a_nearer_wing_too() {
    for wing in [false, true] {
        let mut before = if wing { house_and_wing(7.5) } else { house() };
        for part in &mut before.parts[..1] {
            for e in part.edges.iter_mut().filter(|e| e.pitch_deg < 90.0) {
                e.pitch_deg = 20.0;
            }
        }
        let eave = 3.0 + 1.6 * 20f64.to_radians().tan() + 0.8;
        let mut d = default_params(DormerKind::Gable, Point2::new(8.0, 1.6), 0.0, eave);
        d.width = 2.4;
        before.dormers.push(build_dormer(&d));
        let mut p = before.clone();
        p.towers.push(tower(9.2, 4.3));
        refused_as(
            &before,
            &p,
            "tower_over_object: tower 0 would stand over dormer 0",
        );
    }
}

/// A dormer that names a wall of its house (`MODEL-020`) stands on that house
/// though its front is drawn 0.3 m before the eave, nearer to the wing.
#[test]
fn a_dormer_that_names_its_wall_is_looked_for_on_that_building() {
    let mut before = house_and_wing(7.5);
    let mut d = default_params(DormerKind::Gable, Point2::new(7.6, -0.3), 0.0, 4.2);
    d.width = 2.0;
    let mut d = build_dormer(&d);
    d.host_wall = Some([Point2::new(0.0, 0.0), Point2::new(14.0, 0.0)]);
    before.dormers.push(d);
    let mut p = before.clone();
    p.chimneys.push(block(8.4, 1.2, 0.5, 2.5));
    refused_as(&before, &p, "objects_overlap: chimney 0");
}

fn with_chimneys(c: &[Chimney]) -> Project {
    let mut p = house();
    p.chimneys = c.to_vec();
    p
}

fn sq(x: f64) -> Chimney {
    block(x, 1.0, 0.8, 0.8)
}

/// PAIR-03: chimneys Y and Z stand 0.5 m deep in each other, X alone.
#[test]
fn a_stored_pair_comes_apart_while_another_object_is_deleted() {
    let (x, y, z) = (sq(11.0), sq(3.0), sq(3.3));
    let out = sq(3.5);
    for before in [
        [x.clone(), y.clone(), z.clone()],
        [y.clone(), x.clone(), z.clone()],
        [y.clone(), z.clone(), x.clone()],
    ] {
        let before = with_chimneys(&before);
        for after in [
            // Z drawn out by 0.2 m, both unchanged, both moved as one.
            [y.clone(), out.clone()],
            [y.clone(), z.clone()],
            [sq(4.0), sq(4.3)],
            [sq(8.0), sq(8.3)],
        ] {
            assert_eq!(refusal(&before, &with_chimneys(&after)), None, "{after:?}");
        }
    }
}

/// The reverse stays refused: a deeper pair, one more pair, and a pair made
/// with an object that stood alone.
#[test]
fn a_deletion_excuses_no_deeper_and_no_other_pair() {
    let (x, y, z) = (sq(11.0), sq(3.0), sq(3.3));
    let w = sq(6.0);
    let before = with_chimneys(&[x.clone(), y.clone(), z.clone(), w.clone()]);
    for after in [
        vec![y.clone(), sq(3.2), w.clone()],
        vec![y.clone(), z.clone(), sq(3.6)],
        vec![x.clone(), y.clone(), sq(11.1)],
        vec![y.clone(), sq(3.5), sq(3.9)],
    ] {
        refused_as(&before, &with_chimneys(&after), "objects_overlap: chimney");
    }
}

fn move_dormer(p: &Project, dx: f64) -> Project {
    let mut q = p.clone();
    let d = &mut q.dormers[0];
    d.edges.iter_mut().for_each(|e| e.start.x += dx);
    d.end.x += dx;
    q
}

/// PAIR-02: the 2 cm are measured from the building, not from the last write.
#[test]
fn a_dormer_does_not_creep_off_its_building() {
    for step in [0.005, 0.015, 0.019] {
        let mut p = house();
        p.dormers.push(dormer(11.95));
        let mut taken = 0;
        for _ in 0..40 {
            let next = move_dormer(&p, step);
            match refusal(&p, &next) {
                None => p = next,
                Some(why) => {
                    assert!(why.starts_with("object_off_roof: dormer 0"), "{why}");
                    break;
                }
            }
            taken += 1;
        }
        let end = p.dormers[0].end.x;
        assert!((14.0..=14.0201).contains(&end), "{step}: {taken}, {end}");
    }
}

/// `INP-006`: a dormer stored further out stays, moves along the verge and
/// back, never out.
#[test]
fn a_stored_dormer_beside_its_building_may_come_back_and_not_go_out() {
    let mut stored = house();
    stored.dormers.push(dormer(12.5));
    for (dx, ok) in [(-0.3, true), (-0.001, true), (0.001, false), (0.019, false)] {
        let why = refusal(&stored, &move_dormer(&stored, dx));
        assert_eq!(why.is_none(), ok, "{dx}: {why:?}");
    }
    let mut along = stored.clone();
    let d = &mut along.dormers[0];
    d.edges.iter_mut().for_each(|e| e.start.y += 0.1);
    d.end.y += 0.1;
    assert_eq!(refusal(&stored, &along), None);
    // Another object deleted in the same write changes nothing.
    let mut two = stored.clone();
    two.dormers.insert(0, dormer(3.0));
    for (dx, ok) in [(-0.3, true), (0.019, false)] {
        let after = move_dormer(&stored, dx);
        assert_eq!(refusal(&two, &after).is_none(), ok, "{dx}");
    }
}

/// PAIR-05: an object 0.4 m past the verge at 14.
#[test]
fn an_object_partly_off_the_roof_comes_nearer_and_goes_no_further() {
    let mut stored = house();
    stored.chimneys = vec![sq(13.6)];
    stored.roof_openings = vec![block(13.6, 2.5, 0.8, 0.8)];
    stored.windows = vec![RoofWindow {
        x: 13.6,
        y: 3.5,
        width: 0.8,
        height: 0.8,
    }];
    for kind in [ItemKind::Chimney, ItemKind::RoofOpening, ItemKind::Window] {
        for (dx, dy, ok) in [
            (-0.1, 0.0, true),
            (-0.3, 0.0, true),
            (-0.4, 0.0, true),
            (0.0, 0.1, true),
            (0.001, 0.0, false),
            (0.1, 0.0, false),
        ] {
            let mut p = stored.clone();
            let it = ItemRef { kind, index: 0 };
            transform_items(&mut p, &[it], PlanMap::Move { dx, dy }, 0).unwrap();
            let why = refusal(&stored, &p);
            assert_eq!(why.is_none(), ok, "{kind:?} {dx} {dy}: {why:?}");
            assert!(why.is_none_or(|w| w.starts_with("object_off_roof")));
        }
    }
    // Narrower it hangs over by less, wider by more.
    let mut p = stored.clone();
    p.chimneys[0] = block(13.6, 1.0, 0.6, 0.8);
    assert_eq!(refusal(&stored, &p), None);
    p.chimneys[0] = block(13.6, 1.0, 0.9, 0.8);
    refused_as(&stored, &p, "object_off_roof: chimney 0");
}

/// The house got shorter under its chimney, which then comes back in two
/// steps, also while the object before it in the list is deleted.
#[test]
fn a_chimney_a_wall_edit_left_off_the_roof_comes_back_step_by_step() {
    let long = with_chimneys(&[sq(3.0), sq(13.0)]);
    let mut short = long.clone();
    for i in [1, 2] {
        short.parts[0].edges[i].start.x = 13.4;
    }
    assert_eq!(refusal(&long, &short), None);
    let mut nearer = short.clone();
    nearer.chimneys = vec![sq(12.8)];
    assert_eq!(refusal(&short, &nearer), None);
    let mut on = nearer.clone();
    on.chimneys = vec![sq(12.5)];
    assert_eq!(refusal(&nearer, &on), None);
    refused_as(&on, &nearer, "object_off_roof: chimney 0");
}

/// One wholly beside the roof stays there or is put on it, not half way.
#[test]
fn an_object_wholly_beside_the_roof_is_put_on_it_whole() {
    let stored = with_chimneys(&[sq(15.0)]);
    for (x, ok) in [(15.0, true), (20.0, false), (13.6, false), (13.2, true)] {
        let why = refusal(&stored, &with_chimneys(&[sq(x)]));
        assert_eq!(why.is_none(), ok, "{x}: {why:?}");
    }
}

/// PAIR-04: a stored object off the roof excuses itself, one for one.
#[test]
fn a_stored_object_off_the_roof_excuses_no_copy() {
    let mut one = house();
    one.windows.push(window(16.0, 2.0));
    let mut more = one.clone();
    more.windows.push(window(3.0, 2.0));
    assert_eq!(refusal(&one, &more), None);
    for n in [2, 5] {
        let mut p = one.clone();
        p.windows = vec![window(16.0, 2.0); n];
        refused_as(&one, &p, "object_off_roof: roof window 1");
        // They were stored: they stay, and one of them can go.
        let mut fewer = p.clone();
        fewer.windows.pop();
        assert_eq!(refusal(&p, &fewer), None);
    }
    let mut one = house();
    one.dormers.push(dormer(12.6));
    let mut two = one.clone();
    two.dormers.push(dormer(12.6));
    refused_as(&one, &two, "object_off_roof: dormer 1");
    for off in [16.0, 13.6] {
        let one = with_chimneys(&[sq(off)]);
        let two = with_chimneys(&[sq(off), sq(off)]);
        refused_as(&one, &two, "object_off_roof: chimney 1");
        let mut one = house();
        one.roof_openings = vec![sq(off)];
        let mut two = house();
        two.roof_openings = vec![sq(off), sq(off)];
        refused_as(&one, &two, "object_off_roof: roof opening 1");
    }
}

/// Two equal windows stored beside the roof, both deleted and put back with
/// Undo, which names each thing once and the state as it was.
#[test]
fn undo_brings_back_two_equal_objects_beside_the_roof() {
    let mut stored = house();
    stored.windows = vec![window(16.0, 2.0); 2];
    let mut file = stored.clone();
    file.windows.clear();
    let back = commands::RestoredObjects {
        parts: stored.parts.clone(),
        windows: stored.windows[..1].to_vec(),
        states: vec![commands::RestoredState {
            parts: stored.parts.clone(),
            windows: stored.windows.clone(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let saved = commands::check_write_restoring(Some(&file), &stored, &back);
    assert_eq!(saved, Ok(()));
    let mut three = stored.clone();
    three.windows.push(window(16.0, 2.0));
    commands::check_write_restoring(Some(&file), &three, &back).expect_err("one more");
}

fn warned(p: &Project) -> bool {
    (generate_project(p).iter().flat_map(|g| &g.warnings))
        .any(|w| w.kind == WarningKind::ObjectsOverlap)
}

/// PAIR-06: a shaft reaching `k` into the dormer from its right, or with its
/// corner from the front: the calculation tells what the edit refuses. The
/// cheek stands out of the roof for more than the metre behind the front.
#[test]
fn a_tower_in_a_dormer_is_told_exactly_when_it_is_refused() {
    let mut before = house();
    before.dormers.push(dormer(5.0));
    let mut seen = [0, 0];
    for k in [0.004, 0.006, 0.011, 0.013, 0.05, 0.099, 0.101, 0.2] {
        for (x, y) in [(7.4 - k, 2.1), (7.4 - k, 1.2 + k)] {
            let mut p = before.clone();
            p.towers.push(tower(x, y));
            let refused = refusal(&before, &p);
            assert_eq!(refused.is_some(), k > 0.005, "{k} at {y}: {refused:?}");
            assert_eq!(warned(&p), refused.is_some(), "{k} at {y}");
            seen[usize::from(refused.is_some())] += 1;
        }
    }
    assert_eq!(seen, [2, 14]);
}

/// The comparison is for an edit of the object: in a write that moves its
/// building too, an object that does not go along is judged as a new one.
#[test]
fn an_object_off_the_roof_is_no_nearer_on_other_walls() {
    let stored = with_chimneys(&[sq(13.6)]);
    let mut after = stored.clone();
    for e in &mut after.parts[0].edges {
        e.start.x += 1.0;
    }
    for (x, ok) in [(14.6, true), (14.55, false), (14.0, true)] {
        after.chimneys = vec![sq(x)];
        let why = refusal(&stored, &after);
        assert_eq!(why.is_none(), ok, "{x}: {why:?}");
    }
}

/// PAIR-05, reopened: made smaller in the same write an object 0.4 m past the
/// verge at 14 has less area off the roof wherever it is put. It stays partly
/// on the roof, and no larger share of it lies beside.
#[test]
fn an_object_past_the_verge_is_not_put_off_the_roof_by_making_it_smaller() {
    let (house, past) = (house(), block(13.6, 2.0, 0.8, 0.8));
    for (x, y, w, d) in [
        // Wholly beside it, near and 1 m away.
        (15.0, 2.0, 0.5, 0.5),
        (14.0, 2.0, 0.4, 0.8),
        // Three quarters of it beside, by moving out or by its inner side.
        (13.9, 2.0, 0.4, 0.4),
        (13.8, 2.0, 0.6, 0.8),
    ] {
        let mut before = house.clone();
        before.chimneys = vec![past.clone()];
        let mut after = house.clone();
        after.chimneys = vec![block(x, y, w, d)];
        refused_as(&before, &after, "object_off_roof: chimney 0");
        let mut before = house.clone();
        before.roof_openings = vec![past.clone()];
        let mut after = house.clone();
        after.roof_openings = vec![block(x, y, w, d)];
        refused_as(&before, &after, "object_off_roof: roof opening 0");
        let on_slope = |x, y, width, height| RoofWindow {
            x,
            y,
            width,
            height,
        };
        let mut before = house.clone();
        before.windows = vec![on_slope(13.6, 2.0, 0.8, 0.8)];
        let mut after = house.clone();
        after.windows = vec![on_slope(x, y, w, d)];
        refused_as(&before, &after, "object_off_roof: roof window 0");
    }
    // Past the corner of the roof, 0.7 m before the eave: its depth alone
    // takes it off.
    let corner = |w, d| with_chimneys(&[block(13.6, -0.7, w, d)]);
    refused_as(
        &corner(0.8, 0.8),
        &corner(0.8, 0.3),
        "object_off_roof: chimney 0",
    );
    // Smaller and nearer it comes back in steps.
    let mut p = with_chimneys(&[past]);
    for next in [
        block(13.6, 2.0, 0.6, 0.8),
        block(13.5, 2.0, 0.6, 0.6),
        block(13.4, 2.0, 0.6, 0.6),
    ] {
        let next = with_chimneys(&[next]);
        assert_eq!(refusal(&p, &next), None);
        p = next;
    }
}

/// PAIR-02, reopened: on a turned house the corners of a dormer moved along the
/// verge are rounded to millimetres, which is no way off the building; 2 mm
/// out is.
#[test]
fn a_stored_dormer_moves_along_the_verge_of_a_turned_house() {
    let mut drawn = house();
    drawn.dormers.push(dormer(12.3));
    for deg in [0.0, 7.0, 33.0, -12.34] {
        let mut stored = drawn.clone();
        let centre = Point2::new(0.0, 0.0);
        transform_part(&mut stored, 0, PlanMap::Rotate { centre, deg }, 0);
        let (sin, cos) = f64::to_radians(deg).sin_cos();
        let moved = |out: f64, along: f64| {
            let mut p = stored.clone();
            let mm = |v: f64| (v * 1000.0).round() / 1000.0;
            let by = PlanMap::Move {
                dx: mm(out * cos - along * sin),
                dy: mm(out * sin + along * cos),
            };
            let it = ItemRef {
                kind: ItemKind::Dormer,
                index: 0,
            };
            transform_items(&mut p, &[it], by, 0).unwrap();
            p
        };
        for i in 1..=20 {
            let along = 0.04 * f64::from(i);
            let why = refusal(&stored, &moved(0.0, along));
            assert_eq!(why, None, "{deg} degrees, {along} m along");
        }
        for along in [0.0, 0.2, 0.8] {
            refused_as(&stored, &moved(0.002, along), "object_off_roof: dormer 0");
        }
    }
}

/// A house with one dormer `w` wide whose front starts at `x`, its verge at 14.
fn with_dormer(x: f64, w: f64) -> Project {
    let mut p = house();
    let mut d = tectora_core::edit::dormers::parse_dormer(&dormer(x));
    d.width = w;
    p.dormers.push(build_dormer(&d));
    p
}

/// PAIR-07: a dormer 2 m wide stored 0.5 m beside its house has no more metres
/// beside it once it is narrow, wherever it is put. It stays partly on the
/// house, and no larger share of its front lies beside.
#[test]
fn a_dormer_past_the_verge_is_not_put_off_the_building_by_making_it_narrower() {
    let stored = with_dormer(12.5, 2.0);
    for (x, w) in [
        // Wholly beside the house, far and near.
        (17.0, 0.5),
        (14.05, 0.5),
        (17.0, 0.3),
        // No roof under its middle.
        (13.9, 0.5),
        // Partly on it, 0.2 of 0.5 m and 0.25 of 0.9 m beside.
        (13.7, 0.5),
        (13.35, 0.9),
    ] {
        refused_as(&stored, &with_dormer(x, w), "object_off_roof: dormer 0");
    }
    // Narrower and nearer, and narrower with the same share beside.
    for (x, w) in [(12.6, 1.6), (13.25, 1.0), (12.0, 1.0)] {
        assert_eq!(refusal(&stored, &with_dormer(x, w)), None, "{x}, {w} wide");
    }
}

/// PAIR-07: narrower from its inner side the same 0.5 m are a larger part of
/// the dormer, from its outer side less of it lies beside.
#[test]
fn a_dormer_past_the_verge_is_made_narrower_on_its_outer_side_only() {
    let stored = with_dormer(12.5, 2.0);
    for w in [1.9, 1.5, 1.1, 0.6] {
        let inner = with_dormer(14.5 - w, w);
        refused_as(&stored, &inner, "object_off_roof: dormer 0");
    }
    for w in [1.9, 1.7, 1.5, 1.0] {
        assert_eq!(refusal(&stored, &with_dormer(12.5, w)), None, "{w} wide");
    }
}

/// PAIR-07: a dormer wholly beside its house stays where it is, whatever else
/// of it is edited, or is put on the house; it is not moved about beside it.
#[test]
fn a_dormer_wholly_beside_its_building_is_only_put_back_on_it() {
    let stored = with_dormer(16.0, 2.0);
    for (x, w) in [(16.2, 2.0), (19.0, 2.0), (15.8, 2.0), (16.0, 1.0)] {
        refused_as(&stored, &with_dormer(x, w), "object_off_roof: dormer 0");
    }
    for (x, w) in [(16.0, 2.0), (12.0, 2.0), (3.0, 2.0), (12.5, 2.0)] {
        assert_eq!(refusal(&stored, &with_dormer(x, w)), None, "{x}, {w} wide");
    }
    // Lower, and of another covering, it stands where it stood.
    let mut edited = stored.clone();
    for e in &mut edited.dormers[0].edges {
        e.eave_height -= 0.1;
        e.material += 1;
    }
    assert_ne!(stored, edited);
    assert_eq!(refusal(&stored, &edited), None);
}

/// PAIR-07: back onto its house in steps, each refused the other way.
#[test]
fn a_dormer_past_the_verge_comes_back_in_steps() {
    for (from, w, step) in [(12.8, 2.0, 0.2), (12.95, 2.0, 0.05), (13.5, 0.9, 0.1)] {
        let mut x = from;
        while x + w > 14.0 + 1e-9 {
            let (p, next) = (with_dormer(x, w), with_dormer(x - step, w));
            assert_eq!(refusal(&p, &next), None, "from {x}, {w} wide");
            if x + w - step > 14.0 - step / 2.0 {
                refused_as(&next, &p, "object_off_roof: dormer 0");
            }
            x -= step;
        }
    }
}

/// A dormer 1.6 m wide, its front from `(x, y)` turned by `deg`, its eave a
/// metre above the slope under its start.
fn turned(x: f64, y: f64, deg: f64, kind: DormerKind) -> Dormer {
    let eave = 3.0 + y.max(0.0) * 42f64.to_radians().tan() + 1.0;
    let mut d = default_params(kind, Point2::new(x, y), deg.to_radians(), eave);
    d.width = 1.6;
    d.overhang = 0.0;
    d.side_overhang = 0.0;
    build_dormer(&d)
}

fn with(d: Dormer) -> Project {
    let mut p = house();
    p.dormers.push(d);
    p
}

/// R2A-02: turned so that it looks back over the house the front of a dormer
/// stands as far past the verge, 0.5 m at 0 and 0.16 m at 40 degrees.
#[test]
fn a_turned_dormer_whose_front_passes_the_verge_is_refused() {
    for kind in [DormerKind::Gable, DormerKind::Shed] {
        for deg in [0.0, 2.0, 3.0, 5.0, 20.0, 40.0] {
            let past = with(turned(12.9, 1.6, deg, kind));
            refused_as(&house(), &past, "object_off_roof: dormer 0");
            // The start past the other verge, turned the other way.
            let (sin, cos) = f64::to_radians(deg).sin_cos();
            let start = (1.1 - 1.6 * cos, 1.6 + 1.6 * sin);
            let west = with(turned(start.0, start.1, -deg, kind));
            refused_as(&house(), &west, "object_off_roof: dormer 0");
            let on = with(turned(8.0, 1.6, deg, kind));
            assert_eq!(refusal(&house(), &on), None, "{kind:?} at {deg}");
        }
    }
}

/// R2A-02: before the eave the front of a dormer that names its wall
/// (`MODEL-020`) stands in the air too; on the eave, and less than 2 cm before
/// it, it is on the roof.
#[test]
fn a_dormer_whose_front_stands_before_the_eave_is_refused() {
    for (y, ok) in [(0.0, true), (-0.01, true), (-0.03, false), (-0.5, false)] {
        let mut d = turned(5.0, y, 0.0, DormerKind::Gable);
        d.host_wall = Some([Point2::new(0.0, 0.0), Point2::new(14.0, 0.0)]);
        let p = with(d);
        let why = refusal(&house(), &p);
        assert_eq!(why.is_none(), ok, "{y}: {why:?}");
        assert!(why.is_none_or(|w| w.starts_with("object_off_roof: dormer 0")));
    }
}

/// R2A-02: one stored so stays, comes back and goes no further.
#[test]
fn a_stored_turned_dormer_past_the_verge_comes_back_and_not_out() {
    let at = |x: f64, y: f64, deg: f64| with(turned(x, y, deg, DormerKind::Gable));
    let stored = at(12.9, 1.6, 20.0);
    for (x, y, deg, ok) in [
        (12.8, 1.6, 20.0, true),
        (12.0, 1.6, 20.0, true),
        (12.9, 1.7, 20.0, true),
        (12.9, 1.6, 30.0, true),
        (12.91, 1.6, 20.0, false),
        (13.1, 1.6, 20.0, false),
        (12.9, 1.6, 0.0, false),
    ] {
        let why = refusal(&stored, &at(x, y, deg));
        assert_eq!(why.is_none(), ok, "{x}, {y} at {deg}: {why:?}");
    }
    // With its house it goes anywhere.
    let mut moved = stored.clone();
    let centre = Point2::new(0.0, 0.0);
    transform_part(&mut moved, 0, PlanMap::Rotate { centre, deg: 33.0 }, 0);
    assert_eq!(refusal(&stored, &moved), None);
}

/// The editor's drag and dialog, which ask before they store an edit.
fn bad_value_code(before: &Project, after: &Project) -> Option<String> {
    let bad = commands::object_bad_value(before, after).unwrap();
    bad["code"].as_str().map(str::to_string)
}

/// Refused as `item` with `code` on the save, in the check of every write and
/// in what the editor asks.
fn bad_everywhere(before: &Project, after: &Project, code: &str, item: &str) {
    refused_as(before, after, &format!("{code}: {item}: "));
    assert_eq!(bad_value_code(before, after).as_deref(), Some(code));
}

fn good_everywhere(before: &Project, after: &Project) {
    assert_eq!(refusal(before, after), None);
    assert_eq!(bad_value_code(before, after), None);
}

/// A 12 x 8 m house with a wing across it from x = 3 to 8 as high as it, 40
/// degrees, and dormers 2 m wide with a wall of 10 cm at the places `at`.
fn wing_over_dormers(at: &[[f64; 2]]) -> Project {
    let mut p = Project::new("House");
    for (name, from, size, pitches) in [
        ("House", [0.0, 0.0], [12.0, 8.0], [40.0, 90.0]),
        ("Cross", [3.0, -5.0], [5.0, 9.0], [90.0, 40.0]),
    ] {
        p.parts.push(building(name, from, size, pitches));
    }
    for &[x, y] in at {
        let eave = 3.0 + y * 40f64.to_radians().tan() + 0.1;
        let mut d = default_params(DormerKind::Gable, Point2::new(x, y), 0.0, eave);
        d.width = 2.0;
        d.overhang = 0.0;
        d.side_overhang = 0.0;
        p.dormers.push(build_dormer(&d));
    }
    p
}

/// R2A-04: dormer 0 is stored with a corner under the wing. A sound one of its
/// size is not moved there, whichever of the two comes first.
#[test]
fn a_stored_buried_dormer_excuses_no_other_dormer() {
    let (buried, sound, to) = ([2.9, 1.0], [8.8, 1.0], [2.75, 1.02]);
    let below = "dormer_below_roof";
    let job = wing_over_dormers;
    bad_everywhere(&job(&[sound]), &job(&[to]), below, "dormer 0");
    bad_everywhere(
        &job(&[buried, sound]),
        &job(&[buried, to]),
        below,
        "dormer 1",
    );
    bad_everywhere(
        &job(&[sound, buried]),
        &job(&[to, buried]),
        below,
        "dormer 0",
    );
    let (before, after) = (job(&[buried, sound]), job(&[buried, to]));
    commands::check_dormer_edit(Some(&before), &after, 1).expect_err("its dialog");
    // The stored one itself is moved where it is no deeper.
    good_everywhere(&before, &job(&[to, sound]));
    // Also when the sound one goes or another one comes in the same write.
    good_everywhere(&before, &job(&[to]));
    good_everywhere(&before, &job(&[to, sound, [9.5, 1.5]]));
}

/// R2A-04: one chimney 40 m high or 4 cm wide lets no other one become so; a
/// copy of it is no worse than it is and is taken.
#[test]
fn a_stored_faulty_chimney_excuses_only_itself_and_its_copies() {
    let high = |x: f64, height: f64| Chimney {
        height,
        ..block(x, 1.0, 0.6, 0.6)
    };
    let thin = |x: f64, w: f64| block(x, 1.0, w, 0.5);
    type Of<'a> = &'a dyn Fn(f64, f64) -> Chimney;
    for (of, bad, sound, worse, code) in [
        (&high as Of, 40.0, 7.0, 41.0, "chimney_height"),
        (&thin as Of, 0.04, 0.5, 0.03, "object_too_small"),
    ] {
        let stored = with_chimneys(&[of(3.0, bad), of(6.0, sound)]);
        let other = with_chimneys(&[of(3.0, bad), of(6.0, bad)]);
        bad_everywhere(&stored, &other, code, "chimney 1");
        let turned = with_chimneys(&[of(6.0, sound), of(3.0, bad)]);
        bad_everywhere(
            &turned,
            &with_chimneys(&[of(6.0, bad), of(3.0, bad)]),
            code,
            "chimney 0",
        );
        // Moved, beside another one that is moved, and copied.
        for after in [
            vec![of(4.0, bad), of(6.0, sound)],
            vec![of(4.0, bad), of(7.0, sound)],
            vec![of(3.0, bad), of(6.0, sound), of(9.0, bad)],
            vec![of(4.0, bad)],
        ] {
            good_everywhere(&stored, &with_chimneys(&after));
        }
        let copy = with_chimneys(&[of(3.0, bad), of(6.0, sound), of(9.0, worse)]);
        bad_everywhere(&stored, &copy, code, "chimney 2");
        // An opening has no height; its size is judged alike.
        if code == "object_too_small" {
            let openings = |p: &Project| {
                let mut p = p.clone();
                p.roof_openings = std::mem::take(&mut p.chimneys);
                p
            };
            let (a, b) = (openings(&stored), openings(&other));
            bad_everywhere(&a, &b, code, "roof opening 1");
        }
    }
}

/// R2C-01: a write that deletes a sound object and moves a faulty one past its
/// place is read as the sound one made faulty. The stored fault excuses it, for
/// it is no other object's.
#[test]
fn a_faulty_object_goes_past_a_deleted_one() {
    let high = |x: f64, height: f64| Chimney {
        height,
        ..block(x, 1.0, 0.6, 0.6)
    };
    let thin = |x: f64, w: f64| block(x, 1.0, w, 0.5);
    let openings = |p: &Project| {
        let mut p = p.clone();
        p.roof_openings = std::mem::take(&mut p.chimneys);
        p
    };
    type Of<'a> = &'a dyn Fn(f64, f64) -> Chimney;
    for (of, bad, sound, worse, code) in [
        (&high as Of, 40.0, 7.0, 41.0, "chimney_height"),
        (&thin as Of, 0.04, 0.5, 0.03, "object_too_small"),
    ] {
        let two = with_chimneys(&[of(3.0, bad), of(6.0, sound)]);
        let past = with_chimneys(&[of(9.0, bad)]);
        good_everywhere(&two, &past);
        let further = with_chimneys(&[of(9.0, worse)]);
        bad_everywhere(&two, &further, code, "chimney 0");
        if code == "object_too_small" {
            good_everywhere(&openings(&two), &openings(&past));
        }
        // One stored fault is one object's, whether it stands or went on.
        let three = with_chimneys(&[of(3.0, bad), of(6.0, sound), of(10.0, sound)]);
        for first in [3.0, 8.0] {
            let after = with_chimneys(&[of(first, bad), of(10.0, bad)]);
            bad_everywhere(&three, &after, code, "chimney 1");
        }
        good_everywhere(&three, &with_chimneys(&[of(8.0, bad), of(10.0, sound)]));
    }
    // Too thin and too high, it is one object with both faults.
    let both = |x: f64| Chimney {
        height: 40.0,
        ..thin(x, 0.04)
    };
    let two = with_chimneys(&[both(3.0), high(6.0, 7.0)]);
    good_everywhere(&two, &with_chimneys(&[both(9.0)]));
    // From under the left side of the wing to as deep under its right side.
    let job = wing_over_dormers;
    let stored = job(&[[2.9, 1.0], [8.8, 1.0]]);
    good_everywhere(&stored, &job(&[[6.1, 1.0]]));
    let deeper = job(&[[6.05, 1.0]]);
    bad_everywhere(&stored, &deeper, "dormer_below_roof", "dormer 0");
}

/// A dormer `w` wide before the south eave of the house, which names that wall.
fn before_the_eave(x: f64, y: f64, w: f64) -> Project {
    let mut d = tectora_core::edit::dormers::parse_dormer(&turned(x, y, 0.0, DormerKind::Gable));
    d.width = w;
    let mut d = build_dormer(&d);
    d.host_wall = Some([Point2::new(0.0, 0.0), Point2::new(14.0, 0.0)]);
    with(d)
}

/// R2C-02: a dormer stored with its front 0.3 m before the eave is moved along
/// it and nearer, and no further out.
#[test]
fn a_stored_dormer_before_the_eave_moves_along_it_and_nearer() {
    let stored = before_the_eave(5.0, -0.3, 1.6);
    for (x, y, w, ok) in [
        (5.01, -0.3, 1.6, true),
        (9.0, -0.3, 1.6, true),
        (5.0, -0.29, 1.6, true),
        (5.5, -0.1, 1.6, true),
        (5.0, 0.0, 1.6, true),
        (5.0, -0.3, 1.2, true),
        (5.0, -0.302, 1.6, false),
        (5.0, -0.31, 1.6, false),
        (5.0, -0.31, 1.0, false),
        (5.0, -0.3, 1.7, false),
        // Past the verge too, and wholly beside the house.
        (12.9, -0.3, 1.6, false),
        (13.5, -0.1, 1.6, false),
        (20.0, -0.3, 1.6, false),
    ] {
        let why = refusal(&stored, &before_the_eave(x, y, w));
        assert_eq!(why.is_none(), ok, "{x}, {y}, {w} wide: {why:?}");
        assert!(why.is_none_or(|w| w.starts_with("object_off_roof: dormer 0")));
    }
    // A new one there and a copy of it stay refused.
    refused_as(&house(), &stored, "object_off_roof: dormer 0");
    let mut two = stored.clone();
    two.dormers.extend(before_the_eave(9.0, -0.3, 1.6).dormers);
    refused_as(&stored, &two, "object_off_roof: dormer 1");
    // Moved so that it names no wall any more the calculation would leave it
    // out with all its roof.
    let mut unnamed = before_the_eave(5.01, -0.3, 1.6);
    unnamed.dormers[0].host_wall = None;
    refused_as(&stored, &unnamed, "object_off_roof: dormer 0");
    // One within the 2 cm stays within them.
    let near = before_the_eave(5.0, -0.015, 1.6);
    let out = before_the_eave(5.0, -0.025, 1.6);
    refused_as(&near, &out, "object_off_roof: dormer 0");
}

/// R2C-02: on a turned house the rounding of a move along the eave is no way
/// out.
#[test]
fn a_stored_dormer_moves_along_the_eave_of_a_turned_house() {
    for deg in [7.0, 33.0, -12.34] {
        let mut stored = before_the_eave(5.0, -0.3, 1.6);
        let centre = Point2::new(0.0, 0.0);
        let turn = PlanMap::Rotate { centre, deg };
        transform_part(&mut stored, 0, turn, 0);
        // Before the walls it is not taken along.
        let it = ItemRef {
            kind: ItemKind::Dormer,
            index: 0,
        };
        transform_items(&mut stored, &[it], turn, 0).unwrap();
        // The wall it names stays named.
        let wall = [0, 1].map(|i| stored.parts[0].edges[i].start);
        stored.dormers[0].host_wall = Some(wall);
        let (sin, cos) = f64::to_radians(deg).sin_cos();
        let moved = |along: f64, out: f64| {
            let mut p = stored.clone();
            let mm = |v: f64| (v * 1000.0).round() / 1000.0;
            let by = PlanMap::Move {
                dx: mm(along * cos + out * sin),
                dy: mm(along * sin - out * cos),
            };
            transform_items(&mut p, &[it], by, 0).unwrap();
            p.dormers[0].host_wall = Some(wall);
            p
        };
        for i in 1..=20 {
            let along = 0.04 * f64::from(i);
            assert_eq!(refusal(&stored, &moved(along, 0.0)), None, "{deg}, {along}");
        }
        assert_eq!(refusal(&stored, &moved(0.0, -0.1)), None, "{deg}");
        refused_as(&stored, &moved(0.4, 0.003), "object_off_roof: dormer 0");
    }
}

/// R2C-02: a dormer that stood on an overhang which was then taken away.
#[test]
fn a_dormer_on_an_overhang_taken_away_moves_along_and_nearer() {
    let at = |x: f64, y: f64, overhang: f64| {
        let mut p = with(turned(x, y, 0.0, DormerKind::Gable));
        p.parts[0]
            .edges
            .iter_mut()
            .for_each(|e| e.overhang = overhang);
        p
    };
    assert_eq!(refusal(&at(5.0, -0.3, 0.5), &at(5.0, -0.3, 0.0)), None);
    let stored = at(5.0, -0.3, 0.0);
    for (x, y, ok) in [
        (5.01, -0.3, true),
        (5.0, -0.2, true),
        (5.0, 0.0, true),
        (5.0, -0.31, false),
        (12.9, -0.3, false),
    ] {
        let why = refusal(&stored, &at(x, y, 0.0));
        assert_eq!(why.is_none(), ok, "{x}, {y}: {why:?}");
    }
}

/// R2A-04 with CUT-06: a stored side of 4 cm may be moved, turned and made
/// larger, smaller only by the millimetre its corners round to; a sound object
/// beside it is judged by its own size.
#[test]
fn a_stored_thin_object_gets_no_thinner_and_lets_no_other_be() {
    use tectora_core::edit::probe::chimney_from_rect;
    let rect = |x: f64, w: f64, deg: f64| chimney_from_rect(x, 1.0, w, 0.5, deg, 9.0);
    let stored = with_chimneys(&[rect(3.0, 0.04, 0.0), rect(6.0, 0.05, 0.0)]);
    for (first, ok) in [
        (rect(4.0, 0.04, 0.0), true),
        (rect(4.0, 0.04, 33.0), true),
        (rect(3.0, 0.045, 0.0), true),
        (rect(3.0, 0.039, 0.0), true),
        (rect(3.0, 0.037, 0.0), false),
    ] {
        let after = with_chimneys(&[first, rect(6.0, 0.05, 0.0)]);
        if ok {
            good_everywhere(&stored, &after);
        } else {
            bad_everywhere(&stored, &after, "object_too_small", "chimney 0");
        }
    }
    for w in [0.045, 0.04] {
        let after = with_chimneys(&[rect(3.0, 0.04, 0.0), rect(6.0, w, 0.0)]);
        bad_everywhere(&stored, &after, "object_too_small", "chimney 1");
    }
}

/// R2C-02, D-1: a dormer stored 0.3 m before the eave with an end on the line of
/// a verge, or a hair beside it: on a house turned any way it goes nearer and
/// never out. A line from that end back to the roof may meet the verge itself,
/// metres up.
#[test]
fn a_dormer_before_the_eave_at_a_verge_goes_nearer_and_not_out() {
    let it = ItemRef {
        kind: ItemKind::Dormer,
        index: 0,
    };
    // Straight, and turned with one end farther from the eave.
    for (deg, front) in [0.0, 7.0, 33.0, 45.0, 123.0, 137.3, -12.34]
        .into_iter()
        .flat_map(|deg| [(deg, 0.0), (deg, 20.0), (deg, -20.0)])
    {
        let width = 1.6 * f64::to_radians(front).cos();
        for x in [0.0, 14.0 - width] {
            for off in [0.0, 0.001, -0.001, 0.003, -0.003] {
                // Its nearest end 0.3 m before the eave.
                let y = -0.3 - 1.6 * f64::to_radians(front).sin().max(0.0);
                let mut stored = with(turned(x + off, y, front, DormerKind::Gable));
                let centre = Point2::new(0.0, 0.0);
                let turn = PlanMap::Rotate { centre, deg };
                transform_part(&mut stored, 0, turn, 0);
                transform_items(&mut stored, &[it], turn, 0).unwrap();
                let (sin, cos) = f64::to_radians(deg).sin_cos();
                let case = format!("{deg}, front {front} at {x} {off:+}");
                for out in [0.01, 0.1, 0.5, 1.0, 2.0, 4.0, 8.0, -0.01, -0.1, -0.25] {
                    let mut p = stored.clone();
                    let mm = |v: f64| (v * 1000.0).round() / 1000.0;
                    let by = PlanMap::Move {
                        dx: mm(out * sin),
                        dy: mm(-out * cos),
                    };
                    transform_items(&mut p, &[it], by, 0).unwrap();
                    let why = refusal(&stored, &p);
                    assert_eq!(why.is_none(), out < 0.0, "{case}, out {out}: {why:?}");
                }
            }
        }
    }
}

/// R2C-02: an end that comes back from past the verge is nearer to the corner of
/// the roof, which makes up for no way out of the front.
#[test]
fn a_dormer_past_the_verge_and_before_the_eave_comes_back_without_going_out() {
    let at = |x: f64, y: f64| with(turned(x, y, 0.0, DormerKind::Gable));
    for (x, back) in [(12.8, -1.0), (-0.4, 1.0)] {
        let stored = at(x, -0.3);
        for (along, y, ok) in [
            (0.3, -0.3, true),
            (0.3, -0.2, true),
            (0.0, -0.29, true),
            (0.3, -0.31, false),
            (0.3, -0.4, false),
            (3.0, -0.4, false),
            (-0.1, -0.3, false),
            (-0.1, -0.1, false),
        ] {
            let why = refusal(&stored, &at(x + along * back, y));
            assert_eq!(why.is_none(), ok, "{x}, {along} along, {y}: {why:?}");
        }
    }
}
