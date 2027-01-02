//! MODEL-006, MODEL-007, MODEL-012, MODEL-017: the roof in the overhang of a
//! gable, where a pitch break lies in it, where two hips meet on its eave line
//! and where a hip runs in from its end; figures by hand, in every pose.

mod common;

use common::*;
use tectora_roof::{LineKind, Profile, Roof, V2, Wall, roof};

type Def = (Profile, f64);

/// Walls round points: the points, the profile and overhang of each wall and
/// whether it is the gable asked about, which may have a half-hip.
#[derive(Clone)]
struct House {
    pts: Vec<(f64, f64)>,
    defs: Vec<(Def, bool)>,
}

impl House {
    fn new(pts: &[(f64, f64)], gable: usize, defs: Vec<Def>) -> House {
        assert_eq!(pts.len(), defs.len());
        let defs = defs.into_iter().enumerate();
        House {
            pts: pts.to_vec(),
            defs: defs.map(|(i, d)| (d, i == gable)).collect(),
        }
    }

    fn moved(&self, dx: f64, dy: f64) -> House {
        self.with(|(x, y)| (x + dx, y + dy))
    }

    fn turned(&self, deg: f64) -> House {
        let (s, c) = deg.to_radians().sin_cos();
        self.with(|(x, y)| (c * x - s * y, s * x + c * y))
    }

    fn with(&self, f: impl Fn((f64, f64)) -> (f64, f64)) -> House {
        House {
            pts: self.pts.iter().map(|&p| f(p)).collect(),
            defs: self.defs.clone(),
        }
    }

    /// Mirrored at the y axis, drawn counter-clockwise again: the wall from
    /// corner `i` to `i + 1` starts at `i + 1`.
    fn mirrored(&self) -> House {
        let n = self.pts.len();
        let (pts, defs) = (0..n)
            .rev()
            .map(|i| {
                let (x, y) = self.pts[(i + 1) % n];
                ((-x, y), self.defs[i].clone())
            })
            .unzip();
        House { pts, defs }
    }

    fn started_at(&self, k: usize) -> House {
        let mut out = self.clone();
        out.pts.rotate_left(k);
        out.defs.rotate_left(k);
        out
    }

    fn walls(&self) -> Vec<Wall> {
        let defs: Vec<Def> = self.defs.iter().map(|d| d.0.clone()).collect();
        let mut out = walls(&self.pts, &defs);
        for (w, (_, gable)) in out.iter_mut().zip(&self.defs) {
            w.eave_wall &= !gable;
        }
        out
    }

    fn poses(&self) -> Vec<(String, House)> {
        let mut out = vec![
            ("as drawn".into(), self.clone()),
            ("mirrored".into(), self.mirrored()),
            ("mirrored and turned".into(), self.mirrored().turned(37.3)),
        ];
        for deg in [90.0, 180.0, 37.3] {
            out.push((format!("turned {deg}"), self.turned(deg)));
        }
        for (dx, dy) in [(3.0, 5.0), (137.0, -52.0), (1234.567, -987.654)] {
            out.push((format!("moved {dx} {dy}"), self.moved(dx, dy)));
        }
        for k in 1..self.pts.len() {
            out.push((format!("from corner {k}"), self.started_at(k)));
        }
        out
    }
}

/// The figures of a roof by hand: area, highest point and the lengths of lines.
struct ByHand {
    area: f64,
    top: f64,
    lines: Vec<(LineKind, f64)>,
}

/// Asks `house` for `hand` in every pose, and for one total of every kind of
/// line in all of them.
fn as_by_hand(report: &mut Report, name: &str, house: &House, hand: &ByHand) {
    let drawn = roof(&house.walls()).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    for (pose, h) in house.poses() {
        let mut c = Case::new(format!("{name}, {pose}"));
        match roof(&h.walls()) {
            Err(e) => c.errors.push(format!("{e:?}")),
            Ok(r) => {
                c.eq("area", r.area(), hand.area);
                c.eq("top", max_z(&r), hand.top);
                for &(kind, len) in &hand.lines {
                    c.len(&r, kind, len);
                }
                one_total_per_kind(&mut c, &r, &drawn);
            }
        }
        report.add(c);
    }
}

