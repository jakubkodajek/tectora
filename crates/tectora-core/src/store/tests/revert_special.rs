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
    let step = store.activity(&id).last().unwrap().ts_ms;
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
