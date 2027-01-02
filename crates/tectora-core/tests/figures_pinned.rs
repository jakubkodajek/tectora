//! Figures and texts of the Results, the Calculation tab, the stored result
//! and the plan file that no other test holds to a value of its own (hunt
//! 2026-12-31, review R3-TEST: a wrong figure there went unnoticed). Each
//! test names the finding it closes.
//!
//! The expected figures are closed forms or follow from the rule named; the
//! few that only record today's output say so.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::commands;
use tectora_core::edit::position::placements;
use tectora_core::export::{ListOptions, SheetFormat, preview, sheet_file_named};
use tectora_core::quantities::{roof_totals, uncounted_lines_of};
use tectora_core::snapshot;

fn project(v: Value) -> Project {
    Project::from_json(&v.to_string()).expect("a job")
}

/// A building of `(x, y, pitch, covering)` per wall, eaves at 3 m.
fn walls(overhang: f64, w: &[(f64, f64, f64, u8)]) -> Value {
    let edges: Vec<Value> = (w.iter())
        .map(|&(x, y, pitch, material)| {
            json!({ "start": { "x": x, "y": y }, "pitch_deg": pitch, "eave_height": 3.0,
                    "overhang": overhang, "material": material })
        })
        .collect();
    json!({ "name": "house", "edges": edges })
}

/// A gable house 10 x 8 m of 40 degrees in tiles: ridge and eaves of 10 m,
/// verges of `4 / cos 40` = 5.222 m.
fn gable(overhang: f64) -> Value {
    walls(
        overhang,
        &[
            (0.0, 0.0, 40.0, 1),
            (10.0, 0.0, 90.0, 1),
            (10.0, 8.0, 40.0, 1),
            (0.0, 8.0, 90.0, 1),
        ],
    )
}

/// A gable house with its ridge from `x` over `length`, 8 m deep: tiles in
/// front; behind, sheet metal (2) from `cut` on and slate (3) before it.
fn three_coverings(x: f64, length: f64, cut: f64) -> Value {
    walls(
        0.0,
        &[
            (x, 0.0, 40.0, 1),
            (x + length, 0.0, 90.0, 1),
            (x + length, 8.0, 40.0, 2),
            (x + cut, 8.0, 40.0, 3),
            (x, 8.0, 90.0, 1),
        ],
    )
}

/// The row of `code` for `material`: in the Results, in the Calculation tab
/// and in the stored result.
fn rows(p: &Project, material: u8, code: &str) -> [Option<f64>; 3] {
    let calc = commands::calc(p).unwrap();
    let c = &calc["covering_lines"];
    let results = match material {
        1 => c["tiles"]["codes"][code].as_f64(),
        _ => (c["other"].as_array().unwrap().iter())
            .find(|o| o["material"] == material)
            .and_then(|o| o["codes"][code].as_f64()),
    };
    let b = commands::calc_breakdown(p).unwrap();
    let breakdown = (b["lines"].as_array().unwrap().iter())
        .find(|g| g["code"] == code)
        .and_then(|g| {
            (g["coverings"].as_array()?.iter()).find(|s| s["material"] == material)?["total"]
                .as_f64()
        });
    let stored = snapshot::take(p).figures.unwrap();
    let key = format!("covering:{material}:line:{code}");
    [results, breakdown, stored.get(&key).copied()]
}

/// The steps of `code` in the Calculation tab.
fn steps(p: &Project, code: &str) -> Vec<Value> {
    let b = commands::calc_breakdown(p).unwrap();
    (b["lines"].as_array().unwrap().iter())
        .find(|g| g["code"] == code)
        .and_then(|g| g["items"].as_array().cloned())
        .unwrap_or_default()
}

/// R3-TEST-11, `GEO-009`: "ridges of 3.86 m and 5.395 m are 9.26 m
/// everywhere", also where the ridge is a sum of stretches, as the slope
/// behind it is of two coverings.
#[test]
fn ridges_in_stretches_add_up_to_the_half_centimetre_and_are_rounded_up() {
    let cut = 1.932_499_999_999_999_9;
    let p = project(json!({ "name": "two", "parts": [
        three_coverings(0.0, 3.86, cut),
        three_coverings(30.0, 5.395, 2.699_999_999_999_995_7),
    ] }));
    for code in ["F", "T"] {
        assert_eq!(rows(&p, 1, code), [Some(9.26); 3], "{code} of the tiles");
    }
}

