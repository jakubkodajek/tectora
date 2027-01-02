//! Hunt 2026-12-31-whole-mcp, round 3, package outb: a reading from the
//! drawing follows its wall through the edits that renumber the walls
//! (PAR-014, OUTB-01, R2-JOB-02).

use tectora_core::commands::{self, ArcEdit};
use tectora_core::edit::evidence::{EvidenceInput, set_evidence};
use tectora_core::edit::follow::{Place, WallMap, Why, follow_walls, told};
use tectora_core::edit::outline::match_walls;
use tectora_core::edit::transform::{PlanMap, replace_outline};
use tectora_core::edit::{corners, plain_edge};
use tectora_core::geom::Point2;
use tectora_core::model::{Project, RoofPart};

type Xy = (f64, f64);

const L: &[Xy] = &[
    (0.0, 0.0),
    (14.0, 0.0),
    (14.0, 7.0),
    (6.0, 7.0),
    (6.0, 12.0),
    (0.0, 12.0),
];

/// A building whose walls are told apart by their pitch: 20, 21, …
fn building(points: &[Xy]) -> RoofPart {
    let wall =
        |(i, &(x, y)): (usize, &Xy)| plain_edge(Point2::new(x, y), 20.0 + i as f64, 3.0, 0.5);
    RoofPart::new("A", points.iter().enumerate().map(wall).collect())
}

/// For each wall of each building a reading of its pitch (id: 1 + 2 i) and of
/// its length (2 + 2 i).
fn job(parts: Vec<RoofPart>) -> Project {
    let mut p = Project::new("House");
    p.parts = parts;
    let mut readings = Vec::new();
    for (k, part) in p.parts.iter().enumerate() {
        for i in 0..part.edges.len() {
            let n = readings.len();
            for (id, kind, value) in [
                (n + 1, "pitch", part.edges[i].pitch_deg),
                (n + 2, "wall_length", long(part, i)),
            ] {
                readings.push(serde_json::json!({
                    "id": id, "kind": kind, "value": value, "part": k, "wall": i
                }));
            }
        }
    }
    let input = serde_json::json!({ "readings": readings });
    let input: EvidenceInput = serde_json::from_value(input).unwrap();
    set_evidence(&mut p, &input).unwrap();
    p
}

fn long(part: &RoofPart, i: usize) -> f64 {
    let next = part.edges[(i + 1) % part.edges.len()].start;
    part.edges[i].start.distance(next)
}

/// Every reading left has the value of the wall it names, and the ids of
/// those that are not left are `gone`.
fn holds(before: &Project, after: &Project, gone: &[u32], what: &str) {
    let readings = &after.evidence.as_ref().unwrap().readings;
    for r in readings {
        let part = &after.parts[r.part.unwrap()];
        let i = r.wall.unwrap();
        let is = match r.kind.code() {
            "pitch" => part.edges[i].pitch_deg,
            _ => long(part, i),
        };
        assert!((is - r.value).abs() < 0.02, "{what}: {r:?} is {is}");
    }
    let told = told(before, after, |_| Why::WallGone);
    let dropped: Vec<u32> = told.dropped.iter().map(|d| d.id).collect();
    assert_eq!(dropped, gone, "{what}");
}

/// The corners of `points` from corner `first`, the other way round if `back`.
fn listed(points: &[Xy], first: usize, back: bool) -> Vec<Xy> {
    let mut p = points.to_vec();
    p.rotate_left(first);
    if back {
        p.reverse();
    }
    p
}

/// The building stored counter-clockwise and clockwise, a corner put on each
/// of its walls, the outline given from each corner and either way round: the
/// reading goes where the definition went, and only the length of the wall
/// that was cut is taken out.
#[test]
fn a_reading_goes_to_the_wall_its_definition_went_to() {
    let n = L.len();
    for stored_back in [false, true] {
        let stored = listed(L, 0, stored_back);
        let before = job(vec![building(&stored)]);
        for cut in 0..n {
            let (a, b) = (stored[cut], stored[(cut + 1) % n]);
            for share in [0.3, 0.5, 0.7] {
                let on = (a.0 + share * (b.0 - a.0), a.1 + share * (b.1 - a.1));
                let mut points = stored.clone();
                points.insert(cut + 1, on);
                for first in 0..=n {
                    for back in [false, true] {
                        let mut new = building(&listed(&points, first, back));
                        new.normalize_ccw();
                        let fresh = plain_edge(Point2::new(0.0, 0.0), 60.0, 3.0, 0.5);
                        let old = &before.parts[0];
                        let found = match_walls(old, &mut new, &fresh);
                        let map = WallMap::of_outline(old, &new, &found);
                        let mut after = before.clone();
                        replace_outline(&mut after, 0, new, &map).unwrap();
                        let what = format!("{stored_back} {cut} {share} {first} {back}");
                        holds(&before, &after, &[2 * cut as u32 + 2], &what);
                        let r = &before.evidence.as_ref().unwrap().readings[2 * cut + 1];
                        assert_eq!(map.why(r), Why::WallCut, "{what}");
                    }
                }
            }
        }
    }
}

