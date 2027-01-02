//! The hole the shaft cuts into the host roof: against its plan area over
//! the cosine of the pitch, over a ridge, at the join of two buildings,
//! mirrored, tiny, rounded, round, beside the roofs and on a flat roof.

use crate::support;
use crate::support::tower::*;
use serde_json::Value;
use tectora_core::edit::towers::{TOWER_PRESETS, TowerPreset, preset};
use tectora_core::geom::Point2;
use tectora_core::report::calc;
use tectora_core::tower::{MIN_SHAFT_EDGE, Tower, TowerShape};

#[test]
fn the_turret_cuts_its_shaft_out_of_the_ridge_and_adds_its_roof() {
    let alone = calc(&host());
    let mut p = host();
    p.towers.push(turret());
    let with = calc(&p);
    let roof = |v: &Value| f(&v["totals"]["roof_area"]);
    let parts = |v: &Value| -> f64 {
        v["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| f(&p["quantities"]["roof_area"]))
            .sum()
    };
    let tower = &with["towers"][0];
    let tower_roof = f(&tower["roof_area"]);
    let t = turret();
    let rr = t.calculate().unwrap();
    assert!((tower_roof - rr.roof_area()).abs() < 1e-9);
    // The shaft stands on both faces of the ridge: its hole is its plan
    // area (a rounded square) over cos 40°, the same on either side.
    let plan = 4.36 * 4.36 - (4.0 - std::f64::consts::PI) * 0.8 * 0.8;
    let hole = plan / PITCH.to_radians().cos();
    let cut = parts(&alone) - parts(&with);
    assert!(
        (cut - hole).abs() < 0.01 * hole,
        "hole {cut} m², expected {hole} m²"
    );
    // Totals: the roof minus the hole plus the tower's roof.
    assert!(
        (roof(&with) - (roof(&alone) - cut + tower_roof)).abs() < 1e-6,
        "{} vs {} - {cut} + {tower_roof}",
        roof(&with),
        roof(&alone)
    );
    // The shaft stands in the roof, its base above the ridge; its walls go
    // from the roof (lowest at the shaft's sides away from the ridge) up to
    // 17 m.
    let shaft = &tower["shaft"];
    assert_eq!(shaft["on_roof"], true);
    assert_eq!(shaft["base_below_roof"], false);
    let ridge = EAVE + 6.0 * PITCH.to_radians().tan();
    let zs: Vec<f64> = shaft["bottom"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| f(&p[2]))
        .collect();
    let lowest = ridge - (2.18 + 0.05) * PITCH.to_radians().tan();
    assert!(
        zs.iter().all(|&z| z <= ridge + 1e-6 && z >= lowest - 1e-6),
        "{zs:?}"
    );
    let wall = f(&shaft["wall_area"]);
    let perimeter = 4.0 * (4.36 - 1.6) + 2.0 * std::f64::consts::PI * 0.8;
    assert!(
        wall > perimeter * (17.0 - ridge) && wall < perimeter * (17.0 - lowest),
        "{wall}"
    );
}

/// Audit MATH-008: a square shaft 4 × 4 m on the ridge: the front and back
/// walls stand on the roof 2 m below the ridge's plan line, the sides run
/// over the ridge (mean roof height halfway). Exact, but for the 5 cm
/// the roof is read outside the shaft.
#[test]
fn the_shaft_walls_follow_the_roof_over_the_ridge() {
    let mut p = host();
    let mut t = Tower::pyramid(Point2::new(15.0, 6.0), 4.0, 17.0, 3.0);
    t.label = String::new();
    p.towers.push(t);
    let v = calc(&p);
    let tan = PITCH.to_radians().tan();
    let ridge = EAVE + 6.0 * tan;
    let front = ridge - 2.05 * tan;
    let sides_mean = ridge - 1.025 * tan;
    let exact = 2.0 * 4.0 * (17.0 - front) + 2.0 * 4.0 * (17.0 - sides_mean);
    let wall = f(&v["towers"][0]["shaft"]["wall_area"]);
    assert!((wall - exact).abs() < 0.01 * exact, "{wall} vs {exact}");
}

/// Audit MATH-002/004: the hole of a shaft with a tiny corner radius, a
/// small round shaft or a many-sided one is its true plan area over the
/// cosine of the pitch, and the building keeps the standard calculation.
#[test]
fn every_shaft_is_cut_by_its_true_plan_area() {
    let alone = calc(&host());
    let parts = |v: &Value| -> f64 {
        v["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| f(&p["quantities"]["roof_area"]))
            .sum()
    };
    let base = parts(&alone);
    let mut cases: Vec<(String, Tower)> = Vec::new();
    for r in [1e-9, 1e-7, 1e-4, 1e-3, 5e-3, 0.01, 0.02, 0.05, 0.1, 0.5] {
        let mut t = Tower::pyramid(Point2::new(15.0, 3.0), 2.0, 14.0, 1.5);
        t.corner_radius = r;
        cases.push((format!("radius {r}"), t));
    }
    for w in [0.2, 0.3, 0.5, 2.0, 4.0] {
        let mut t = Tower::pyramid(Point2::new(15.0, 3.0), w, 14.0, 1.5);
        t.shape = TowerShape::Circle;
        cases.push((format!("circle {w}"), t));
        let mut p = Tower::pyramid(Point2::new(15.0, 3.0), w, 14.0, 1.5);
        p.shape = TowerShape::Polygon;
        p.sides = 64;
        cases.push((format!("64-gon {w}"), p));
    }
    let cos = PITCH.to_radians().cos();
    for (name, t) in cases {
        assert!(t.problems().is_empty(), "{name}: {:?}", t.problems());
        let plan = t.calculate().unwrap().base_area;
        let mut p = host();
        p.towers.push(t);
        let v = calc(&p);
        let cut = base - parts(&v);
        let hole = plan / cos;
        assert!(
            (cut - hole).abs() < 0.005 * hole + 1e-3,
            "{name}: cut {cut} m², expected {hole} m²"
        );
        let warnings = serde_json::to_string(&v["parts"][0]["geometry"]["warnings"]).unwrap();
        assert!(["[]", "null"].contains(&&*warnings), "{name}: {warnings}");
    }
}

/// Audit MATH-010: a mirrored building's tower is the mirror image of the
/// tower, also for a shape symmetric about one axis only (a triangle).
#[test]
fn a_mirrored_towers_shaft_is_the_mirror_image() {
    use tectora_core::edit::transform::{PlanMap, transform_part};
    for sides in [3u32, 4, 5, 8] {
        let mut t = Tower::pyramid(Point2::new(15.0, 3.0), 2.0, 14.0, 1.5);
        t.shape = TowerShape::Polygon;
        t.sides = sides;
        t.rotation_deg = 10.0;
        let mut p = host();
        p.towers.push(t.clone());
        let m = PlanMap::Mirror {
            centre: Point2::new(15.0, 6.0),
            deg: 0.0,
        };
        transform_part(&mut p, 0, m, 0);
        let got = p.towers[0].footprint();
        let want: Vec<Point2> = t.footprint().iter().map(|&q| m.apply(q)).collect();
        for w in &want {
            assert!(
                got.iter().any(|g| g.distance(*w) < 1e-3),
                "{sides} sides: {w:?} not in {got:?}"
            );
        }
    }
}

/// Audit ERR-005: a shaft wider than the building takes all of its roof;
/// the warning names the tower, not a chimney the job does not have.
#[test]
fn a_shaft_that_takes_the_whole_roof_is_named_in_the_warning() {
    let mut p = host();
    p.towers
        .push(Tower::pyramid(Point2::new(15.0, 6.0), 40.0, 17.0, 2.0));
    let geos = tectora_core::calc::generate_project(&p);
    let w = geos[0]
        .warnings
        .iter()
        .find(|w| w.kind == tectora_core::check::WarningKind::NoRoofArea)
        .unwrap_or_else(|| panic!("no_roof_area: {:?}", geos[0].warnings));
    assert_eq!(w.towers, vec![0], "{w:?}");
    // A chimney over the whole building is no tower's doing.
    let mut c = host();
    c.chimneys.push(tectora_core::model::Chimney {
        corners: [(-5.0, -5.0), (35.0, -5.0), (35.0, 17.0), (-5.0, 17.0)]
            .map(|(x, y)| Point2::new(x, y))
            .to_vec(),
        height: 17.0,
    });
    c.towers
        .push(Tower::pyramid(Point2::new(60.0, 6.0), 3.0, 17.0, 2.0));
    let geos = tectora_core::calc::generate_project(&c);
    for w in &geos[0].warnings {
        assert!(w.towers.is_empty(), "{w:?}");
    }
}

/// Audit r2 MATH-001: a square shaft with rounded corners on one face has
/// its front (WV) and back (WH) abutment, each as long as the straight
/// side, as the sharp square has; the dialog's baroque preset included.
#[test]
fn a_rounded_shaft_on_a_face_keeps_its_front_and_back_abutments() {
    let mut cases: Vec<(String, Tower, f64)> = Vec::new();
    for w in [0.8, 1.0, 1.2, 1.5, 3.0, 4.4] {
        let t = preset(TowerPreset::Baroque, Point2::new(15.0, 3.0), w, 20.0);
        let side = w - 2.0 * t.corner_radius;
        cases.push((format!("baroque {w}"), t, side));
    }
    for r in [0.0, 0.01, 0.02, 0.03, 0.05, 0.08, 0.2, 0.5, 0.8] {
        let mut t = Tower::pyramid(Point2::new(15.0, 3.0), 2.0, 20.0, 1.5);
        t.corner_radius = r;
        // A corner whose whole arc is under the shortest edge of the cut
        // stays a sharp corner of it: the side is then the full width.
        let side = if r * 2f64.sqrt() < MIN_SHAFT_EDGE {
            2.0
        } else {
            2.0 - 2.0 * r
        };
        cases.push((format!("square 2, radius {r}"), t, side));
    }
    for (name, t, side) in cases {
        let mut p = host();
        p.towers.push(t);
        let v = calc(&p);
        let (wv, wh) = (code(&v, "WV"), code(&v, "WH"));
        assert!(
            (wv - side).abs() < 0.03 * side + 0.011 && (wh - side).abs() < 0.03 * side + 0.011,
            "{name}: WV {wv}, WH {wh}, straight side {side}, codes {}",
            v["codes"]
        );
    }
}

/// Audit r2 MATH-001: for every preset at the usual sizes the cut keeps
/// the tower's own symmetry (mirror image about both of its axes for the
/// shapes that have it), so its straight sides keep their direction.
#[test]
fn every_presets_cut_is_mirror_symmetric_to_the_towers_axes() {
    for kind in TOWER_PRESETS {
        for w in [0.8, 1.0, 1.2, 2.0, 3.0, 4.4, 12.0] {
            let mut t = preset(kind, Point2::new(0.0, 0.0), w, 20.0);
            t.rotation_deg = 0.0;
            let fp = t.footprint();
            assert!(fp.len() >= 4, "{kind:?} {w}: {fp:?}");
            for q in &fp {
                for m in [Point2::new(-q.x, q.y), Point2::new(q.x, -q.y)] {
                    assert!(
                        fp.iter().any(|p| p.distance(m) < 1e-6),
                        "{kind:?} {w}: {q:?} has no mirror image {m:?} in {fp:?}"
                    );
                }
            }
        }
    }
}

/// Audit r2 MATH-011: the smallest shafts are cut as a polygon of a few
/// corners of their own area, never a sliver or corners 1 cm apart, and
/// the roof keeps the standard calculation.
#[test]
fn a_tiny_shaft_is_cut_as_a_small_regular_polygon() {
    let alone = calc(&host());
    let parts = |v: &Value| -> f64 {
        v["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["quantities"]["roof_area"].as_f64().unwrap())
            .sum()
    };
    let mut cases: Vec<(String, Tower)> = Vec::new();
    for w in [0.1, 0.105, 0.12, 0.15, 0.2] {
        let mut c = Tower::pyramid(Point2::new(15.0, 3.0), w, 14.0, 0.5);
        c.shape = TowerShape::Circle;
        cases.push((format!("circle {w}"), c));
        let mut g = Tower::pyramid(Point2::new(15.0, 3.0), w, 14.0, 0.5);
        g.shape = TowerShape::Polygon;
        g.sides = 64;
        cases.push((format!("64-gon {w}"), g));
    }
    let mut sq = Tower::pyramid(Point2::new(15.0, 3.0), 0.1, 14.0, 0.5);
    sq.corner_radius = 0.05;
    cases.push(("square 0.1, radius 0.05".into(), sq));
    for (name, t) in cases {
        assert!(t.problems().is_empty(), "{name}: {:?}", t.problems());
        let fp = t.footprint();
        let n = fp.len();
        assert!(n >= 4, "{name}: {n} corners");
        let shortest = (0..n)
            .map(|i| fp[i].distance(fp[(i + 1) % n]))
            .fold(f64::MAX, f64::min);
        // At least the minimum edge, or the square of the shaft's area.
        assert!(
            shortest >= MIN_SHAFT_EDGE - 1e-9 || n == 4,
            "{name}: an edge of {shortest} m"
        );
        let plan = t.calculate().unwrap().base_area;
        let mut p = host();
        p.towers.push(t);
        let v = calc(&p);
        let cut = parts(&alone) - parts(&v);
        let hole = plan / PITCH.to_radians().cos();
        assert!((cut - hole).abs() < 0.002, "{name}: cut {cut}, hole {hole}");
        let warnings = serde_json::to_string(&v["parts"][0]["geometry"]["warnings"]).unwrap();
        assert!(["[]", "null"].contains(&&*warnings), "{name}: {warnings}");
        // The abutment is about the shaft's perimeter (an ellipse on the
        // 40° face), not three times it.
        let abut = code(&v, "WV") + code(&v, "WH") + code(&v, "WS");
        let perimeter = t_perimeter_on_face(plan);
        assert!(
            abut > 0.0 && abut < 1.35 * perimeter,
            "{name}: abutment {abut}, about {perimeter}"
        );
    }
}

/// The perimeter of a circle of plan area `plan` on the 40° face, as an
/// ellipse (Ramanujan): the upper bound of a fair cut's abutment.
fn t_perimeter_on_face(plan: f64) -> f64 {
    let r = (plan / std::f64::consts::PI).sqrt();
    let (a, b) = (r / PITCH.to_radians().cos(), r);
    let h = ((a - b) / (a + b)).powi(2);
    std::f64::consts::PI * (a + b) * (1.0 + 3.0 * h / (10.0 + (4.0 - 3.0 * h).sqrt()))
}

/// Audit r2 MATH-009: a square shaft 4 × 4 m on the ridge of the 40° hip
/// roof, base 17 m: its front and back walls stand on the roof 2 m off the
/// ridge line, its sides run over the ridge (the mean of both ends'
/// heights): 2 · 4 · (17 − 11.3564) + 2 · 4 · (17 − 12.1955) = 83.585 m².
#[test]
fn the_shaft_walls_over_a_ridge_match_the_closed_form() {
    let mut p = host();
    p.towers
        .push(Tower::pyramid(Point2::new(15.0, 6.0), 4.0, 17.0, 3.0));
    let v = calc(&p);
    let tan = PITCH.to_radians().tan();
    let ridge = EAVE + 6.0 * tan;
    let front = EAVE + 4.0 * tan;
    let exact = 2.0 * 4.0 * (17.0 - front) + 2.0 * 4.0 * (17.0 - (front + ridge) / 2.0);
    let wall = v["towers"][0]["shaft"]["wall_area"].as_f64().unwrap();
    assert!((wall - exact).abs() < 0.01, "{wall} vs {exact}");
}

/// Audit r2 MATH-008 (round 1 MATH-012): a round shaft standing where a
/// lower wing joins the house leaves no plan "without a roof": its hole is
/// the shaft's, not a face the join lost. A chimney of the same shape
/// neither.
#[test]
fn a_shaft_at_the_join_of_two_buildings_is_no_uncovered_plan() {
    let mut p = host();
    let wing = support::uniform(
        &[(11.0, -8.0), (19.0, -8.0), (19.0, 2.0), (11.0, 2.0)],
        40.0,
        5.0,
        0.0,
    );
    p.parts.push(wing.parts[0].clone());
    let mut t = Tower::pyramid(Point2::new(15.0, 0.0), 2.0, 16.0, 3.0);
    t.shape = TowerShape::Circle;
    let mut with_tower = p.clone();
    with_tower.towers.push(t.clone());
    let mut with_chimney = p.clone();
    with_chimney.chimneys.push(tectora_core::model::Chimney {
        corners: t.footprint(),
        height: 16.0,
    });
    for (name, q) in [("tower", with_tower), ("chimney", with_chimney)] {
        let v = calc(&q);
        let w = serde_json::to_string(&v["parts"]).unwrap();
        assert!(!w.contains("uncovered_plan"), "{name}: {w}");
    }
}

/// Every valid shaft, whatever its shape, size and turn: the cut's outline
/// has the plan area, is convex as the core reads it, has no side under the
/// minimum unless the shaft itself is that small, and at most 32 corners.
#[test]
fn r20_every_valid_shafts_cut_is_a_polygon_the_core_takes() {
    let mut bad = Vec::new();
    let mut n = 0;
    for &w in &[
        0.1, 0.12, 0.15, 0.19, 0.2, 0.25, 0.3, 0.5, 1.0, 2.0, 4.36, 10.0, 100.0,
    ] {
        for &rot in &[0.0, 10.0, 33.0, 45.0, 81.01] {
            let mut shapes: Vec<(String, Tower)> = Vec::new();
            for &d in &[0.1, 0.3, 1.0, 7.0] {
                for &cr in &[0.0, 0.01, 0.05, 0.3] {
                    let mut t = Tower::pyramid(Point2::new(15.0, 3.0), w, 14.0, 1.5);
                    t.depth = Some(d);
                    t.corner_radius = cr;
                    t.rotation_deg = rot;
                    shapes.push((format!("rect {w}x{d} r{cr} rot{rot}"), t));
                }
            }
            for &s in &[3u32, 5, 6, 8, 12, 17, 32, 64] {
                for &cr in &[0.0, 0.01, 0.05] {
                    let mut t = Tower::pyramid(Point2::new(15.0, 3.0), w, 14.0, 1.5);
                    t.shape = TowerShape::Polygon;
                    t.sides = s;
                    t.corner_radius = cr;
                    t.rotation_deg = rot;
                    shapes.push((format!("{s}-gon {w} r{cr} rot{rot}"), t));
                }
            }
            let mut c = Tower::pyramid(Point2::new(15.0, 3.0), w, 14.0, 1.5);
            c.shape = TowerShape::Circle;
            c.rotation_deg = rot;
            shapes.push((format!("circle {w} rot{rot}"), c));
            for (name, t) in shapes {
                if !t.problems().is_empty() {
                    continue;
                }
                n += 1;
                let fp = t.footprint();
                let plan = t.calculate().unwrap().base_area;
                let m = fp.len();
                let shortest = (0..m)
                    .map(|i| fp[i].distance(fp[(i + 1) % m]))
                    .fold(f64::INFINITY, f64::min);
                let mut why = Vec::new();
                if !(3..=32).contains(&m) {
                    why.push(format!("{m} corners"));
                }
                if (area(&fp) - plan).abs() > 1e-6 * plan.max(1.0) {
                    why.push(format!("area {} vs plan {plan}", area(&fp)));
                }
                if !tectora_core::planar::turns_one_way(&fp) {
                    why.push("not convex as the core reads it".into());
                }
                if shortest < 0.02 {
                    why.push(format!(
                        "a side of {shortest:.4} m (the core merges points within 2 cm)"
                    ));
                }
                if !why.is_empty() {
                    bad.push(format!("{name}: {}", why.join("; ")));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {n} shafts:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn p03_a_tower_beside_the_roofs_cuts_nothing_and_stands_on_the_ground() {
    let mut p = host();
    p.towers
        .push(Tower::pyramid(Point2::new(60.0, 6.0), 4.0, 5.0, 3.0));
    let alone = calc(&host());
    let with = calc(&p);
    assert!((parts(&with) - parts(&alone)).abs() < 1e-9);
    let sh = &with["towers"][0]["shaft"];
    assert_eq!(sh["on_roof"], false);
    assert_eq!(sh["base_below_roof"], false);
    assert!(
        (f(&sh["wall_area"]) - 16.0 * 5.0).abs() < 1e-9,
        "{}",
        sh["wall_area"]
    );
}

#[test]
fn p05_a_square_shaft_on_one_face_has_its_exact_wall_area_and_hole() {
    // On the south face (y 0..6), x 14..16, y 2..4, base 14 m, no rotation:
    // roof height at y is 8 + y*tan40. The probe points lie 5 cm outside
    // the corners along the diagonal.
    let mut p = host();
    p.towers
        .push(Tower::pyramid(Point2::new(15.0, 3.0), 2.0, 14.0, 2.0));
    let alone = calc(&host());
    let with = calc(&p);
    let tan = 40f64.to_radians().tan();
    let hole = 4.0 / 40f64.to_radians().cos();
    assert!(
        (parts(&alone) - parts(&with) - hole).abs() < 1e-6,
        "hole {}",
        parts(&alone) - parts(&with)
    );
    // Exact wall above the roof: two side walls (mean roof height at y=3),
    // the low wall at y=2 and the high wall at y=4.
    let exact = 2.0 * 2.0 * (14.0 - (8.0 + 3.0 * tan))
        + 2.0 * (14.0 - (8.0 + 2.0 * tan))
        + 2.0 * (14.0 - (8.0 + 4.0 * tan));
    let wall = f(&with["towers"][0]["shaft"]["wall_area"]);
    assert!(
        (wall - exact).abs() < 0.02 * exact,
        "shaft wall {wall} vs exact {exact}"
    );
}

#[test]
fn p06_a_round_shaft_cuts_its_circle_over_the_cosine() {
    let mut p = host();
    let mut t = Tower::pyramid(Point2::new(15.0, 3.0), 2.0, 14.0, 2.0);
    t.shape = TowerShape::Circle;
    p.towers.push(t);
    let alone = calc(&host());
    let with = calc(&p);
    let hole = PI / 40f64.to_radians().cos();
    let cut = parts(&alone) - parts(&with);
    assert!(
        (cut - hole).abs() < 0.01 * hole,
        "round hole {cut} vs {hole}"
    );
}

#[test]
fn p20_a_flat_roof_job_loses_the_shaft_and_gains_the_tower() {
    let mut p = host();
    p.flat_roof = true;
    let alone = calc(&p);
    p.towers
        .push(Tower::pyramid(Point2::new(15.0, 6.0), 2.0, 14.0, 2.0));
    let with = calc(&p);
    let tower = f(&with["towers"][0]["roof_area"]);
    assert!(
        (parts(&alone) - parts(&with) - 4.0).abs() < 1e-6,
        "flat hole {}",
        parts(&alone) - parts(&with)
    );
    assert!((roof(&with) - (roof(&alone) - 4.0 + tower)).abs() < 1e-6);
}

/// Cases written with `support::tower::preset_tier`: a tier copied from the
/// pyramid's and `f` reading a missing number as NaN.
mod with_preset_tiers {
    use super::*;
    use crate::support::tower::preset_tier::parts;

    /// The same shafts on a roof: the building keeps its roof and loses the
    /// shaft's plan area over the cosine (only shafts wholly on one face).
    #[test]
    pub(super) fn r21_small_and_odd_shafts_on_one_face_are_cut_by_their_plan_area() {
        let base = parts(&calc(&host()));
        let cos = PITCH.to_radians().cos();
        let mut bad = Vec::new();
        let mut cases: Vec<(String, Tower)> = Vec::new();
        for &w in &[0.1, 0.12, 0.15, 0.19] {
            for &s in &[3u32, 5, 8, 17, 64] {
                let mut t = Tower::pyramid(Point2::new(15.0, 3.0), w, 14.0, 1.5);
                t.shape = TowerShape::Polygon;
                t.sides = s;
                t.rotation_deg = 33.0;
                cases.push((format!("{s}-gon {w}"), t));
            }
            let mut c = Tower::pyramid(Point2::new(15.0, 3.0), w, 14.0, 1.5);
            c.shape = TowerShape::Circle;
            cases.push((format!("circle {w}"), c));
            let mut r = Tower::pyramid(Point2::new(15.0, 3.0), 3.0, 14.0, 1.5);
            r.depth = Some(w);
            r.rotation_deg = 33.0;
            cases.push((format!("rect 3x{w} turned"), r));
        }
        for &(w, d, cr) in &[(2.0, 1.0, 0.45), (1.0, 3.0, 0.2), (0.4, 0.4, 0.19)] {
            let mut r = Tower::pyramid(Point2::new(15.0, 3.0), w, 14.0, 1.5);
            r.depth = Some(d);
            r.corner_radius = cr;
            r.rotation_deg = 17.0;
            cases.push((format!("rect {w}x{d} r{cr} turned"), r));
        }
        for (name, t) in cases {
            if !t.problems().is_empty() {
                continue;
            }
            let plan = t.calculate().unwrap().base_area;
            let mut p = host();
            p.towers.push(t);
            let v = calc(&p);
            let cut = base - parts(&v);
            let hole = plan / cos;
            let err = v["parts"][0]["geometry"]["error"].clone();
            let warn = serde_json::to_string(&v["parts"][0]["geometry"]["warnings"]).unwrap();
            if !err.is_null()
                || (cut - hole).abs() > 0.005 * hole + 1e-3
                || !["[]", "null"].contains(&&*warn)
            {
                bad.push(format!(
                    "{name}: cut {cut:.4} vs {hole:.4}, error {err}, warnings {warn}"
                ));
            }
        }
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    }

    /// Towers on each other, and a tower on a chimney: the overlap is warned.
    #[test]
    pub(super) fn r22_shafts_on_each_other_or_on_a_chimney_carry_the_overlap_warning() {
        let kinds = |p: &tectora_core::Project| -> String {
            let v = calc(p);
            serde_json::to_string(&v["parts"][0]["geometry"]["warnings"]).unwrap()
        };
        let mut p = host();
        p.towers
            .push(Tower::pyramid(Point2::new(15.0, 3.0), 2.0, 14.0, 1.5));
        assert!(!kinds(&p).contains("objects_overlap"), "one tower alone");
        p.towers
            .push(Tower::pyramid(Point2::new(16.0, 3.0), 2.0, 14.0, 1.5));
        assert!(
            kinds(&p).contains("objects_overlap"),
            "two shafts 1 m apart, 2 m wide: {}",
            kinds(&p)
        );
        let mut c = host();
        c.towers
            .push(Tower::pyramid(Point2::new(15.0, 3.0), 2.0, 14.0, 1.5));
        c.chimneys.push(tectora_core::model::Chimney {
            corners: [(14.5, 2.5), (15.5, 2.5), (15.5, 3.5), (14.5, 3.5)]
                .map(|(x, y)| Point2::new(x, y))
                .to_vec(),
            height: 10.0,
        });
        assert!(
            kinds(&c).contains("objects_overlap"),
            "a chimney inside a shaft: {}",
            kinds(&c)
        );
        // A tower with problems is cut out of nothing and overlaps nothing.
        let mut b = host();
        b.towers
            .push(Tower::pyramid(Point2::new(15.0, 3.0), 2.0, 14.0, 1.5));
        let mut broken = Tower::pyramid(Point2::new(15.0, 3.0), 2.0, 14.0, 1.5);
        broken.tiers.clear();
        b.towers.push(broken);
        assert!(!kinds(&b).contains("objects_overlap"), "{}", kinds(&b));
    }
}

/// A tower standing on the ridge with its base under it is named with how
/// far the ridge stands above its base: the ridge of a gable house 10 by 8 m
/// at 40 degrees with overhangs of 0.5 m (eave 3 m at the overhang's edge) is
/// 3 + 4.5 tan 40 m high. The two planes meet on the ridge to a float's
/// noise, so the tower's axis lies on neither of them by the plan test alone.
#[test]
fn a_tower_on_the_ridge_is_named_with_the_ridge_above_its_base() {
    use tectora_core::check::WarningKind;
    let mut p = support::rect(
        10.0,
        8.0,
        [
            (40.0, 3.0, 0.5),
            (90.0, 3.0, 0.5),
            (40.0, 3.0, 0.5),
            (90.0, 3.0, 0.5),
        ],
    );
    p.towers
        .push(Tower::pyramid(Point2::new(5.0, 4.0), 1.0, 4.0, 1.0));
    let want = 3.0 + 4.5 * support::tan(40.0) - 4.0;
    let geos = tectora_core::calc::generate_project(&p);
    let w = geos[0]
        .warnings
        .iter()
        .find(|w| w.kind == WarningKind::TowerBaseBelowRoof)
        .unwrap_or_else(|| panic!("{:?}", geos[0].warnings));
    assert!((w.value - want).abs() < 1e-9, "{} vs {want}", w.value);
}

/// A gable house 10 x 8 m at 45 degrees, eave 3 m at overhangs of 0.5 m: its
/// roof is 3.5 + min(y, 8 - y) high over x -0.5..10.5, y -0.5..8.5.
fn gable_45() -> tectora_core::Project {
    let (e, g) = ((45.0, 3.0, 0.5), (90.0, 3.0, 0.5));
    support::rect(10.0, 8.0, [e, g, e, g])
}

/// The cladding of a square shaft on [`gable_45`] in closed form: each side
/// is cut where it crosses the eaves, the verges and the ridge; between two
/// cuts the roof under the side is linear, so its height halfway times the
/// length is exact. No roof under the side: from the ground.
fn cladding_on_gable_45(t: &Tower) -> f64 {
    let (s, c) = t.rotation_deg.to_radians().sin_cos();
    let h = t.width / 2.0;
    let at = |x: f64, y: f64| (t.center.x + x * c - y * s, t.center.y + x * s + y * c);
    let k = [at(-h, -h), at(h, -h), at(h, h), at(-h, h)];
    let mut sum = 0.0;
    for i in 0..4 {
        let (a, b) = (k[i], k[(i + 1) % 4]);
        let mut cuts = vec![0.0, 1.0];
        for (at, from, d) in [
            (-0.5, a.0, b.0 - a.0),
            (10.5, a.0, b.0 - a.0),
            (-0.5, a.1, b.1 - a.1),
            (4.0, a.1, b.1 - a.1),
            (8.5, a.1, b.1 - a.1),
        ] {
            let u = (at - from) / d;
            if u > 0.0 && u < 1.0 {
                cuts.push(u);
            }
        }
        cuts.sort_by(f64::total_cmp);
        for w in cuts.windows(2) {
            let m = (w[0] + w[1]) / 2.0;
            let (x, y) = (a.0 + (b.0 - a.0) * m, a.1 + (b.1 - a.1) * m);
            let roof = (-0.5..10.5).contains(&x) && (-0.5..8.5).contains(&y);
            let z = if roof { 3.5 + y.min(8.0 - y) } else { 0.0 };
            sum += t.width * (w[1] - w[0]) * (t.base_height - z);
        }
    }
    sum
}

fn cladding(t: &Tower) -> f64 {
    let mut p = gable_45();
    p.towers.push(t.clone());
    f(&calc(&p)["towers"][0]["shaft"]["wall_area"])
}

/// GEO-015, hunt whole-objects TOW-07: a shaft over the verge is clad from
/// the roof as far as the roof goes and from the ground beyond. Width 2, base
/// 10: 2 (10 - 7) on the roof, twice 3 + 10 across the verge, 20 outside.
#[test]
fn a_shaft_over_the_verge_is_clad_from_the_roof_and_from_the_ground() {
    for (width, base, want) in [(2.0, 10.0, 53.0), (0.5, 8.0, 8.6875)] {
        let t = Tower::pyramid(Point2::new(10.5, 4.0), width, base, 1.0);
        let exact = cladding_on_gable_45(&t);
        assert!((exact - want).abs() < 1e-9, "{exact} vs {want}");
        let got = cladding(&t);
        assert!((got - want).abs() < 1e-6, "width {width}: {got} vs {want}");
    }
}

/// GEO-015, GAP-MATH-01: a side is clad from the roof under its own line, not
/// from what lies 5 cm beyond it: a front 3 cm inside the eave from the roof,
/// a back 3 cm before the ridge from its own face.
#[test]
fn a_shaft_side_is_clad_from_the_roof_under_its_own_line() {
    for y in [-0.47, 1.0, 1.97, 3.0, 4.03, 6.47] {
        let t = Tower::pyramid(Point2::new(5.0, y + 1.0), 2.0, 9.0, 1.0);
        let (got, want) = (cladding(&t), cladding_on_gable_45(&t));
        assert!((got - want).abs() < 1e-6, "front at y {y}: {got} vs {want}");
    }
    // The front on the eave line itself: no roof before it, from the ground.
    let t = Tower::pyramid(Point2::new(5.0, 0.5), 2.0, 9.0, 1.0);
    let want = 2.0 * 9.0 + 2.0 * 2.0 * (9.0 - 4.0) + 2.0 * (9.0 - 5.0);
    let got = cladding(&t);
    assert!((got - want).abs() < 1e-6, "on the eave: {got} vs {want}");
}

/// GEO-015: turned shafts of any size over the verges, eaves, corners and the
/// ridge have the closed form's cladding.
#[test]
fn shafts_anywhere_on_a_gable_roof_have_their_closed_form_cladding() {
    let mut bad = Vec::new();
    for (i, x) in [-0.42, 0.3, 5.0, 9.7, 10.2, 10.62, 11.1]
        .into_iter()
        .enumerate()
    {
        for (j, y) in [-0.62, 0.2, 2.1, 3.7, 4.2, 7.9, 8.62]
            .into_iter()
            .enumerate()
        {
            for rot in [0.0, 17.0, 45.0, 81.0] {
                let mut t = Tower::pyramid(Point2::new(x, y), 1.0, 9.0, 1.0);
                t.width = [0.2, 0.6, 1.3, 3.0][(i + j) % 4];
                t.rotation_deg = rot;
                let (got, want) = (cladding(&t), cladding_on_gable_45(&t));
                if !got.is_finite() || (got - want).abs() >= 1e-3 {
                    bad.push(format!("{x} {y} {} m {rot} deg: {got} vs {want}", t.width));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong:\n{}", bad.len(), bad.join("\n"));
}

/// GEO-015, CODE-003: a side that crosses a verge, an eave or the ridge at a
/// few degrees is cut where it crosses, not where a line beside it does. A
/// shaft 2 m wide whose side lies near the line, turned by 0.5 to 10 degrees.
#[test]
fn a_shaft_side_at_a_small_angle_to_a_roof_edge_is_cut_where_it_crosses() {
    // The reviewer's four figures, so that the closed form is checked too.
    for (x, rot, want) in [
        (9.5, 1.0, 37.552),
        (11.5, 1.0, 73.449),
        (9.5, 3.0, 37.653),
        (11.5, 5.0, 73.270),
    ] {
        let mut t = Tower::pyramid(Point2::new(x, 2.5), 2.0, 10.0, 1.0);
        t.rotation_deg = rot;
        let exact = cladding_on_gable_45(&t);
        assert!((exact - want).abs() < 1e-3, "{x} {rot}: {exact} vs {want}");
    }
    let mut bad = Vec::new();
    for (x, y) in [
        // Across the verge x = 10.5 from inside and from beyond it.
        (9.5, 2.5),
        (9.497, 2.5),
        (9.503, 2.5),
        (11.5, 2.5),
        (11.497, 2.5),
        (11.503, 2.5),
        // The same at the ridge's end, the eave y = -0.5 and the ridge y = 4.
        (9.5, 4.3),
        (11.5, 4.3),
        (5.0, 0.5),
        (5.0, -1.5),
        (5.0, 3.0),
        (5.0, 5.0),
    ] {
        for k in 1..=20 {
            for turn in [0.0, 90.0] {
                let mut t = Tower::pyramid(Point2::new(x, y), 2.0, 10.0, 1.0);
                t.rotation_deg = f64::from(k) * 0.5 + turn;
                let (got, want) = (cladding(&t), cladding_on_gable_45(&t));
                if !got.is_finite() || (got - want).abs() >= 1e-4 {
                    bad.push(format!("{x} {y} {} deg: {got} vs {want}", t.rotation_deg));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} wrong:\n{}", bad.len(), bad.join("\n"));
}

/// GEO-015, CODE-003: a side along the verge x = 10.5. It is clad from the
/// roof when roof lies under its own line and goes on for 5 mm before it. The
/// shaft is 2 m wide, y 1.5..3.5, base 10; the roof there is 3.5 + y high, so
/// a side along y stands 4 m high on it, the one at y 1.5 5 m, at 3.5 3 m.
#[test]
fn a_shaft_side_along_a_verge_needs_roof_under_and_before_it() {
    for (x, want) in [
        // The shaft inside, its east side 6 and 3 mm before the verge, on it.
        (9.494, 8.0 + 10.0 + 6.0 + 8.0),
        (9.497, 8.0 + 10.0 + 6.0 + 20.0),
        (9.5, 8.0 + 10.0 + 6.0 + 20.0),
        // Beyond, its west side 3 mm inside the verge, on it, 3 mm outside.
        (
            11.497,
            8.0 + (20.0 - 0.003 * 5.0) + (20.0 - 0.003 * 7.0) + 20.0,
        ),
        (11.5, 8.0 + 20.0 + 20.0 + 20.0),
        (11.503, 80.0),
    ] {
        let t = Tower::pyramid(Point2::new(x, 2.5), 2.0, 10.0, 1.0);
        let got = cladding(&t);
        assert!((got - want).abs() < 1e-6, "centre x {x}: {got} vs {want}");
    }
    // The corners of the drawn shaft agree: 3 mm beyond, all on the ground.
    let mut p = gable_45();
    p.towers
        .push(Tower::pyramid(Point2::new(11.503, 2.5), 2.0, 10.0, 1.0));
    let v = calc(&p);
    for c in v["towers"][0]["shaft"]["bottom"].as_array().unwrap() {
        assert_eq!(f(&c[2]), 0.0, "{c}");
    }
}

/// `p` turned by `deg` about the origin, its corners to the last digit
/// (`exact`) or to the millimetre, as the editor stores them.
fn turned(p: &tectora_core::Project, deg: f64, exact: bool) -> tectora_core::Project {
    use tectora_core::edit::transform::{PlanMap, transform_part};
    let mut p = p.clone();
    let m = PlanMap::Rotate {
        centre: Point2::new(0.0, 0.0),
        deg,
    };
    if !exact {
        for i in (0..p.parts.len()).rev() {
            transform_part(&mut p, i, m, 0);
        }
        return p;
    }
    assert!(p.dormers.is_empty());
    for e in p.parts.iter_mut().flat_map(|x| &mut x.edges) {
        e.start = turn(e.start, deg);
    }
    for t in &mut p.towers {
        t.center = turn(t.center, deg);
        t.rotation_deg += deg;
    }
    p
}

fn turn(p: Point2, deg: f64) -> Point2 {
    let (s, c) = deg.to_radians().sin_cos();
    Point2::new(p.x * c - p.y * s, p.x * s + p.y * c)
}

const TURNS: [f64; 9] = [0.0, 1.0, 7.0, 17.0, 30.0, 33.0, 45.0, 73.0, 90.0];

fn wall_of(p: &tectora_core::Project) -> f64 {
    f(&calc(p)["towers"][0]["shaft"]["wall_area"])
}

/// GEO-015, R2B-01: the back of a shaft on the front of a gable dormer is
/// clad from the dormer's roof at every turn of the house. House 12 x 8 m,
/// 40 degrees, eave 3 m at y -0.5; dormer front from (2, 1) to (4, 1), 1 m
/// high at its middle, 45 degrees; shaft 2 m wide, y -1..1, base 6 m.
#[test]
fn a_shaft_before_a_dormers_front_is_clad_from_the_dormer_at_every_turn() {
    use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
    let (e, g) = ((40.0, 3.0, 0.5), (90.0, 3.0, 0.5));
    let mut p = support::rect(12.0, 8.0, [e, g, e, g]);
    let k = 40f64.to_radians().tan();
    let eave = 3.0 + 1.5 * k + 1.0;
    p.towers
        .push(Tower::pyramid(Point2::new(3.0, 0.0), 2.0, 6.0, 1.0));
    // The front from the ground; each side 0.5 m from the ground and 1.5 m
    // from the roof; the back from the dormer's gable, up to 1 m over its
    // eave in the middle, as far as it is under the base.
    let side = 0.5 * 6.0 + 1.5 * 3.0 - k * 1.5 * 1.5 / 2.0;
    let back = (6.0 - eave) * (6.0 - eave);
    // A dormer 1.2 m wide leaves the back 0.4 m of the house's roof, 3 + 1.5
    // tan 40 high, on both sides; its gable is 0.6 m high, all under the base.
    let narrow = 2.0 * 0.4 * (6.0 - eave + 1.0) + 1.2 * (6.0 - eave) - 0.6 * 0.6;
    for (x, width, back) in [(2.0, 2.0, back), (2.4, 1.2, narrow)] {
        let mut p = p.clone();
        let mut d = default_params(DormerKind::Gable, Point2::new(x, 1.0), 0.0, eave);
        (d.width, d.pitch_deg) = (width, 45.0);
        (d.overhang, d.side_overhang) = (0.0, 0.0);
        p.dormers.push(build_dormer(&d));
        let want = 2.0 * 6.0 + 2.0 * side + back;
        assert!(width < 2.0 || (want - 25.66).abs() < 0.005, "{want}");
        for deg in TURNS {
            let got = wall_of(&turned(&p, deg, false));
            // The corners are stored to the millimetre.
            assert!(
                (got - want).abs() < 0.02,
                "dormer {width} turned {deg}: {got} vs {want}"
            );
        }
    }
}

/// GEO-015, R2B-01: a side on the wall of a taller house beside it is clad
/// from that house's roof at every turn. Low house 12 x 8 m, 40 degrees, eave
/// 3 m; the taller one from x = 12, a hip roof with its eave at 5 m; shaft
/// x 10..12, y 3..5, base 9 m.
#[test]
fn a_shaft_side_on_a_taller_houses_wall_is_clad_from_that_house_at_every_turn() {
    let (e, g) = ((40.0, 3.0, 0.0), (90.0, 3.0, 0.0));
    let mut p = support::rect(12.0, 8.0, [e, g, e, g]);
    let b = support::uniform(
        &[(12.0, 0.0), (20.0, 0.0), (20.0, 8.0), (12.0, 8.0)],
        40.0,
        5.0,
        0.0,
    );
    p.parts.push(b.parts[0].clone());
    p.towers
        .push(Tower::pyramid(Point2::new(11.0, 4.0), 2.0, 9.0, 1.0));
    let k = 40f64.to_radians().tan();
    // y 3 and y 5 on the low roof, x 10 over its ridge, x 12 on the eave.
    let want = 2.0 * 2.0 * (6.0 - 3.0 * k) + 2.0 * (6.0 - 3.5 * k) + 2.0 * (9.0 - 5.0);
    assert!((want - 28.06).abs() < 0.005, "{want}");
    for deg in TURNS {
        for exact in [true, false] {
            let got = wall_of(&turned(&p, deg, exact));
            let tol = if exact { 1e-4 } else { 0.02 };
            assert!((got - want).abs() < tol, "turned {deg}: {got} vs {want}");
        }
    }
}

/// GEO-015: a side that crosses the step to the taller house at a small angle
/// is cut where it crosses, as at a verge. The houses of the test above, their
/// heights written out and read at 20,000 points of each side.
#[test]
fn a_shaft_side_at_a_small_angle_to_a_step_is_cut_where_it_crosses() {
    let k = 40f64.to_radians().tan();
    let (e, g) = ((40.0, 3.0, 0.0), (90.0, 3.0, 0.0));
    let mut p = support::rect(12.0, 8.0, [e, g, e, g]);
    let tall = [(12.0, 0.0), (20.0, 0.0), (20.0, 8.0), (12.0, 8.0)];
    p.parts
        .push(support::uniform(&tall, 40.0, 5.0, 0.0).parts[0].clone());
    for x in [11.0, 13.0, 12.3] {
        for i in 1..=10 {
            let mut t = Tower::pyramid(Point2::new(x, 2.5), 2.0, 12.0, 1.0);
            t.rotation_deg = f64::from(i);
            let fp = t.footprint();
            let mut want = 0.0;
            for j in 0..4 {
                let (a, b) = (fp[j], fp[(j + 1) % 4]);
                for m in 0..20_000 {
                    let s = (f64::from(m) + 0.5) / 20_000.0;
                    let (x, y) = (a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s);
                    let rise = y.min(8.0 - y);
                    let z = if x < 12.0 {
                        3.0 + k * rise
                    } else {
                        5.0 + k * rise.min(x - 12.0)
                    };
                    want += 2.0 / 20_000.0 * (12.0 - z);
                }
            }
            let mut q = p.clone();
            q.towers.push(t);
            let got = wall_of(&q);
            assert!((got - want).abs() < 1e-3, "{x} at {i}: {got} vs {want}");
        }
    }
}

/// GEO-015: roof up to and with 5 mm wide before a side is none, whatever the
/// last digits of its corners: the east side of a shaft 5 mm inside the verge
/// x = 10.5 from the ground, at 5.1 mm from the roof. A ridge as near is no
/// edge of the roof: the back 3 mm before it stays on its own face.
#[test]
fn the_five_millimetres_before_a_side_do_not_hang_on_the_last_digit() {
    for (x, y, want) in [
        (9.495, 2.5, 8.0 + 10.0 + 6.0 + 20.0),
        (9.4949, 2.5, 8.0 + 10.0 + 6.0 + 8.0),
        // y 1.997..3.997 on the south face, 3.5 + y high.
        (5.0, 2.997, 2.0 * (4.503 + 2.503) + 4.0 * 3.503),
    ] {
        let mut p = gable_45();
        p.towers
            .push(Tower::pyramid(Point2::new(x, y), 2.0, 10.0, 1.0));
        for deg in TURNS {
            for shift in [0.0, 1234.567, 50_000.0] {
                let mut q = turned(&p, deg, true);
                for e in &mut q.parts[0].edges {
                    e.start = Point2::new(e.start.x + shift, e.start.y - shift);
                }
                let c = q.towers[0].center;
                q.towers[0].center = Point2::new(c.x + shift, c.y - shift);
                let got = wall_of(&q);
                assert!(
                    (got - want).abs() < 1e-5,
                    "{x} {y} turned {deg} moved {shift}: {got} vs {want}"
                );
            }
        }
    }
}
