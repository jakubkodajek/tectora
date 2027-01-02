//! An AI's change waits while the user mirrors, turns, copies or deletes
//! buildings: walls and buildings are told by where they stand, never by their
//! number in the list (`DATA-002`, ADR-0007 R3; hunt 2026-12-31 WR-01, WR-02).

use super::*;
use crate::edit::transform::{PlanMap, delete_part, transform_part};
use crate::geom::Point2;

/// The pitch the AI sets.
const AI: f64 = 60.0;

fn mirror(deg: f64) -> PlanMap {
    let centre = Point2::new(6.0, 4.0);
    PlanMap::Mirror { centre, deg }
}

/// A job the user accepted: `design`, then the AI's change by `change`.
fn waiting(store: &Store, design: &Project, change: impl FnOnce(&mut Project)) -> String {
    let id = store.save_as(None, design, USER_ACTOR, "Made").unwrap();
    let mut p = store.load(&id).unwrap();
    change(&mut p);
    store
        .save_as(Some(id.clone()), &p, "claude", "AI change")
        .unwrap();
    assert!(store.pending_review(&id).unwrap().is_some());
    id
}

/// The editor's own save, without a log entry.
fn user(store: &Store, id: &str, edit: impl FnOnce(&mut Project)) -> Project {
    let mut p = store.load(id).unwrap();
    edit(&mut p);
    store.save(Some(id.to_string()), &p).unwrap();
    p
}

fn set_pitch(p: &mut Project, part: usize, walls: &[usize], pitch: f64) {
    for &i in walls {
        p.parts[part].edges[i].pitch_deg = pitch;
    }
}

fn hip() -> Project {
    examples::find("hip").unwrap().project()
}

/// The hip roof with a second building `B` beside it.
fn two_houses() -> Project {
    let mut p = hip();
    let mut b = p.parts[0].clone();
    b.name = "B".into();
    for e in &mut b.edges {
        e.start.x = e.start.x * 0.75 + 30.0;
    }
    p.parts.push(b);
    p
}

fn last(store: &Store, id: &str) -> Result<RevertedChanges, StoreError> {
    store.revert_last_reported(id, USER_ACTOR, None, None)
}

fn all(store: &Store, id: &str) -> Result<RevertedChanges, StoreError> {
    let since = store.pending_review(id)?.expect("open").since_ts_ms;
    store.revert_review(id, since, USER_ACTOR, None)
}

type Revert = fn(&Store, &str) -> Result<RevertedChanges, StoreError>;
const REVERTS: [(&str, Revert); 2] = [("last", last), ("all", all)];