/// R3-TEST-13, `GEO-009` and `PROD-007`: the eave of 3.495 m whose covering
/// changes at 1.75 m is two lines, of 1.745 and 1.75 m; each covering has its
/// own, and 1.745 m is 1.75 m.
#[test]
fn an_eave_is_cut_where_its_covering_changes() {
    let p = project(json!({ "name": "cut", "parts": [three_coverings(0.0, 3.495, 1.75)] }));
    let mut behind: Vec<f64> = (steps(&p, "T").iter())
        .filter(|s| s["a"][1] == 8.0)
        .map(|s| s["length"].as_f64().unwrap())
        .collect();
    behind.sort_by(f64::total_cmp);
    assert_eq!(behind.len(), 2, "{behind:?}");
    assert!((behind[0] - 1.745).abs() < 1e-9 && (behind[1] - 1.75).abs() < 1e-9);
    for material in [2, 3] {
        assert_eq!(rows(&p, material, "T"), [Some(1.75); 3], "{material}");
    }
    assert_eq!(rows(&p, 1, "T"), [Some(3.5); 3]);
}

/// R3-TEST-12, `PROD-007`: a tower whose only sheet metal is the flat top on
/// a wall stage has two coverings, so its lines are told apart. The octagon
/// of 3 m has `8 tan 22.5 · 1.5²` = 7.456 m² and a perimeter of
/// `24 tan 22.5` = 9.941 m, the eave all round the flat top.
#[test]
fn a_metal_flat_top_on_a_wall_stage_splits_the_lines() {
    let p = project(json!({ "name": "lantern", "parts": [], "towers": [{
        "center": { "x": 20, "y": 4 }, "shape": "polygon", "width": 4, "sides": 8,
        "base_height": 3, "tiers": [
            { "rise": 1, "top_width": 3, "material": 1 },
            { "rise": 2, "top_width": 3, "material": 2 }] }] }));
    let calc = commands::calc(&p).unwrap();
    let other = calc["covering_lines"]["other"].as_array().expect("a split");
    assert_eq!(other.len(), 1, "{other:?}");
    assert_eq!(other[0]["material"], 2);
    let metal: f64 = (other[0]["codes"].as_object().unwrap().values())
        .map(|v| v.as_f64().unwrap())
        .sum();
    assert_eq!(metal, 9.94, "{other:?}");
    let area = &calc["totals"]["area_by_material"][1];
    assert_eq!(area[0], 2);
    assert!((area[1].as_f64().unwrap() - 7.4558).abs() < 1e-4, "{area}");
}

/// A gable dormer of 45 degrees, 1 m wide from `x`, its front at `y` and its
/// eave at `eave`.
fn dormer(x: f64, y: f64, eave: f64) -> Value {
    let wall = |x: f64, pitch: f64, turn: f64| {
        json!({ "start": { "x": x, "y": y }, "pitch_deg": pitch, "eave_height": eave,
                "overhang": 0.0, "direction_rad": turn })
    };
    let (west, east) = (4.712_388_980_384_69, std::f64::consts::FRAC_PI_2);
    let front = json!({ "start": { "x": x, "y": y }, "pitch_deg": 90.0,
                        "eave_height": eave, "overhang": 0.0 });
    json!({ "edges": [wall(x, 45.0, west), front, wall(x + 1.0, 45.0, east)],
            "end": { "x": x + 1.0, "y": y } })
}

/// R3-TEST-14, `MODEL-025`: pieces on one line are one valley where both
/// faces beside them are the same. The west valleys of two dormers on one
/// slope of 45 degrees, from (2, 1) and from (3.5, 2.5), lie on one line in
/// space and share the house's slope only: they are two, beside the two east
/// ones.
#[test]
fn valleys_on_one_line_that_share_one_face_are_counted_apart() {
    let w = [
        (0.0, 0.0, 45.0, 1),
        (10.0, 0.0, 90.0, 1),
        (10.0, 8.0, 45.0, 1),
        (0.0, 8.0, 90.0, 1),
    ];
    let p = project(json!({ "name": "dormers", "parts": [walls(0.0, &w)],
        "dormers": [dormer(2.0, 0.5, 4.0), dormer(3.5, 2.0, 5.5)] }));
    let t = roof_totals(&p);
    // Each valley runs (0.5, 0.5, 0.5).
    let each = 0.75f64.sqrt();
    assert!((t.valley_length - 4.0 * each).abs() < 1e-6, "{t:?}");
    assert_eq!(t.valley_count, 4);
}

