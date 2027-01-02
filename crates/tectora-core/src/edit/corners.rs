//! Dragging the corners of a part's outline: a direction change (a
//! zero-length marker wall) moves with the corner it sits on, a corner
//! dropped onto its neighbour merges into it, and a drawn footprint loses
//! its repeated corners. The plan draws the drag itself; what is saved comes
//! from here (the editor's `moveend`, finishing a drawn part; the MCP tool
//! `edit_walls` uses [`corner_group`] for `move_point`).

use super::follow::WallMap;
use super::is_marker;
use crate::geom::Point2;
use crate::model::{EdgeDef, MARKER_LEN, MIN_WALL_LENGTH};

/// Corners that are the same point within `tol` m.
fn at(a: Point2, b: Point2, tol: f64) -> bool {
    (a.x - b.x).abs() < tol && (a.y - b.y).abs() < tol
}

/// A drawn footprint without repeated corners: a corner on the one before it
/// and closing corners on the first one are dropped, so no wall has zero
/// length (closer than the core's `MIN_WALL_LENGTH`). O(n).
pub fn without_repeats(pts: &[Point2]) -> Vec<Point2> {
    let same = |a: Point2, b: Point2| a.distance(b) < MIN_WALL_LENGTH;
    let mut out: Vec<Point2> = Vec::new();
    for &p in pts {
        if out.last().is_none_or(|&l| !same(l, p)) {
            out.push(p);
        }
    }
    while out.len() > 1 && same(out[out.len() - 1], out[0]) {
        out.pop();
    }
    out
}

/// Whether wall `i` is a direction change the calculation takes as a point:
/// one stored up to 1 cm long is on the corner after it (`MODEL-021`).
pub fn is_point(es: &[EdgeDef], i: usize) -> bool {
    let end = es[(i + 1) % es.len()].start;
    is_marker(&es[i]) && es[i].start.distance(end) <= MARKER_LEN
}

