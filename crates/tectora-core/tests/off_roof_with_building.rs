//! `INP-006`: a dormer stored partly beside its building goes with the building
//! as it stands; taken further off by itself it is refused. The house is
//! 12 x 8 m with a gable roof of 40 degrees and a 0.5 m overhang.

use tectora_core::edit::dormers::{DormerKind, build_dormer, default_params};
use tectora_core::edit::onroof::object_off_roof;
use tectora_core::edit::plain_edge;
use tectora_core::edit::transform::{PlanMap, transform_part};
use tectora_core::geom::Point2;
use tectora_core::model::{Project, RoofPart};

fn hanging() -> Project {
    let mut p = Project::new("House");
    let e = |x, y, pitch| plain_edge(Point2::new(x, y), pitch, 3.0, 0.5);
    p.parts.push(RoofPart::new(
        "House",
        vec![
            e(0.0, 0.0, 40.0),
            e(12.0, 0.0, 90.0),
            e(12.0, 8.0, 40.0),
            e(0.0, 8.0, 90.0),
        ],
    ));
    // Its front from 11.4 to 13.4: 0.9 m of it past the verge, its middle on
    // the roof.
    let eave = 3.0 + 2.0 * 40f64.to_radians().tan() + 0.1;
    let mut d = default_params(DormerKind::Gable, Point2::new(11.4, 1.5), 0.0, eave);
    d.width = 2.0;
    p.dormers.push(build_dormer(&d));
    p
}

#[test]
fn a_dormer_past_the_verge_goes_with_its_building() {
    let base = hanging();
    assert!(object_off_roof(None, &base).is_some(), "new it is refused");
    let centre = Point2::new(6.0, 4.0);
    let mut maps = vec![PlanMap::Move { dx: 30.0, dy: 0.3 }];
    for deg in [0.4, 17.3, 45.0, 90.0, 201.7] {
        maps.push(PlanMap::Rotate { centre, deg });
        maps.push(PlanMap::Mirror { centre, deg });
    }
    for m in maps {
        let mut p = base.clone();
        transform_part(&mut p, 0, m, 0);
        assert_ne!(p.dormers, base.dormers, "{m:?} takes it along");
        assert_eq!(object_off_roof(Some(&base), &p), None, "{m:?}");
    }
    let mut p = base.clone();
    transform_part(&mut p, 0, PlanMap::Move { dx: 30.0, dy: 0.0 }, 1);
    assert_eq!((p.parts.len(), p.dormers.len()), (2, 2), "copied with it");
    assert_eq!(object_off_roof(Some(&base), &p), None);
}

#[test]
fn moved_further_past_the_verge_by_itself_it_is_refused() {
    let base = hanging();
    let mut p = base.clone();
    let d = &mut p.dormers[0];
    d.edges.iter_mut().for_each(|e| e.start.x += 0.3);
    d.end.x += 0.3;
    let off = object_off_roof(Some(&base), &p).expect("refused");
    assert!(off.beside.is_some(), "{off:?}");
}