/// R3-TEST-15, `PROD-013`: the total of the uncounted lines is what its rows
/// add up to. The verges are of `4.5 / cos 40` = 5.874 m, 5.87, and the one a
/// chimney 0.6 m wide stands on `3.9 / cos 40` = 5.091 m, 5.09: 10.96 m, where
/// the exact sum, 10.965, would give 10.97. (That the rows decide is today's
/// output: the rule names the rows only.)
#[test]
fn the_uncounted_total_is_the_sum_of_its_rows() {
    let mut house = gable(0.5);
    house["edges"][1]["roof_continues"] = json!(true);
    let corners = [(10.0, 1.0), (10.5, 1.0), (10.5, 1.6), (10.0, 1.6)]
        .map(|(x, y)| json!({ "x": x, "y": y }));
    let p = project(json!({ "name": "chimney", "parts": [house],
        "chimneys": [{ "corners": corners, "height": 9 }] }));
    let u = uncounted_lines_of(&tectora_core::calc::generate_project(&p)).unwrap();
    let mut lengths: Vec<f64> = u.codes.values().copied().collect();
    lengths.sort_by(f64::total_cmp);
    assert_eq!(lengths, [5.09, 5.87]);
    assert_eq!(u.total, 10.96);
}

/// R3-TEST-16: an opening that cuts a face with a dormer's hole in it has no
/// figure of its own, as the hole and the cut cannot be told apart there:
/// none is given, not a part of it. On the bare slope it is the cut's area,
/// `0.8² / cos 40`. (Today's output, no rule names the field.)
#[test]
fn an_opening_without_a_figure_of_its_own_gives_none() {
    let shed = |x: f64, pitch: f64, turn: Option<f64>| {
        let mut e = json!({ "start": { "x": x, "y": 9.0 }, "pitch_deg": pitch,
                            "eave_height": 4.42, "overhang": 0.0 });
        e["direction_rad"] = json!(turn);
        e
    };
    let (east, west) = (std::f64::consts::FRAC_PI_2, 4.712_388_980_384_69);
    let house = walls(
        0.5,
        &[
            (0.0, 0.0, 40.0, 1),
            (12.0, 0.0, 90.0, 1),
            (12.0, 9.0, 40.0, 2),
            (0.0, 9.0, 90.0, 1),
        ],
    );
    let corners =
        [(6.5, 7.0), (7.3, 7.0), (7.3, 7.8), (6.5, 7.8)].map(|(x, y)| json!({ "x": x, "y": y }));
    let job = |dormers: Value| {
        let p = project(
            json!({ "name": "opening", "parts": [house.clone()], "dormers": dormers,
            "roof_openings": [{ "corners": corners }] }),
        );
        let v = serde_json::to_value(placements(&p)).unwrap();
        v["roof_openings"][0].clone()
    };
    let bare = job(json!([]));
    let want = 0.64 / 40f64.to_radians().cos();
    let got = bare["deducted_m2"].as_f64().expect("a figure");
    assert!((got - want).abs() < 1e-3, "{got} for {want}");
    let under = job(json!([{
        "edges": [shed(8.0, 90.0, Some(east)), shed(8.0, 15.0, None), shed(6.0, 90.0, Some(west))],
        "end": { "x": 6.0, "y": 9.0 },
    }]));
    assert!(under.is_object(), "the opening is on the roof: {under}");
    assert!(
        under.get("deducted_m2").is_none_or(Value::is_null),
        "{under}"
    );
}

/// R3-TEST-29, `PROD-013`: "on a flat roof, it means nothing".
#[test]
fn a_flat_roof_does_not_say_that_the_roof_goes_on() {
    let mut house = gable(0.0);
    house["edges"][1]["roof_continues"] = json!(true);
    for flat in [false, true] {
        let p = project(json!({ "name": "j", "flat_roof": flat, "parts": [house] }));
        let b = commands::calc_breakdown(&p).unwrap();
        let said: Vec<bool> = (b["parts"][0]["walls"].as_array().unwrap().iter())
            .map(|w| w["roof_continues"] == true)
            .collect();
        assert_eq!(said, [false, !flat, false, false], "flat: {flat}");
    }
}

fn round_to(v: f64, digits: u64) -> f64 {
    let k = 10f64.powi(digits as i32);
    (v * k).round() / k
}

