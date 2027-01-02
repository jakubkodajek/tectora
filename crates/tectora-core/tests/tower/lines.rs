//! The tower's own lines: their codes, the eave of a flat top, tiers of no
//! size, pitch breaks per material, upper tiers' pitches and the hips of a
//! curved helm.

use crate::support::rect;
use crate::support::tower::*;
use serde_json::Value;
use tectora_core::edit::towers as edit;
use tectora_core::geom::Point2;
use tectora_core::report::calc;
use tectora_core::tower::{Tower, TowerTier};

/// Audit MATH-001 / TEST-001: a tower's lines land under their own codes
/// in the job's line totals: eaves T, pitch breaks c (never K, the valley),
/// hips G, Pult lines P.
#[test]
fn the_turrets_lines_are_added_under_their_codes() {
    let r = turret().calculate().unwrap();
    let sum = |code: &str| -> f64 {
        r.lines
            .iter()
            .filter(|l| l.code == code)
            .map(|l| l.length)
            .sum()
    };
    assert!(
        r.lines
            .iter()
            .all(|l| ["T", "c", "P", "G"].contains(&l.code))
    );
    assert!(sum("c") > 0.0 && sum("P") > 0.0);
    let alone = calc(&host());
    let mut p = host();
    p.towers.push(turret());
    let with = calc(&p);
    let code = |v: &Value, c: &str| v["codes"][c].as_f64().unwrap_or(0.0);
    for c in ["T", "c", "P", "G"] {
        assert!(
            (code(&with, c) - code(&alone, c) - sum(c)).abs() < 0.011,
            "{c}: {} vs {} + {}",
            code(&with, c),
            code(&alone, c),
            sum(c)
        );
    }
    assert_eq!(code(&with, "K"), code(&alone, "K"));
}

/// The tower's line lengths by code.
fn lines_of(t: &Tower) -> std::collections::BTreeMap<&'static str, f64> {
    let mut out = std::collections::BTreeMap::new();
    for l in t.calculate().unwrap().lines {
        *out.entry(l.code).or_insert(0.0) += l.length;
    }
    out
}

fn square2(tiers: Vec<TowerTier>) -> Tower {
    let mut t = Tower::pyramid(Point2::new(0.0, 0.0), 2.0, 10.0, 1.0);
    t.tiers = tiers;
    t
}

/// Audit r2 MATH-007: a flat top has its edge (an eave, T) whether it lies
/// on the shaft or on a vertical tier (a lantern or plain turret with a
/// flat sheet-metal top), as a roof tier above a wall starts with one.
#[test]
fn a_flat_top_over_a_vertical_tier_has_its_eave() {
    let on_shaft = lines_of(&square2(vec![tier(0.0, 2.0, 0.0)]));
    assert_eq!(on_shaft.get("T").copied(), Some(8.0), "{on_shaft:?}");
    let wall_flat = lines_of(&square2(vec![tier(1.0, 2.0, 0.0)]));
    assert_eq!(wall_flat.get("T").copied(), Some(8.0), "{wall_flat:?}");
    // A frustum 2 → 1 m, then a 1 m wall, then the flat top: the eave at
    // the bottom (8 m), the Pult against the wall (4 m) and the top's
    // edge (4 m) as an eave.
    let roof_wall_flat = lines_of(&square2(vec![tier(1.0, 1.0, 0.0), tier(1.0, 1.0, 0.0)]));
    assert!(
        (roof_wall_flat["T"] - 12.0).abs() < 1e-9 && (roof_wall_flat["P"] - 4.0).abs() < 1e-9,
        "{roof_wall_flat:?}"
    );
    assert!(!roof_wall_flat.contains_key("c"), "{roof_wall_flat:?}");
}

/// Audit r2 MATH-010: a tier of no size (no rise, the width of the tier
/// below) adds no line: the tower has the lines it has without it.
#[test]
fn a_tier_of_no_size_adds_no_line() {
    let plain = lines_of(&square2(vec![tier(3.0, 0.0, 0.0)]));
    let with_empty = lines_of(&square2(vec![tier(0.0, 2.0, 0.0), tier(3.0, 0.0, 0.0)]));
    assert_eq!(
        plain.keys().collect::<Vec<_>>(),
        with_empty.keys().collect::<Vec<_>>()
    );
    for (k, v) in &plain {
        assert!(
            (with_empty[k] - v).abs() < 1e-9,
            "{k}: {with_empty:?} vs {plain:?}"
        );
    }
    let mid_empty = lines_of(&square2(vec![
        tier(1.0, 1.0, 0.0),
        tier(0.0, 1.0, 0.0),
        tier(1.0, 0.0, 0.0),
    ]));
    let mid_plain = lines_of(&square2(vec![tier(1.0, 1.0, 0.0), tier(1.0, 0.0, 0.0)]));
    assert_eq!(mid_empty, mid_plain);
}

