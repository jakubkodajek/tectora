//! A roof cut out of a bigger one (`PROD-013`): two wings whose ridges
//! meet, a low sheet-metal roof against the west one, and the west edge of
//! the west wing's north half where the real roof goes on. The outline, the
//! pitches and the eave heights are those of the roof plan behind the bug
//! report of 2026-12-30.

use super::*;

/// The west wing's index among the buildings.
pub const WEST: usize = 1;
/// Its wall from the north eave down to the foot of the ridge: the edge the
/// plan was cut along.
pub const CUT_WALL: usize = 7;

/// The job, without a word on where the roof continues.
pub fn cut_out_roof() -> Project {
    let e = |x: f64, y: f64, pitch: f64, eave: f64| edge(x, y, pitch, eave, 0.0);
    let mut p = Project::new("cut-out");
    p.parts.push(RoofPart::new(
        "east wing",
        vec![
            e(6.9369, 0.0, G, 3.0),
            e(17.3123, 0.2114, 37.8, 4.229),
            e(17.035, 13.4848, G, 3.0),
            e(6.6586, 13.2616, 38.1, 3.0),
        ],
    ));
    p.parts.push(RoofPart::new(
        "west wing",
        vec![
            e(0.0459, 5.1737, 38.7, 3.2876),
            e(6.8323, 5.2116, G, 3.0),
            e(6.8351, 4.8526, 38.7, 3.0),
            e(12.75, 4.8857, G, 3.0),
            e(12.75, 13.3248, 37.1, 4.3677),
            e(8.4108, 13.2993, G, 3.0),
            e(7.8125, 13.8997, 37.1, 3.911),
            e(0.0, 13.8538, G, 3.0),
            // The foot of the ridge.
            e(0.0214944, 9.7890144, G, 3.0),
        ],
    ));
    let mut lean_to = vec![
        e(0.0459, 5.1737, 9.9, 5.322),
        e(6.8323, 5.2078, G, 5.322),
        e(6.8072, 8.4567, G, 5.322),
        e(0.0259, 8.4208, G, 5.322),
    ];
    lean_to[1].overhang = 0.369;
    for w in &mut lean_to {
        w.material = 2;
    }
    p.parts.push(RoofPart::new("lean-to", lean_to));
    p
}
