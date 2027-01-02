//! The price-sheet list row for row (`GEO-009`: the owner keeps the list
//! unchanged, `PROD-007`: the tiles alone beside another covering). The
//! expected lists are written out, glyph `m˛` and all, and never built with
//! the functions that write the list: a mutation review found words, face
//! numbers and roundings of it that could change unnoticed (R3-TEST-01 to 08,
//! 11, 16 and 27). Each figure has its closed form beside it.

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::breakdown::breakdown;
use tectora_core::calc::generate_project;
use tectora_core::export::{
    ListOptions, covering_lines_of, cutout_deductions, dacad_list, list_summary,
};

const STAMP: &str = "31.12.2026 10:00";

// ------------------------------------------------------------------- jobs

fn job(mut fields: Value) -> Project {
    fields["name"] = json!("w");
    if fields["parts"].is_null() {
        fields["parts"] = json!([]);
    }
    Project::from_json(&fields.to_string()).expect("a job")
}

/// A building of walls `(x, y, pitch, material)`, eaves 3 m high.
fn walls(overhang: f64, walls: &[(f64, f64, f64, u8)]) -> Value {
    let edges: Vec<Value> = (walls.iter())
        .map(|(x, y, pitch, material)| {
            json!({ "start": { "x": x, "y": y }, "pitch_deg": pitch, "eave_height": 3.0,
                    "overhang": overhang, "material": material })
        })
        .collect();
    json!({ "name": "house", "edges": edges })
}

/// A gable house without overhang from `(x, 0)`, its ridge along `length`.
fn gable(x: f64, length: f64, depth: f64, pitch: f64, material: u8) -> Value {
    walls(
        0.0,
        &[
            (x, 0.0, pitch, material),
            (x + length, 0.0, 90.0, material),
            (x + length, depth, pitch, material),
            (x, depth, 90.0, material),
        ],
    )
}

/// A 10 x 8 m hip roof at 35 degrees, a covering for each wall.
fn hip(materials: [u8; 4]) -> Value {
    let [a, b, c, d] = materials;
    walls(
        0.0,
        &[
            (0.0, 0.0, 35.0, a),
            (10.0, 0.0, 35.0, b),
            (10.0, 8.0, 35.0, c),
            (0.0, 8.0, 35.0, d),
        ],
    )
}

fn square(x: f64, y: f64, side: f64) -> Value {
    json!([{ "x": x, "y": y }, { "x": x + side, "y": y },
           { "x": x + side, "y": y + side }, { "x": x, "y": y + side }])
}

/// An octagonal tower 4 m wide at (20, 4) of tiers `(rise, top width,
/// material)`.
fn octagon(tiers: &[(f64, f64, u8)]) -> Value {
    let tiers: Vec<Value> = (tiers.iter())
        .map(
            |(rise, top, material)| json!({ "rise": rise, "top_width": top, "material": material }),
        )
        .collect();
    json!({ "center": { "x": 20, "y": 4 }, "shape": "polygon", "sides": 8, "width": 4,
            "base_height": 3, "tiers": tiers })
}

fn hand_line(code: &str, length: f64) -> Value {
    json!({ "a": [0, -3, 0], "b": [length, -3, 0], "code": code, "label": "", "material": 1 })
}

// --------------------------------------------------------------- the list

fn list(p: &Project) -> String {
    dacad_list(p, &ListOptions::new("w", STAMP))
}

/// The list of `p`, its head line apart, is byte for byte these sections.
#[track_caller]
fn lists(p: &Project, faces: &str, areas: &str, lines: &str) {
    let d = "------------------------------------------------------------";
    let want = format!(
        "w                                           31.12.2026 10:00\n\n\
         {d}\nSTREŠNÉ PLOCHY\n{d}\n{faces}{d}\n\n\n\
         {d}\nPLOCHY\n{d}\n{areas}\n\n\
         {d}\nLÍNIE\n{d}\n{lines}"
    );
    let got = list(p);
    assert!(got == want, "listed:\n{got}\nexpected:\n{want}");
}