fn one_total_per_kind(c: &mut Case, r: &Roof, drawn: &Roof) {
    use LineKind::*;
    for kind in [
        Eave,
        Ridge,
        Hip,
        Valley,
        VergeOblique,
        WallValley,
        Break,
        ShedTop,
    ] {
        c.len(r, kind, drawn.length(kind));
    }
    // Left and right change places on the mirrored plan.
    let verges = |r: &Roof| r.length(VergeLeft) + r.length(VergeRight);
    c.eq("verges", verges(r), verges(drawn));
}

/// WALL-R1-01. A house 10 x 8 at 40 degrees from 3, overhangs 0.5, its east
/// gable with the overhang `v` and a half-hip at `h1` of `p1` degrees with a
/// break at `h2` to `p2`.
fn half_hip_with_a_break(v: f64, (h1, p1): (f64, f64), (h2, p2): (f64, f64)) -> (House, ByHand) {
    let side = (eave(40.0, 3.0), 0.5);
    let house = House::new(
        &rect(10.0, 8.0),
        1,
        vec![
            side.clone(),
            (broken(p1, h1, &[(h2, p2)]), v),
            side,
            (gable(), 0.5),
        ],
    );
    // Across the ridge the roof is 9 wide, the ridge at s = 4.5 from the eave
    // lines. The half-hip starts at `h1` on the gable's eave line, where the
    // sides have got to `s1`, and breaks at `h2`, `d1` further in, where they
    // have got to `s2`; it ends on the ridge `d2` beyond.
    let (half, t) = (4.5, tan(40.0));
    let (s1, s2) = ((h1 - 3.0) / t, (h2 - 3.0) / t);
    let (d1, d2) = ((h2 - h1) / tan(p1), (half - s2) * t / tan(p2));
    let low = d1 * (2.0 * half - s1 - s2);
    let high = d2 * (half - s2);
    let long = 10.5 + v;
    let sides = 2.0 * half * long - low - high;
    let hip = |s: f64, d: f64| (s * s + d * d + (s * t).powi(2)).sqrt();
    let hand = ByHand {
        area: sides / cos(40.0) + low / cos(p1) + high / cos(p2),
        top: 3.0 + half * t,
        lines: vec![
            (LineKind::Eave, 2.0 * long + 2.0 * (half - s1)),
            (LineKind::Break, 2.0 * (half - s2)),
            (LineKind::Ridge, long - d1 - d2),
            (LineKind::Hip, 2.0 * (hip(s2 - s1, d1) + hip(half - s2, d2))),
        ],
    };
    (house, hand)
}

/// WALL-R1-01: the plane of a half-hip below its pitch break stays where the
/// break lies in the gable's overhang.
///
/// Overhang 0.44, half-hip 5.0 / 30, break 5.25 / 55: `d1 = 0.25 / tan 30 =
/// 0.4330`, `s1 = 2 / tan 40 = 2.3835`, `s2 = 2.25 / tan 40 = 2.6814`; plan at
/// 30 degrees `0.4330 (9 - 2.3835 - 2.6814) = 1.7039`, at 55 degrees `1.8186 *
/// 1.0685 = 1.9431`, the sides `10.94 * 9 - 3.6470 = 94.813`: `94.813 / cos 40 +
/// 1.7039 / cos 30 + 1.9431 / cos 55 = 129.125`. Until 2026-12-31 130.211.
/// The same for the mansard form (131.217, until then 128.057) and a flatter
/// flare in an overhang of 0.8 (133.322, until then 134.271).
#[test]
fn a_break_of_a_half_hip_in_its_overhang_is_kept() {
    let mut report = Report::default();
    for (v, low, high, area) in [
        (0.43, (5.0, 30.0), (5.25, 55.0), 129.007),
        (0.44, (5.0, 30.0), (5.25, 55.0), 129.125),
        (0.57, (3.5, 60.0), (4.5, 30.0), 131.100),
        (0.58, (3.5, 60.0), (4.5, 30.0), 131.217),
        (0.8, (4.6, 35.0), (5.0, 50.0), 133.322),
    ] {
        let (house, hand) = half_hip_with_a_break(v, low, high);
        assert!(
            (hand.area - area).abs() < 6e-4,
            "{v}: {} by hand",
            hand.area
        );
        as_by_hand(&mut report, &format!("{v} {low:?} {high:?}"), &house, &hand);
    }
    report.finish("a break of a half-hip in its overhang");
}

