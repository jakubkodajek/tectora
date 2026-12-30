//! `INP-007` for a revert that mixes two states of a tower.

use super::*;
use crate::edit::towers::{TowerPreset, preset};
use crate::geom::Point2;

/// The AI narrows the roof of a wide tower, the user then narrows its shaft.
/// Taking the AI's step back would set the wide roof on the narrow shaft,
/// which no edit may make; every way back refuses it and writes nothing.
#[test]
fn a_revert_sets_no_wide_roof_on_a_narrow_tower() {
    let store = temp_store("revert-wide-tower");
    let mut start = examples::find("gable").unwrap().project();
    let mut t = preset(TowerPreset::Pyramid, Point2::new(100.0, 100.0), 60.0, 7.0);
    t.tiers[0].top_width = 60.0;
    t.tiers[0].rise = 2.0;
    start.towers = vec![t];
    let id = store.save_as(None, &start, USER_ACTOR, "create").unwrap();
    let mut ai = start.clone();
    ai.towers[0].tiers[0].top_width = 0.0;
    store
        .save_as(Some(id.clone()), &ai, "claude", "Pointed roof")
        .unwrap();
    let step = store.activity(&id).unwrap().last().unwrap().ts_ms;
    let mut mine = ai.clone();
    mine.towers[0].width = 2.0;
    assert_eq!(crate::edit::check_written(Some(&start), &ai), Ok(()));
    assert_eq!(crate::edit::check_written(Some(&ai), &mine), Ok(()));
    store.save_checked(&id, &mine, &ai).unwrap();
    for e in [
        store.revert_last(&id, "claude", None).unwrap_err(),
        store.revert_to(&id, step, USER_ACTOR, None).unwrap_err(),
        store
            .revert_review(&id, step, USER_ACTOR, None)
            .unwrap_err(),
    ] {
        assert_eq!((e.code(), e.id()), ("not_buildable", Some(id.as_str())));
        let d = e.detail().unwrap();
        assert!(d.starts_with("tower_tier_size: tower 0"), "{d}");
    }
    assert_eq!(store.load(&id).unwrap(), mine);
    let _ = fs::remove_dir_all(&store.dir);
}

/// The AI deletes a dormer, the user then makes the roof flat: the AI's step
/// taken back brings the dormer onto the flat roof, where it is stored, told
/// and left out.
#[test]
fn a_revert_brings_a_dormer_back_onto_a_flat_roof_and_says_so() {
    use crate::edit::dormers::{DormerKind, build_dormer, default_params};
    let store = temp_store("revert-flat-dormer");
    let mut start = examples::find("gable").unwrap().project();
    let o = start.parts[0].outline();
    let at = Point2::new((o[0].x + o[1].x) / 2.0, o[0].y + 1.0);
    let d = default_params(
        DormerKind::Gable,
        at,
        0.0,
        start.parts[0].edges[0].eave_height + 1.5,
    );
    start.dormers.push(build_dormer(&d));
    let id = store.save_as(None, &start, USER_ACTOR, "create").unwrap();
    let mut ai = start.clone();
    ai.dormers.clear();
    store
        .save_as(Some(id.clone()), &ai, "claude", "No dormer")
        .unwrap();
    let mut mine = ai.clone();
    mine.flat_roof = true;
    store.save_checked(&id, &mine, &ai).unwrap();
    store.revert_last(&id, "claude", None).unwrap();
    let now = store.load(&id).unwrap();
    assert!(now.flat_roof);
    assert_eq!(now.dormers, start.dormers);
    let geos = crate::calc::generate_project(&now);
    let told: Vec<_> = (geos.iter().flat_map(|g| &g.warnings))
        .filter(|w| w.kind == crate::check::WarningKind::FlatRoofDormer)
        .map(|w| w.dormer)
        .collect();
    assert_eq!(told, [Some(0)]);
    let _ = fs::remove_dir_all(&store.dir);
}