/// GEO-014, hunt whole-objects TOW-01: where a curved tier meets the next
/// one, the break is between the profile's directions at the seam, not
/// between the chords. An arc of chord `l` and height `b` leaves its chord by
/// 2 atan(2b / l) at both ends; the chords here are all of one pitch
/// (1.5 up, 1 in), so only the curve makes the break. The seam's ring is
/// 4 x 4 m, the edge of the flat top 4 x 2 m.
#[test]
fn a_kink_beside_a_curved_tier_is_a_pitch_break() {
    let square6 = |tiers: Vec<TowerTier>| {
        let mut t = Tower::pyramid(Point2::new(0.0, 0.0), 6.0, 10.0, 1.0);
        t.tiers = tiers;
        t
    };
    let l = 1.5f64.hypot(1.0);
    let at_end = |b: f64| 2.0 * (2.0 * b / l).atan().to_degrees();
    // The curve below and above, and the kink between them.
    for (below, above, kink) in [
        (0.4, 0.0, at_end(0.4)),
        (0.05, 0.0, at_end(0.05)),
        (0.0, -0.3, at_end(0.3)),
        (0.3, 0.3, 2.0 * at_end(0.3)),
        // Under half a degree, and an S whose two arcs run on in each other.
        (0.003, 0.0, at_end(0.003)),
        (0.3, -0.3, 0.0),
        (0.0, 0.0, 0.0),
    ] {
        let t = square6(vec![tier(1.5, 4.0, below), tier(1.5, 2.0, above)]);
        let r = t.calculate().unwrap();
        assert!((r.tiers[0].pitch_deg - r.tiers[1].pitch_deg).abs() < 1e-9);
        let c: f64 = (r.lines.iter())
            .filter(|l| l.code == "c")
            .map(|l| l.length)
            .sum();
        let want = if kink > 0.5 { 24.0 } else { 8.0 };
        assert!(
            (c - want).abs() < 1e-9,
            "curves {below} and {above}, kink {kink}: c {c}, expected {want}"
        );
    }
}

/// GEO-014: the fold of a flat ledge that goes out and comes back is a break
/// (0 and 180 degrees), its ring 4 x 8 m; so is the seam where the ledge
/// meets the pyramid, 4 x 4 m.
#[test]
fn the_fold_of_a_flat_ledge_is_a_pitch_break() {
    let mut t = Tower::pyramid(Point2::new(0.0, 0.0), 4.0, 10.0, 1.0);
    t.tiers = vec![
        tier(0.0, 8.0, 0.0),
        tier(0.0, 4.0, 0.0),
        tier(3.0, 0.0, 0.0),
    ];
    assert!(
        (lines_of(&t)["c"] - 48.0).abs() < 1e-9,
        "{:?}",
        lines_of(&t)
    );
}

/// A rectangular tower `w` x `d` turned by `deg`; the seams are given as
/// shares of the plan, so that the same solid can be entered either way.
fn rectangle(w: f64, d: f64, deg: f64, tiers: &[(f64, f64)]) -> Tower {
    let mut t = Tower::pyramid(Point2::new(3.0, 2.0), w, 20.0, 1.0);
    t.depth = Some(d);
    t.rotation_deg = deg;
    t.tiers = tiers.iter().map(|&(r, k)| tier(r, k * w, 0.0)).collect();
    t
}

/// GEO-014, R2B-03: a seam of a rectangular tower is a pitch break when
/// either pair of its sides folds by more than 0.5 degrees, whichever pair is
/// called the width. The ring at half size is W + D long.
#[test]
fn a_rectangles_pitch_break_does_not_depend_on_which_side_is_the_width() {
    for (w, d, r0, r1, want) in [
        (10.0, 1.0, 0.5, 0.52, 11.0),
        (6.0, 2.0, 0.5, 0.51, 8.0),
        (10.0, 1.0, 10.0, 11.0, 11.0),
        (10.0, 1.0, 0.1, 0.115, 11.0),
        // Both pairs under half a degree: 0.17 and 0.29.
        (6.0, 2.0, 0.5, 0.505, 0.0),
    ] {
        // The folds from the two pairs' own pitches.
        let fold = |side: f64| {
            let p = |r: f64| r.atan2(side / 4.0).to_degrees();
            (p(r0) - p(r1)).abs()
        };
        assert_eq!(fold(w).max(fold(d)) > 0.5, want > 0.0);
        let tiers = [(r0, 0.5), (r1, 0.0)];
        for t in [
            rectangle(w, d, 0.0, &tiers),
            rectangle(d, w, 90.0, &tiers),
            rectangle(w, d, 33.0, &tiers),
            rectangle(d, w, 123.0, &tiers),
        ] {
            let c = lines_of(&t).get("c").copied().unwrap_or(0.0);
            assert!(
                (c - want).abs() < 1e-9,
                "{} x {:?}, rises {r0} / {r1}: c {c}, expected {want}",
                t.width,
                t.depth
            );
        }
    }
}