/// Corner `v` and the direction changes on it ([`is_point`]), sorted. Empty
/// for a corner that does not exist. O(n).
pub fn corner_group(es: &[EdgeDef], v: usize) -> Vec<usize> {
    let n = es.len();
    if v >= n {
        return Vec::new();
    }
    let mut out = vec![v];
    // Direction changes just before v.
    for k in 1..n {
        let j = (v + n - k) % n;
        if !is_point(es, j) {
            break;
        }
        out.push(j);
    }
    // v is a direction change: the corners after it.
    for k in 1..n {
        let (prev, j) = ((v + k - 1) % n, (v + k) % n);
        if !is_point(es, prev) {
            break;
        }
        out.push(j);
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// After a drag: when corner `v` lies on the next or previous wall corner
/// (within 5 mm) it is removed with its direction changes, as long as three
/// walls remain. Returns whether it was merged. One of its two walls has no
/// length then and goes with its `roof_continues`; the one that stays keeps the
/// definition of the wall before the corner, and continues where the stretched
/// one did, if it is a plain gable (`PROD-013`).
pub fn merge_dropped_corner(es: &mut Vec<EdgeDef>, v: usize) -> bool {
    let n = es.len();
    if v >= n || is_marker(&es[v]) || es.iter().filter(|e| !is_marker(e)).count() <= 3 {
        return false;
    }
    let p = es[v].start;
    let wall_at = |dir: isize| -> Option<usize> {
        (1..n).find_map(|k| {
            let j = (v as isize + dir * k as isize).rem_euclid(n as isize) as usize;
            (!is_marker(&es[j])).then_some(j)
        })
    };
    let on = |j: Option<usize>| j.filter(|&j| at(es[j].start, p, 0.005));
    let (next, before) = (on(wall_at(1)), wall_at(-1));
    let Some(before) = before.filter(|_| next.is_some() || on(before).is_some()) else {
        return false;
    };
    // On the next corner the wall before is the stretched one, else wall `v`.
    let stretched = if next.is_some() { before } else { v };
    let continues = es[stretched].continues_roof();
    let stays = &mut es[before];
    stays.roof_continues = true;
    stays.roof_continues = continues && stays.continues_roof();
    remove_corner(es, v);
    true
}

/// Deletes corner `v` with the direction changes on it, so none of them gets
/// a length (`INP-007`); a direction change alone, its corner stays. Nothing
/// for a corner that does not exist. The wall that is left keeps the definition
/// of the one before the corner, and `roof_continues` only where both walls had
/// it and it meant something on the one that goes (`PROD-013`). O(n).
pub fn delete_corner(es: &mut Vec<EdgeDef>, v: usize) {
    if es.get(v).is_some_and(is_marker) {
        es.remove(v);
        return;
    }
    let group = corner_group(es, v);
    let n = es.len();
    let before = (1..n)
        .map(|k| (v + n - k) % n)
        .find(|j| !group.contains(j) && !is_marker(&es[*j]));
    if let Some(j) = before {
        es[j].roof_continues &= es[v].continues_roof();
    }
    remove_corner(es, v);
}

/// Where the walls of `es` go when corner `v` is deleted ([`delete_corner`])
/// or merges into its neighbour ([`merge_dropped_corner`]): wall `v` and the
/// direction changes on the corner are gone. Asked before the edit.
pub fn without_corner(es: &[EdgeDef], v: usize) -> WallMap {
    if es.get(v).is_some_and(is_marker) {
        return WallMap::without(es.len(), &[v]);
    }
    WallMap::without(es.len(), &corner_group(es, v))
}

/// Puts a corner at `at` on wall `after`, which now ends there and keeps its
/// whole definition; the new wall behind it gets the same one without the
/// half-hip. Returns where the walls went, `None` for a wall that does not
/// exist.
pub fn insert_corner(es: &mut Vec<EdgeDef>, after: usize, at: Point2) -> Option<WallMap> {
    let wall = es.get(after)?;
    let mut e = wall.clone();
    e.start = at;
    // The half-hip's pitch breaks go with it, or the new wall is a gable no
    // write may make (`break_on_gable`).
    if e.half_hip.is_some() {
        super::wallrules::half_hip_off(&mut e);
    }
    e.direction_rad = None;
    e.source = None;
    super::wallrules::no_flag_comes_alive(&mut e, wall.continues_roof());
    let map = WallMap::cut(es.len(), after, 2);
    es.insert(after + 1, e);
    Some(map)
}

/// Takes corner `v` out with the direction changes on it.
fn remove_corner(es: &mut Vec<EdgeDef>, v: usize) {
    for j in corner_group(es, v).into_iter().rev() {
        es.remove(j);
    }
}

/// Wall `i` set to `len` metres with the outline's angles kept (DACAD:
/// Länge ändern of one wall in a rectangle): its end corner moves along the
/// wall, and so do the corners after it up to the next wall that runs
/// parallel to it, which stretches; a rectangle stays a rectangle. Where no
/// wall after it runs parallel (a triangle), only the end corner moves, with
/// its direction changes. Corners are rounded to the millimetre. Returns
/// false for a wall that does not exist, a direction change, a wall of no
/// length or a length that is not a positive finite number. O(n).
pub fn set_wall_length(es: &mut [EdgeDef], i: usize, len: f64) -> bool {
    let n = es.len();
    if n < 3 || i >= n || is_marker(&es[i]) || !(len.is_finite() && len > 0.0) {
        return false;
    }
    let (a, b) = (es[i].start, es[(i + 1) % n].start);
    let cur = a.distance(b);
    if cur < MIN_WALL_LENGTH {
        return false;
    }
    let u = Point2::new((b.x - a.x) / cur, (b.y - a.y) / cur);
    let d = Point2::new(u.x * (len - cur), u.y * (len - cur));
    // sin of the angle under which a wall counts as parallel (about 0.6°):
    // drawn outlines are rounded to the millimetre, so opposite walls of a
    // turned rectangle are parallel only within that.
    const PARALLEL: f64 = 0.01;
    let mut moved = Vec::new();
    let mut j = (i + 1) % n;
    let mut closed = false;
    while j != i {
        moved.push(j);
        let next = (j + 1) % n;
        let w = Point2::new(
            es[next].start.x - es[j].start.x,
            es[next].start.y - es[j].start.y,
        );
        let l = w.x.hypot(w.y);
        if !is_marker(&es[j])
            && l >= MIN_WALL_LENGTH
            && (u.x * w.y - u.y * w.x).abs() / l < PARALLEL
        {
            closed = true;
            break;
        }
        j = next;
    }
    if !closed {
        moved = corner_group(es, (i + 1) % n);
    }
    let mm = |v: f64| {
        let r = (v * 1000.0).round() / 1000.0;
        if r == 0.0 { 0.0 } else { r }
    };
    for k in moved {
        let p = es[k].start;
        es[k].start = Point2::new(mm(p.x + d.x), mm(p.y + d.y));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::plain_edge;

    fn wall(x: f64, y: f64) -> EdgeDef {
        plain_edge(Point2::new(x, y), 40.0, 3.0, 0.5)
    }
    fn marker(x: f64, y: f64) -> EdgeDef {
        EdgeDef {
            direction_rad: Some(1.0),
            ..wall(x, y)
        }
    }
    fn square() -> Vec<EdgeDef> {
        vec![
            wall(0.0, 0.0),
            wall(4.0, 0.0),
            wall(4.0, 4.0),
            wall(0.0, 4.0),
        ]
    }

    #[test]
    fn a_marker_moves_with_its_corner() {
        let es = vec![
            marker(0.0, 0.0),
            wall(0.0, 0.0),
            wall(4.0, 0.0),
            wall(4.0, 4.0),
        ];
        assert_eq!(corner_group(&es, 1), vec![0, 1]);
        assert_eq!(corner_group(&es, 0), vec![0, 1]);
        assert_eq!(corner_group(&es, 2), vec![2]);
        assert!(corner_group(&es, 9).is_empty());
    }

    #[test]
    fn a_corner_dropped_on_its_neighbour_merges_while_three_walls_remain() {
        let mut es = square();
        es[1].start = Point2::new(0.003, 0.0);
        assert!(merge_dropped_corner(&mut es, 1));
        assert_eq!(es.len(), 3);
        // Three walls stay three.
        es[1].start = es[0].start;
        assert!(!merge_dropped_corner(&mut es, 1));
        assert_eq!(es.len(), 3);
        // Far apart: nothing merges; a missing corner is no panic.
        let mut es = square();
        assert!(!merge_dropped_corner(&mut es, 1) && !merge_dropped_corner(&mut es, 9));
    }

    #[test]
    fn the_markers_of_a_merged_corner_go_with_it() {
        let mut es = vec![
            wall(0.0, 0.0),
            marker(4.0, 0.0),
            wall(4.0, 0.0),
            wall(4.0, 4.0),
            wall(0.0, 4.0),
            wall(0.001, 4.0),
        ];
        assert!(merge_dropped_corner(&mut es, 4));
        assert_eq!(es.len(), 5);
    }

    #[test]
    fn a_corner_only_near_its_neighbour_stays_and_a_square_corner_merges_with_its_cell() {
        // The editor's former tests of `mergeDroppedCorner`.
        let mut es = vec![
            wall(0.0, 0.0),
            wall(9.9, 0.0),
            wall(10.0, 0.0),
            wall(10.0, 6.0),
            wall(0.0, 6.0),
        ];
        assert!(!merge_dropped_corner(&mut es, 1));
        let mut es = vec![
            wall(0.0, 0.0),
            wall(5.0, 0.0),
            wall(10.0, 0.0),
            wall(10.0, 6.0),
            wall(0.0, 6.0),
        ];
        es[1].start = Point2::new(10.002, 0.0);
        assert!(merge_dropped_corner(&mut es, 1));
        assert_eq!(
            es.iter().map(|e| e.start.x).collect::<Vec<_>>(),
            vec![0.0, 10.0, 10.0, 0.0]
        );
        let mut tri = vec![wall(0.0, 0.0), wall(10.0, 0.0), wall(0.0, 6.0)];
        tri[1].start = Point2::new(0.0, 6.0);
        assert!(!merge_dropped_corner(&mut tri, 1) && tri.len() == 3);
    }

    #[test]
    fn corners_a_few_mm_apart_are_one_point_and_one_cm_is_not() {
        // The editor's former tests of `withoutRepeats` (review ERR-001).
        let p = Point2::new;
        let a = [
            p(0.0, 0.0),
            p(8.0, 0.0),
            p(8.0, 0.0),
            p(8.0, 6.0),
            p(0.0, 6.0),
            p(0.0, 0.0),
        ];
        assert_eq!(
            without_repeats(&a),
            vec![p(0.0, 0.0), p(8.0, 0.0), p(8.0, 6.0), p(0.0, 6.0)]
        );
        let b = [
            p(0.0, 0.0),
            p(8.0, 0.0),
            p(8.0, 0.006),
            p(8.0, 6.0),
            p(0.0, 6.0),
        ];
        assert_eq!(
            without_repeats(&b),
            vec![p(0.0, 0.0), p(8.0, 0.0), p(8.0, 6.0), p(0.0, 6.0)]
        );
        let c = [p(0.0, 0.0), p(0.01, 0.0), p(8.0, 6.0)];
        assert_eq!(without_repeats(&c), c.to_vec());
    }

    #[test]
    fn repeated_corners_are_dropped() {
        let p = Point2::new;
        let pts = [
            p(0.0, 0.0),
            p(0.0, 0.004),
            p(4.0, 0.0),
            p(4.0, 4.0),
            p(0.003, 0.0),
        ];
        assert_eq!(
            without_repeats(&pts),
            vec![p(0.0, 0.0), p(4.0, 0.0), p(4.0, 4.0)]
        );
        assert!(without_repeats(&[]).is_empty());
    }

    #[test]
    fn a_longer_wall_keeps_a_rectangle_a_rectangle() {
        let mut es = vec![
            wall(0.0, 0.0),
            wall(12.0, 0.0),
            wall(12.0, 8.0),
            wall(0.0, 8.0),
        ];
        assert!(set_wall_length(&mut es, 0, 13.0));
        let pts: Vec<(f64, f64)> = es.iter().map(|e| (e.start.x, e.start.y)).collect();
        assert_eq!(pts, vec![(0.0, 0.0), (13.0, 0.0), (13.0, 8.0), (0.0, 8.0)]);
    }

    #[test]
    fn a_shorter_wall_moves_the_corners_up_to_the_next_parallel_wall() {
        // L: walls 0 → 14 m, 1 ↑ 7 m, 2 ← 7 m (parallel to wall 0), ...
        let mut es = vec![
            wall(0.0, 0.0),
            wall(14.0, 0.0),
            wall(14.0, 7.0),
            wall(7.0, 7.0),
            wall(7.0, 14.0),
            wall(0.0, 14.0),
        ];
        assert!(set_wall_length(&mut es, 0, 12.0));
        let pts: Vec<(f64, f64)> = es.iter().map(|e| (e.start.x, e.start.y)).collect();
        assert_eq!(pts[1..4], [(12.0, 0.0), (12.0, 7.0), (7.0, 7.0)]);
        assert_eq!(pts[4..], [(7.0, 14.0), (0.0, 14.0)]);
    }

    #[test]
    fn a_direction_change_on_a_moved_corner_moves_with_it() {
        let mut es = vec![
            wall(0.0, 0.0),
            marker(4.0, 0.0),
            wall(4.0, 0.0),
            wall(4.0, 4.0),
            wall(0.0, 4.0),
        ];
        assert!(set_wall_length(&mut es, 0, 5.0));
        assert_eq!(
            (es[1].start.x, es[2].start.x, es[3].start.x),
            (5.0, 5.0, 5.0)
        );
        assert_eq!(es[4].start.x, 0.0);
    }

    #[test]
    fn without_a_parallel_wall_only_the_end_corner_moves() {
        let mut tri = vec![wall(0.0, 0.0), wall(4.0, 0.0), wall(0.0, 3.0)];
        assert!(set_wall_length(&mut tri, 0, 8.0));
        let pts: Vec<(f64, f64)> = tri.iter().map(|e| (e.start.x, e.start.y)).collect();
        assert_eq!(pts, vec![(0.0, 0.0), (8.0, 0.0), (0.0, 3.0)]);
    }

    #[test]
    fn a_bad_wall_or_length_changes_nothing() {
        let mut es = square();
        for (i, l) in [
            (9, 5.0),
            (0, 0.0),
            (0, -1.0),
            (0, f64::NAN),
            (0, f64::INFINITY),
        ] {
            assert!(!set_wall_length(&mut es, i, l));
        }
        assert_eq!(es, square());
        let mut m = vec![
            marker(0.0, 0.0),
            wall(0.0, 0.0),
            wall(4.0, 0.0),
            wall(4.0, 4.0),
        ];
        assert!(!set_wall_length(&mut m, 0, 3.0));
    }
    fn starts(es: &[EdgeDef]) -> Vec<(f64, f64)> {
        es.iter().map(|e| (e.start.x, e.start.y)).collect()
    }

    /// Audit r23 TEST-2205 (mutant E3): a typed wall length on a turned
    /// rectangle leaves every corner on the millimetre and the rectangle a
    /// rectangle (the case the tolerance's comment names).
    #[test]
    fn a_typed_length_on_a_turned_rectangle_keeps_corners_on_the_millimetre() {
        let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
        let r = |x: f64, y: f64| {
            let mm = |v: f64| (v * 1000.0).round() / 1000.0;
            wall(mm(x * c - y * s), mm(x * s + y * c))
        };
        let mut es = vec![r(0.0, 0.0), r(12.0, 0.0), r(12.0, 8.0), r(0.0, 8.0)];
        assert!(set_wall_length(&mut es, 0, 12.3456));
        for (x, y) in starts(&es) {
            assert!(((x * 1000.0).round() - x * 1000.0).abs() < 1e-6, "{x}");
            assert!(((y * 1000.0).round() - y * 1000.0).abs() < 1e-6, "{y}");
        }
        let p = starts(&es);
        let len = |a: (f64, f64), b: (f64, f64)| (b.0 - a.0).hypot(b.1 - a.1);
        assert!((len(p[0], p[1]) - 12.3456).abs() < 2e-3);
        assert!(
            (len(p[3], p[2]) - 12.3456).abs() < 2e-3,
            "the opposite wall follows"
        );
    }

    /// Audit r23 TEST-2205 (mutant E4): a wall 9° off parallel is not the
    /// wall up to which the corners move: only the end corner moves.
    #[test]
    fn a_wall_nine_degrees_off_parallel_does_not_close_the_move() {
        let mut es = vec![
            wall(0.0, 0.0),
            wall(10.0, 0.0),
            wall(10.0, 5.0),
            wall(1.0, 6.4),
        ];
        assert!(set_wall_length(&mut es, 0, 11.0));
        assert_eq!(
            starts(&es),
            vec![(0.0, 0.0), (11.0, 0.0), (10.0, 5.0), (1.0, 6.4)]
        );
    }

    /// `PROD-013`: two walls made one by deleting the corner between them
    /// continue only where both did, whichever of them stays, also at the
    /// outline's first corner and over a direction change.
    #[test]
    fn a_merged_wall_continues_only_where_both_walls_did() {
        // Wall 1 and wall 2 are the halves of the 8 m gable at x = 10.
        let gable = |x: f64, y: f64, on: bool| EdgeDef {
            pitch_deg: 90.0,
            roof_continues: on,
            ..wall(x, y)
        };
        for (first, second) in [(true, true), (true, false), (false, true), (false, false)] {
            let house = vec![
                wall(0.0, 0.0),
                gable(10.0, 0.0, first),
                gable(10.0, 4.0, second),
                wall(10.0, 8.0),
                wall(0.0, 8.0),
            ];
            let what = format!("{first} then {second}");
            let mut es = house.clone();
            delete_corner(&mut es, 2);
            assert_eq!(es.len(), 4, "{what}");
            assert_eq!(es[1].roof_continues, first && second, "{what}");

            // The corner between them is the outline's first.
            let mut es = house.clone();
            es.rotate_left(2);
            delete_corner(&mut es, 0);
            assert_eq!(es[3].start, Point2::new(10.0, 0.0));
            assert_eq!(es[3].roof_continues, first && second, "{what}, wrapped");

            // A direction change lies on the corner.
            let mut es = house;
            es.insert(2, marker(10.0, 4.0));
            delete_corner(&mut es, 3);
            assert_eq!(es.len(), 4, "{what}, with a direction change");
            assert_eq!(es[1].roof_continues, first && second, "{what}, marker");
        }
        // A stored flag on a clad gable means nothing: its verge was counted.
        let clad = EdgeDef {
            clad: true,
            ..gable(10.0, 4.0, true)
        };
        let (a, b) = (wall(0.0, 0.0), gable(10.0, 0.0, true));
        let mut es = vec![a, b, clad, wall(10.0, 8.0), wall(0.0, 8.0)];
        delete_corner(&mut es, 2);
        assert!(!es[1].roof_continues, "the flag of a clad gable");
    }

    /// `PROD-013`: a corner dragged onto its neighbour leaves one of its two
    /// walls without a length. The wall that stays continues where the other
    /// one, stretched to the neighbour, did, if it is a plain gable; the flag
    /// of the wall without a length goes with that wall.
    #[test]
    fn a_dropped_corner_leaves_the_flag_of_the_stretched_wall() {
        let gable = |y: f64, on: bool| EdgeDef {
            pitch_deg: 90.0,
            roof_continues: on,
            ..wall(10.0, y)
        };
        // The corner (10, 4) between walls 1 and 2 goes to (10, `to`).
        let dropped = |first: EdgeDef, second: EdgeDef, to: f64| {
            let mut es = vec![
                wall(0.0, 0.0),
                first,
                second,
                wall(10.0, 8.0),
                wall(0.0, 8.0),
            ];
            es[2].start.y = to;
            assert!(merge_dropped_corner(&mut es, 2));
            assert_eq!(es.len(), 4);
            assert_eq!(es[1].start, Point2::new(10.0, 0.0));
            es[1].clone()
        };
        let mut bad = Vec::new();
        for (first, second) in [(true, true), (true, false), (false, true), (false, false)] {
            // At y = 8 wall 1 is the stretched one, at y = 0 wall 2.
            for (to, want) in [(8.0, first), (0.0, second)] {
                let got = dropped(gable(0.0, first), gable(4.0, second), to).roof_continues;
                if got != want {
                    bad.push(format!(
                        "continue {first}, {second}, dropped at y = {to}: {got}, want {want}"
                    ));
                }
            }
        }
        // What stays is no plain gable: the stretched wall's flag is not for it.
        let clad = EdgeDef {
            clad: true,
            ..gable(0.0, false)
        };
        for (what, first) in [("an eave", wall(10.0, 0.0)), ("a clad gable", clad)] {
            let e = dropped(first, gable(4.0, true), 0.0);
            if e.roof_continues && !e.continues_roof() {
                bad.push(format!("{what} got the flag"));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("; "));
    }
}