/// Where a break line of the sides meets the hips on the gable's eave line, no
/// two hips meet there, and the roof is decided: a house 10 x 8 whose sides, 40
/// degrees from 3, break at 5 to 50, with a half-hip of 30 degrees from 5 in an
/// overhang of 0.5. The sides get to 5 at `s = 2 / tan 40 = 2.3835` and rise by
/// `h = 2.1165 tan 50 = 2.5223` to the ridge; the half-hip is the triangle
/// `4.2330 * h / tan 30 / 2 = 9.2467` of plan.
#[test]
fn a_break_line_that_ends_on_a_gables_eave_line_is_kept_in_every_pose() {
    let side = (broken(40.0, 3.0, &[(5.0, 50.0)]), 0.5);
    let house = House::new(
        &rect(10.0, 8.0),
        1,
        vec![side.clone(), (eave(30.0, 5.0), 0.5), side, (gable(), 0.5)],
    );
    let s = 2.0 / tan(40.0);
    let h = (4.5 - s) * tan(50.0);
    let hip = (4.5 - s) * h / tan(30.0);
    let (low, high) = (2.0 * s * 11.0, 9.0 * 11.0 - 2.0 * s * 11.0 - hip);
    let hand = ByHand {
        area: low / cos(40.0) + high / cos(50.0) + hip / cos(30.0),
        top: 5.0 + h,
        lines: vec![
            (LineKind::Eave, 22.0 + 2.0 * (4.5 - s)),
            (LineKind::Break, 22.0),
            (LineKind::Ridge, 11.0 - h / tan(30.0)),
        ],
    };
    let mut report = Report::default();
    as_by_hand(&mut report, "break line to the eave line", &house, &hand);
    report.finish("a break line that ends on a gable's eave line");
}

/// WALL-R1-02. A house 6 x 3, south 35 degrees from 3, east 35 from 2.9, west
/// 60 from 3 with a break at 5.5 to 20, overhangs 0.5; the north gable with the
/// overhang `v`.
fn neighbour_with_a_break(v: f64) -> (House, ByHand) {
    let house = House::new(
        &rect(6.0, 3.0),
        2,
        vec![
            (eave(35.0, 3.0), 0.5),
            (eave(35.0, 2.9), 0.5),
            (gable(), v),
            (broken(60.0, 3.0, &[(5.5, 20.0)]), 0.5),
        ],
    );
    // West to east 7 from eave line to eave line, `deep` from the south eave
    // line to the gable's. Above 3 the west plane has risen by 2.5 at its break
    // `u1` in and by `z` at `u2`, where the east plane meets it; the south plane
    // is the lower where it has not risen so far yet, by `t` per metre.
    let (t, flat, deep) = (tan(35.0), tan(20.0), 3.5 + v);
    let u1 = 2.5 / tan(60.0);
    let u2 = (2.9 + 7.0 * t - 5.5 + flat * u1) / (flat + t);
    let z = 7.0 * t - 0.1 - t * u2;
    // Where the south plane reaches the gable's eave line below `z` it is cut
    // off there: `over` is what is missing.
    let over = (z - deep * t).max(0.0);
    let steep = u1 * deep - 2.5 / 2.0 * u1 / t;
    let shallow = (u2 - u1) * deep - (2.5 + z) / 2.0 * (u2 - u1) / t + over * over / 2.0 / flat / t;
    // The east plane is under 3 for the last `0.1 / t`.
    let east = (7.0 - u2) * deep - z * z / 2.0 / t / t + over * over / 2.0 / t / t;
    let south = 7.0 * deep - steep - shallow - east;
    let hand = ByHand {
        area: (south + east) / cos(35.0) + steep / cos(60.0) + shallow / cos(20.0),
        top: 3.0 + z.min(deep * t),
        lines: vec![
            (LineKind::Break, deep - 2.5 / t),
            (LineKind::Eave, 2.0 * deep + 7.0 - 0.1 / t),
        ],
    };
    (house, hand)
}