/// GEO-014, R2B-03: on the depth sides a curved tier is its arc with the run
/// drawn in by depth / width, and so are the directions at its ends. 10 x 1 m,
/// two tiers of one chord (0.5 up, 2.5 in; 0.25 in on the depth sides), the
/// lower one an arc: a bulge of 4 mm turns 0.36 degrees at the seam on the
/// sides at half the width and over half a degree on the others.
#[test]
fn a_curve_folds_on_the_depth_sides_by_its_drawn_in_arc() {
    let (rise, run, share) = (0.5_f64, 2.5_f64, 0.1);
    for (bulge, want) in [(0.004, 11.0), (0.001, 0.0), (-0.004, 11.0), (0.006, 11.0)] {
        let end = rise.atan2(run) - 2.0 * (2.0 * bulge / rise.hypot(run)).atan();
        let width = (rise.atan2(run) - end).to_degrees().abs();
        let depth = (rise.atan2(run * share) - end.sin().atan2(end.cos() * share))
            .to_degrees()
            .abs();
        assert_eq!(width.max(depth) > 0.5, want > 0.0, "{width} {depth}");
        let mut t = rectangle(10.0, 1.0, 0.0, &[]);
        t.tiers = vec![tier(rise, 5.0, bulge), tier(rise, 0.0, 0.0)];
        let c = lines_of(&t).get("c").copied().unwrap_or(0.0);
        assert!(
            (c - want).abs() < 1e-9,
            "bulge {bulge}: c {c}, folds {width} {depth}"
        );
    }
}

/// GEO-014, R2B-03: square, round and polygonal towers have one pair of
/// sides; a square entered with its depth is the square to the last bit.
#[test]
fn a_square_entered_with_its_depth_is_the_same_square() {
    use tectora_core::edit::towers::{TOWER_PRESETS, preset};
    for kind in TOWER_PRESETS {
        for w in [0.8, 2.0, 4.0, 4.36] {
            let t = preset(kind, Point2::new(1.0, 2.0), w, 20.0);
            let mut q = t.clone();
            q.depth = Some(w);
            assert_eq!(t.calculate(), q.calculate(), "{kind:?} {w}");
        }
    }
}

/// GEO-014, R2B-03: 200 random towers entered as W x D and as D x W turned
/// by 90 degrees are one solid: every line, area and hip is equal.
#[test]
fn a_rectangular_tower_is_the_same_whichever_side_is_the_width() {
    let mut seed = 20_270_102_u64;
    let mut next = |lo: f64, hi: f64| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        lo + (hi - lo) * ((seed >> 11) as f64 / (1u64 << 53) as f64)
    };
    let mut breaks = 0;
    for i in 0..200 {
        let (w, d) = (next(0.5, 12.0), next(0.5, 12.0));
        let (r, k) = (next(0.1, 4.0), next(0.3, 0.9));
        // The second tier near the first one's pitch, a third anywhere.
        let near = r / (1.0 - k) * (k / 2.0) * next(0.97, 1.03);
        let tiers = [(r, k), (near, k / 2.0), (next(0.0, 3.0), next(0.0, 1.2))];
        let mut a = rectangle(w, d, 10.0, &tiers);
        let mut b = rectangle(d, w, 100.0, &tiers);
        let o = if i % 3 == 0 { next(0.05, 0.5) } else { 0.0 };
        let round = if i % 4 == 0 {
            next(0.0, w.min(d) / 2.0)
        } else {
            0.0
        };
        for t in [&mut a, &mut b] {
            (t.overhang, t.corner_radius) = (o, round);
            if !t.problems().is_empty() {
                t.overhang = 0.0;
            }
        }
        assert_eq!(a.overhang, b.overhang);
        let (ra, rb) = (a.calculate().unwrap(), b.calculate().unwrap());
        let (la, lb) = (lines_of(&a), lines_of(&b));
        let name = format!("{i}: {w} x {d}, {tiers:?}, overhang {o}, radius {round}");
        assert_eq!(
            la.keys().collect::<Vec<_>>(),
            lb.keys().collect::<Vec<_>>(),
            "{name}"
        );
        for (c, v) in &la {
            assert!(
                (lb[c] - v).abs() < 1e-6 * v.max(1.0),
                "{name}: {la:?} {lb:?}"
            );
        }
        assert!(
            (ra.roof_area() - rb.roof_area()).abs() < 1e-6 * ra.roof_area(),
            "{name}"
        );
        assert!((ra.wall_area() - rb.wall_area()).abs() < 1e-6, "{name}");
        breaks += usize::from(la.contains_key("c"));
    }
    assert!(breaks > 100, "{breaks}");
}