// ------------------------------------------------- R3-TEST-01, buildings

/// A face is numbered after its wall, counted through all buildings. The
/// faces are `10 * 4 / cos 40` and `6 * 2 / cos 40` m2, the roofs `80 / cos 40`
/// and `24 / cos 40`; the walls 36 * 3 + 2 * 16 tan 40 and
/// 20 * 3 + 2 * 4 tan 40; a verge is `4 / cos 40` and `2 / cos 40`.
#[test]
fn the_list_of_two_buildings_is_pinned() {
    let p =
        job(json!({ "parts": [gable(0.0, 10.0, 8.0, 40.0, 1), gable(20.0, 6.0, 4.0, 40.0, 1)] }));
    lists(
        &p,
        "Z1.01 40,00° 52,216m˛ Dĺžka krokvy=5,222m\n\
         Z1.03 40,00° 52,216m˛ Dĺžka krokvy=5,222m\n\
         Z2.05 40,00° 15,665m˛ Dĺžka krokvy=2,611m\n\
         Z2.07 40,00° 15,665m˛ Dĺžka krokvy=2,611m\n   \
         Dach-Nummer 1: normal: S=104,433m˛\n   \
         Dach-Nummer 2: normal: S=31,330m˛\n",
        "Stena : 1 201,564m˛\n\
         Škridla -  135,762m˛\n",
        "1 Hrebeň - 16,000m\n\
         4 Krajné ľavé - 15,665m\n\
         5 Krajné pravé - 15,665m\n\
         6 Odkvap - 32,000m\n",
    );
}

/// The roof of each building is less its holes: a chimney of 0.6 x 0.6 m takes
/// `0.36 / cos 40 = 0.470` m2, `0.6 / cos 40 = 0.783` m up the slope, and
/// leaves `79.64 / cos 40 = 103.963`; the window is listed as 0.78 x 1.18 m,
/// 0.920 m2, on the second building: `24 / cos 40 - 0.9204 = 30.409`.
#[test]
fn the_dach_nummer_rows_are_less_the_holes() {
    let p = job(json!({
        "parts": [gable(0.0, 10.0, 8.0, 40.0, 1), gable(20.0, 6.0, 4.0, 40.0, 1)],
        "chimneys": [{ "corners": square(2.0, 1.0, 0.6), "height": 9 }],
        "windows": [{ "x": 22, "y": 0.4, "width": 0.78, "height": 1.18 }],
    }));
    let got = list(&p);
    for rows in [
        "Z1.01 40,00° 52,216m˛ Dĺžka krokvy=5,222m\n\
         Z1.01:1 40,00° -0,470m˛ Dĺžka krokvy=0,783m\n\
         Z1.03 40,00° 52,216m˛ Dĺžka krokvy=5,222m\n\
         Z2.05 40,00° 15,665m˛ Dĺžka krokvy=2,611m\n\
         Z2.05/1 40,00° -0,920m˛ Dĺžka krokvy=2,611m\n\
         Z2.07 40,00° 15,665m˛ Dĺžka krokvy=2,611m\n   \
         Dach-Nummer 1: normal: S=103,963m˛\n   \
         Dach-Nummer 2: normal: S=30,409m˛\n",
        "\n Fenster2.05/1   Breite = 0,780m   Höhe = 1,180m   Material = žiadny Materiál\n",
        "\nŠkridla -  134,372m˛\n",
    ] {
        assert!(got.contains(rows), "{rows}\nnot in\n{got}");
    }
}