/// R3-TEST-30, `GEO-009`: a step of the Calculation tab adds up as printed:
/// the root of the sum at `sq_digits` is the length at `digits`. A line of a
/// tenth of a millimetre needs 8 decimals for its square, one of 2 m the
/// usual ones.
#[test]
fn the_squares_of_a_short_line_have_the_decimals_it_needs() {
    let p = project(
        json!({ "name": "hand", "parts": [gable(0.0)], "manual_lines": [
        { "a": [0, 0, 3], "b": [0, 0.0001, 3], "code": "G" },
        { "a": [0, 0, 3], "b": [2, 0, 3], "code": "G" }] }),
    );
    let items = steps(&p, "G");
    assert_eq!(items.len(), 2);
    for (s, length) in items.iter().zip([0.0001, 2.0]) {
        let digits = s["digits"].as_u64().unwrap();
        let squares = round_to(
            s["sum_sq"].as_f64().unwrap(),
            s["sq_digits"].as_u64().unwrap(),
        );
        assert_eq!(
            round_to(squares.sqrt(), digits),
            round_to(length, digits),
            "{s}"
        );
    }
    assert_eq!(items[0]["sq_digits"], 8);
}

/// R3-TEST-31, `DATA-009`: "rows under 5 mm left out", and a code so short in
/// the line totals too.
#[test]
fn a_line_under_half_a_centimetre_is_not_stored() {
    let p = project(
        json!({ "name": "hand", "parts": [gable(0.0)], "manual_lines": [
        { "a": [0, 0, 3], "b": [0, 0.0001, 3], "code": "K" },
        { "a": [0, 0, 3], "b": [0, 0.005, 3], "code": "G" }] }),
    );
    let s = snapshot::take(&p);
    let codes: Vec<&str> = s.lines_by_code.keys().map(String::as_str).collect();
    assert_eq!(codes, ["F", "G", "OL", "OR", "T"]);
    assert_eq!(s.lines_by_code["G"], 0.01);
    assert!(!s.figures.unwrap().contains_key("covering:1:line:K"));
}

/// R3-TEST-32, `PROD-008`: a hand-drawn face without a covering counts with
/// the tiles, and the app's answer names them.
#[test]
fn a_hand_drawn_face_without_a_covering_is_listed_as_tiles() {
    let points = [(0, 0), (3, 0), (3, 2), (0, 2)].map(|(x, y)| json!({ "x": x, "y": y }));
    let p = project(json!({ "name": "hand", "parts": [],
        "manual_faces": [{ "points": points, "pitch_deg": 0, "material": 0 }] }));
    assert_eq!(p.manual_faces[0].material, 0, "stored as given");
    let calc = commands::calc(&p).unwrap();
    assert_eq!(calc["manual_faces"][0]["material"], 1);
    assert_eq!(calc["totals"]["area_by_material"], json!([[1, 6.0]]));
}

fn names() -> BTreeMap<String, String> {
    [("T", "okap"), ("F", "hreben")]
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .into()
}

/// R3-TEST-10 and 22, `PROD-014` and `GEO-009`: the plan file is the sheet
/// the Export dialog shows, to the byte: its three decimals, its legend.
#[test]
fn the_plan_file_is_the_sheet_of_the_preview() {
    let mut house = gable(0.0);
    house["edges"][1]["roof_continues"] = json!(true);
    let p = project(json!({ "name": "D\u{16f}m (A)", "parts": [house],
        "job": { "number": "1", "customer": "Nov\u{e1}k", "address": "Dlouh\u{e1} 12" } }));
    let opts = ListOptions::new("list", "01.02.2027 10:00");
    let shown = preview(&p, &opts, &names()).unwrap().svg;
    let file = sheet_file_named(&p, &opts.stamp, SheetFormat::Svg, &names()).unwrap();
    assert_eq!(String::from_utf8(file).unwrap(), shown);
    for text in [">5,222m<", "T okap", "F hreben"] {
        assert!(shown.contains(text), "{text}");
    }
}

/// A text of the PDF: its matrix `[a b c d x y]`, and its bytes.
struct PdfText {
    tm: Vec<f64>,
    text: Vec<u8>,
}

