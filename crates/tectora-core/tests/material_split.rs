//! Roof material per face: every face takes the material of the wall it
//! rises from, and the area per material is exactly the area of those
//! faces. Sheet metal on a wall never lands in the tiles' area and never
//! changes the roof itself. Checked on every standard and example roof,
//! with half-hips, pitch breaks, dormers, chimneys, windows, clad gables,
//! joined and separate buildings, wall by wall.

use tectora_core::calc::generate_project;
use tectora_core::check::WarningKind;
use tectora_core::edit::dormers::{DORMER_KINDS, build_dormer, default_params};
use tectora_core::examples::{EXAMPLES, StandardRoof, standard_roof};
use tectora_core::export::{ListOptions, list_summary};
use tectora_core::geom::Point2;
use tectora_core::quantities::roof_totals_of;
use tectora_core::{Chimney, PitchBreak, Project, RoofWindow};

mod support;

const SHEET: u8 = 2;
const TILES: u8 = 1;

fn by(q: &tectora_core::roof::RoofQuantities, m: u8) -> f64 {
    q.area_by_material
        .iter()
        .find(|(k, _)| *k == m)
        .map_or(0.0, |x| x.1)
}

/// The roofs the check runs on: the examples as they are and with each
/// kind of object and wall option, and buildings side by side and joined.
fn roofs() -> Vec<(String, Project)> {
    let mut out = Vec::new();
    for (k, ex) in EXAMPLES.iter().enumerate() {
        let base = ex.project();
        out.push((ex.id.to_string(), base.clone()));
        let pts: Vec<Point2> = base.parts[0].outline();
        let x0 = pts.iter().fold(f64::MAX, |a, p| a.min(p.x));
        let x1 = pts.iter().fold(f64::MIN, |a, p| a.max(p.x));
        let y0 = pts.iter().fold(f64::MAX, |a, p| a.min(p.y));
        let mid = x0 + (x1 - x0) * 0.4;
        let e0 = &base.parts[0].edges[0];

        // A dormer on the first wall's face.
        let mut p = base.clone();
        let host = e0.eave_height + 1.2 * e0.pitch_deg.to_radians().tan();
        p.dormers.push(build_dormer(&default_params(
            DORMER_KINDS[k % DORMER_KINDS.len()],
            Point2::new(mid, y0 + 1.2),
            0.0,
            (host * 100.0).round() / 100.0 + 1.0,
        )));
        out.push((format!("{} + dormer", ex.id), p));

        // A chimney and a roof window on the first wall's face.
        let mut p = base.clone();
        let (cx, cy) = (mid, y0 + 2.0);
        p.chimneys.push(Chimney {
            corners: vec![
                Point2::new(cx, cy),
                Point2::new(cx + 0.6, cy),
                Point2::new(cx + 0.6, cy + 0.6),
                Point2::new(cx, cy + 0.6),
            ],
            height: e0.eave_height + 5.0,
        });
        p.windows.push(RoofWindow {
            x: mid + 1.5,
            y: y0 + 1.5,
            width: 0.78,
            height: 1.18,
        });
        out.push((format!("{} + chimney + window", ex.id), p));

        // Clad gables and a pitch break on every eave wall.
        let mut p = base.clone();
        for e in p.parts[0].edges.iter_mut() {
            if e.is_gable() {
                e.clad = true;
            } else if e.pitch_deg > 20.0 {
                e.breaks = vec![PitchBreak {
                    height: e.eave_height + 1.0,
                    pitch_deg: e.pitch_deg - 15.0,
                }];
            }
        }
        out.push((format!("{} + clad gables + breaks", ex.id), p));
    }

    // Two buildings side by side (each its own roof).
    let mut two = Project::new("two");
    two.parts
        .push(standard_roof(StandardRoof::Hip, 12.0, 8.0, 35.0, 3.0, 0.5));
    let mut b = standard_roof(StandardRoof::Gable, 10.0, 8.0, 38.0, 3.0, 0.3);
    for e in b.edges.iter_mut() {
        e.start.x += 20.0;
    }
    two.parts.push(b);
    out.push(("two buildings".into(), two));

    // A wing joined to a house (the multi-roof join).
    let mut joined = Project::new("joined");
    joined.parts.push(standard_roof(
        StandardRoof::Gable,
        12.0,
        8.0,
        40.0,
        3.0,
        0.5,
    ));
    let mut w = standard_roof(StandardRoof::Gable, 6.0, 5.0, 40.0, 3.0, 0.5);
    for e in w.edges.iter_mut() {
        // Turned 90° and pushed into the house's long side.
        let (x, y) = (e.start.x, e.start.y);
        e.start = Point2::new(3.0 + y, -4.0 + x);
    }
    w.normalize_ccw();
    joined.parts.push(w);
    out.push(("joined wing".into(), joined));
    out
}

