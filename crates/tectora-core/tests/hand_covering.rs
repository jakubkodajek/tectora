//! `PROD-008`: a line or face drawn by hand counts with its own covering.

use std::collections::BTreeMap;

use tectora_core::Project;
use tectora_core::calc::generate_project;
use tectora_core::examples::{StandardRoof, standard_roof};
use tectora_core::export::{ListOptions, covering_lines_of, dacad_list, list_summary};
use tectora_core::geom::Point2;
use tectora_core::model::{ManualFace, ManualLine};
use tectora_core::quantities::roof_totals;

/// A gable house of 12 x 8 m (35°) with a 4 x 3 m flat face and an eave of
/// 4 m drawn by hand beside it, both of `material`.
fn job(material: u8) -> Project {
    let mut p = Project::new("hand");
    p.parts.push(standard_roof(
        StandardRoof::Gable,
        12.0,
        8.0,
        35.0,
        3.0,
        0.0,
    ));
    p.manual_faces.push(ManualFace {
        points: [(20.0, 0.0), (24.0, 0.0), (24.0, 3.0), (20.0, 3.0)]
            .map(|(x, y)| Point2::new(x, y))
            .to_vec(),
        pitch_deg: 0.0,
        label: String::new(),
        material,
    });
    p.manual_lines.push(ManualLine {
        a: [20.0, 0.0, 0.0],
        b: [24.0, 0.0, 0.0],
        code: "T".into(),
        length: None,
        label: String::new(),
        material,
    });
    p
}

fn list(p: &Project) -> String {
    dacad_list(p, &ListOptions::new("x", "29.12.2026 10:00"))
}

fn eave(p: &Project) -> (Option<f64>, Option<f64>) {
    let c = covering_lines_of(p, &generate_project(p));
    (
        c.as_ref().and_then(|c| c.tiles.codes.get("T").copied()),
        c.as_ref()
            .and_then(|c| c.other.iter().find(|o| o.material == 2))
            .and_then(|o| o.lines.codes.get("T").copied()),
    )
}

#[test]
fn sheet_metal_drawn_by_hand_is_not_counted_with_the_tiles() {
    let p = job(2);
    assert_eq!(eave(&p), (Some(24.0), Some(4.0)));
    let areas: BTreeMap<u8, f64> = roof_totals(&p).area_by_material.into_iter().collect();
    assert!((areas[&2] - 12.0).abs() < 1e-9, "{areas:?}");
    let house = 96.0 / 35f64.to_radians().cos();
    assert!((areas[&1] - house).abs() < 0.01, "{areas:?}");
    // The price list: the tiles' eave, no row of the metal face.
    let s = list_summary(&p, &ListOptions::new("x", "29.12.2026 10:00"));
    let t = s.lines.iter().find(|l| l.code == "T").unwrap().length;
    assert!((t - 24.0).abs() < 0.005, "{t}");
    assert!(!list(&p).contains("Z0.01"), "{}", list(&p));
}

/// A line alone, without a face of its covering, is enough.
#[test]
fn one_metal_line_on_a_tile_roof_has_a_row_of_its_own() {
    let mut p = job(2);
    p.manual_faces.clear();
    assert_eq!(eave(&p), (Some(24.0), Some(4.0)));
    // One that does not count splits nothing.
    p.manual_lines[0].code = "M".into();
    assert_eq!(eave(&p), (None, None));
    // Nor does one of no length.
    p.manual_lines[0].code = "T".into();
    p.manual_lines[0].b = p.manual_lines[0].a;
    assert_eq!(eave(&p), (None, None));
}

/// The list says itself that it holds the tiles only, also where the metal
/// has no area row.
#[test]
fn the_summary_tells_a_list_of_the_tiles_only() {
    let told = |p: &Project| list_summary(p, &ListOptions::new("x", "")).tiles_only;
    let mut p = job(2);
    p.manual_faces.clear();
    assert!(told(&p));
    assert!(!told(&job(1)));
}