/// The texts of a one-page PDF, each string literal read by the PDF's own
/// rules (ISO 32000-1, 7.3.4.2): it ends at the bracket that balances its
/// first, `\` escapes.
fn pdf_texts(pdf: &[u8]) -> Vec<PdfText> {
    let s: Vec<u8> = pdf.to_vec();
    let find = |what: &[u8], from: usize| {
        (s[from..].windows(what.len()).position(|w| w == what)).map(|i| i + from)
    };
    let end = find(b"endstream", 0).expect("a page");
    let mut at = find(b"stream\n", 0).unwrap();
    let mut out = Vec::new();
    while let Some(tm) = find(b" Tm (", at).filter(|t| *t < end) {
        let from = s[..tm].iter().rposition(|b| *b == b'f').unwrap() + 1;
        let tail = std::str::from_utf8(&s[from..tm]).unwrap();
        // After "Tf": the matrix.
        let tm_values = tail
            .split_whitespace()
            .map(|v| v.parse().unwrap())
            .collect();
        let (mut i, mut open, mut text) = (tm + 5, 1, Vec::new());
        loop {
            match s[i] {
                b'\\' if s[i + 1].is_ascii_digit() => {
                    let octal = std::str::from_utf8(&s[i + 1..i + 4]).unwrap();
                    text.push(u8::from_str_radix(octal, 8).unwrap());
                    i += 3;
                }
                b'\\' => {
                    text.push(s[i + 1]);
                    i += 1;
                }
                b'(' => open += 1,
                b')' => open -= 1,
                b => text.push(b),
            }
            i += 1;
            if open == 0 {
                break;
            }
            assert!(i < end, "a string runs past the page's end");
        }
        assert!(s[i..].starts_with(b" Tj ET"), "after {text:?}");
        out.push(PdfText {
            tm: tm_values,
            text,
        });
        at = i;
    }
    out
}

/// The width of a figure or a date in Helvetica (Adobe's AFM) at `size`.
fn width(text: &[u8], size: f64) -> f64 {
    let em = |b: &u8| match b {
        b'0'..=b'9' => 556.0,
        b'.' | b',' | b':' | b' ' => 278.0,
        b'm' => 833.0,
        _ => panic!("no width for {b}"),
    };
    text.iter().map(em).sum::<f64>() * size / 1000.0
}

/// R3-TEST-23, `PROD-014`: every reader takes the sheet's texts. Brackets and
/// backslashes of a name stay text; the date ends at the right margin
/// (841.89 - 28 pt); a line's length is turned with the line and centred on
/// it as in the SVG.
#[test]
fn the_pdfs_texts_are_whole_turned_and_aligned() {
    let p = project(json!({ "name": "D\u{16f}m (A", "parts": [gable(0.0)],
        "job": { "customer": "a\\b) c" } }));
    let stamp = "01.02.2027 10:00";
    let file = |f: SheetFormat| sheet_file_named(&p, stamp, f, &names()).unwrap();
    let texts = pdf_texts(&file(SheetFormat::Pdf));
    let svg = String::from_utf8(file(SheetFormat::Svg)).unwrap();
    assert_eq!(texts.len(), svg.matches("<text ").count(), "one each");
    // The "u" with a ring is the 17th extra letter of the sheet's fonts.
    assert_eq!(texts[0].text, b"D\x11m (A");
    assert_eq!(texts[1].text, b"a\\b) c");
    let of =
        |t: &str| -> Vec<&PdfText> { texts.iter().filter(|p| p.text == t.as_bytes()).collect() };
    let date = of(stamp)[0];
    let end = date.tm[4] + width(&date.text, 9.0);
    assert!((end - 813.89).abs() < 0.02, "the date ends at {end}");

    let number = |el: &str, name: &str| -> f64 {
        let from = el.find(&format!(" {name}=\"")).unwrap() + name.len() + 3;
        el[from..].split('"').next().unwrap().parse().unwrap()
    };
    for (label, matrix, n) in [
        ("5,222m", [0.0, 1.0, -1.0, 0.0], 4),
        ("10,000m", [1.0, 0.0, 0.0, 1.0], 3),
    ] {
        let els: Vec<&str> = (svg.lines())
            .filter(|l| l.ends_with(&format!(">{label}</text>")))
            .collect();
        let pdf = of(label);
        assert_eq!((pdf.len(), els.len()), (n, n), "{label}");
        for (t, el) in pdf.iter().zip(els) {
            assert!(el.contains("text-anchor=\"middle\""), "{el}");
            assert_eq!(t.tm[..4], matrix, "{label}");
            let half = width(&t.text, number(el, "font-size")) / 2.0;
            let mid = [t.tm[4] + half * matrix[0], t.tm[5] + half * matrix[1]];
            let want = [number(el, "x"), 595.28 - number(el, "y")];
            for k in [0, 1] {
                assert!(
                    (mid[k] - want[k]).abs() < 0.03,
                    "{label}: {mid:?} for {want:?}"
                );
            }
        }
    }
}