/// A building all of sheet metal has neither face rows nor a Dach-Nummer row
/// beside one of tiles; its roof is in the row of its covering.
#[test]
fn a_metal_building_beside_a_tiled_one_has_no_dach_nummer_row() {
    let p =
        job(json!({ "parts": [gable(0.0, 10.0, 8.0, 40.0, 1), gable(20.0, 6.0, 4.0, 40.0, 2)] }));
    lists(
        &p,
        "Z1.01 40,00° 52,216m˛ Dĺžka krokvy=5,222m\n\
         Z1.03 40,00° 52,216m˛ Dĺžka krokvy=5,222m\n   \
         Dach-Nummer 1: normal: S=104,433m˛\n",
        "Stena : 1 201,564m˛\n\
         Škridla -  104,433m˛\n\
         Plech -  31,330m˛\n",
        "1 Hrebeň - 10,000m\n\
         4 Krajné ľavé - 10,443m\n\
         5 Krajné pravé - 10,443m\n\
         6 Odkvap - 20,000m\n",
    );
}

/// The numbers of the buildings and of their walls count the metal one that
/// comes first. The third house is 5 x 4 m: `5 * 2 / cos 40 = 13.054` a face
/// and 18 * 3 + 2 * 4 tan 40 = 60.713 m2 of wall.
#[test]
fn the_buildings_after_a_metal_one_keep_their_numbers() {
    let p = job(json!({ "parts": [
        gable(20.0, 6.0, 4.0, 40.0, 2),
        gable(0.0, 10.0, 8.0, 40.0, 1),
        gable(40.0, 5.0, 4.0, 40.0, 1),
    ] }));
    lists(
        &p,
        "Z2.05 40,00° 52,216m˛ Dĺžka krokvy=5,222m\n\
         Z2.07 40,00° 52,216m˛ Dĺžka krokvy=5,222m\n\
         Z3.09 40,00° 13,054m˛ Dĺžka krokvy=2,611m\n\
         Z3.11 40,00° 13,054m˛ Dĺžka krokvy=2,611m\n   \
         Dach-Nummer 2: normal: S=104,433m˛\n   \
         Dach-Nummer 3: normal: S=26,108m˛\n",
        "Stena : 1 262,277m˛\n\
         Škridla -  130,541m˛\n\
         Plech -  31,330m˛\n",
        "1 Hrebeň - 15,000m\n\
         4 Krajné ľavé - 15,665m\n\
         5 Krajné pravé - 15,665m\n\
         6 Odkvap - 30,000m\n",
    );
}

// ------------------------------------------- R3-TEST-02 to 04, the towers

/// A tower of 4 x 2 m with a tier 1 m high that leaves a top of 1 x 0.5 m: two
/// faces over the 4 m sides, `2 * (4 + 1) / 2 * 1.25 = 6.250` m2 at
/// atan(1 / 0.75), two over the 2 m sides,
/// `2 * (2 + 0.5) / 2 * sqrt(1 + 1.5^2) = 4.507` at atan(1 / 1.5), and the
/// top, 0.500: 11.257 together. Four hips of `sqrt(1.5^2 + 0.75^2 + 1)`.
#[test]
fn a_rectangular_tower_lists_the_sides_along_its_depth_once() {
    let p = job(json!({ "towers": [{
        "center": { "x": 20, "y": 4 }, "shape": "rectangle", "sides": 8, "width": 4, "depth": 2,
        "base_height": 3, "tiers": [{ "rise": 1, "top_width": 1, "material": 1 }],
    }] }));
    lists(
        &p,
        "Z1.01 33,69° 4,507m˛\n\
         Z1.01 53,13° 6,250m˛\n\
         Z1.02 0,00° 0,500m˛\n",
        "Škridla -  11,257m˛\n",
        "2 Nárožie - 7,810m\n\
         6 Odkvap - 12,000m\n\
         Zlom - 3,000m\n",
    );
}