/// WALL-R1-02: the plane of an eave wall beside a gable turns at its pitch
/// break in front of the gable too, whatever the eaves.
///
/// Overhang 1: plan of the 60 degree plane 3.919, of the 20 degree plane 0.745,
/// of the south 16.113 and of the east 10.723: `26.836 / cos 35 + 3.919 / cos 60
/// + 0.745 / cos 20 = 41.391`, the top at 5.941. Until 2026-12-31 41.644 and
///   6.151, the 60 degree plane going on above 5.5. At 0.5 and 0.7 the south plane
///   reaches the gable's eave line: 36.645 (36.702) and 38.547 (38.669). At 1.5 the
///   roof was right: 46.131.
#[test]
fn a_break_of_the_wall_beside_a_gable_is_kept_in_its_overhang() {
    let mut report = Report::default();
    for (v, area) in [(0.5, 36.645), (0.7, 38.547), (1.0, 41.391), (1.5, 46.131)] {
        let (house, hand) = neighbour_with_a_break(v);
        assert!(
            (hand.area - area).abs() < 6e-4,
            "{v}: {} by hand",
            hand.area
        );
        as_by_hand(&mut report, &format!("overhang {v}"), &house, &hand);
    }
    report.finish("a break of the wall beside a gable");
}

/// WALL-R1-04, house 1: a T of 7 x 3 with a wing `[1, 4] x [3, 7]`, whose east
/// gable has the overhang `v` and at an inside corner a half-hip, if `hipped`.
fn t_house(v: f64, hipped: bool) -> House {
    let half_hip = if hipped { eave(45.0, 5.26) } else { gable() };
    House::new(
        &[
            (0.0, 0.0),
            (7.0, 0.0),
            (7.0, 3.0),
            (4.0, 3.0),
            (4.0, 7.0),
            (1.0, 7.0),
            (1.0, 3.0),
            (0.0, 3.0),
        ],
        3,
        vec![
            (eave(30.0, 3.0), 0.5),
            (broken(30.0, 3.0, &[(3.62, 50.0)]), 0.5),
            (eave(30.0, 3.23), 0.1),
            (half_hip, v),
            (eave(30.0, 3.0), 0.5),
            (eave(30.0, 3.0), 0.5),
            (eave(30.0, 3.32), 0.5),
            (eave(20.0, 3.42), 0.5),
        ],
    )
}

/// WALL-R1-04, house 2: 13.41 x 8.65 with a jog of 5 cm in the north, whose
/// west end is a gable with the overhang `v` and a half-hip at 3.75, if
/// `hipped`.
fn jogged_house(v: f64, hipped: bool) -> House {
    let half_hip = if hipped { eave(45.0, 3.75) } else { gable() };
    House::new(
        &[
            (0.0, 0.0),
            (13.41, 0.0),
            (13.41, 8.65),
            (13.11, 8.65),
            (13.11, 8.7),
            (1.0, 8.7),
            (1.0, 8.65),
            (0.0, 8.65),
        ],
        5,
        vec![
            (eave(30.0, 3.07), 1.0),
            (gable(), 1.0),
            (eave(20.0, 3.0), 1.0),
            (eave(30.0, 3.24), 0.0),
            (eave(30.0, 3.0), 1.0),
            (half_hip, v),
            (broken(89.0, 3.0, &[(3.9, 50.0)]), 0.1),
            (eave(30.0, 3.0), 1.0),
        ],
    )
}

/// WALL-R1-04: where two hips meet on the gable's eave line the roof is the
/// same wherever the building stands.
///
/// House 1: the planes of the west and of the south and north meet in two hips
/// that end in `(4.5, 3.5)`. Without the half-hip 54.3258 m²; the half-hip is
/// the lower over 0.00366 m² of plan at the tip, `0.00366 (1 / cos 45 - 1 / cos
/// 30) = 0.00095`: 54.327, ridges 2.36, hips 19.86, eaves 27.53. Until
/// 2026-12-31 54.334 or, moved, 54.234 with 0.08 m² of the overhang bare.
/// House 2: the half-hip's plane is `3.75 + x` over the gable's strip and the
/// north plane at most 3.61, so the roof is the one of the house without a
/// half-hip, 187.719; until then 187.989 in some places.
#[test]
fn hips_that_meet_on_a_gables_eave_line_give_one_roof_in_every_pose() {
    let mut report = Report::default();
    let near = |c: &mut Case, what: &str, got: f64, want: f64| {
        if (got - want).abs() > 6e-3 {
            c.errors.push(format!("{what}={got:.4} by hand {want}"));
        }
    };
    let plain = roof(&jogged_house(1.0, false).walls()).unwrap();
    for (name, house) in [("T", t_house(0.5, true)), ("jog", jogged_house(1.0, true))] {
        let drawn = roof(&house.walls()).unwrap();
        let moves = (0..50).map(|k| {
            let (dx, dy) = (
                f64::from(k % 10) * 7.0 - 24.0,
                f64::from(k / 10) * 9.0 - 17.0,
            );
            (format!("moved {dx} {dy}"), house.moved(dx, dy))
        });
        for (pose, h) in house.poses().into_iter().chain(moves) {
            let mut c = Case::new(format!("{name}, {pose}"));
            match roof(&h.walls()) {
                Err(e) => c.errors.push(format!("{e:?}")),
                Ok(r) => {
                    c.eq("area as drawn", r.area(), drawn.area());
                    c.eq("top as drawn", max_z(&r), max_z(&drawn));
                    one_total_per_kind(&mut c, &r, &drawn);
                    if name == "T" {
                        if (r.area() - 54.327).abs() > 5e-4 {
                            c.errors
                                .push(format!("area {:.5} by hand 54.327", r.area()));
                        }
                        near(&mut c, "ridges", r.length(LineKind::Ridge), 2.36);
                        near(&mut c, "hips", r.length(LineKind::Hip), 19.86);
                        near(&mut c, "eaves", r.length(LineKind::Eave), 27.53);
                    } else {
                        c.eq("area without half-hip", r.area(), plain.area());
                        near(&mut c, "area", r.area(), 187.72);
                    }
                }
            }
            report.add(c);
        }
    }
    report.finish("hips that meet on a gable's eave line");
}