/// A drawn length is added to the calculated ones before the sum is rounded.
#[test]
fn a_hand_drawn_length_is_not_added_to_a_rounded_sum() {
    let mut p = job(2);
    // A metal house with an eave of 12.004 m on both sides: 24.008 m.
    p.parts.push(standard_roof(
        StandardRoof::Gable,
        12.004,
        8.0,
        35.0,
        3.0,
        0.0,
    ));
    for e in &mut p.parts[1].edges {
        e.start.y += 50.0;
        e.material = 2;
    }
    // 24.014 m, not the rounded 24.01 + 0.006.
    p.manual_lines[0].length = Some(0.006);
    assert_eq!(eave(&p).1, Some(24.01));
    p.manual_lines[0].length = Some(0.008);
    assert_eq!(eave(&p).1, Some(24.02));
}

/// `INP-007` for what is drawn by hand: a number nobody names is refused,
/// and so is a list of names cut under one in use; what a job is stored with
/// stays, and Undo is never refused.
#[test]
fn a_hand_drawn_covering_has_a_name() {
    use tectora_core::edit::buildable::{check_buildable, first_unbuildable};
    type Only = fn(&mut Project);
    let lines: Only = |p| p.manual_faces.clear();
    let faces: Only = |p| p.manual_lines.clear();
    for (only, want) in [
        (lines, "material_unknown: hand-drawn line 0: "),
        (faces, "material_unknown: hand-drawn face 0: "),
    ] {
        let of = |m: u8| {
            let mut p = job(m);
            only(&mut p);
            p
        };
        let (tiles, odd) = (of(1), of(6));
        let mut named = odd.clone();
        named.material_names = vec![String::new(); 5];
        named.material_names.push("Zinc".into());
        for before in [None, Some(&tiles), Some(&named)] {
            let e = check_buildable(before, &odd).unwrap_err();
            assert!(e.starts_with(want), "{e}");
        }
        check_buildable(Some(&tiles), &named).unwrap();
        // Stored so: it may be moved, but not made two.
        let mut moved = odd.clone();
        moved.manual_lines.iter_mut().for_each(|l| l.b[0] += 1.0);
        (moved.manual_faces.iter_mut()).for_each(|f| f.points[0].x -= 1.0);
        check_buildable(Some(&odd), &moved).unwrap();
        let mut two = odd.clone();
        two.manual_lines.extend(moved.manual_lines.clone());
        two.manual_faces.extend(moved.manual_faces.clone());
        assert!(check_buildable(Some(&odd), &two).is_err());
        assert_eq!(first_unbuildable(&[&tiles], Some(&odd), &odd), None);
        // A revert: the version it goes back to held it so.
        assert_eq!(first_unbuildable(&[&tiles, &odd], None, &odd), None);
    }
}

/// Tiles, as every hand-drawn item of an older job: the roof has one
/// covering, on a metal roof too, and its list holds every line.
#[test]
fn tiles_drawn_by_hand_count_as_before() {
    let p = job(1);
    assert_eq!(eave(&p), (None, None));
    assert!(list(&p).contains("Z0.01"));
    let mut metal = job(1);
    metal.manual_faces.clear();
    for e in &mut metal.parts[0].edges {
        e.material = 2;
    }
    assert_eq!(eave(&metal), (None, None));
    let s = list_summary(&metal, &ListOptions::new("x", "29.12.2026 10:00"));
    let t = s.lines.iter().find(|l| l.code == "T").unwrap().length;
    assert!((t - 28.0).abs() < 0.005, "{t}");
}

#[test]
fn the_covering_is_saved_and_an_older_file_reads_as_tiles() {
    let p = job(2);
    let back = Project::from_json(&p.to_json().unwrap()).unwrap();
    assert_eq!(back.manual_faces, p.manual_faces);
    assert_eq!(back.manual_lines, p.manual_lines);
    let mut v = serde_json::to_value(job(1)).unwrap();
    // Left out for tiles, as an older release wrote it.
    assert!(v["manual_faces"][0].get("material").is_none());
    v["schema_version"] = 5.into();
    let old = Project::from_json(&v.to_string()).unwrap();
    assert_eq!(old.manual_faces[0].material, 1);
    assert_eq!(old.manual_lines[0].material, 1);
}

#[test]
fn a_face_made_into_a_building_keeps_its_covering() {
    let mut p = job(2);
    let i = tectora_core::edit::face_to_part(&mut p, 0, "x", 30.0, 3.0, 0.0).unwrap();
    assert!(p.parts[i].edges.iter().all(|e| e.material == 2));
}