/// Every wall of every roof in turn in sheet metal: its faces (and its
/// clad gable) are sheet metal, all other faces tiles; the area per
/// material adds up to the roof area, which does not change.
#[test]
fn each_wall_in_sheet_metal_moves_exactly_its_own_faces() {
    let mut checked = 0;
    for (name, base) in roofs() {
        let geos = generate_project(&base);
        // A variant the core gives no roof for (a dormer off a shed roof's
        // only face) has nothing to split.
        if geos.iter().any(|g| g.error.is_some()) {
            continue;
        }
        let all = roof_totals_of(&geos, &base);
        assert!(all.roof_area > 1.0, "{name}: no roof");
        if name == "joined wing" {
            assert!(!geos[0].joined_with.is_empty(), "the wing is not joined");
        }
        assert!(
            (by(&all, TILES) - all.roof_area).abs() < 1e-6,
            "{name}: all tiles {:?} vs {}",
            all.area_by_material,
            all.roof_area
        );
        for pi in 0..base.parts.len() {
            for wi in 0..base.parts[pi].edges.len() {
                let mut p = base.clone();
                p.parts[pi].edges[wi].material = SHEET;
                let g = generate_project(&p);
                let q = roof_totals_of(&g, &p);
                let ctx = format!("{name}, building {pi}, wall {wi}");

                // The roof is the same roof.
                assert!(
                    (q.roof_area - all.roof_area).abs() < 1e-6,
                    "{ctx}: roof area {} became {}",
                    all.roof_area,
                    q.roof_area
                );
                for (a, b) in geos.iter().zip(&g) {
                    assert_eq!(a.faces.len(), b.faces.len(), "{ctx}");
                    for (fa, fb) in a.faces.iter().zip(&b.faces) {
                        assert_eq!(fa.polygon, fb.polygon, "{ctx}");
                        assert_eq!(fa.area, fb.area, "{ctx}");
                    }
                }

                // Each face is in its own wall's material (dormer faces in
                // the dormer's, tiles here).
                let mut sheet = 0.0;
                for (gi, geo) in g.iter().enumerate() {
                    for f in &geo.faces {
                        let want = if gi == pi && f.edge == wi {
                            SHEET
                        } else {
                            TILES
                        };
                        assert_eq!(
                            f.material, want,
                            "{ctx}: face of wall {} in building {gi} ({:.2} m²)",
                            f.edge, f.area
                        );
                        if want == SHEET {
                            sheet += f.area;
                        }
                    }
                    for c in &geo.clad_faces {
                        let want = if gi == pi && c.edge == wi {
                            SHEET
                        } else {
                            TILES
                        };
                        assert_eq!(c.material, want, "{ctx}: clad gable of wall {}", c.edge);
                        if want == SHEET {
                            sheet += c.area;
                        }
                    }
                }

                // The split is exactly those faces, and adds up.
                assert!(
                    (by(&q, SHEET) - sheet).abs() < 1e-4,
                    "{ctx}: sheet metal {:?}, its faces {sheet}",
                    q.area_by_material
                );
                assert!(
                    (by(&q, TILES) - (all.roof_area - sheet)).abs() < 1e-6,
                    "{ctx}: tiles {:?}, roof {} less sheet {sheet}",
                    q.area_by_material,
                    all.roof_area
                );
                let sum: f64 = q.area_by_material.iter().map(|x| x.1).sum();
                assert!(
                    (sum - q.roof_area).abs() < 1e-6,
                    "{ctx}: {sum} vs {}",
                    q.roof_area
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 150, "{checked} walls checked");
}

/// The price-sheet list and the results agree on every material, and a
/// window or chimney on the sheet-metal face is taken off sheet metal.
#[test]
fn the_list_books_each_material_like_the_results() {
    for (name, base) in roofs() {
        let mut p = base.clone();
        p.parts[0].edges[0].material = SHEET;
        let q = roof_totals_of(&generate_project(&p), &p);
        let s = list_summary(&p, &ListOptions::new("", "21.11.2026 13:00"));
        for m in [TILES, SHEET] {
            let list = s
                .materials
                .iter()
                .find(|x| x.material == m)
                .map_or(0.0, |x| x.area);
            // The list reads areas back as float32, as the core's file
            // has them (`export::sol_value`): a few mm² at most.
            assert!(
                (list - by(&q, m)).abs() < 1e-3,
                "{name}: material {m} list {list} results {:?}",
                q.area_by_material
            );
        }
    }
}

/// A window on the sheet-metal face reduces sheet metal, not tiles.
#[test]
fn a_window_on_sheet_metal_is_taken_off_sheet_metal() {
    let mut p = Project::new("w");
    p.parts.push(standard_roof(
        StandardRoof::Gable,
        12.0,
        8.0,
        40.0,
        3.0,
        0.0,
    ));
    let front = p.parts[0]
        .edges
        .iter()
        .position(|e| !e.is_gable() && e.start.y.abs() < 1e-9)
        .unwrap();
    p.parts[0].edges[front].material = SHEET;
    let before = roof_totals_of(&generate_project(&p), &p);
    p.windows.push(RoofWindow {
        x: 5.0,
        y: 1.5,
        width: 1.0,
        height: 1.0,
    });
    let after = roof_totals_of(&generate_project(&p), &p);
    assert!((by(&before, TILES) - by(&after, TILES)).abs() < 1e-9);
    assert!(
        (by(&before, SHEET) - by(&after, SHEET) - 1.0).abs() < 1e-6,
        "{:?} -> {:?}",
        before.area_by_material,
        after.area_by_material
    );
}

/// Hip roof 12 × 8 m, 35°, 0.5 m overhang, its front wall split by an
/// extra corner at x = 3 into two walls in line. The core roofs the two as
/// one plane (DACAD's collinear merge does not look at the material).
fn front_split_at_3() -> (Project, usize) {
    let mut p = Project::new("split wall");
    p.parts
        .push(standard_roof(StandardRoof::Hip, 12.0, 8.0, 35.0, 3.0, 0.5));
    let front = p.parts[0]
        .edges
        .iter()
        .position(|e| e.start.y.abs() < 1e-9 && e.start.x.abs() < 1e-9)
        .unwrap();
    let mut half = p.parts[0].edges[front].clone();
    half.start = Point2::new(3.0, 0.0);
    p.parts[0].edges.insert(front + 1, half);
    (p, front)
}

fn merged_warnings(g: &[tectora_core::roof::RoofGeometry]) -> usize {
    g.iter()
        .flat_map(|g| &g.warnings)
        .filter(|w| w.kind == WarningKind::MergedMaterials)
        .count()
}

/// One part of the front wall in sheet metal: the front plane is split
/// square to the wall at the corner (Jakub, 2026-11-21). In plan the front
/// face is the trapezoid from the eave at y = −0.5 (x −0.5 … 12.5) to the
/// ridge at y = 4 (x 4 … 8), its left hip on y = x, so the strip left of
/// x = 3 is the triangle ∫(x + 0.5) dx from −0.5 to 3 = 3.5²/2 = 6.125 m²
/// and the rest 17/2 · 4.5 − 6.125 = 32.125 m², each over cos 35°. The
/// roof, its area and its lines' lengths stay the same; the eave is split
/// at the corner, 3.5 m and 9.5 m.
#[test]
fn walls_in_line_with_two_materials_split_the_plane_per_wall() {
    let (mut p, front) = front_split_at_3();
    let base = generate_project(&p);
    let all = roof_totals_of(&base, &p);
    assert_eq!(merged_warnings(&base), 0);
    let sec = 1.0 / 35f64.to_radians().cos();
    let (left, right) = (6.125 * sec, 32.125 * sec);

    for (left_mat, right_mat) in [(TILES, SHEET), (SHEET, TILES)] {
        p.parts[0].edges[front].material = left_mat;
        p.parts[0].edges[front + 1].material = right_mat;
        let g = generate_project(&p);
        let ctx = format!("left {left_mat}, right {right_mat}");
        assert!(g[0].error.is_none(), "{ctx}");
        assert_eq!(merged_warnings(&g), 0, "{ctx}: {:?}", g[0].warnings);
        let q = roof_totals_of(&g, &p);
        assert!((q.roof_area - all.roof_area).abs() < 1e-9, "{ctx}");
        let sheet = if left_mat == SHEET { left } else { right };
        assert!(
            (by(&q, SHEET) - sheet).abs() < 1e-4,
            "{ctx}: sheet {} want {sheet}",
            by(&q, SHEET)
        );
        assert!((by(&q, TILES) + by(&q, SHEET) - q.roof_area).abs() < 1e-9);
        // Each wall has its own face now, with its material.
        let on = |w: usize| -> f64 {
            g[0].faces
                .iter()
                .filter(|f| f.edge == w)
                .map(|f| f.area)
                .sum()
        };
        assert!((on(front) - left).abs() < 1e-4, "{ctx}: {}", on(front));
        assert!((on(front + 1) - right).abs() < 1e-4, "{ctx}");
        for f in &g[0].faces {
            if f.edge == front || f.edge == front + 1 {
                assert_eq!(f.material, p.parts[0].edges[f.edge].material, "{ctx}");
                assert!(f.polygon.iter().all(|v| v.iter().all(|c| c.is_finite())));
            }
        }
        // Same lines, same lengths; the eave split at the corner.
        for code in ["T", "F", "G"] {
            let len = |g: &[tectora_core::roof::RoofGeometry]| -> f64 {
                g[0].lines
                    .iter()
                    .filter(|l| l.dacad_code() == code)
                    .map(|l| l.length())
                    .sum()
            };
            assert!((len(&g) - len(&base)).abs() < 1e-9, "{ctx} {code}");
        }
        let lines = tectora_core::quantities::lines_by_material_of(&g);
        let eave = |m: u8| {
            lines
                .iter()
                .find(|(k, _)| *k == m)
                .and_then(|(_, l)| l.get("T").copied())
                .unwrap_or(0.0)
        };
        let sheet_eave = if left_mat == SHEET { 3.5 } else { 9.5 };
        assert!((eave(SHEET) - sheet_eave).abs() < 0.011, "{ctx}: {lines:?}");
    }

    // A different overhang keeps the walls apart: the core makes two
    // planes itself, nothing to split or report.
    p.parts[0].edges[front + 1].overhang = 0.8;
    let g = generate_project(&p);
    assert_eq!(merged_warnings(&g), 0);
}

/// Windows and a chimney on the split plane: each window is taken off the
/// strip its corner lies on, a chimney across the cut by its share on
/// each side; what the faces lose in all stays what the core deducted.
#[test]
fn objects_on_a_split_plane_are_taken_off_their_own_strip() {
    let (mut p, front) = front_split_at_3();
    // A window on each strip, a chimney 0.6 × 0.6 from x 2.7 to 3.3.
    p.windows.push(RoofWindow {
        x: 1.0,
        y: 0.0,
        width: 0.78,
        height: 1.18,
    });
    p.windows.push(RoofWindow {
        x: 6.0,
        y: 0.5,
        width: 0.78,
        height: 1.18,
    });
    p.chimneys.push(Chimney {
        corners: vec![
            Point2::new(2.7, 2.0),
            Point2::new(3.3, 2.0),
            Point2::new(3.3, 2.6),
            Point2::new(2.7, 2.6),
        ],
        height: 9.0,
    });
    let g0 = generate_project(&p);
    let mut sheet = p.clone();
    sheet.parts[0].edges[front].material = SHEET;
    let g = generate_project(&sheet);
    assert!(g[0].error.is_none());
    assert_eq!(merged_warnings(&g), 0, "{:?}", g[0].warnings);
    let q0 = roof_totals_of(&g0, &p);
    let q = roof_totals_of(&g, &sheet);
    assert!((q.roof_area - q0.roof_area).abs() < 1e-9);

    let sec = 1.0 / 35f64.to_radians().cos();
    let window = 0.78 * 1.18;
    // The chimney's half left of x = 3 (0.3 × 0.6 in plan) is on the left
    // strip (under the hip y = x there).
    let chimney_left = 0.3 * 0.6 * sec;
    let all_ded: f64 = g0[0].faces.iter().map(|f| f.deducted).sum();
    let split_ded: f64 = g[0].faces.iter().map(|f| f.deducted).sum();
    assert!(
        (split_ded - all_ded).abs() < 1e-9,
        "{split_ded} vs {all_ded}"
    );
    let ded: f64 = g[0]
        .faces
        .iter()
        .filter(|f| f.edge == front)
        .map(|f| f.deducted)
        .sum();
    assert!(
        (ded - (window + chimney_left)).abs() < 2e-3,
        "left strip deducted {ded}"
    );
    assert!(
        (by(&q, SHEET) - (6.125 * sec - window - chimney_left)).abs() < 2e-3,
        "sheet {}",
        by(&q, SHEET)
    );
    // Each window cut names the face it now lies on.
    let edges: Vec<usize> = g[0]
        .window_cuts
        .iter()
        .map(|w| g[0].faces[w.face].edge)
        .collect();
    assert_eq!(edges, vec![front, front + 1]);
}

/// A dormer in sheet metal: its own faces are sheet metal, the roof it
/// stands on stays tiles, and the split adds up.
#[test]
fn a_sheet_metal_dormer_books_its_faces_as_sheet_metal() {
    use tectora_core::edit::dormers::DormerKind;
    let mut p = Project::new("dormer");
    p.parts.push(standard_roof(
        StandardRoof::Gable,
        12.0,
        8.0,
        40.0,
        3.0,
        0.0,
    ));
    let mut params = default_params(DormerKind::Gable, Point2::new(5.0, 1.2), 0.0, 5.0);
    params.material = SHEET;
    p.dormers.push(build_dormer(&params));
    let g = generate_project(&p);
    assert!(g[0].error.is_none());
    let q = roof_totals_of(&g, &p);
    let dormer: f64 = g[0]
        .faces
        .iter()
        .filter(|f| f.edge >= 4)
        .map(|f| f.area)
        .sum();
    assert!(
        dormer > 0.5,
        "{:?}",
        g[0].faces
            .iter()
            .map(|f| (f.edge, f.material))
            .collect::<Vec<_>>()
    );
    for f in &g[0].faces {
        let want = if f.edge >= 4 { SHEET } else { TILES };
        assert_eq!(f.material, want, "face of wall {}", f.edge);
    }
    assert!(
        (by(&q, SHEET) - dormer).abs() < 1e-6,
        "{:?}",
        q.area_by_material
    );
    assert!((by(&q, TILES) + by(&q, SHEET) - q.roof_area).abs() < 1e-6);
}

/// A gable roof 12 × 8 m, 40°, 0.5 m overhang, its front wall split at
/// x = 4 and x = 8 with the middle wall in sheet metal: the strip over the
/// middle wall is the sheet metal, 4 m wide from the eave to the ridge,
/// 4 × 4.5 / cos 40° in all, also with a pitch break on the three walls
/// (two faces, each split).
#[test]
fn a_middle_wall_in_sheet_metal_takes_its_strip_up_to_the_ridge() {
    for with_break in [false, true] {
        let mut p = Project::new("three in line");
        p.parts.push(standard_roof(
            StandardRoof::Gable,
            12.0,
            8.0,
            40.0,
            3.0,
            0.5,
        ));
        let front = p.parts[0]
            .edges
            .iter()
            .position(|e| e.start.y.abs() < 1e-9 && e.start.x.abs() < 1e-9)
            .unwrap();
        if with_break {
            p.parts[0].edges[front].breaks = vec![PitchBreak {
                height: 4.5,
                pitch_deg: 25.0,
            }];
        }
        for x in [8.0, 4.0] {
            let mut e = p.parts[0].edges[front].clone();
            e.start = Point2::new(x, 0.0);
            p.parts[0].edges.insert(front + 1, e);
        }
        let g0 = generate_project(&p);
        let q0 = roof_totals_of(&g0, &p);
        p.parts[0].edges[front + 1].material = SHEET;
        let g = generate_project(&p);
        let q = roof_totals_of(&g, &p);
        let ctx = format!("break {with_break}");
        assert!(g[0].error.is_none(), "{ctx}");
        assert_eq!(merged_warnings(&g), 0, "{ctx}: {:?}", g[0].warnings);
        assert!((q.roof_area - q0.roof_area).abs() < 1e-9, "{ctx}");
        // The front plane(s): the sheet metal share is 4 of the 13 m.
        let front_area: f64 = g0[0]
            .faces
            .iter()
            .filter(|f| f.edge == front)
            .map(|f| f.area)
            .sum();
        assert!(
            (by(&q, SHEET) - front_area * 4.0 / 13.0).abs() < 1e-4,
            "{ctx}: sheet {} of {front_area}",
            by(&q, SHEET)
        );
        if !with_break {
            let want = 4.0 * 4.5 / 40f64.to_radians().cos();
            assert!((by(&q, SHEET) - want).abs() < 1e-4, "{ctx}");
        }
        let sheet_faces = g[0].faces.iter().filter(|f| f.material == SHEET).count();
        assert_eq!(sheet_faces, if with_break { 2 } else { 1 }, "{ctx}");
        assert!(
            g[0].faces
                .iter()
                .filter(|f| f.material == SHEET)
                .all(|f| f.edge == front + 1)
        );
    }
}

/// A roof with faces on the given walls only, for the warning alone.
fn faces_on(walls: &[usize]) -> tectora_core::roof::RoofGeometry {
    tectora_core::roof::RoofGeometry {
        faces: walls
            .iter()
            .map(|&w| tectora_core::roof::RoofFace {
                edge: w,
                pitch_deg: 35.0,
                polygon: vec![[0.0, 0.0, 3.0], [1.0, 0.0, 3.0], [0.0, 1.0, 4.0]],
                area: 1.0,
                deducted: 0.0,
                material: 1,
            })
            .collect(),
        ..Default::default()
    }
}

/// The warning (the fallback where the split cannot be made) sees the
/// pair of the last and the first wall too, and walls that differ in
/// cladding, eave height or overhang are not one plane.
#[test]
fn the_merged_materials_warning_checks_every_pair_and_every_condition() {
    use tectora_core::check::merged_materials;
    // Hip 12 × 8 with the front wall split at x = 3, turned so the split
    // pair is the last wall and the first.
    let (p, front) = front_split_at_3();
    let mut part = p.parts[0].clone();
    let n = part.edges.len();
    part.edges.rotate_left(front + 1);
    let (last, first) = (n - 1, 0);
    assert!((part.edges[first].start.x - 3.0).abs() < 1e-9);
    part.edges[first].material = SHEET;

    let w = merged_materials(&part, &faces_on(&[last, 1, 2, 3]));
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].edges, vec![last, first]);
    let w = merged_materials(&part, &faces_on(&[first, 1, 2, 3]));
    assert_eq!(w[0].edges, vec![first, last]);
    // Both walls have faces: nothing lost.
    assert!(merged_materials(&part, &faces_on(&[last, first, 1, 2, 3])).is_empty());

    for change in ["clad", "eave", "overhang", "gable"] {
        let mut q = part.clone();
        let e = &mut q.edges[first];
        match change {
            "clad" => e.clad = !e.clad,
            "eave" => e.eave_height += 0.2,
            "overhang" => e.overhang += 0.2,
            _ => e.pitch_deg = 90.0,
        }
        assert!(
            merged_materials(&q, &faces_on(&[last, 1, 2, 3])).is_empty(),
            "{change}"
        );
    }
}

/// The split works across the place where the wall loop closes: the split
/// pair is the last wall and the first.
#[test]
fn a_plane_over_the_last_and_the_first_wall_is_split_too() {
    let (mut p, front) = front_split_at_3();
    let n = p.parts[0].edges.len();
    p.parts[0].edges.rotate_left(front + 1);
    let (last, first) = (n - 1, 0);
    p.parts[0].edges[last].material = SHEET;
    let g = generate_project(&p);
    assert!(g[0].error.is_none());
    assert_eq!(merged_warnings(&g), 0, "{:?}", g[0].warnings);
    let q = roof_totals_of(&g, &p);
    let sec = 1.0 / 35f64.to_radians().cos();
    // The last wall is the part from x = 0 to 3: the 6.125 m² triangle.
    assert!(
        (by(&q, SHEET) - 6.125 * sec).abs() < 1e-4,
        "{:?}",
        q.area_by_material
    );
    assert!(g[0].faces.iter().any(|f| f.edge == first));
}

/// A gable house 10 × 8 m at 45°, eave 3 m, overhang 0.5 m, its front wall
/// in two walls of 5 m, the left one in tiles, the right one in sheet metal.
/// The front plane is 4.5 m deep in plan up to the ridge at y = 4, so each
/// strip is 5.5 · 4.5 · √2 = 35.002 m².
fn halved_front(windows: &[(f64, f64, f64, f64)]) -> Project {
    let mut p = Project::new("halved front");
    let mut part = standard_roof(StandardRoof::Gable, 10.0, 8.0, 45.0, 3.0, 0.5);
    assert!(part.edges[0].start.x.abs() < 1e-9 && part.edges[0].start.y.abs() < 1e-9);
    let mut right = part.edges[0].clone();
    right.start = Point2::new(5.0, 0.0);
    right.material = SHEET;
    part.edges.insert(1, right);
    p.parts.push(part);
    p.windows = (windows.iter())
        .map(|&(x, y, width, height)| RoofWindow {
            x,
            y,
            width,
            height,
        })
        .collect();
    p
}

const STRIP: f64 = 5.5 * 4.5 * std::f64::consts::SQRT_2;

/// The roof of `p`, a [`halved_front`], and what its two front strips lose
/// to the windows, after the checks every one of them passes: the split is
/// made, no strip loses more than it has or less than nothing, and the plane
/// has the area and the deduction it has in one covering.
fn strips_lose(p: &Project) -> (tectora_core::roof::RoofGeometry, [f64; 2]) {
    let g = generate_project(p).remove(0);
    assert!(g.error.is_none(), "{:?}", g.error);
    assert_eq!(merged_warnings(std::slice::from_ref(&g)), 0);
    let mut one = p.clone();
    one.parts[0].edges[1].material = TILES;
    let whole = generate_project(&one).remove(0);
    let whole = whole.faces.iter().find(|f| f.edge < 2).unwrap();
    let lost = [0, 1].map(|wall| {
        let of: Vec<_> = g.faces.iter().filter(|f| f.edge == wall).collect();
        assert_eq!(of.len(), 1, "wall {wall}");
        let f = of[0];
        assert!(f.deducted > -1e-9 && f.area > -1e-9, "wall {wall}: {f:?}");
        assert!((f.area + f.deducted - STRIP).abs() < 1e-6, "{f:?}");
        assert_eq!(f.material, p.parts[0].edges[wall].material);
        f.deducted
    });
    assert!((lost[0] + lost[1] - whole.deducted).abs() < 1e-9);
    (g, lost)
}

/// GEO-005, GEO-006, MODEL-019: a window of 1 x 2 m from (2, 3) runs over
/// the ridge, 1 m of its depth in plan lies on the face: the tiles lose
/// 1 · 1 · √2 m², not 2, and the sheet metal beside them nothing (issue
/// #106: it gained 0.586 m²).
#[test]
fn a_window_over_the_ridge_takes_what_lies_on_its_own_strip() {
    let p = halved_front(&[(2.0, 3.0, 1.0, 2.0)]);
    let (g, lost) = strips_lose(&p);
    assert!((lost[0] - 2f64.sqrt()).abs() < 1e-6, "{lost:?}");
    assert!(lost[1].abs() < 1e-9, "{lost:?}");
    // The results, the breakdown and the price-sheet list show the same sheet
    // metal (GEO-009).
    let q = roof_totals_of(std::slice::from_ref(&g), &p);
    let steps = tectora_core::breakdown::from_geometry(&p, &[g]).materials;
    let list = list_summary(&p, &ListOptions::new("", "21.11.2026 13:00")).materials;
    let steps = steps.iter().find(|m| m.material == SHEET).unwrap().area;
    let list = list.iter().find(|m| m.material == SHEET).unwrap().area;
    for (area, near) in [(by(&q, SHEET), 1e-6), (steps, 0.00501), (list, 1e-3)] {
        assert!((area - STRIP).abs() < near, "{area}");
    }
}

/// GEO-005: a mistyped window of 2 x 50 m from (2, 3) takes the 2 · 1 · √2
/// m² that lie on the tiles; the plane is split as without it, so the sheet
/// metal is not lost (issue #106). The warning names the window.
#[test]
fn a_window_larger_than_the_plane_leaves_the_plane_split() {
    let p = halved_front(&[(2.0, 3.0, 2.0, 50.0)]);
    let (g, lost) = strips_lose(&p);
    assert!((lost[0] - 8f64.sqrt()).abs() < 1e-6, "{lost:?}");
    assert!(lost[1].abs() < 1e-9, "{lost:?}");
    let told: Vec<_> = (g.warnings.iter())
        .filter(|w| w.kind == WarningKind::CutExceedsFace)
        .collect();
    assert_eq!(told.len(), 1, "{:?}", g.warnings);
    assert_eq!((&told[0].edges[..], told[0].item), (&[0][..], Some(0)));
    assert!((told[0].value - (100.0 - STRIP)).abs() < 1e-6, "{told:?}");
}

/// A window of 1 x 1 m from (4.75, 1) lies across the cut at x = 5, a quarter
/// of it on the tiles. It is booked on the strip its corner lies on, and that
/// one loses all of it, the sheet metal nothing (GEO-005). The same past the
/// ridge, from (4.75, 3) and 2 m high: the tiles lose the √2 m² on the face.
#[test]
fn a_window_across_the_cut_is_taken_off_the_strip_it_is_booked_on() {
    for (y, height, on) in [(1.0, 1.0, 1.0), (3.0, 2.0, 2f64.sqrt())] {
        let p = halved_front(&[(4.75, y, 1.0, height)]);
        let (g, lost) = strips_lose(&p);
        assert!((lost[0] - on).abs() < 1e-6, "{lost:?}");
        assert!(lost[1].abs() < 1e-9, "{lost:?}");
        assert_eq!(g.faces[g.window_cuts[0].face].edge, 0);
    }
}

/// GEO-009: a window of 1 x 1 m from (4.5, 1), half over each covering: the
/// list gives each covering the area the results do, tiles 104.005 and sheet
/// metal 35.002 m² of 139.007; also with a chimney of 0.6 x 0.6 m on the cut,
/// `0.18·√2` m² off each, whose row stands beside the window's.
#[test]
fn a_window_across_the_cut_is_listed_as_in_the_results() {
    for chimney in [false, true] {
        let mut p = halved_front(&[(4.5, 1.0, 1.0, 1.0)]);
        if chimney {
            let corners = [(4.7, 2.5), (5.3, 2.5), (5.3, 3.1), (4.7, 3.1)];
            p.chimneys.push(Chimney {
                corners: corners.map(|(x, y)| Point2::new(x, y)).to_vec(),
                height: 9.0,
            });
        }
        let half = if chimney { 0.18 * 2f64.sqrt() } else { 0.0 };
        let q = roof_totals_of(&generate_project(&p), &p);
        let options = ListOptions::new("", "21.11.2026 13:00");
        let list = list_summary(&p, &options).materials;
        for (m, want) in [(TILES, 3.0 * STRIP - 1.0 - half), (SHEET, STRIP - half)] {
            assert!((by(&q, m) - want).abs() < 1e-6, "{m}: {q:?}");
            let listed = list.iter().find(|x| x.material == m).unwrap().area;
            assert!((listed - want).abs() < 1e-3, "{m}: {listed} {want}");
        }
        let text = tectora_core::export::dacad_list(&p, &options);
        let cuts: Vec<&str> = (text.lines())
            .filter(|r| r.starts_with("Z1.01:") || r.starts_with("Z1.01/"))
            .collect();
        assert_eq!(cuts.len(), if chimney { 2 } else { 1 }, "{text}");
    }
}

/// A window whose corner lies on the cut is on the strip that holds it, as
/// one whose corner lies on a line of the roof (MODEL-019).
#[test]
fn a_window_from_the_cut_on_is_booked_on_the_strip_that_holds_it() {
    let (g, lost) = strips_lose(&halved_front(&[(5.0, 1.0, 1.0, 1.0)]));
    assert!(lost[0].abs() < 1e-9 && (lost[1] - 1.0).abs() < 1e-6);
    assert_eq!(g.faces[g.window_cuts[0].face].edge, 1);
}

/// A window with its foot on the ridge takes nothing off the front and does
/// not keep it whole, nor is the one after it, of the same size, taken for it.
#[test]
fn a_window_that_lies_on_no_face_leaves_the_plane_split() {
    let (g, lost) = strips_lose(&halved_front(&[(2.0, 4.0, 1.0, 1.0), (7.0, 1.0, 1.0, 1.0)]));
    let on_front = (g.window_cuts.iter()).filter(|c| g.faces[c.face].edge < 2);
    assert_eq!(on_front.count(), 1, "{:?}", g.window_cuts);
    assert!((lost[1] - 1.0).abs() < 1e-6, "{lost:?}");
}

/// No strip loses more than it has: two windows in one place, each over the
/// whole left strip and 0.5 m of the right one, are twice what the left one
/// has; what it cannot give comes off the right one, so that the plane loses
/// what it does in one covering. The warning measures both, whole, by the
/// left strip.
#[test]
fn windows_over_each_other_take_no_strip_below_zero() {
    let w = (-0.5, -0.5, 6.0, 4.5 * 2f64.sqrt());
    let (g, lost) = strips_lose(&halved_front(&[w, w]));
    assert!((lost[0] - STRIP).abs() < 1e-6, "{lost:?}");
    let told: Vec<_> = (g.warnings.iter())
        .filter(|w| w.kind == WarningKind::CutExceedsFace)
        .collect();
    assert_eq!(told.len(), 1, "{:?}", g.warnings);
    assert_eq!(told[0].edges, [0]);
    let over = 2.0 * w.2 * w.3 - STRIP;
    assert!((told[0].value - over).abs() < 1e-6, "{told:?} {over}");
}

/// GEO-005, GEO-009: a window of 3 x 3 m from (-0.4, 0.5) on the gable house
/// of [`halved_front`] cut at x = 0.3 instead: the tiles' strip is 0.8 m wide,
/// `0.8 · 4.5 · √2` = 5.091 m², less than the window's 9 m². The roof takes
/// the strip down to nothing and the other 3.909 m² off the sheet metal, so
/// its total is right. The list books the 9 m² on the strip, which is below
/// zero there, and the sheet metal's spill as a row without a name: it is
/// short of the roof by those 3.909 m². The warning tells the user.
#[test]
fn a_window_larger_than_its_strip_leaves_the_list_short_of_the_roof() {
    let mut p = halved_front(&[(-0.4, 0.5, 3.0, 3.0)]);
    p.parts[0].edges[1].start.x = 0.3;
    let plane = 11.0 * 4.5 * 2f64.sqrt();
    let strip = 0.8 * 4.5 * 2f64.sqrt();
    let spill = 9.0 - strip;
    let g = generate_project(&p);
    let q = roof_totals_of(&g, &p);
    let sheet = plane - strip - spill;
    for (area, want, shown) in [
        (by(&q, TILES), plane, 70.004),
        (by(&q, SHEET), sheet, 61.004),
        (q.roof_area, 2.0 * plane - 9.0, 131.007),
    ] {
        assert!((area - want).abs() < 1e-6, "{area} {want}");
        assert!((area - shown).abs() < 0.00051, "{area} {shown}");
    }
    let options = ListOptions::new("", "21.11.2026 13:00");
    let list = list_summary(&p, &options).materials;
    let of = |m: u8| list.iter().find(|x| x.material == m).unwrap().area;
    for (area, want, shown) in [
        (of(TILES), plane - spill, 66.095),
        (of(SHEET), sheet, 61.004),
        (of(TILES) + of(SHEET), 2.0 * plane - 9.0 - spill, 127.099),
    ] {
        assert!((area - want).abs() < 1e-3, "{area} {want}");
        assert!((area - shown).abs() < 1.1e-3, "{area} {shown}");
    }
    let text = tectora_core::export::dacad_list(&p, &options);
    // The rows of building 1's face `n`: `Z1.0n <pitch> <area>m²`.
    let rows = |text: &str, n: usize| -> Vec<String> {
        (text.lines())
            .filter(|r| r.starts_with(&format!("Z1.0{n}")))
            .map(|r| {
                r.split(' ')
                    .step_by(2)
                    .take(2)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    };
    assert_eq!(rows(&text, 1), ["Z1.01 5,091m˛", "Z1.01/1 -9,000m˛"]);
    // The coverings swapped, so that the list shows the wide strip and what
    // spills onto it, in a cut row that names no object.
    let mut swapped = p.clone();
    swapped.parts[0].edges[0].material = SHEET;
    swapped.parts[0].edges[1].material = TILES;
    let text = tectora_core::export::dacad_list(&swapped, &options);
    let wide = ["Z1.02 64,912m˛", "Z1.02:1 -3,909m˛"];
    assert_eq!(rows(&text, 2), wide);
    let told = (g[0].warnings.iter())
        .find(|w| w.kind == WarningKind::CutExceedsFace)
        .unwrap();
    assert_eq!((&told.edges[..], told.item), (&[0][..], Some(0)));
    assert!((told.value - spill).abs() < 1e-6, "{told:?} {spill}");
}

/// A gable house 12 x 8 m at 40 degrees, overhang 0.5 m, its ridge at y = 4;
/// the front wall is tiles up to x = 6 and sheet metal beyond, the rear sheet
/// metal and stone. On the tiles a shed dormer in slate from (2, 0.8) to
/// (4, 0.8), 15 degrees, its eave at 5.09 m. Four windows of 0.8 x 1.0 m, in
/// the order `order`: on the dormer, on the front sheet metal, on the rear
/// sheet metal and on the stone (issue #126).
fn twin_windows(order: [usize; 4]) -> Project {
    const STONE: u8 = 3;
    const SLATE: u8 = 4;
    let edge = |x: f64, y: f64, pitch: f64, eave: f64, overhang: f64, material: u8| {
        serde_json::from_value(serde_json::json!({
            "start": { "x": x, "y": y }, "pitch_deg": pitch,
            "eave_height": eave, "overhang": overhang, "material": material,
        }))
        .unwrap()
    };
    let mut p = Project::new("twin windows");
    p.parts.push(tectora_core::RoofPart::new(
        "A",
        vec![
            edge(0.0, 0.0, 40.0, 3.0, 0.5, TILES),
            edge(6.0, 0.0, 40.0, 3.0, 0.5, SHEET),
            edge(12.0, 0.0, 90.0, 3.0, 0.5, TILES),
            edge(12.0, 8.0, 40.0, 3.0, 0.5, SHEET),
            edge(6.0, 8.0, 40.0, 3.0, 0.5, STONE),
            edge(0.0, 8.0, 90.0, 3.0, 0.5, TILES),
        ],
    ));
    let mut dormer = default_params(
        tectora_core::edit::dormers::DormerKind::Shed,
        Point2::new(2.0, 0.8),
        0.0,
        5.09,
    );
    dormer.width = 2.0;
    dormer.pitch_deg = 15.0;
    dormer.overhang = 0.0;
    dormer.side_overhang = 0.0;
    let mut dormer = build_dormer(&dormer);
    for e in &mut dormer.edges {
        e.material = SLATE;
    }
    p.dormers.push(dormer);
    let places = [(2.5, 1.3), (8.5, 0.5), (8.5, 6.5), (2.5, 6.5)];
    p.windows = (order.iter())
        .map(|&i| RoofWindow {
            x: places[i].0,
            y: places[i].1,
            width: 0.8,
            height: 1.0,
        })
        .collect();
    p
}

/// Every order of four things.
fn orders() -> Vec<[usize; 4]> {
    let mut out = Vec::new();
    for n in 0..256 {
        let of = [n / 64, n / 16 % 4, n / 4 % 4, n % 4];
        if (0..4).all(|i| of.contains(&i)) {
            out.push(of);
        }
    }
    assert_eq!(out.len(), 24);
    out
}

/// GEO-005, GEO-009, DEP-003: a window comes off the part it lies on,
/// whichever of the job's windows of its size stands first (issue #126: with
/// the dormer's window first the 0.80 m2 of the one on the front sheet metal
/// came off the tiles). By hand, every one of the four front and rear parts
/// is `6.5 * 4.5 / cos 40` = 38.183 m2:
///
/// * tiles: the dormer covers 2 m of width from y = 0.8 to where its plane
///   meets the house's, `5.09 + t tan 15 = 3 + (1.3 + t) tan 40`, `t` =
///   1.7494 m: `2 t / cos 40` = 4.567 m2 less, 33.616 m2, no window;
/// * sheet metal: two parts, each with the window that lies on it: the one
///   from (8.5, 0.5) is on wall 1's, x from 6 on: 74.766 m2;
/// * stone: one window, 37.383 m2;
/// * slate: the dormer's `2 t / cos 15` = 3.622 m2 less its own window,
///   2.822 m2.
#[test]
fn a_window_on_a_split_plane_is_not_taken_for_one_of_its_size_on_a_dormer() {
    let (tan, cos) = (
        |deg: f64| deg.to_radians().tan(),
        |deg: f64| deg.to_radians().cos(),
    );
    let part = 6.5 * 4.5 / cos(40.0);
    let deep = (5.09 - 3.0 - 1.3 * tan(40.0)) / (tan(40.0) - tan(15.0));
    let tiles = part - 2.0 * deep / cos(40.0);
    let want = [
        (TILES, tiles, 33.616),
        (SHEET, 2.0 * (part - 0.8), 74.766),
        (3, part - 0.8, 37.383),
        (4, 2.0 * deep / cos(15.0) - 0.8, 2.822),
    ];
    let options = ListOptions::new("", "21.11.2026 13:00");
    for (what, order) in [
        ("dormer first", [0, 1, 2, 3]),
        ("split first", [1, 0, 3, 2]),
    ] {
        let p = twin_windows(order);
        let g = generate_project(&p);
        let q = roof_totals_of(&g, &p);
        let steps = tectora_core::breakdown::from_geometry(&p, &g).materials;
        let list = list_summary(&p, &options).materials;
        for (m, area, shown) in want {
            assert!((area - shown).abs() < 0.00051, "{m}: {area}");
            let got = by(&q, m);
            assert!((got - area).abs() < 1e-6, "{what}, {m}: {got}, not {area}");
            let step = steps.iter().find(|x| x.material == m).unwrap().area;
            assert!((step - area).abs() < 0.00501, "{what}, {m}: {step}");
            let listed = list.iter().find(|x| x.material == m).unwrap().area;
            assert!((listed - area).abs() < 1.1e-3, "{what}, {m}: {listed}");
        }
        let off = |wall: usize| {
            let of = g[0].faces.iter().find(|f| f.edge == wall).unwrap();
            of.deducted
        };
        assert!((off(0) - 2.0 * deep / cos(40.0)).abs() < 1e-6, "{what}");
        assert!((off(1) - 0.8).abs() < 1e-6, "{what}: {}", off(1));
    }
}

/// GEO-005: the order of the job's windows changes no face, no material, no
/// row of the price-sheet list and no text of the plan sheet.
#[test]
fn the_order_of_the_windows_changes_no_figure() {
    use tectora_core::export::{Shape, SheetInfo, dacad_list, plan_sheet};
    let options = ListOptions::new("", "21.11.2026 13:00");
    let info = SheetInfo {
        stamp: "21.11.2026 13:00".into(),
        decimals: 2,
    };
    let shown = |p: &Project| {
        let mut labels: Vec<String> = (plan_sheet(p, &info).into_iter())
            .filter_map(|s| match s {
                Shape::Text { text, .. } => Some(text),
                Shape::Line { .. } => None,
            })
            .collect();
        labels.sort();
        (generate_project(p), dacad_list(p, &options), labels)
    };
    let (first, list, labels) = shown(&twin_windows([0, 1, 2, 3]));
    for order in orders() {
        let (g, l, texts) = shown(&twin_windows(order));
        assert_eq!(l, list, "{order:?}");
        assert_eq!(texts, labels, "{order:?}");
        assert_eq!(g[0].faces.len(), first[0].faces.len());
        for (a, b) in g[0].faces.iter().zip(&first[0].faces) {
            assert_eq!((a.edge, a.material), (b.edge, b.material), "{order:?}");
            let same = (a.area - b.area).abs() < 1e-9 && (a.deducted - b.deducted).abs() < 1e-9;
            assert!(same, "{order:?}: {a:?}, not {b:?}");
        }
    }
}

/// GEO-005, GEO-009: a window of 1.0 x 0.84 m whose foot lies a hair under the
/// ridge at y = 4 takes next to nothing off the plane, and is booked on the
/// part its corner lies on: from x = 7 on the sheet metal, from the cut on on
/// the sheet metal that holds it, from x = 4.75 on the tiles. The plane stays
/// split: `3 · 35.002` = 105.005 m² of tiles and 35.002 of sheet metal. The
/// list takes the whole 0.84 m² off that part, for the sheet metal 34.162.
#[test]
fn a_window_a_hair_under_the_ridge_is_booked_on_the_part_under_its_corner() {
    let options = ListOptions::new("", "21.11.2026 13:00");
    for below in [2e-6, 9e-7, 5e-7, 2e-7] {
        for (x, wall) in [(7.0, 1), (5.0, 1), (4.75, 0)] {
            let what = format!("{below} m below the ridge at x = {x}");
            let p = halved_front(&[(x, 4.0 - below, 1.0, 0.84)]);
            let (g, lost) = strips_lose(&p);
            assert!(lost[0].abs() < 3e-6 && lost[1].abs() < 3e-6, "{what}");
            assert_eq!(g.window_cuts.len(), 1, "{what}");
            assert_eq!(g.faces[g.window_cuts[0].face].edge, wall, "{what}");
            let q = roof_totals_of(std::slice::from_ref(&g), &p);
            let list = list_summary(&p, &options).materials;
            for (m, area, on) in [(TILES, 3.0 * STRIP, 0), (SHEET, STRIP, 1)] {
                assert!((by(&q, m) - area).abs() < 3e-6, "{what}, {m}: {q:?}");
                let booked = area - if on == wall { 0.84 } else { 0.0 };
                let listed = list.iter().find(|x| x.material == m).unwrap().area;
                assert!((listed - booked).abs() < 1.1e-3, "{what}, {m}: {listed}");
            }
            let text = tectora_core::export::dacad_list(&p, &options);
            let row = format!("Fenster1.0{}/1", wall + 1);
            assert!(text.contains(&row), "{what}: {text}");
        }
    }
}

/// With its foot on the ridge, 1e-7 m from it (`MODEL-013`), a window lies on
/// no face: no row in the list, as without a second covering, and the warning
/// tells its whole size. The plane stays split.
#[test]
fn a_window_with_its_foot_on_the_ridge_leaves_the_plane_split_and_is_told() {
    let p = halved_front(&[(7.0, 4.0 - 1e-7, 1.0, 0.84)]);
    let (g, lost) = strips_lose(&p);
    assert_eq!((lost, g.window_cuts.len()), ([0.0; 2], 0));
    let told: Vec<_> = g.warnings.iter().map(|w| (w.kind, w.item)).collect();
    assert_eq!(told, [(WarningKind::WindowPastFace, Some(0))]);
    // Told apart from a window with a cut: the list has no row for this one.
    assert_eq!(g.warnings[0].code.as_deref(), Some("no_face"));
    let options = ListOptions::new("", "21.11.2026 13:00");
    let mut bare = p.clone();
    bare.windows.clear();
    let list = |p: &Project| tectora_core::export::dacad_list(p, &options);
    assert_eq!(list(&p), list(&bare));
    let (over, _) = strips_lose(&halved_front(&[(7.0, 3.5, 1.0, 1.5)]));
    let told: Vec<_> = (over.warnings.iter())
        .map(|w| (w.kind, w.code.as_deref()))
        .collect();
    assert_eq!(told, [(WarningKind::WindowPastFace, None)]);
}

/// GEO-005: a window without a size, left out of the calculation, before the
/// others of [`twin_windows`] changes no figure and no row.
#[test]
fn a_window_without_a_size_before_the_others_changes_no_figure() {
    let options = ListOptions::new("", "21.11.2026 13:00");
    for order in orders() {
        let p = twin_windows(order);
        let mut with = p.clone();
        let empty = RoofWindow {
            x: 8.0,
            y: 1.0,
            width: 0.0,
            height: 1.0,
        };
        with.windows.insert(0, empty);
        let (a, b) = (
            generate_project(&p).remove(0),
            generate_project(&with).remove(0),
        );
        assert_eq!(a.faces, b.faces, "{order:?}");
        let list = |p: &Project| tectora_core::export::dacad_list(p, &options);
        assert_eq!(list(&p), list(&with), "{order:?}");
        for (a, b) in a.window_cuts.iter().zip(&b.window_cuts) {
            assert_eq!((a.window + 1, a.face), (b.window, b.face), "{order:?}");
        }
    }
}