/// A corner put in, and each corner deleted or dropped on its neighbour.
#[test]
fn a_reading_follows_through_the_corner_edits() {
    let before = job(vec![building(L)]);
    for i in 0..L.len() {
        let (a, b) = (L[i], L[(i + 1) % L.len()]);
        let middle = Point2::new((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        let mut after = before.clone();
        let cut = corners::insert_corner(&mut after.parts[0].edges, i, middle).unwrap();
        follow_walls(&mut after, 0, &before.parts[0], &cut);
        holds(&before, &after, &[2 * i as u32 + 2], &format!("insert {i}"));
        // And out again: the wall behind the corner goes, which had no reading.
        let cut_up = after.clone();
        let gone = corners::without_corner(&after.parts[0].edges, i + 1);
        corners::delete_corner(&mut after.parts[0].edges, i + 1);
        follow_walls(&mut after, 0, &cut_up.parts[0], &gone);
        holds(&before, &after, &[2 * i as u32 + 2], &format!("delete {i}"));
        assert_eq!(after.parts, before.parts);
        // Both in one edit: the wall is as long as it was.
        let mut once = before.clone();
        once.parts = after.parts.clone();
        follow_walls(&mut once, 0, &before.parts[0], &cut.then(&gone));
        assert_eq!(once, before, "{i}");
    }
}

/// Every arc edit on every wall: what is left is right for its wall.
#[test]
fn a_reading_follows_through_every_arc_edit() {
    let before = job(vec![building(L)]);
    for index in 0..L.len() {
        let arc = |p: &Project, edit: ArcEdit| commands::arc_edit(p, 0, edit).unwrap();
        let pitches = |p: &Project, gone: usize, what: &str| {
            let left: Vec<_> = (p.evidence.as_ref().unwrap().readings.iter())
                .filter(|r| r.kind.code() == "pitch")
                .collect();
            assert_eq!(left.len(), L.len() - gone, "{what} {index}");
            for r in left {
                let wall = &p.parts[0].edges[r.wall.unwrap()];
                assert_eq!(wall.pitch_deg, r.value, "{what} {index}: {r:?}");
            }
        };
        let segments = Some(5);
        let bulge = 0.8;
        let bent = arc(
            &before,
            ArcEdit::BendWall {
                index,
                bulge,
                segments,
            },
        );
        holds(&before, &bent, &[2 * index as u32 + 2], "bend");
        let wall = index + 2;
        let again = arc(
            &bent,
            ArcEdit::ReshapeArc {
                index: wall,
                bulge: 0.6,
                segments: Some(4),
            },
        );
        holds(&before, &again, &[2 * index as u32 + 2], "reshape");
        let flat = arc(&again, ArcEdit::StraightenArc { index: index + 1 });
        holds(&before, &flat, &[2 * index as u32 + 2], "straighten");
        assert_eq!(flat.parts[0].edges.len(), L.len());
        // A rounded corner takes a piece of two walls, none of them is cut.
        let radius = 1.0;
        let round = arc(
            &before,
            ArcEdit::RoundCorner {
                index,
                radius,
                segments,
            },
        );
        pitches(&round, 0, "round");
        let other = arc(
            &round,
            ArcEdit::ChangeCornerRadius {
                index: wall,
                radius: 1.5,
                segments: Some(7),
            },
        );
        pitches(&other, 0, "radius");
        let sharp = arc(&other, ArcEdit::StraightenArc { index: wall });
        holds(&before, &sharp, &[], "sharp again");
    }
}

/// The commands the app calls: Delete building, Replace building, Mirror and
/// a copy.
#[test]
fn the_apps_edits_take_the_readings_along() {
    let at = |x: f64| {
        let points: Vec<Xy> = L.iter().map(|p| (p.0 + x, p.1)).collect();
        building(&points)
    };
    let before = job(vec![at(0.0), at(30.0), at(60.0)]);
    let of =
        |v: serde_json::Value| -> Project { serde_json::from_value(v["project"].clone()).unwrap() };
    let gone: Vec<u32> = (13..=24).collect();
    let after = of(commands::delete_part(&before, 1).unwrap());
    holds(&before, &after, &gone, "delete");
    let moved = told(&before, &after, |_| Why::BuildingDeleted).moved;
    assert_eq!(moved.len(), 12);
    let place = |part, wall| Place {
        part: Some(part),
        wall: Some(wall),
    };
    assert_eq!((moved[0].from, moved[0].to), (place(2, 0), place(1, 0)));
    let after = of(commands::replace_part(&before, 1, at(31.0)).unwrap());
    holds(&before, &after, &gone, "replace");
    let centre = Point2::new(33.0, 3.0);
    for (map, copies) in [
        (PlanMap::Mirror { centre, deg: 35.0 }, 0),
        (PlanMap::Rotate { centre, deg: 35.0 }, 0),
        (PlanMap::Move { dx: 0.0, dy: 40.0 }, 2),
    ] {
        let v = commands::transform_part(&before, 1, map, copies).unwrap();
        holds(&before, &of(v), &[], &format!("{map:?}"));
    }
}

/// A reading of a job file that names a wall or building the job does not
/// have names the same one after an edit; whole-job readings stay too.
#[test]
fn a_reading_of_no_wall_is_left_alone() {
    let mut before = job(vec![building(L), building(L)]);
    {
        let readings = &mut before.evidence.as_mut().unwrap().readings;
        readings.truncate(4);
        readings[0].wall = Some(77);
        readings[1].part = Some(u32::MAX as usize);
        (readings[2].part, readings[2].wall) = (None, None);
        (readings[3].part, readings[3].wall) = (None, Some(1));
    }
    let edit = ArcEdit::BendWall {
        index: 0,
        bulge: 1.0,
        segments: None,
    };
    let after = commands::arc_edit(&before, 0, edit).unwrap();
    assert_eq!(after.evidence, before.evidence);
    let after = commands::delete_part(&before, 1).unwrap();
    let after: Project = serde_json::from_value(after["project"].clone()).unwrap();
    assert_eq!(after.evidence, before.evidence);
}