/// The pitch break between tiers of tiles and of sheet metal bounds the tiles
/// whichever of the two is above (`PROD-007`): the octagon 3 m wide,
/// `24 tan 22.5 = 9.941` m. The lower tier has 12.967 m2, the upper 10.544.
///
/// The hips of the house are `4 sqrt(4^2 + 4^2 + 2.8008^2) = 25.250` m, of the
/// lower tier 9.095 and of the upper 17.683; the house has 36 m of eave and the
/// tower 32 tan 22.5 = 13.255.
#[test]
fn the_pitch_break_between_tiles_and_metal_of_a_tower_is_listed() {
    let house = "Z1.01 35,00° 29,299m˛ Dĺžka krokvy=4,883m\n\
                 Z1.02 35,00° 19,532m˛ Dĺžka krokvy=4,883m\n\
                 Z1.03 35,00° 29,299m˛ Dĺžka krokvy=4,883m\n\
                 Z1.04 35,00° 19,532m˛ Dĺžka krokvy=4,883m\n";
    let of = |lower, upper| {
        let tower = octagon(&[(1.0, 3.0, lower), (1.5, 0.0, upper)]);
        job(json!({ "parts": [hip([1; 4])], "towers": [tower] }))
    };
    lists(
        &of(1, 2),
        &format!("{house}Z2.01 63,43° 12,967m˛\n"),
        "Stena : 1 108,000m˛\n\
         Škridla -  110,629m˛\n\
         Plech -  10,544m˛\n",
        "1 Hrebeň - 2,000m\n\
         2 Nárožie - 34,345m\n\
         6 Odkvap - 49,255m\n\
         Zlom - 9,941m\n",
    );
    lists(
        &of(2, 1),
        &format!("{house}Z2.02 45,00° 10,544m˛\n"),
        "Stena : 1 108,000m˛\n\
         Škridla -  108,206m˛\n\
         Plech -  12,967m˛\n",
        "1 Hrebeň - 2,000m\n\
         2 Nárožie - 42,933m\n\
         6 Odkvap - 36,000m\n\
         Zlom - 9,941m\n",
    );
}

/// Faces drawn by hand are a roof of their own in the numbers, so the tower
/// after them is roof 3, in the list and in the Calculation alike. The face is
/// `6 / cos 33 = 7.154` m2, the tower's flat top `2 * 3^2 * tan 22.5 = 7.456`.
#[test]
fn a_tower_is_numbered_after_the_faces_drawn_by_hand() {
    let face =
        json!([{ "x": 0, "y": -9 }, { "x": 3, "y": -9 }, { "x": 3, "y": -7 }, { "x": 0, "y": -7 }]);
    let p = job(json!({
        "parts": [hip([1; 4])],
        "manual_faces": [{ "points": face, "pitch_deg": 33, "material": 1, "label": "" }],
        "towers": [octagon(&[(1.0, 3.0, 1)])],
    }));
    lists(
        &p,
        "Z1.01 35,00° 29,299m˛ Dĺžka krokvy=4,883m\n\
         Z1.02 35,00° 19,532m˛ Dĺžka krokvy=4,883m\n\
         Z1.03 35,00° 29,299m˛ Dĺžka krokvy=4,883m\n\
         Z1.04 35,00° 19,532m˛ Dĺžka krokvy=4,883m\n\
         Z0.01 33,00° 7,154m˛\n\
         Z3.01 63,43° 12,967m˛\n\
         Z3.02 0,00° 7,456m˛\n",
        "Stena : 1 108,000m˛\n\
         Škridla -  125,239m˛\n",
        "1 Hrebeň - 2,000m\n\
         2 Nárožie - 34,345m\n\
         6 Odkvap - 49,255m\n\
         Zlom - 9,941m\n",
    );
    let b = serde_json::to_value(breakdown(&p)).unwrap();
    let tower = &b["towers"][0];
    assert_eq!(tower["tiers"][0]["list_row"], "Z3.01", "{tower}");
    assert_eq!(tower["cap_list_row"], "Z3.02", "{tower}");
}

// ------------------------------------------------- R3-TEST-05, the words