/// The plan of `r` that lies under a face, what lies under two of them once.
fn roofed(r: &Roof) -> f64 {
    let plan = |f: &tectora_roof::Face| {
        let q: Vec<V2> = f.polygon.iter().map(|p| V2::new(p[0], p[1])).collect();
        (0..q.len())
            .map(|i| q[i].cross(q[(i + 1) % q.len()]))
            .sum::<f64>()
            / 2.0
    };
    r.faces.iter().map(plan).sum::<f64>() - r.under_overhangs
}

/// Decision of 2026-12-31 on WALL-R1-04: no part of the plan inside the eave
/// outline is without a face, whatever the overhang of the gable. Until then
/// the T had 0.005, 0.020 and 0.061 m² bare at 0.2, 0.3 and 0.45, and an L of
/// 12 x 8 with a wing of 8 x 12 half the square of the overhang (0.125 at 0.5),
/// where a hip runs in from the gable's end.
#[test]
fn no_part_of_a_gables_overhang_is_bare() {
    let mut report = Report::default();
    for k in 0..=28 {
        let v = 0.1 + 0.05 * f64::from(k);
        let flare = half_hip_with_a_break(v, (5.0, 30.0), (5.25, 55.0)).0;
        let mansard = half_hip_with_a_break(v, (3.5, 60.0), (4.5, 30.0)).0;
        let side = (eave(40.0, 3.0), 0.5);
        let ell = House::new(
            &[
                (0.0, 0.0),
                (12.0, 0.0),
                (12.0, 8.0),
                (8.0, 8.0),
                (8.0, 20.0),
                (0.0, 20.0),
            ],
            3,
            vec![
                side.clone(),
                side.clone(),
                (eave(40.0, 3.0), 0.0),
                (eave(45.0, 9.8), v),
                side.clone(),
                side,
            ],
        );
        // The eave outlines as rectangles side by side.
        let houses = [
            ("flare", flare, (10.5 + v) * 9.0),
            ("mansard", mansard, (10.5 + v) * 9.0),
            ("break beside", neighbour_with_a_break(v).0, 7.0 * (3.5 + v)),
            ("T", t_house(v, true), 8.0 * 3.6 + 0.4 + (3.5 + v) * 4.4),
            (
                "jog",
                jogged_house(v, true),
                15.41 * 9.75 + 1.3 * 0.9 + (12.11 + v) * 0.95,
            ),
            ("L", ell, 13.0 * 8.5 + (8.5 + v) * 12.5),
        ];
        for (name, house, outline) in houses {
            for (pose, h) in [
                ("as drawn", house.clone()),
                ("moved", house.moved(16.0, -8.0)),
                ("mirrored", house.mirrored()),
            ] {
                let mut c = Case::new(format!("{name}, overhang {v:.2}, {pose}"));
                match roof(&h.walls()) {
                    Err(e) => c.errors.push(format!("{e:?}")),
                    Ok(r) => c.eq("roofed plan", roofed(&r), outline),
                }
                report.add(c);
            }
        }
    }
    report.finish("no part of a gable's overhang is bare");
}