/// Cases written with `support::tower::preset_tier`: a tier copied from the
/// pyramid's and `f` reading a missing number as NaN.
mod with_preset_tiers {
    use super::*;
    use crate::support::tower::preset_tier::tier;

    /// M221, M220: the pitch of an upper tier is measured from the tier below
    /// it, and a pitch that is not 45° gives run · tan(pitch).
    #[test]
    pub(super) fn r02_an_upper_tiers_pitch_uses_the_tier_below_and_the_tangent() {
        let mut t = Tower::pyramid(Point2::new(0.0, 0.0), 6.0, 10.0, 1.0);
        t.tiers = vec![tier(1.0, 4.0, 0.0), tier(1.0, 1.0, 0.0)];
        assert_eq!(edit::tier_bottom_width(&t, 1), Some(4.0));
        let v = tectora_core::commands::item_geometry(
            &tectora_core::commands::GeometryRequest::TowerTierRise {
                tower: t.clone(),
                tier: 1,
                pitch_deg: 60.0,
            },
        )
        .unwrap();
        let want = 1.5 * 60f64.to_radians().tan();
        assert!(
            (v["rise"].as_f64().unwrap() - want).abs() < 1e-3,
            "{v} vs {want}"
        );
        // And the tier with that rise has that pitch.
        t.tiers[1].rise = v["rise"].as_f64().unwrap();
        let r = t.calculate().unwrap();
        assert!(
            (r.tiers[1].pitch_deg - 60.0).abs() < 0.01,
            "{}",
            r.tiers[1].pitch_deg
        );
        // 30° is not 60°.
        let lo = edit::rise_for_pitch(6.0, 4.0, 30.0).unwrap();
        assert!((lo - 30f64.to_radians().tan()).abs() < 1e-3, "{lo}");
    }

    /// M7, M8 (surviving since round 1): what the Results panel reads
    /// (`totals.hip_length`, `hip_count`, `pult_length`, `eave_length`,
    /// `knick_length`) follows the tower's lines by code.
    #[test]
    pub(super) fn r12_the_totals_fields_follow_the_towers_lines() {
        let alone = calc(&host());
        let mut t = Tower::pyramid(Point2::new(100.0, 100.0), 2.0, 9.0, 1.0);
        // A frustum, a wall (lantern), a steeper helm: eave, Pult, hips, a second eave.
        t.tiers = vec![
            tier(1.0, 1.0, 0.0),
            tier(1.0, 1.0, 0.0),
            tier(0.5, 0.6, 0.0),
            tier(2.0, 0.0, 0.0),
        ];
        let r = t.calculate().unwrap();
        let by = |code: &str| -> f64 {
            r.lines
                .iter()
                .filter(|l| l.code == code)
                .map(|l| l.length)
                .sum()
        };
        let n = |code: &str| r.lines.iter().filter(|l| l.code == code).count() as f64;
        assert!(
            by("G") > 0.0 && by("P") > 0.0 && by("T") > 0.0 && by("c") > 0.0,
            "{:?}",
            r.lines.iter().map(|l| l.code).collect::<Vec<_>>()
        );
        let mut p = host();
        p.towers.push(t);
        let v = calc(&p);
        let d = |k: &str| v["totals"][k].as_f64().unwrap() - alone["totals"][k].as_f64().unwrap();
        assert!(
            (d("hip_length") - by("G")).abs() < 1e-6,
            "hips {} vs {}",
            d("hip_length"),
            by("G")
        );
        assert!(
            (d("hip_count") - n("G")).abs() < 1e-9,
            "hip count {} vs {}",
            d("hip_count"),
            n("G")
        );
        assert!(
            (d("pult_length") - by("P")).abs() < 1e-6,
            "Pult {} vs {}",
            d("pult_length"),
            by("P")
        );
        assert!(
            (d("eave_length") - by("T")).abs() < 1e-6,
            "eave {} vs {}",
            d("eave_length"),
            by("T")
        );
        assert!(
            (d("knick_length") - by("c")).abs() < 1e-6,
            "break {} vs {}",
            d("knick_length"),
            by("c")
        );
        assert!(d("valley_length").abs() < 1e-9);
    }