/// Every line word the list can print, on lines of 3.3 m drawn by hand beside
/// a gable house with 10 m of ridge, 20 m of eave and verges of
/// `2 * 4 / cos 40 = 10.443` m on either hand; its `K` and `G` are drawn too.
#[test]
fn every_line_word_of_the_list_is_pinned() {
    let codes = [
        "T", "F", "G", "K", "P", "OL", "OR", "OS", "WV", "WH", "WS", "c", "S",
    ];
    let lines: Vec<Value> = codes.iter().map(|c| hand_line(c, 3.3)).collect();
    let p = job(json!({ "parts": [gable(0.0, 10.0, 8.0, 40.0, 1)], "manual_lines": lines }));
    lists(
        &p,
        "Z1.01 40,00° 52,216m˛ Dĺžka krokvy=5,222m\n\
         Z1.03 40,00° 52,216m˛ Dĺžka krokvy=5,222m\n",
        "Stena : 1 134,851m˛\n\
         Škridla -  104,433m˛\n",
        "1 Hrebeň - 13,300m\n\
         2 Nárožie - 3,300m\n\
         3 Úžlabie - 3,300m\n\
         4 Krajné ľavé - 13,743m\n\
         5 Krajné pravé - 13,743m\n\
         6 Odkvap - 23,300m\n\
         7 Pult - 3,300m\n\
         91 Predné napojenie - 3,300m\n\
         92 Bočné napojenie - 3,300m\n\
         93 Zadné napojenie - 3,300m\n\
         94 Krajné šikmo - 3,300m\n\
         Schlucht - 3,300m\n\
         Zlom - 3,300m\n",
    );
}

/// The word of each covering: a hip roof of 10 x 8 m at 35 degrees with tiles
/// (1), stone (3), slate (4) and solar panels (5) on its walls. The long faces
/// are `24 / cos 35 = 29.299` m2, the short `16 / cos 35 = 19.532`; the tiles
/// have 2 m of ridge, two hips of 6.312 m and 10 m of eave.
///
/// The sheet metal's word is in `a_metal_building_beside_a_tiled_one_...`.
#[test]
fn every_covering_word_of_the_list_is_pinned() {
    let p = job(json!({ "parts": [hip([1, 3, 4, 5])] }));
    lists(
        &p,
        "Z1.01 35,00° 29,299m˛ Dĺžka krokvy=4,883m\n",
        "Stena : 1 108,000m˛\n\
         Škridla -  29,299m˛\n\
         Kameň 19,532m˛\n\
         Bridlica 29,299m˛\n\
         Solarpanel 19,532m˛\n",
        "1 Hrebeň - 2,000m\n\
         2 Nárožie - 12,625m\n\
         6 Odkvap - 10,000m\n",
    );
}

// ------------------------- R3-TEST-06, 11, 27: how the figures are rounded

/// A gable house of 12.5 x 10 m at 30 degrees: a rafter of
/// `5 / cos 30 = 5.773503` m, a little over the half of its last millimetre.
fn rafter_over_the_half() -> Project {
    job(json!({ "parts": [gable(0.0, 12.5, 10.0, 30.0, 1)] }))
}

/// Every figure of the list is printed to five decimals and read back in
/// single precision first (`GEO-009`): 5.773503 is 5.7735 then, which single
/// precision holds as 5.7734999..., 5,773 m and not 5,774.
#[test]
fn a_rafter_length_goes_through_single_precision() {
    lists(
        &rafter_over_the_half(),
        "Z1.01 30,00° 72,169m˛ Dĺžka krokvy=5,773m\n\
         Z1.03 30,00° 72,169m˛ Dĺžka krokvy=5,773m\n",
        "Stena : 1 163,868m˛\n\
         Škridla -  144,338m˛\n",
        "1 Hrebeň - 12,500m\n\
         4 Krajné ľavé - 11,547m\n\
         5 Krajné pravé - 11,547m\n\
         6 Odkvap - 25,000m\n",
    );
}

/// A typed length of 2.0005 m, 2.00049996... in single precision, is 2,000 m.
#[test]
fn a_line_drawn_by_hand_goes_through_single_precision() {
    let mut line = hand_line("F", 1.0);
    line["length"] = json!(2.0005);
    let got = list(&job(json!({ "manual_lines": [line] })));
    assert!(got.ends_with("\n1 Hrebeň - 2,000m\n"), "{got}");
}

