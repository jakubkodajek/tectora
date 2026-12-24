use crate::profile::Knot;

use super::*;

/// Math, (MODEL-011, MODEL-012): one face in `(s, z)` of a 45 degree
/// plane, the rectangle `[0, 4] x [0, 3]` without the diamond `(2, 0)`,
/// `(1.5, 1)`, `(2, 2)`, `(2.5, 1)`, which touches the bottom side at
/// `(2, 0)`, made of five strips. By hand one face (pieces of one plane
/// that lie side by side, the hole touching their outline in a point),
/// plan `12 - 1 = 11` in `(s, z)`, area `11·√2` on the plane: from every
/// order of the strips. Before, the outline closed where it first came
/// back to its starting point, so started at `(2, 0)` it closed round
/// the outside alone and the diamond came out as a second outline (area
/// `13·√2`).
#[test]
fn a_face_pinched_at_a_point_is_one_outline_from_every_strip_order() {
    let st = |z0: f64, z1: f64, a0: f64, b0: f64, a1: f64, b1: f64| Strip {
        edge: 0,
        seg: 0,
        z0,
        z1,
        a0: V2::new(a0, z0),
        b0: V2::new(b0, z0),
        a1: V2::new(a1, z1),
        b1: V2::new(b1, z1),
    };
    let all = [
        st(0.0, 1.0, 0.0, 2.0, 0.0, 1.5),
        st(0.0, 1.0, 2.0, 4.0, 2.5, 4.0),
        st(1.0, 2.0, 0.0, 1.5, 0.0, 2.0),
        st(1.0, 2.0, 2.5, 4.0, 2.0, 4.0),
        st(2.0, 3.0, 0.0, 4.0, 0.0, 4.0),
    ];
    let edge = Edge {
        u: V2::new(1.0, 0.0),
        axis: V2::new(1.0, 0.0),
        n: V2::new(0.0, 1.0),
        c: 0.0,
        profile: Profile::new(vec![Knot { z: 0.0, slope: 1.0 }]).unwrap(),
        yields: false,
        ends: false,
        step: None,
        point: false,
        stands: false,
        over: 0.0,
        came: 0.0,
        holds: false,
    };
    let want = 11.0 * 2f64.sqrt();
    let mut orders: Vec<Vec<usize>> = vec![vec![]];
    for _ in 0..all.len() {
        let mut next = Vec::new();
        for p in &orders {
            for i in (0..all.len()).filter(|i| !p.contains(i)) {
                let mut q = p.clone();
                q.push(i);
                next.push(q);
            }
        }
        orders = next;
    }
    for order in orders {
        let pick: Vec<&Strip> = order.iter().map(|&i| &all[i]).collect();
        let rings = crate::faces::outlines(&edge, &pick);
        let area: f64 = rings.iter().map(|r| crate::faces::area3(r)).sum();
        assert!(
            rings.len() == 1 && (area - want).abs() <= 1e-9,
            "strips {order:?}: {} outline(s), area {area}",
            rings.len()
        );
    }
}