    /// M1: two tiers of one pitch meet in no break line; two of different
    /// pitch do.
    #[test]
    pub(super) fn r14_tiers_of_one_pitch_have_no_break_line() {
        let mut t = Tower::pyramid(Point2::new(0.0, 0.0), 4.0, 10.0, 1.0);
        t.tiers = vec![tier(1.0, 3.0, 0.0), tier(3.0, 0.0, 0.0)];
        let r = t.calculate().unwrap();
        assert!((r.tiers[0].pitch_deg - r.tiers[1].pitch_deg).abs() < 1e-9);
        assert!(
            !r.lines.iter().any(|l| l.code == "c"),
            "{:?}",
            r.lines.iter().map(|l| l.code).collect::<Vec<_>>()
        );
        t.tiers = vec![tier(1.0, 3.0, 0.0), tier(1.0, 0.0, 0.0)];
        let r = t.calculate().unwrap();
        let c: f64 = r
            .lines
            .iter()
            .filter(|l| l.code == "c")
            .map(|l| l.length)
            .sum();
        assert!((c - 12.0).abs() < 1e-9, "{c}");
    }
}

/// Cases written with `support::tower::material_tier`: tiers that take
/// their material.
mod with_material_tiers {
    use super::*;
    use crate::support::tower::material_tier::tier;

    /// Audit r3 MATH-004: the pitch break between two tiers of different
    /// materials counts for both, whatever the height it lies at (a rise set
    /// by a pitch is not a whole millimetre).
    #[test]
    pub(super) fn a_pitch_break_counts_for_both_materials_at_any_height() {
        for (base, rise) in [(10.0, 1.0), (10.0, 1.2345), (10.0004, 1.0), (10.0, 1.1918)] {
            let mut p = tectora_core::Project::new("t");
            let mut t = Tower::pyramid(Point2::new(0.0, 0.0), 4.0, base, 1.0);
            t.tiers = vec![tier(rise, 2.0, 0.0, 2), tier(2.0, 0.0, 0.0, 3)];
            p.towers.push(t);
            let lines = tectora_core::tower::lines_by_material(&p);
            let c = |m: u8| -> f64 {
                lines
                    .iter()
                    .filter(|l| l.0 == m && l.1 == "c")
                    .map(|l| l.2)
                    .sum()
            };
            assert!((c(2) - 8.0).abs() < 1e-9, "{base} {rise}: {lines:?}");
            assert!((c(3) - 8.0).abs() < 1e-9, "{base} {rise}: {lines:?}");
        }
    }

    /// GEO-014, hunt whole-objects TOW-02: a tier of no size between two
    /// coverings is no neighbour. The pitch break (4 x 2 m) counts for the
    /// coverings that meet there, as without the empty tier.
    #[test]
    pub(super) fn a_pitch_break_passes_over_a_tier_of_no_size() {
        let c_of = |t: &Tower| {
            let mut p = tectora_core::Project::new("t");
            p.towers.push(t.clone());
            tectora_core::tower::lines_by_material(&p)
                .into_iter()
                .filter(|l| l.1 == "c")
                .map(|l| (l.0, l.2))
                .collect::<Vec<_>>()
        };
        let mut t = Tower::pyramid(Point2::new(0.0, 0.0), 4.0, 10.0, 1.0);
        t.tiers = vec![tier(1.5, 2.0, 0.0, 1), tier(3.0, 0.0, 0.0, 2)];
        let plain = c_of(&t);
        assert_eq!(plain, [(2, 8.0), (1, 8.0)]);
        for empty in [vec![4], vec![2], vec![1], vec![4, 3]] {
            let mut e = t.clone();
            for m in &empty {
                e.tiers.insert(1, tier(0.0, 2.0, 0.0, *m));
            }
            assert_eq!(c_of(&e), plain, "empty tiers of {empty:?}");
            let top = e.tiers.len() - 1;
            assert_eq!(tectora_core::tower::tier_below(&e, top), Some(0));
        }
        // Nothing with a size below: no neighbour, whatever the index.
        t.tiers.insert(0, tier(0.0, 4.0, 0.0, 4));
        assert_eq!(tectora_core::tower::tier_below(&t, 1), None);
        assert_eq!(tectora_core::tower::tier_below(&t, 0), None);
        assert_eq!(tectora_core::tower::tier_below(&t, 99), Some(2));
    }