/// The stretches of a line add up to the line, to the last digit the list
/// keeps. Two sheds back to back, the tiled one 3.000008 m wide and the metal
/// one 1.500004 m: the top edge of the tiles is cut where the metal ends, into
/// two stretches that are 1.50000 m each to five decimals, and stays 3.00001 m.
#[test]
fn the_last_stretch_of_a_line_is_the_rest_of_it() {
    let p = job(json!({ "parts": [
        walls(0.0, &[
            (0.0, 0.0, 30.0, 1),
            (3.000008, 0.0, 90.0, 1),
            (3.000008, 4.0, 90.0, 1),
            (0.0, 4.0, 90.0, 1),
        ]),
        walls(0.0, &[
            (0.0, 4.0, 90.0, 2),
            (1.500004, 4.0, 90.0, 2),
            (1.500004, 8.0, 30.0, 2),
            (0.0, 8.0, 90.0, 2),
        ]),
    ] }));
    let opts = ListOptions {
        decimals: 5,
        ..ListOptions::new("w", STAMP)
    };
    let got = dacad_list(&p, &opts);
    assert!(
        got.ends_with("\n6 Odkvap - 3,00001m\n7 Pult - 3,00001m\n"),
        "{got}"
    );
    let lines = list_summary(&p, &opts).lines;
    let top = lines.iter().find(|l| l.code == "P").unwrap();
    assert_eq!(format!("{:.5}", top.length), "3.00001");
}

/// Two houses of 3.86 and 5.395 m with half the back in sheet metal and half in
/// stone: the tiles' ridge and eave are 9.255 m, in the list to the millimetre
/// and in the tiles' totals to the centimetre, where the half goes up
/// (`GEO-009`), though the floating-point sum of the stretches is under it.
#[test]
fn the_tiles_total_of_lines_in_stretches_is_settled() {
    let house = |x: f64, width: f64, joint: f64| {
        walls(
            0.0,
            &[
                (x, 0.0, 40.0, 1),
                (width, 0.0, 90.0, 1),
                (width, 8.0, 40.0, 2),
                (joint, 8.0, 40.0, 3),
                (x, 8.0, 90.0, 1),
            ],
        )
    };
    // The corners as a program stored them, the last digits and all.
    let p = job(json!({ "parts": [
        house(0.0, 3.86, 1.932_499_999_999_999_9),
        house(30.0, 35.394_999_999_999_996, 32.699_999_999_999_996),
    ] }));
    let got = list(&p);
    let rows = "\n1 Hrebeň - 9,255m\n\
                4 Krajné ľavé - 10,443m\n\
                5 Krajné pravé - 10,443m\n\
                6 Odkvap - 9,255m\n";
    assert!(got.ends_with(&format!("-{rows}")), "{got}");
    let c = covering_lines_of(&p, &generate_project(&p)).expect("two coverings");
    assert_eq!(c.tiles.codes["F"], 9.26);
    assert_eq!(c.tiles.codes["T"], 9.26);
}

/// The Export dialog's numbers, printed, are the list's: the rafter of 5,773 m
/// is not 5,774 there.
#[test]
fn the_summary_has_the_digits_of_the_list() {
    let s = list_summary(&rafter_over_the_half(), &ListOptions::new("w", STAMP));
    let faces: Vec<_> = (s.faces.iter())
        .map(|f| {
            (
                f.name.as_str(),
                format!("{:.3} {:.3}", f.area, f.rafter.unwrap()),
            )
        })
        .collect();
    let row = || "72.169 5.773".to_string();
    assert_eq!(faces, [("1.01", row()), ("1.03", row())]);
    // The very value, not one that prints alike: 5.77350 in single precision.
    assert_eq!(s.faces[0].rafter, Some(f64::from(5.7735_f32)));
}

// ------------------------------------------------- R3-TEST-07, the head

