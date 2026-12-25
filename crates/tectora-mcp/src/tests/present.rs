//! The rounding of the answers.

/// Audit HUNTC-004: an area of -0.00002 m2 was reported as "-0.0".
#[test]
fn a_total_a_hair_below_zero_is_zero_not_minus_zero() {
    let v = crate::present::round(-0.0000209, 2);
    assert_eq!(serde_json::json!(v).to_string(), "0.0");
    assert_eq!(crate::present::round(-0.006, 2), -0.01);
    assert_eq!(crate::present::round(152.734, 2), 152.73);
}

/// MODEL-024: a wall taken without its overhang reaches the AI with its
/// kind, its walls (0-based, as the core gives them) and an English
/// sentence that calls it a notice; a dormer's wall is told by its dormer.
#[test]
fn a_wall_left_without_its_overhang_is_told_as_a_notice() {
    use tectora_core::check::{RoofWarning, WarningKind};
    let w = RoofWarning {
        edges: vec![2, 5],
        ..RoofWarning::new(WarningKind::OverhangLeftOut, 0.5)
    };
    let v = crate::present::warning(&w);
    assert_eq!(v["kind"], "overhang_left_out");
    assert_eq!(v["edges"], serde_json::json!([2, 5]));
    assert_eq!(v["value"], 0.5);
    let text = v["message"].as_str().unwrap();
    assert!(text.contains("edges [2, 5] (0-based)"), "{text}");
    assert!(
        text.contains("0.50 m")
            && text.contains("A notice")
            && text.starts_with("part or all of the overhang"),
        "{text}"
    );
    let d = RoofWarning {
        dormer: Some(1),
        ..RoofWarning::new(WarningKind::OverhangLeftOut, 0.3)
    };
    let v = crate::present::warning(&d);
    assert_eq!(v["dormer"], 1);
    assert!(v.get("edges").is_none());
    let text = v["message"].as_str().unwrap();
    assert!(
        text.starts_with("dormer 1 (0-based): part or all of the overhang")
            && text.contains("0.30 m"),
        "{text}"
    );
}

/// MODEL-024: a wall whose plane is missing over or under another roof is told
/// as a warning of its own: the area is too small, and nothing says that the figures are
/// right or that the overhang is bare.
#[test]
fn a_wall_missing_under_another_roof_is_told_as_area_that_is_missing() {
    use tectora_core::check::{RoofWarning, WarningKind};
    let told = |edges: Vec<usize>, dormer: Option<usize>| {
        let v = crate::present::warning(&RoofWarning {
            edges,
            dormer,
            ..RoofWarning::new(WarningKind::LayerLeftOut, 0.5)
        });
        assert_eq!(v["kind"], "layer_left_out");
        let text = v["message"].as_str().unwrap().to_string();
        assert!(text.contains("the area is too small"), "{text}");
        assert!(!text.contains("right"), "{text}");
        assert!(!text.contains("has no roof"), "{text}");
        // No bound: h/2026/18077 lacks 3.70 m² of roof over 2.43 m² of plan.
        assert!(!text.contains("up to the plan"), "{text}");
        text
    };
    let text = told(vec![6, 7], None);
    assert!(text.contains("edges [6, 7] (0-based)"), "{text}");
    let text = told(vec![], Some(1));
    assert!(text.contains("dormer 1 (0-based)"), "{text}");
}

/// MODEL-026: two walls a rounded plan leaves near one line reach the AI
/// with both walls and their gap; a wall whose pair stands on another
/// building is told alone.
#[test]
fn walls_near_one_line_are_told_with_their_gap() {
    use tectora_core::check::{RoofWarning, WarningKind};
    let of = |edges: Vec<usize>| {
        crate::present::warning(&RoofWarning {
            edges,
            ..RoofWarning::new(WarningKind::WallsNearLine, 0.0103)
        })
    };
    let v = of(vec![2, 6]);
    assert_eq!(v["kind"], "walls_near_line");
    assert_eq!(v["edges"], serde_json::json!([2, 6]));
    let text = v["message"].as_str().unwrap();
    assert!(
        text.starts_with("edges 2 and 6 (0-based) run 1.0 cm apart") && text.contains("A notice"),
        "{text}"
    );
    let text = of(vec![3])["message"].as_str().unwrap().to_string();
    assert!(
        text.starts_with("edge 3 (0-based) runs 1.0 cm beside a wall of another building"),
        "{text}"
    );
}

/// MODEL-017: two eaves less than a centimetre apart in height reach the AI
/// with both walls and the difference in millimetres, not as walls apart in
/// plan.
#[test]
fn eaves_near_one_height_are_told_with_their_difference() {
    use tectora_core::check::{EAVE_HEIGHT, RoofWarning, WarningKind};
    let v = crate::present::warning(&RoofWarning {
        edges: vec![1, 2],
        code: Some(EAVE_HEIGHT.to_string()),
        ..RoofWarning::new(WarningKind::WallsNearLine, 0.0051)
    });
    assert_eq!(v["kind"], "walls_near_line");
    assert_eq!(v["code"], "eave_height");
    let text = v["message"].as_str().unwrap();
    assert!(
        text.starts_with("the roofs of edges [1, 2] (0-based) meet at heights 5.1 mm apart")
            && text.contains("A notice"),
        "{text}"
    );
    // Micrometres are a gap too, never told as none (MODEL-008).
    let hair = crate::present::warning(&RoofWarning {
        edges: vec![1, 2],
        code: Some(EAVE_HEIGHT.to_string()),
        ..RoofWarning::new(WarningKind::WallsNearLine, 2e-6)
    });
    let text = hair["message"].as_str().unwrap();
    assert!(text.contains("less than 0.1 mm apart"), "{text}");
    // The other wall stands on another building, which names it (MODEL-018).
    let one = crate::present::warning(&RoofWarning {
        edges: vec![3],
        code: Some(EAVE_HEIGHT.to_string()),
        ..RoofWarning::new(WarningKind::WallsNearLine, 0.0049)
    });
    let text = one["message"].as_str().unwrap();
    assert!(
        text.starts_with(
            "the eave of edge 3 (0-based) and an eave of the building beside it are 4.9 mm"
        ),
        "{text}"
    );
}