    /// GEO-014, EXP-TOW-02: the edge of a flat top counts for the top's own
    /// covering, the last tier's, also where that tier has no size. Square
    /// 4 m; metal 2, stone 4, tiles 1. The edge of the top is 4 x 2 m, or
    /// 16 m where the top lies on the shaft's or a vertical tier's width.
    #[test]
    pub(super) fn a_flat_top_on_a_tier_of_no_size_has_its_edge_by_its_own_covering() {
        let empty = |w: f64, m: u8| tier(0.0, w, 0.0, m);
        let (roof, wall) = (tier(1.0, 2.0, 0.0, 2), tier(1.0, 4.0, 0.0, 2));
        for (name, tiers, want) in [
            // On a roof tier: its upper edge and the top's.
            (
                "roof",
                vec![roof.clone(), empty(2.0, 4)],
                vec![(2, "T", 16.0), (2, "c", 8.0), (4, "c", 8.0)],
            ),
            (
                "roof, two empty tiers",
                vec![roof.clone(), empty(2.0, 1), empty(2.0, 4)],
                vec![(2, "T", 16.0), (2, "c", 8.0), (4, "c", 8.0)],
            ),
            // On a vertical tier and on the shaft the edge is the top's eave.
            ("wall", vec![wall, empty(4.0, 4)], vec![(4, "T", 16.0)]),
            (
                "shaft",
                vec![empty(4.0, 2), empty(4.0, 4)],
                vec![(4, "T", 16.0)],
            ),
            // One covering: one row, as without the empty tier.
            (
                "one covering",
                vec![roof.clone(), empty(2.0, 2)],
                vec![(2, "T", 16.0), (2, "c", 8.0)],
            ),
            (
                "no empty tier",
                vec![roof],
                vec![(2, "T", 16.0), (2, "c", 8.0)],
            ),
        ] {
            let mut p = tectora_core::Project::new("t");
            let mut t = Tower::pyramid(Point2::new(0.0, 0.0), 4.0, 10.0, 1.0);
            t.tiers = tiers;
            p.towers.push(t.clone());
            let r = t.calculate().unwrap();
            let top = r.cap.as_ref().unwrap();
            assert!(top.area > 0.0);
            let mut got: Vec<_> = tectora_core::tower::lines_by_material(&p)
                .into_iter()
                .filter(|l| l.1 != "G")
                .collect();
            got.sort_by(|a, b| (a.0, a.1).partial_cmp(&(b.0, b.1)).unwrap());
            assert_eq!(got, want, "{name}");
            assert!(got.iter().any(|l| l.0 == top.material), "{name}");
            // The job's own total has the edge once.
            let c: f64 = (tectora_core::tower::line_totals(&p).iter())
                .filter(|l| l.0 == "c")
                .map(|l| l.1)
                .sum();
            assert_eq!(
                c,
                if name == "wall" || name == "shaft" {
                    0.0
                } else {
                    8.0
                }
            );
        }
    }

    /// GEO-014, T-1: what the edge of a flat top counts for besides its tier is
    /// no matter of the price list: with two tiers of no size under the top the
    /// list is, row by row, the one it was before the top's covering got the
    /// edge (written down from the revision before it, adbe25ae).
    #[test]
    pub(super) fn the_list_of_a_flat_top_on_empty_tiers_stays_as_it_was() {
        let (tiles, metal) = (1, 2);
        let on_tiles: &[&str] = &[
            "x                                                          y",
            "",
            "------------------------------------------------------------",
            "STREŠNÉ PLOCHY",
            "------------------------------------------------------------",
            "Z1.01 45,00° 16,971m˛",
            "------------------------------------------------------------",
            "",
            "",
            "------------------------------------------------------------",
            "PLOCHY",
            "------------------------------------------------------------",
            "Škridla -  16,971m˛",
            "Plech -  4,000m˛",
            "",
            "",
            "------------------------------------------------------------",
            "LÍNIE",
            "------------------------------------------------------------",
            "2 Nárožie - 6,928m",
            "6 Odkvap - 16,000m",
            "Zlom - 8,000m",
        ];
        let on_metal: &[&str] = &[
            "x                                                          y",
            "",
            "------------------------------------------------------------",
            "STREŠNÉ PLOCHY",
            "------------------------------------------------------------",
            "Z1.02 0,00° 0,000m˛",
            "------------------------------------------------------------",
            "",
            "",
            "------------------------------------------------------------",
            "PLOCHY",
            "------------------------------------------------------------",
            "Škridla -  0,000m˛",
            "Plech -  20,971m˛",
            "",
            "",
            "------------------------------------------------------------",
            "LÍNIE",
            "------------------------------------------------------------",
        ];
        for (covers, want) in [
            ([tiles, metal, metal], on_tiles),
            ([metal, tiles, metal], on_metal),
        ] {
            let mut p = tectora_core::Project::new("t");
            let mut t = Tower::pyramid(Point2::new(0.0, 0.0), 4.0, 10.0, 1.0);
            t.tiers = vec![
                tier(1.0, 2.0, 0.0, covers[0]),
                tier(0.0, 2.0, 0.0, covers[1]),
                tier(0.0, 2.0, 0.0, covers[2]),
            ];
            p.towers.push(t);
            let opts = tectora_core::export::ListOptions::new("x", "y");
            let list = tectora_core::export::dacad_list(&p, &opts);
            assert_eq!(list.lines().collect::<Vec<_>>(), want, "{covers:?}");
            assert!(list.ends_with('\n'));
        }
    }