/// Title and date are 60 characters with the blanks between them; control
/// characters of the title are left out and do not count.
#[test]
fn control_characters_are_left_out_of_the_head_line() {
    let p = job(json!({ "parts": [gable(0.0, 10.0, 8.0, 40.0, 1)] }));
    let got = dacad_list(&p, &ListOptions::new("No\u{1}vak\tA\n", STAMP));
    assert_eq!(
        got.split_once('\n').unwrap().0,
        "NovakA                                      31.12.2026 10:00"
    );
}

/// A title too long for the 60 characters is written whole, one blank before
/// the date.
#[test]
fn a_long_title_keeps_one_blank_before_the_date() {
    let p = job(json!({ "parts": [gable(0.0, 10.0, 8.0, 40.0, 1)] }));
    // 70 letters; and 44, which with the date are 60 without a blank.
    for letters in [70, 44] {
        let title = "ž".repeat(letters);
        let got = dacad_list(&p, &ListOptions::new(title.as_str(), STAMP));
        assert_eq!(
            got.split_once('\n').unwrap().0,
            format!("{title} 31.12.2026 10:00")
        );
    }
}

// --------------------------------------------- R3-TEST-08, no covering

/// Faces of material 0 are in the face rows and in no row of PLOCHY.
#[test]
fn faces_without_a_covering_have_no_row_of_a_covering() {
    let p = job(json!({ "parts": [gable(0.0, 10.0, 8.0, 40.0, 0)] }));
    lists(
        &p,
        "Z1.01 40,00° 52,216m˛ Dĺžka krokvy=5,222m\n\
         Z1.03 40,00° 52,216m˛ Dĺžka krokvy=5,222m\n",
        "Stena : 1 134,851m˛\n",
        "1 Hrebeň - 10,000m\n\
         4 Krajné ľavé - 10,443m\n\
         5 Krajné pravé - 10,443m\n\
         6 Odkvap - 20,000m\n",
    );
}

// -------------------------------- R3-TEST-16, an object without a figure

/// An opening over the top edge of a shed dormer, partly on the dormer's roof
/// and partly on the main roof, where the dormer is cut out of the same face:
/// what it takes off the main roof cannot be told apart, so it has no figure,
/// not the 0.457 m2 it takes off the dormer's roof alone. The dormer starts
/// `1 / (tan 40 - tan 15) = 1.751` m in, at y = 7.249, and the opening takes
/// `0.8 * (7.8 - 7.249) / cos 15 = 0.457` of it, a row of the list.
#[test]
fn an_opening_with_a_figure_on_one_of_its_faces_only_has_none() {
    use std::f64::consts::FRAC_PI_2;
    let wall = |x: f64, pitch: f64, direction: Option<f64>| {
        let mut e = json!({ "start": { "x": x, "y": 9.0 }, "pitch_deg": pitch,
                            "eave_height": 4.42, "overhang": 0.0 });
        if let Some(d) = direction {
            e["direction_rad"] = json!(d);
        }
        e
    };
    let p = job(json!({
        "parts": [walls(0.5, &[
            (0.0, 0.0, 40.0, 1),
            (12.0, 0.0, 90.0, 1),
            (12.0, 9.0, 40.0, 1),
            (0.0, 9.0, 90.0, 1),
        ])],
        "dormers": [{
            "edges": [
                wall(8.0, 90.0, Some(FRAC_PI_2)),
                wall(8.0, 15.0, None),
                wall(6.0, 90.0, Some(3.0 * FRAC_PI_2)),
            ],
            "end": { "x": 6.0, "y": 9.0 },
        }],
        "roof_openings": [{ "corners": square(6.5, 7.0, 0.8), "height": 0 }],
    }));
    let geos = generate_project(&p);
    assert!(geos[0].error.is_none(), "{:?}", geos[0].error);
    let got = list(&p);
    assert!(
        got.contains(":1 15,00° -0,457m˛ Dĺžka krokvy=0,571m\n"),
        "{got}"
    );
    assert_eq!(cutout_deductions(&p, &geos), [None]);
}