/// MODEL-020 (CODE-001): the part of a dormer beside its building is told
/// as a width along its front, by its dormer, never as a height.
#[test]
fn a_dormer_beside_its_building_is_told_as_a_width() {
    use tectora_core::check::{RoofWarning, WarningKind};
    let w = RoofWarning {
        dormer: Some(2),
        ..RoofWarning::new(WarningKind::DormerBesideBuilding, 0.6)
    };
    let v = crate::present::warning(&w);
    assert_eq!(v["kind"], "dormer_beside_building");
    assert_eq!(v["dormer"], 2);
    let text = v["message"].as_str().unwrap();
    assert!(
        text.starts_with("dormer 2 (0-based)") && text.contains("0.60 m of its front"),
        "{text}"
    );
    assert!(!text.contains("above") && !text.contains("pitch"), "{text}");
}

/// MODEL-020 (own-core-41 MATH-005): a dormer whose end stands above the
/// roof under it is told by its dormer, with that height, as built.
#[test]
fn a_dormer_end_above_the_roof_is_told_by_its_dormer() {
    use tectora_core::check::{RoofWarning, WarningKind};
    let w = RoofWarning {
        dormer: Some(0),
        ..RoofWarning::new(WarningKind::DormerEndAboveRoof, 3.0)
    };
    let v = crate::present::warning(&w);
    assert_eq!(v["kind"], "dormer_end_above_roof");
    assert_eq!(v["dormer"], 0);
    let text = v["message"].as_str().unwrap();
    assert!(
        text.starts_with("dormer 0 (0-based)")
            && text.contains("3.00 m above the roof under it")
            && text.contains("as built"),
        "{text}"
    );
}

/// MODEL-020 (GAP-MATH-001 of own-core-40): a dormer of which no roof is
/// built is told by its dormer, with its width.
#[test]
fn a_dormer_without_roof_is_told_by_its_dormer() {
    use tectora_core::check::{RoofWarning, WarningKind};
    let w = RoofWarning {
        dormer: Some(1),
        ..RoofWarning::new(WarningKind::DormerWithoutRoof, 2.0)
    };
    let v = crate::present::warning(&w);
    assert_eq!(v["kind"], "dormer_without_roof");
    assert_eq!(v["dormer"], 1);
    let text = v["message"].as_str().unwrap();
    assert!(
        text.starts_with("dormer 1 (0-based, 2.00 m wide)") && text.contains("no roof"),
        "{text}"
    );
}

/// MODEL-019: of objects in one place a roof window is taken off whole, a
/// chimney and an opening once, and the warning says so.
#[test]
fn objects_on_each_other_are_told_with_what_is_deducted() {
    use tectora_core::check::{RoofWarning, WarningKind};
    let v = crate::present::warning(&RoofWarning::new(WarningKind::ObjectsOverlap, 1.0));
    let text = v["message"].as_str().unwrap();
    for said in ["a roof window is still deducted whole", "are cut out once"] {
        assert!(text.contains(said), "{text}");
    }
}

/// MODEL-020 (review own-core-43 CODE-001): under the own core a dormer
/// whose top stands above its building's roof is told by its dormer, as
/// built; without a dormer named (the standard calculation) the text says
/// the area and lines are too large.
#[test]
fn a_dormer_above_the_roof_is_told_by_its_dormer_under_the_own_core() {
    use tectora_core::check::{RoofWarning, WarningKind};
    let w = RoofWarning {
        dormer: Some(1),
        ..RoofWarning::new(WarningKind::DormerAboveRoof, 1.5)
    };
    let v = crate::present::warning(&w);
    assert_eq!(v["kind"], "dormer_above_roof");
    assert_eq!(v["dormer"], 1);
    let text = v["message"].as_str().unwrap();
    assert!(
        text.starts_with("dormer 1 (0-based)")
            && text.contains("1.50 m above the highest point of its building's roof")
            && text.contains("as built")
            && !text.contains("too large"),
        "{text}"
    );
    let port = crate::present::warning(&RoofWarning::new(WarningKind::DormerAboveRoof, 1.5));
    let text = port["message"].as_str().unwrap();
    assert!(text.contains("too large"), "{text}");
}

// The tests of this file once more with every calculation of their thread
// by Tectora's own core (`calc::with_engine`); see `by_the_own_core!`.
by_the_own_core!(
    ;
    calculates_no_own_roof:
    a_total_a_hair_below_zero_is_zero_not_minus_zero,
    a_wall_left_without_its_overhang_is_told_as_a_notice,
    a_wall_missing_under_another_roof_is_told_as_area_that_is_missing,
    walls_near_one_line_are_told_with_their_gap,
    eaves_near_one_height_are_told_with_their_difference,
    a_dormer_beside_its_building_is_told_as_a_width,
    a_dormer_end_above_the_roof_is_told_by_its_dormer,
    a_dormer_without_roof_is_told_by_its_dormer,
    objects_on_each_other_are_told_with_what_is_deducted,
    a_dormer_above_the_roof_is_told_by_its_dormer_under_the_own_core,
);