    /// GEO-014, T-1: a line carries the tier it bounds, never one of no size,
    /// wherever such tiers lie; readers find the roof beside it by the index.
    #[test]
    pub(super) fn every_line_carries_a_tier_that_has_a_size() {
        let empty = |w: f64| tier(0.0, w, 0.0, 4);
        for (name, tiers) in [
            ("roof", vec![tier(1.0, 2.0, 0.0, 1), empty(2.0), empty(2.0)]),
            ("wall", vec![tier(1.0, 4.0, 0.0, 1), empty(4.0), empty(4.0)]),
            (
                "between",
                vec![
                    empty(4.0),
                    tier(1.0, 2.0, 0.0, 1),
                    empty(2.0),
                    tier(2.0, 1.0, 0.0, 2),
                    empty(1.0),
                ],
            ),
        ] {
            let mut t = Tower::pyramid(Point2::new(0.0, 0.0), 4.0, 10.0, 1.0);
            t.tiers = tiers;
            let r = t.calculate().unwrap();
            assert!(!r.lines.is_empty());
            for l in &r.lines {
                assert!(r.tiers[l.tier].area > 0.0, "{name}: {} {}", l.code, l.tier);
            }
        }
    }

    /// GEO-009, EXP-TOW-03: a tier of no size has no row among the areas by
    /// pitch; the flat top and a flat ledge keep theirs at pitch 0.
    #[test]
    pub(super) fn a_tier_of_no_size_gives_no_row_by_pitch() {
        for depth in [None, Some(3.0)] {
            let rows = |tiers: Vec<TowerTier>| {
                let mut p = tectora_core::Project::new("t");
                let mut t = Tower::pyramid(Point2::new(0.0, 0.0), 4.0, 10.0, 1.0);
                (t.depth, t.tiers) = (depth, tiers);
                p.towers.push(t);
                let rows = tectora_core::tower::area_by_pitch(&p);
                assert!(rows.iter().all(|r| r.1 > 0.0), "{rows:?}");
                (rows, tectora_core::quantities::area_by_pitch(&p))
            };
            let (low, high) = (tier(1.5, 2.0, 0.0, 1), tier(3.0, 0.0, 0.0, 2));
            let empty = tier(0.0, 2.0, 0.0, 4);
            let plain = rows(vec![low.clone(), high.clone()]);
            assert!(plain.1.iter().all(|r| r.0 > 0.0));
            assert_eq!(rows(vec![low.clone(), empty.clone(), high]), plain);
            // A flat top 2 m wide, with the empty tier under it or without.
            let top = rows(vec![low.clone()]);
            let area = depth.unwrap_or(4.0);
            assert_eq!(top.1.first(), Some(&(0.0, area)));
            assert_eq!(rows(vec![low, empty]), top);
        }
    }

