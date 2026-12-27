//! `INP-007`, which building a tower stands on: one with its centre within its
//! walls or on them, a corner included, however the building is turned. It
//! moves, turns, rises and goes with that building.

use tectora_core::edit::height::{set_part_eave_height, set_part_height};
use tectora_core::edit::plain_edge;
use tectora_core::edit::transform::{
    PlanMap, removed_by_delete, replace_part, tower_on, transform_part,
};
use tectora_core::geom::Point2;
use tectora_core::model::{Project, RoofPart};
use tectora_core::tower::Tower;

fn mm(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn turned(x: f64, y: f64, deg: f64) -> Point2 {
    let (s, c) = deg.to_radians().sin_cos();
    Point2::new(mm(x * c - y * s), mm(x * s + y * c))
}

const HOUSE: [(f64, f64); 4] = [(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)];

/// The house turned by `deg` with a turret at `at` of the upright one.
fn job(deg: f64, at: (f64, f64)) -> Project {
    let mut p = Project::new("House");
    let edges = (HOUSE.iter())
        .map(|&(x, y)| plain_edge(turned(x, y, deg), 35.0, 3.0, 0.5))
        .collect();
    p.parts.push(RoofPart::new("House", edges));
    p.towers
        .push(Tower::pyramid(turned(at.0, at.1, deg), 3.0, 4.5, 2.0));
    p
}

/// The corners, the middles of the walls, a grid step beside a corner, and
/// the middle of the house.
const PLACES: [(f64, f64); 10] = [
    (0.0, 0.0),
    (10.0, 0.0),
    (10.0, 8.0),
    (0.0, 8.0),
    (5.0, 0.0),
    (10.0, 4.0),
    (5.0, 8.0),
    (0.0, 4.0),
    (10.05, 8.0),
    (5.0, 4.0),
];

/// R2-WALL-03: every corner in every pose.
#[test]
fn a_tower_on_a_corner_goes_with_its_building() {
    for deg in [0.0, 30.0, 45.0, 90.0, 137.0, 180.0, 200.0, 270.0] {
        for at in PLACES {
            let what = format!("{at:?} turned by {deg}");
            let p = job(deg, at);
            let was = p.towers[0].center;
            assert!(tower_on(&p.parts[0], was), "{what}");

            let maps = [
                PlanMap::Move { dx: 30.0, dy: 0.0 },
                PlanMap::Rotate {
                    centre: Point2::new(0.0, 0.0),
                    deg: 90.0,
                },
                PlanMap::Mirror {
                    centre: Point2::new(1.0, 1.0),
                    deg: 30.0,
                },
            ];
            for m in maps {
                let mut moved = p.clone();
                transform_part(&mut moved, 0, m, 0);
                let now = moved.towers[0].center;
                assert!(now.distance(m.apply(was)) < 1e-6, "{what}, {m:?}: {now:?}");
                assert!(tower_on(&moved.parts[0], now), "{what}, {m:?}");
            }
            let mut two = p.clone();
            transform_part(&mut two, 0, maps[0], 1);
            assert_eq!(two.towers.len(), 2, "{what}");

            let mut high = p.clone();
            let h = high.parts[0].building_height().unwrap();
            assert!(set_part_height(&mut high, 0, h + 3.0).unwrap());
            assert_eq!(high.towers[0].base_height, 7.5, "{what}");
            let mut eave = p.clone();
            assert!(set_part_eave_height(&mut eave, 0, 6.0).unwrap());
            assert_eq!(eave.towers[0].base_height, 7.5, "{what}");

            assert_eq!(removed_by_delete(&p, &[0]).unwrap().towers, [0], "{what}");
            let mut gone = p.clone();
            let mut far = p.parts[0].clone();
            far.edges.iter_mut().for_each(|e| e.start.x += 100.0);
            assert_eq!(replace_part(&mut gone, 0, far).unwrap(), [0], "{what}");
        }
    }
}

/// One beside the house stays, and one on the wall two houses share goes with
/// neither alone.
#[test]
fn a_tower_beside_a_building_or_on_two_stays() {
    for deg in [0.0, 30.0, 137.0] {
        for at in [(10.2, 8.0), (5.0, -0.2), (12.0, 4.0)] {
            let mut p = job(deg, at);
            assert!(!tower_on(&p.parts[0], p.towers[0].center), "{at:?} {deg}");
            assert!(removed_by_delete(&p, &[0]).unwrap().towers.is_empty());
            let was = p.towers[0].center;
            transform_part(&mut p, 0, PlanMap::Move { dx: 30.0, dy: 0.0 }, 0);
            assert_eq!(p.towers[0].center, was);
        }
        let mut p = job(deg, (10.0, 8.0));
        let (dx, dy) = (turned(10.0, 0.0, deg).x, turned(10.0, 0.0, deg).y);
        let mut next = p.parts[0].clone();
        for e in &mut next.edges {
            e.start = Point2::new(mm(e.start.x + dx), mm(e.start.y + dy));
        }
        p.parts.push(next);
        for one in [0, 1] {
            assert!(removed_by_delete(&p, &[one]).unwrap().towers.is_empty());
        }
        assert_eq!(removed_by_delete(&p, &[0, 1]).unwrap().towers, [0]);
    }
}