/// The user moves the whole building by `map`; the review stays open and both
/// reverts take the AI's pitch out of the wall that has it now.
fn reverted_where_it_went(map: PlanMap, walls: &[usize]) {
    let design = hip();
    for (name, revert) in REVERTS {
        let store = temp_store("moved");
        let what = format!("{map:?} {walls:?} {name}");
        let id = waiting(&store, &design, |p| set_pitch(p, 0, walls, AI));
        user(&store, &id, |p| {
            transform_part(p, 0, map, 0);
        });
        assert!(store.pending_review(&id).unwrap().is_some(), "{what}");
        let r = revert(&store, &id).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!((r.undone, r.undone_ai), (1, 1), "{what}");
        let mut want = design.clone();
        transform_part(&mut want, 0, map, 0);
        let now = store.load(&id).unwrap();
        assert_eq!(now.parts, want.parts, "{what}");
        assert!(store.pending_review(&id).unwrap().is_none(), "{what}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

#[test]
fn an_ai_pitch_is_reverted_on_the_wall_it_went_to_when_the_user_mirrors() {
    for deg in [0.0, 90.0, 30.0] {
        for walls in [&[0][..], &[1], &[2], &[3], &[0, 2], &[1, 3], &[0, 1]] {
            reverted_where_it_went(mirror(deg), walls);
        }
    }
}

#[test]
fn an_ai_pitch_is_reverted_on_the_wall_it_went_to_when_the_user_turns_or_moves() {
    let centre = Point2::new(6.0, 4.0);
    for map in [
        PlanMap::Rotate { centre, deg: 180.0 },
        PlanMap::Rotate { centre, deg: 90.0 },
        PlanMap::Rotate { centre, deg: 33.0 },
        PlanMap::Move { dx: 12.0, dy: 0.0 },
    ] {
        for walls in [&[0][..], &[1], &[1, 3]] {
            reverted_where_it_went(map, walls);
        }
    }
}

#[test]
fn a_change_of_all_walls_alike_is_reverted_after_a_mirror_or_a_turn() {
    let centre = Point2::new(6.0, 4.0);
    for map in [
        mirror(0.0),
        mirror(90.0),
        PlanMap::Rotate { centre, deg: 90.0 },
        PlanMap::Rotate { centre, deg: 180.0 },
    ] {
        reverted_where_it_went(map, &[0, 1, 2, 3]);
    }
}

/// The AI makes a roof even, so nothing tells which wall was the odd one
/// once the user mirrored the building: it is asked, never guessed.
#[test]
fn a_revert_that_cannot_tell_the_wall_is_refused_and_saves_nothing() {
    let mut design = hip();
    set_pitch(&mut design, 0, &[1], AI);
    for (name, revert) in REVERTS {
        let store = temp_store("unclear");
        let id = waiting(&store, &design, |p| set_pitch(p, 0, &[1], 35.0));
        let now = user(&store, &id, |p| {
            transform_part(p, 0, mirror(90.0), 0);
        });
        let log = store.activity(&id).unwrap().len();
        assert_eq!(
            revert(&store, &id).unwrap_err().code(),
            "revert_conflict",
            "{name}"
        );
        assert_eq!(store.load(&id).unwrap(), now, "{name}");
        assert_eq!(store.activity(&id).unwrap().len(), log, "{name}");
        assert!(store.pending_review(&id).unwrap().is_some(), "{name}");
        // Mirrored back, it is as before and is reverted.
        user(&store, &id, |p| {
            transform_part(p, 0, mirror(90.0), 0);
        });
        revert(&store, &id).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(store.load(&id).unwrap().parts, design.parts, "{name}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

#[test]
fn a_revert_after_the_changed_building_was_copied_and_another_deleted_is_refused() {
    // In two saves of the editor and in one.
    for in_one in [false, true] {
        for (name, revert) in REVERTS {
            let store = temp_store("copied");
            let id = waiting(&store, &two_houses(), |p| {
                set_pitch(p, 1, &[0, 1, 2, 3], 45.0);
            });
            let copy = |p: &mut Project| {
                transform_part(p, 1, PlanMap::Move { dx: 20.0, dy: 0.0 }, 1);
            };
            let delete = |p: &mut Project| {
                delete_part(p, 0).unwrap();
            };
            if in_one {
                user(&store, &id, |p| {
                    copy(p);
                    delete(p);
                });
            } else {
                user(&store, &id, copy);
                user(&store, &id, delete);
            }
            let now = store.load(&id).unwrap();
            assert_eq!(now.parts.len(), 2);
            let r = revert(&store, &id);
            assert_eq!(r.unwrap_err().code(), "revert_conflict", "{name} {in_one}");
            assert_eq!(store.load(&id).unwrap(), now, "{name} {in_one}");
            assert!(store.pending_review(&id).unwrap().is_some());
            let _ = fs::remove_dir_all(&store.dir);
        }
    }
}

/// The user puts another building in the place the AI's one had in the list.
#[test]
fn a_revert_never_reaches_a_building_drawn_in_place_of_the_changed_one() {
    let store = temp_store("replaced");
    let id = waiting(&store, &two_houses(), |p| {
        set_pitch(p, 1, &[0, 1, 2, 3], 45.0);
    });
    let now = user(&store, &id, |p| {
        let mut new = p.parts[0].clone();
        new.name = "Garage".into();
        for e in &mut new.edges {
            e.start = Point2::new(e.start.x * 0.4 + 50.0, e.start.y * 0.5 + 30.0);
            e.pitch_deg = 45.0;
        }
        p.parts[1] = new;
    });
    assert_eq!(last(&store, &id).unwrap_err().code(), "revert_conflict");
    assert_eq!(all(&store, &id).unwrap_err().code(), "revert_conflict");
    assert_eq!(store.load(&id).unwrap(), now);
    let _ = fs::remove_dir_all(&store.dir);
}

/// The same for a roof window: one deleted, another put in.
#[test]
fn a_revert_never_reaches_a_window_that_took_the_number_of_the_changed_one() {
    let window = |x: f64, width: f64| crate::model::RoofWindow {
        x,
        y: 1.0,
        width,
        height: 0.9,
    };
    let mut design = hip();
    design.windows = vec![window(4.0, 0.6), window(6.0, 0.6)];
    let store = temp_store("window");
    let id = waiting(&store, &design, |p| p.windows[1].width = 0.8);
    let now = user(&store, &id, |p| {
        p.windows.remove(0);
        p.windows.push(window(8.0, 0.8));
    });
    assert_eq!(last(&store, &id).unwrap_err().code(), "revert_conflict");
    assert_eq!(all(&store, &id).unwrap_err().code(), "revert_conflict");
    assert_eq!(store.load(&id).unwrap(), now);
    let _ = fs::remove_dir_all(&store.dir);
}

/// The user's own edit of the AI's value is remembered on its wall through
/// a mirror and through the delete of another building: Revert all never
/// takes it.
#[test]
fn an_edit_of_an_ai_value_stays_remembered_when_its_wall_changes_its_number() {
    // Over one axis the wall changes its side, over the other it stays: then
    // the walls alike are not told apart, and need not be.
    for deg in [90.0, 0.0] {
        let store = temp_store("remembered");
        let id = waiting(&store, &hip(), |p| set_pitch(p, 0, &[1], 45.0));
        user(&store, &id, |p| set_pitch(p, 0, &[1], 40.0));
        user(&store, &id, |p| {
            transform_part(p, 0, mirror(deg), 0);
        });
        user(&store, &id, |p| p.notes = "mine".into());
        assert_eq!(all(&store, &id).unwrap_err().code(), "revert_conflict");
        // The AI's value typed back on the wall where it is now ends it.
        let at = (store.load(&id).unwrap().parts[0].edges.iter())
            .position(|e| e.pitch_deg == 40.0)
            .unwrap();
        user(&store, &id, |p| set_pitch(p, 0, &[at], 45.0));
        let r = all(&store, &id).unwrap();
        assert!(r.project.parts[0].edges.iter().all(|e| e.pitch_deg < 40.0));
        let _ = fs::remove_dir_all(&store.dir);
    }

    // `C` takes the number of `B` with the AI's very value, then `Main` comes
    // back.
    let store = temp_store("remembered-parts");
    let mut design = two_houses();
    let mut c = design.parts[1].clone();
    c.name = "C".into();
    for e in &mut c.edges {
        e.start.x += 20.0;
        e.pitch_deg = 45.0;
    }
    design.parts.push(c);
    let id = waiting(&store, &design, |p| set_pitch(p, 1, &[0], 45.0));
    user(&store, &id, |p| set_pitch(p, 1, &[0], 40.0));
    let main = store.load(&id).unwrap().parts[0].clone();
    user(&store, &id, |p| {
        delete_part(p, 0).unwrap();
    });
    user(&store, &id, |p| p.parts.insert(0, main));
    assert_eq!(all(&store, &id).unwrap_err().code(), "revert_conflict");
    let _ = fs::remove_dir_all(&store.dir);
}

/// The AI mirrors the building over the user's own edit of an AI value: the
/// remembered place is no longer that wall's number.
#[test]
fn an_edit_of_an_ai_value_stays_remembered_when_the_ai_mirrors() {
    let store = temp_store("ai-mirror");
    let id = waiting(&store, &hip(), |p| set_pitch(p, 0, &[1], 45.0));
    user(&store, &id, |p| set_pitch(p, 0, &[1], 40.0));
    let mut p = store.load(&id).unwrap();
    transform_part(&mut p, 0, mirror(90.0), 0);
    store
        .save_as(Some(id.clone()), &p, "claude", "Mirrored")
        .unwrap();
    user(&store, &id, |p| p.notes = "mine".into());
    assert_eq!(all(&store, &id).unwrap_err().code(), "revert_conflict");
    let _ = fs::remove_dir_all(&store.dir);
}

/// The AI's mirror is taken back under an edit of the user made since: the
/// edit stays on its wall.
#[test]
fn a_mirror_of_the_ai_is_reverted_under_an_edit_of_the_user() {
    for (name, revert) in REVERTS {
        let store = temp_store("mirror-back");
        let mut design = hip();
        set_pitch(&mut design, 0, &[1], 50.0);
        let id = waiting(&store, &design, |p| {
            transform_part(p, 0, mirror(90.0), 0);
        });
        // Wall 0 of the design is wall 3 now.
        user(&store, &id, |p| p.parts[0].edges[3].overhang = 0.9);
        revert(&store, &id).unwrap_or_else(|e| panic!("{name}: {e}"));
        let mut want = design.clone();
        want.parts[0].edges[0].overhang = 0.9;
        assert_eq!(store.load(&id).unwrap().parts, want.parts, "{name}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// A house that is the same from every side, only moved, is never in doubt
/// (A-R1).
#[test]
fn a_symmetric_house_that_was_only_moved_is_always_reverted() {
    let mut design = hip();
    for e in &mut design.parts[0].edges {
        e.start.x = e.start.x.min(8.0);
    }
    let mut gable = design.clone();
    set_pitch(&mut gable, 0, &[1, 3], 90.0);
    let changes: [(&Project, &[usize], f64); 4] = [
        (&design, &[0], AI),
        (&design, &[3], AI),
        (&design, &[0, 1, 2, 3], AI),
        // A gable house made a hip: the AI's roof is alike on every side.
        (&gable, &[1, 3], 35.0),
    ];
    for (design, walls, pitch) in changes {
        for (dx, dy) in [(0.5, 0.0), (8.0, 0.0), (-3.0, 11.0)] {
            for (name, revert) in REVERTS {
                let store = temp_store("symmetric");
                let id = waiting(&store, design, |p| set_pitch(p, 0, walls, pitch));
                user(&store, &id, |p| {
                    transform_part(p, 0, PlanMap::Move { dx, dy }, 0);
                });
                let r = revert(&store, &id).unwrap_or_else(|e| panic!("{walls:?} {name}: {e}"));
                let mut want = design.clone();
                transform_part(&mut want, 0, PlanMap::Move { dx, dy }, 0);
                assert_eq!(r.project.parts, want.parts, "{walls:?} {name}");
                assert_eq!(r.undone, 1);
                let _ = fs::remove_dir_all(&store.dir);
            }
        }
    }
}

type Corners = &'static [(f64, f64)];

/// A roof of one building with these corners, every wall alike.
fn outline(corners: Corners) -> Project {
    let mut p = hip();
    let wall = p.parts[0].edges[0].clone();
    p.parts[0].edges = (corners.iter())
        .map(|&(x, y)| crate::model::EdgeDef {
            start: Point2::new(x, y),
            ..wall.clone()
        })
        .collect();
    p
}

/// The corners the user has instead, each wall that begins at a corner of
/// before with the pitch it had there.
fn redraw(p: &mut Project, corners: Corners) {
    let old = p.parts[0].edges.clone();
    let mut last = old[old.len() - 1].clone();
    p.parts[0].edges = (corners.iter())
        .map(|&(x, y)| {
            let start = Point2::new(x, y);
            // A wall that was split has the pitch of the one before it.
            let was = old.iter().find(|e| e.start == start).unwrap_or(&last);
            last = crate::model::EdgeDef {
                start,
                ..was.clone()
            };
            last.clone()
        })
        .collect();
}

/// Corners deleted and put in, so that there are as many as before and most
/// stand where they stood, but not under their old numbers (review CODE-002).
#[test]
fn a_corner_deleted_and_another_put_in_never_hides_the_ais_wall() {
    const L: Corners = &[
        (0., 0.),
        (6., -0.5),
        (14., 0.),
        (14., 7.),
        (7., 7.),
        (7., 12.),
        (0., 12.),
    ];
    // The number of the AI's wall and what the user makes of the corners.
    let table: [(usize, Corners); 5] = [
        // The corner before the AI's wall goes, one two walls on is put in.
        (
            2,
            &[
                (0., 0.),
                (14., 0.),
                (14., 7.),
                (10., 7.),
                (7., 7.),
                (7., 12.),
                (0., 12.),
            ],
        ),
        (
            3,
            &[
                (0., 0.),
                (14., 0.),
                (14., 7.),
                (7., 7.),
                (7., 10.),
                (7., 12.),
                (0., 12.),
            ],
        ),
        // Put in before the AI's wall, one behind it goes.
        (
            2,
            &[
                (0., 0.),
                (3., 0.),
                (6., -0.5),
                (14., 0.),
                (14., 7.),
                (7., 12.),
                (0., 12.),
            ],
        ),
        (
            4,
            &[
                (0., 0.),
                (6., -0.5),
                (14., 0.),
                (14., 4.),
                (14., 7.),
                (7., 7.),
                (0., 12.),
            ],
        ),
        // Two go, two are put in.
        (
            3,
            &[
                (0., 0.),
                (14., 7.),
                (7., 7.),
                (7., 9.),
                (7., 11.),
                (7., 12.),
                (0., 12.),
            ],
        ),
    ];
    let design = outline(L);
    for (wall, corners) in table {
        let at = Point2::new(L[wall].0, L[wall].1);
        for (name, revert) in REVERTS {
            for moved in [false, true] {
                let what = format!("wall {wall}, {corners:?}, {name}, moved {moved}");
                let store = temp_store("corners");
                let id = waiting(&store, &design, |p| set_pitch(p, 0, &[wall], AI));
                let now = user(&store, &id, |p| {
                    redraw(p, corners);
                    if moved {
                        let centre = Point2::new(3.0, 9.0);
                        transform_part(p, 0, PlanMap::Rotate { centre, deg: 33.0 }, 0);
                    }
                });
                let kept = |p: &Project| {
                    p.parts[0]
                        .edges
                        .iter()
                        .filter(|e| e.pitch_deg == AI)
                        .count()
                };
                assert!(corners.contains(&(at.x, at.y)) && kept(&now) > 0, "{what}");
                assert!(
                    store.pending_review(&id).unwrap().is_some(),
                    "{what}: closed"
                );
                match revert(&store, &id) {
                    Ok(r) => {
                        assert_eq!(kept(&r.project), 0, "{what}: undone {}", r.undone);
                        let mut want = now;
                        want.parts[0]
                            .edges
                            .iter_mut()
                            .for_each(|e| e.pitch_deg = 35.0);
                        assert_eq!(r.project.parts, want.parts, "{what}");
                    }
                    Err(e) => {
                        assert_eq!(e.code(), "revert_conflict", "{what}");
                        assert_eq!(store.load(&id).unwrap(), now, "{what}");
                    }
                }
                let _ = fs::remove_dir_all(&store.dir);
            }
        }
    }
}

/// The same where the deleted corner is the first of the list, which then
/// begins at another one.
#[test]
fn a_wall_of_the_ai_split_over_the_start_of_the_list_is_never_reverted_by_half() {
    for (name, revert) in REVERTS {
        let store = temp_store("half-start");
        let id = waiting(&store, &hip(), |p| set_pitch(p, 0, &[3], AI));
        let now = user(&store, &id, |p| {
            let walls = &mut p.parts[0].edges;
            walls.remove(0);
            let mut new = walls[2].clone();
            new.start = Point2::new(5.445, 3.168);
            walls.push(new);
        });
        assert!(store.pending_review(&id).unwrap().is_some(), "{name}");
        let r = revert(&store, &id);
        assert_eq!(r.unwrap_err().code(), "revert_conflict", "{name}");
        assert_eq!(store.load(&id).unwrap(), now, "{name}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// The AI makes every wall alike, the user mirrors the house on a diagonal, or
/// turns it and mirrors it upright: its walls run the same ways by number as
/// before, but every one is another wall (A-R3).
#[test]
fn a_house_mirrored_on_a_diagonal_never_gets_its_pitches_on_the_wrong_walls() {
    const RECT: Corners = &[(0., 0.), (12., 0.), (12., 8.), (0., 8.)];
    const HALL: Corners = &[(0., 0.), (30., 0.), (30., 15.), (0., 15.)];
    const L: Corners = &[
        (0., 0.),
        (14., 0.),
        (14., 7.),
        (7., 7.),
        (7., 12.),
        (0., 12.),
    ];
    let centre = Point2::new(6.0, 4.0);
    let turn = PlanMap::Rotate { centre, deg: 90.0 };
    let ways: [&[PlanMap]; 4] = [
        &[mirror(45.0)],
        &[mirror(135.0)],
        &[turn, mirror(90.0)],
        &[turn, mirror(0.0)],
    ];
    for corners in [RECT, HALL, L] {
        let mut design = outline(corners);
        for (i, e) in design.parts[0].edges.iter_mut().enumerate() {
            e.pitch_deg = [35.0, 90.0][i % 2];
        }
        let n = corners.len();
        for maps in ways {
            for (name, revert) in REVERTS {
                let what = format!("{corners:?} {maps:?} {name}");
                let store = temp_store("diagonal");
                let id = waiting(&store, &design, |p| {
                    (0..n).for_each(|i| set_pitch(p, 0, &[i], 40.0));
                });
                let mut want = design.clone();
                for map in maps {
                    transform_part(&mut want, 0, *map, 0);
                    user(&store, &id, |p| {
                        transform_part(p, 0, *map, 0);
                    });
                }
                let now = store.load(&id).unwrap();
                assert!(store.pending_review(&id).unwrap().is_some(), "{what}");
                match revert(&store, &id) {
                    Ok(r) => assert_eq!(r.project.parts, want.parts, "{what}"),
                    Err(e) => {
                        assert_eq!(e.code(), "revert_conflict", "{what}");
                        assert_eq!(store.load(&id).unwrap(), now, "{what}");
                    }
                }
                let _ = fs::remove_dir_all(&store.dir);
            }
        }
    }
}

/// The AI makes every wall of an even house alike, the user drags one corner or
/// one wall: most corners stand with their numbers, so the walls are known
/// although a mirror and a drag would explain the corners as well.
#[test]
fn an_even_house_with_one_corner_dragged_is_reverted_on_the_right_walls() {
    const SQUARE: Corners = &[(0., 0.), (8., 0.), (8., 8.), (0., 8.)];
    const L: Corners = &[
        (0., 0.),
        (12., 0.),
        (12., 5.),
        (5., 5.),
        (5., 12.),
        (0., 12.),
    ];
    let drag = |p: &mut Project, corners: &[usize], (x, y): (f64, f64)| {
        for &i in corners {
            let at = &mut p.parts[0].edges[i].start;
            *at = Point2::new(at.x + x, at.y + y);
        }
    };
    for corners in [SQUARE, L] {
        let n = corners.len();
        let mut drags = Vec::new();
        for i in 0..n {
            for by in [0.2, 1.0, 3.0] {
                for (x, y) in [(1.0, 0.0), (0.0, -1.0), (-0.6, 0.8)] {
                    drags.push((vec![i], (x * by, y * by)));
                }
            }
            // A wall moved out, square to where it runs: the other four of the
            // L's corners stand.
            if n == 6 {
                let ((ax, ay), (bx, by)) = (corners[i], corners[(i + 1) % n]);
                let long = (bx - ax).hypot(by - ay);
                let out = ((by - ay) / long, (ax - bx) / long);
                drags.push((vec![i, (i + 1) % n], out));
            }
        }
        // Every wall another pitch, and one odd wall the AI evens.
        for odd in [None, Some(0), Some(n - 1)] {
            let mut design = outline(corners);
            for (i, e) in design.parts[0].edges.iter_mut().enumerate() {
                e.pitch_deg = match odd {
                    None => 30.0 + i as f64,
                    Some(odd) if odd == i => 60.0,
                    Some(_) => 40.0,
                };
            }
            for (moved, by) in &drags {
                for (name, revert) in REVERTS {
                    let what = format!("{n} corners, odd {odd:?}, {moved:?} by {by:?}, {name}");
                    let store = temp_store("dragged");
                    let id = waiting(&store, &design, |p| {
                        (0..n).for_each(|i| set_pitch(p, 0, &[i], 40.0));
                    });
                    user(&store, &id, |p| drag(p, moved, *by));
                    let mut want = design.clone();
                    drag(&mut want, moved, *by);
                    let r = revert(&store, &id).unwrap_or_else(|e| panic!("{what}: {e}"));
                    assert_eq!(r.project.parts, want.parts, "{what}");
                    let _ = fs::remove_dir_all(&store.dir);
                }
            }
        }
    }
}

/// A square mirrored over its own middle may as well have been turned: the one
/// wall the AI made like the others is not told from them.
#[test]
fn a_mirrored_square_whose_walls_became_alike_is_refused() {
    let mut design = hip();
    for e in &mut design.parts[0].edges {
        e.start.x = e.start.x.min(8.0);
    }
    set_pitch(&mut design, 0, &[1], AI);
    let centre = Point2::new(4.0, 4.0);
    for (name, revert) in REVERTS {
        let store = temp_store("square");
        let id = waiting(&store, &design, |p| set_pitch(p, 0, &[1], 35.0));
        let now = user(&store, &id, |p| {
            transform_part(p, 0, PlanMap::Mirror { centre, deg: 90.0 }, 0);
        });
        let r = revert(&store, &id);
        assert_eq!(r.unwrap_err().code(), "revert_conflict", "{name}");
        assert_eq!(store.load(&id).unwrap(), now, "{name}");
        assert!(store.pending_review(&id).unwrap().is_some(), "{name}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// The AI's wall loses its end corner and is split at a new one off its line:
/// both halves have the AI's pitch, and never only one of them is reverted.
#[test]
fn a_wall_of_the_ai_split_at_a_new_corner_is_never_reverted_by_half() {
    for (name, revert) in REVERTS {
        let store = temp_store("half");
        let id = waiting(&store, &hip(), |p| set_pitch(p, 0, &[0], AI));
        let now = user(&store, &id, |p| {
            let walls = &mut p.parts[0].edges;
            walls[1].start = Point2::new(6.555, 3.168);
            walls[1].pitch_deg = AI;
        });
        let r = revert(&store, &id);
        assert_eq!(r.unwrap_err().code(), "revert_conflict", "{name}");
        assert_eq!(store.load(&id).unwrap(), now, "{name}");
        let _ = fs::remove_dir_all(&store.dir);
    }
}

/// Every pair of an AI's change and a few edits of the user: a revert that
/// says it undid something changed the job, in what the log entry names and in
/// nothing else, or it is refused and the job is as it was; and no review
/// closes while the AI's value stands.
#[test]
fn a_revert_that_says_it_undid_a_change_changed_that_and_nothing_else() {
    type Edit = (&'static str, fn(&mut Project));
    const EDITS: [Edit; 15] = [
        ("mirror 0", |p| {
            transform_part(p, 0, mirror(0.0), 0);
        }),
        ("mirror 90", |p| {
            transform_part(p, 0, mirror(90.0), 0);
        }),
        ("mirror on a diagonal", |p| {
            transform_part(p, 0, mirror(45.0), 0);
        }),
        ("turn 90 then mirror", |p| {
            let centre = Point2::new(6.0, 4.0);
            transform_part(p, 0, PlanMap::Rotate { centre, deg: 90.0 }, 0);
            transform_part(p, 0, mirror(90.0), 0);
        }),
        ("turn", |p| {
            let centre = Point2::new(6.0, 4.0);
            transform_part(p, 0, PlanMap::Rotate { centre, deg: 90.0 }, 0);
        }),
        ("move the last", |p| {
            let i = p.parts.len() - 1;
            transform_part(p, i, PlanMap::Move { dx: 0.0, dy: 25.0 }, 0);
        }),
        ("copy the last", |p| {
            let i = p.parts.len() - 1;
            transform_part(p, i, PlanMap::Move { dx: 20.0, dy: 0.0 }, 1);
        }),
        ("delete the first", |p| {
            delete_part(p, 0).unwrap();
        }),
        ("delete the last", |p| {
            let i = p.parts.len() - 1;
            delete_part(p, i).unwrap();
        }),
        ("swap", |p| p.parts.reverse()),
        ("overhang", |p| p.parts[0].edges[2].overhang += 0.1),
        ("split a wall alike", |p| {
            let walls = &mut p.parts[0].edges;
            let mut new = walls[1].clone();
            let to = walls[2].start;
            new.start = Point2::new((new.start.x + to.x) / 2.0, (new.start.y + to.y) / 2.0);
            walls.insert(2, new);
        }),
        ("add a corner", |p| {
            // In the middle of the last wall, as the editor splits it.
            let walls = &mut p.parts[0].edges;
            let mut new = walls[walls.len() - 1].clone();
            let to = walls[0].start;
            new.start = Point2::new((new.start.x + to.x) / 2.0, (new.start.y + to.y) / 2.0);
            new.pitch_deg = 44.0;
            walls.push(new);
        }),
        ("delete a corner", |p| {
            if p.parts[0].edges.len() > 3 {
                p.parts[0].edges.remove(2);
            }
        }),
        ("delete one, add one", |p| {
            let walls = &mut p.parts[0].edges;
            if walls.len() < 4 {
                return;
            }
            let (a, b) = (walls[2].start, walls[3].start);
            let mut new = walls[2].clone();
            new.start = Point2::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
            new.pitch_deg = 45.0;
            walls.insert(3, new);
            walls.remove(0);
        }),
    ];
    // The AI's pitch is one no other wall has, and the design's pitches are
    // set apart, so each wall is known by its own wherever it goes.
    let mut design = two_houses();
    for (i, part) in design.parts.iter_mut().enumerate() {
        for (k, e) in part.edges.iter_mut().enumerate() {
            e.pitch_deg = 30.0 + (4 * i + k) as f64;
        }
    }
    let ais: [(usize, &[usize]); 2] = [(0, &[1]), (1, &[0])];
    let (mut reverted, mut refused) = (0, 0);
    for (part, walls) in ais {
        let was = design.parts[part].edges[walls[0]].pitch_deg;
        for a in EDITS {
            for b in EDITS {
                for (name, revert) in REVERTS {
                    let store = temp_store("any");
                    let what = format!("{part} {walls:?}, {}, {}, {name}", a.0, b.0);
                    let id = waiting(&store, &design, |p| set_pitch(p, part, walls, AI));
                    for (edit, by) in [a, b] {
                        let left = store.load(&id).unwrap().parts.len();
                        if left > 1 || !edit.starts_with("delete") {
                            user(&store, &id, by);
                        }
                    }
                    let now = store.load(&id).unwrap();
                    let stands = |p: &Project| {
                        (p.parts.iter().flat_map(|p| &p.edges)).any(|e| e.pitch_deg == AI)
                    };
                    let open = store.pending_review(&id).unwrap().is_some();
                    assert!(open || !stands(&now), "{what}: closed");
                    if !open && name == "all" {
                        continue;
                    }
                    match revert(&store, &id) {
                        Ok(r) if r.undone > 0 && stands(&now) => {
                            // The AI's pitch is as before on its wall; a copy
                            // the user made is his.
                            let mut want = now.clone();
                            let own = want.parts.iter_mut().filter(|p| !p.name.ends_with(')'));
                            for e in own.flat_map(|p| &mut p.edges) {
                                if e.pitch_deg == AI {
                                    e.pitch_deg = was;
                                }
                            }
                            assert_ne!(want, now, "{what}");
                            assert_eq!(store.load(&id).unwrap().parts, want.parts, "{what}");
                            reverted += 1;
                        }
                        Ok(_) => assert_eq!(store.load(&id).unwrap(), now, "{what}"),
                        Err(e) => {
                            assert_eq!(e.code(), "revert_conflict", "{what}");
                            assert_eq!(store.load(&id).unwrap(), now, "{what}");
                            assert!(open, "{what}");
                            refused += 1;
                        }
                    }
                    let _ = fs::remove_dir_all(&store.dir);
                }
            }
        }
    }
    assert!(reverted > 50 && refused > 50, "{reverted} {refused}");
}