    #[test]
    pub(super) fn p02_tier_materials_reach_the_totals_and_the_lines_per_material() {
        let mut p = host();
        let mut t = Tower::pyramid(Point2::new(60.0, 6.0), 4.0, 5.0, 1.0);
        // Roof tier in material 3, a second, steeper one in material 4, flat top (material 4).
        t.tiers = vec![tier(1.0, 2.0, 0.0, 3), tier(2.0, 1.0, 0.0, 4)];
        p.towers.push(t.clone());
        let r = t.calculate().unwrap();
        let with = calc(&p);
        let by = with["totals"]["area_by_material"].as_array().unwrap();
        let of = |m: u64| {
            by.iter()
                .find(|x| x[0].as_u64() == Some(m))
                .map(|x| f(&x[1]))
                .unwrap_or(0.0)
        };
        assert!(
            (of(3) - r.tiers[0].area).abs() < 1e-9,
            "material 3: {} vs {}",
            of(3),
            r.tiers[0].area
        );
        assert!(
            (of(4) - r.tiers[1].area - r.cap.as_ref().unwrap().area).abs() < 1e-9,
            "material 4: {}",
            of(4)
        );
        let lines = tectora_core::quantities::lines_by_material(&p);
        let get = |m: u8, code: &str| {
            lines
                .iter()
                .find(|x| x.0 == m)
                .and_then(|x| x.1.get(code).copied())
                .unwrap_or(0.0)
        };
        // Eave 16 m on material 3; the break between the tiers (8 m) on both; the top's edge (4 m) on 4.
        assert!((get(3, "T") - 16.0).abs() < 0.01, "T3 {}", get(3, "T"));
        // Pitch breaks are code c (K is the valley: audit MATH-001).
        assert!((get(3, "c") - 8.0).abs() < 0.01, "c3 {}", get(3, "c"));
        assert!((get(4, "c") - 12.0).abs() < 0.01, "c4 {}", get(4, "c"));
        assert_eq!(get(3, "K") + get(4, "K"), 0.0);
    }

    #[test]
    pub(super) fn p18_the_hips_of_a_curved_helm_are_as_long_as_the_lines_drawn() {
        let t = tectora_core::edit::towers::preset(
            tectora_core::edit::towers::TowerPreset::Helm,
            Point2::new(0.0, 0.0),
            4.0,
            10.0,
        );
        let r = t.calculate().unwrap();
        let g: Vec<_> = r
            .lines
            .iter()
            .filter(|l| l.code == "G" && l.tier == 0)
            .collect();
        assert_eq!(g.len(), 4);
        let drawn: f64 = g[0]
            .points
            .windows(2)
            .map(|w| {
                ((w[1][0] - w[0][0]).powi(2)
                    + (w[1][1] - w[0][1]).powi(2)
                    + (w[1][2] - w[0][2]).powi(2))
                .sqrt()
            })
            .sum();
        assert!(
            (g[0].length - drawn).abs() < 0.005 * drawn,
            "{} vs drawn {drawn}",
            g[0].length
        );
        assert!((r.tiers[0].hip_length - g[0].length).abs() < 1e-12);
    }
}

/// Audit r22 TEST-2104 (mutant T05): tiers of 45° and about 39.8° meet at
/// a pitch break line.
#[test]
fn tiers_a_few_degrees_apart_have_a_break_line() {
    let mut t = Tower::pyramid(Point2::new(0.0, 0.0), 4.0, 10.0, 1.0);
    // 45°: rise 0.5 over 0.5; then 1.25 over 1.5 = 39.8°.
    t.tiers = vec![tier(0.5, 3.0, 0.0), tier(1.25, 0.0, 0.0)];
    let r = t.calculate().unwrap();
    assert!((r.tiers[0].pitch_deg - r.tiers[1].pitch_deg).abs() > 4.0);
    let c: f64 = r
        .lines
        .iter()
        .filter(|l| l.code == "c")
        .map(|l| l.length)
        .sum();
    assert!((c - 12.0).abs() < 1e-9, "{c}");
}

/// Audit r22 MATH-2102: with one material, the lines per material are the
/// totals' lines, also where a tower's shaft stands over the ridge (the
/// ridge under the shaft comes off the material as it comes off the
/// totals).
#[test]
fn one_materials_lines_equal_the_totals_with_a_shaft_over_the_ridge() {
    let mut p = rect(10.0, 8.0, [(PITCH, 3.0, 0.0); 4]);
    let mut t = Tower::pyramid(Point2::new(5.0, 4.0), 2.0, 8.0, 2.0);
    for tier in t.tiers.iter_mut() {
        tier.material = 1;
    }
    p.towers.push(t);
    let totals = tectora_core::quantities::dacad_line_totals(&p);
    let by = tectora_core::quantities::lines_by_material(&p);
    assert_eq!(by.len(), 1, "{by:?}");
    let (mat, lines) = &by[0];
    assert_eq!(*mat, 1);
    for (code, len) in &totals {
        let got = lines.get(code).copied().unwrap_or(0.0);
        assert!(
            (got - len).abs() < 0.011,
            "{code}: {got} vs {len} ({lines:?} / {totals:?})"
        );
    }
    // The ridge under the shaft is gone from both: 2 m of ridge, the shaft
    // 2 m wide over all of it.
    assert!(
        totals.get("F").copied().unwrap_or(0.0).abs() < 0.011,
        "{totals:?}"
    );
}
