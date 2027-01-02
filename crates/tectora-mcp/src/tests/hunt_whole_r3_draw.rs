//! Round 3 of hunt 2026-12-31-whole-mcp, package draw: a drawing answer says
//! what it left out, and gives lines and dimensions whole.

use serde_json::{Value, json};

use super::check::pdf;
use super::session::{call, cleanup, refused, server};
use crate::Server;

type Line = ([f64; 2], [f64; 2]);

/// `lines`, all of one pen, as an A4 sheet in the jobs folder; its path.
fn sheet(s: &Server, name: &str, lines: &[Line]) -> String {
    file(s, name, &pdf(lines))
}

fn file(s: &Server, name: &str, bytes: &[u8]) -> String {
    let path = s.store.dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path.display().to_string()
}

/// The published description of tool `name`, its arguments' included.
fn described(name: &str) -> String {
    let tools = crate::tools::tools();
    let t = (tools.as_array().unwrap().iter()).find(|t| t["name"] == name);
    t.unwrap_or_else(|| panic!("{name}")).to_string()
}

fn lines(s: &mut Server, path: &str, more: Value) -> Value {
    let mut args = json!({ "path": path, "region": [0, 0, 210, 297] });
    for (k, v) in more.as_object().unwrap() {
        args[k] = v.clone();
    }
    call(s, "drawing_lines", args)
}

fn upright(x: f64, from: f64, to: f64) -> Line {
    ([x, from], [x, to])
}

/// A dimension line at y = 90 over 40 to 160 mm, its marks at `at`.
fn chain(at: &[f64]) -> Vec<Line> {
    let mut all = vec![([40.0, 90.0], [160.0, 90.0])];
    all.extend(at.iter().map(|&x| upright(x, 88.5, 99.0)));
    all
}

/// R3-DRAW-06: 302 lines were drawn, 200 given, and nothing said so.
#[test]
fn a_cut_list_of_lines_says_how_many_there_are() {
    let mut s = server();
    let drawn: Vec<Line> = (0..30)
        .map(|i| upright(20.0 + 5.0 * i as f64, 50.0, 100.0))
        .collect();
    let path = sheet(&s, "many.pdf", &drawn);
    let r = lines(&mut s, &path, json!({ "limit": 20 }));
    assert_eq!(r["lines"].as_array().unwrap().len(), 20, "{r:#}");
    assert_eq!(r["lines_total"], 30, "{r:#}");
    assert_eq!(r["lines_truncated"], true, "{r:#}");
    let r = lines(&mut s, &path, json!({}));
    assert_eq!(r["lines_total"], 30, "{r:#}");
    assert!(r.get("lines_truncated").is_none(), "{r:#}");
    // Texts only: the lines are not looked at.
    let r = lines(&mut s, &path, json!({ "limit": 0 }));
    assert!(r.get("lines_total").is_none(), "{r:#}");
    assert!(r.get("lines_truncated").is_none(), "{r:#}");
    let d = described("drawing_lines");
    assert!(
        d.contains("`lines_total`") && d.contains("`lines_truncated: true`"),
        "{d}"
    );
    cleanup(&s);
}

/// R3-DRAW-07: a wall through the region was not listed, and a chain was
/// given up to the region's edge as if it ended there.
#[test]
fn a_crop_gives_the_lines_and_chains_in_it_whole() {
    let mut s = server();
    let mut drawn = chain(&[40.0, 90.0, 120.0, 160.0]);
    drawn.push(([10.0, 200.0], [200.0, 200.0]));
    let path = sheet(&s, "crop.pdf", &drawn);
    let r = lines(&mut s, &path, json!({ "region": [100, 195, 20, 10] }));
    assert_eq!(r["lines"][0]["length_mm"], 190.0, "{r:#}");
    assert_eq!(r["lines_total"], 1, "{r:#}");
    for region in [[30, 80, 65, 25], [95, 85, 10, 8]] {
        let args = json!({ "path": path, "scale": 100, "region": region });
        let r = call(&mut s, "drawing_dimensions", args);
        assert_eq!(r["chains"][0]["real_mm"], 12000.0, "{r:#}");
        let dims = r["chains"][0]["dimensions"].as_array().unwrap();
        let real: Vec<f64> = (dims.iter())
            .map(|d| d["real_mm"].as_f64().unwrap())
            .collect();
        assert_eq!(real, [5000.0, 3000.0, 4000.0], "{r:#}");
    }
    assert!(described("drawing_lines").contains("at its full length"));
    assert!(described("drawing_dimensions").contains("is given whole"));
    cleanup(&s);
}

/// R3-DRAW-09 and 10: where it is not sure that a line divides a dimension
/// the answer names the place instead of one length without a word.
#[test]
fn a_dimension_that_may_be_two_says_where() {
    let mut s = server();
    let mut drawn = chain(&[40.0, 160.0]);
    drawn.push(upright(105.0, 90.0, 99.0));
    let path = sheet(&s, "two.pdf", &drawn);
    let args = json!({ "path": path, "scale": 100 });
    let r = call(&mut s, "drawing_dimensions", args);
    let c = &r["chains"][0];
    assert_eq!(c["possible_marks"], json!([[105.0, 90.0]]), "{r:#}");
    let note = r["note"].as_str().unwrap();
    assert!(note.contains("At `possible_marks`"), "{note}");
    let path = sheet(&s, "sure.pdf", &chain(&[40.0, 105.0, 160.0]));
    let args = json!({ "path": path, "scale": 100 });
    let r = call(&mut s, "drawing_dimensions", args);
    assert!(r["chains"][0].get("possible_marks").is_none(), "{r:#}");
    assert!(!r["note"].as_str().unwrap().contains("possible_marks"));
    assert!(described("drawing_dimensions").contains("`possible_marks`"));
    cleanup(&s);
}

/// R3-DRAW-14: on a grid of pieces `joined_over` made the answer four times
/// as long.
#[test]
fn the_crossings_of_a_grid_do_not_fill_the_answer() {
    let mut s = server();
    let mut drawn = Vec::new();
    for i in 0..30 {
        for j in 0..30 {
            let (x, y) = (20.0 + 5.0 * i as f64, 20.0 + 5.0 * j as f64);
            drawn.push(([x, y], [x + 5.0, y]));
            drawn.push(([x, y], [x, y + 5.0]));
        }
    }
    let path = sheet(&s, "grid.pdf", &drawn);
    let r = lines(&mut s, &path, json!({}));
    let all = r["lines"].as_array().unwrap();
    assert_eq!(all.len(), 60);
    let points = |l: &Value| l["joined_over"].as_array().map_or(0, Vec::len);
    assert_eq!(all.iter().map(points).sum::<usize>(), 200);
    // Each line still says that there are such places.
    for l in all {
        assert!(l["joined_over_total"].as_u64().unwrap() >= 29, "{l:#}");
    }
    assert!(described("drawing_lines").contains("200 of an answer"));
    cleanup(&s);
}

/// R3-DRAW-17: the step asked for was answered, not the one drawn.
#[test]
fn view_drawing_tells_the_grid_step_it_drew() {
    let mut s = server();
    let path = sheet(&s, "a.pdf", &chain(&[40.0, 160.0]));
    let mut step = |grid: Value| {
        let args =
            json!({ "path": path, "region": [50, 50, 50, 50], "max_px": 1000, "grid": grid });
        let r = call(&mut s, "view_drawing", args);
        let text = &r[crate::tools::drawings::CONTENT_KEY][1]["text"];
        let info: Value = serde_json::from_str(text.as_str().unwrap()).unwrap();
        info["grid_mm"].clone()
    };
    assert_eq!(step(json!(0.01)), 0.4);
    assert_eq!(step(json!(5)), 5.0);
    assert_eq!(step(json!(true)), 5.0);
    assert_eq!(step(json!(false)), Value::Null);
    assert!(described("view_drawing").contains("`grid_mm` in the answer is the step drawn"));
    cleanup(&s);
}

/// R3-DRAW-13: "page 0 does not exist (the drawing has 0 pages)".
#[test]
fn a_file_cut_before_its_first_page_says_so() {
    let mut s = server();
    let whole = pdf(&chain(&[40.0, 160.0]));
    let pages = whole.windows(6).position(|w| w == b"/Kids ").unwrap();
    for end in [pages, 60, 20] {
        let path = file(&s, "cut.pdf", &whole[..end]);
        for tool in ["drawing_info", "view_drawing", "drawing_dimensions"] {
            let e = refused(&mut s, tool, json!({ "path": path }));
            assert!(e.contains("cut off"), "{tool} {end}: {e}");
            assert!(e.contains("ask the user for the whole file"), "{e}");
        }
    }
    cleanup(&s);
}

/// A plan 1:100, A4, with two dimensions, one divided evenly, and two walls
/// that are marked as a dimension is; `numbers` are its texts at their places.
fn plan(numbers: &[(&str, f64, f64)]) -> Vec<u8> {
    const MM: f64 = 72.0 / 25.4;
    let mut drawn = chain(&[40.0, 90.0, 160.0]);
    drawn.push(([40.0, 60.0], [130.0, 60.0]));
    drawn.extend((0..10).map(|i| upright(40.0 + 10.0 * i as f64, 58.5, 69.0)));
    // A partition between two walls that run on past it a little.
    for x in [60.0, 75.0] {
        drawn.push(upright(x, 200.0, 240.0));
    }
    for y in [200.0, 240.0] {
        drawn.push(([58.0, y], [77.0, y]));
    }
    let mut content = String::new();
    for (a, b) in drawn {
        let [x, y, u, v] = [a[0], 297.0 - a[1], b[0], 297.0 - b[1]].map(|v| v * MM);
        content += &format!("0.5 w {x:.3} {y:.3} m {u:.3} {v:.3} l S\n");
    }
    for (text, x, y) in numbers {
        // 2.5 mm high, four digits 8 mm wide.
        let (x, y) = ((x - 4.0) * MM, (297.0 - y + 1.0) * MM);
        content += &format!("BT /F1 10.1 Tf {x:.3} {y:.3} Td ({text}) Tj ET\n");
    }
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595.276 841.89] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".into(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ];
    let (mut out, mut table) = (String::from("%PDF-1.4\n"), String::new());
    for (i, o) in objects.iter().enumerate() {
        table += &format!("{:010} 00000 n \n", out.len());
        out += &format!("{} 0 obj\n{o}\nendobj\n", i + 1);
    }
    let xref = out.len();
    out += &format!(
        "xref\n0 6\n0000000000 65535 f \n{table}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// Walls and rafters were listed like dimensions, and a dimension divided
/// evenly was left out as a hatch without a word.
#[test]
fn the_answer_tells_dimensions_from_walls_by_their_numbers() {
    let mut s = server();
    let mut read = |name: &str, numbers: &[(&str, f64, f64)]| {
        let path = file(&s, name, &plan(numbers));
        call(
            &mut s,
            "drawing_dimensions",
            json!({ "path": path, "scale": 100 }),
        )
    };
    let flags = |r: &Value| -> Vec<(f64, bool, bool)> {
        let all = r["chains"].as_array().unwrap().iter();
        all.map(|c| {
            let is = |flag: &str| c.get(flag).is_some();
            let real = c["real_mm"].as_f64().unwrap();
            (real, is("no_text"), is("possible_pattern"))
        })
        .collect()
    };
    let mut numbers = vec![("5000", 65.0, 90.0), ("7000", 125.0, 90.0)];
    numbers.extend((0..9).map(|i| ("1000", 45.0 + 10.0 * i as f64, 60.0)));
    let r = read("numbers.pdf", &numbers);
    let got = flags(&r);
    assert_eq!(
        got[..2],
        [(9000.0, false, false), (12000.0, false, false)],
        "{r:#}"
    );
    assert!(got.len() > 2 && got[2..].iter().all(|c| c.1), "{r:#}");
    let note = r["note"].as_str().unwrap();
    assert!(note.contains("A chain with `no_text`"), "{note}");
    // Without its text layer nothing can be told, and the note says that.
    let r = read("plain.pdf", &[]);
    let got = flags(&r);
    assert_eq!(got[0], (9000.0, false, true), "{r:#}");
    assert!(got.iter().all(|c| !c.1), "{r:#}");
    let note = r["note"].as_str().unwrap();
    assert!(note.contains("No number of a text layer"), "{note}");
    assert!(note.contains("`possible_pattern`"), "{note}");
    let d = described("drawing_dimensions");
    assert!(
        d.contains("`no_text: true`") && d.contains("`possible_pattern: true`"),
        "{d}"
    );
    cleanup(&s);
}

/// On a page with numbers, lines without a fitting one say so also where no
/// chain has one, and the label of a window is the number of none.
#[test]
fn lines_without_a_fitting_number_say_so_on_their_own_too() {
    let mut s = server();
    let far = [
        ("12000", 180.0, 20.0),
        ("5000", 180.0, 30.0),
        ("7000", 180.0, 40.0),
    ];
    let mut label = far.to_vec();
    label.push(("78/118", 65.0, 90.0));
    for (name, numbers) in [("far.pdf", &far[..]), ("label.pdf", &label)] {
        let path = file(&s, name, &plan(numbers));
        let args = json!({ "path": path, "scale": 100 });
        let r = call(&mut s, "drawing_dimensions", args);
        let chains = r["chains"].as_array().unwrap();
        assert!(!chains.is_empty(), "{r:#}");
        assert!(chains.iter().all(|c| c["no_text"] == true), "{r:#}");
        let note = r["note"].as_str().unwrap();
        assert!(note.contains("The page has numbers in its text"), "{note}");
    }
    cleanup(&s);
}

/// The lines taken for a hatch are told beside the chains found.
#[test]
fn the_note_counts_the_patterns_left_out() {
    let search = tectora_drawing::DimensionSearch {
        pattern_lines: 3,
        ..Default::default()
    };
    let told = crate::tools::drawings::left_out(&search, &[]);
    assert!(
        told.contains("3 lines are crossed at equal steps"),
        "{told}"
    );
}

/// A4 with the lines `drawn`, mm from the top left, and texts 2.5 mm high
/// that start at their places.
fn page(drawn: &[Line], texts: &[(&str, f64, f64)]) -> Vec<u8> {
    const MM: f64 = 72.0 / 25.4;
    let mut content = String::new();
    for (a, b) in drawn {
        let [x, y, u, v] = [a[0], 297.0 - a[1], b[0], 297.0 - b[1]].map(|v| v * MM);
        content += &format!("0.5 w {x:.3} {y:.3} m {u:.3} {v:.3} l S\n");
    }
    for (text, x, y) in texts {
        let (x, y) = (x * MM, (297.0 - y) * MM);
        content += &format!("BT /F1 10.1 Tf {x:.3} {y:.3} Td ({text}) Tj ET\n");
    }
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595.276 841.89] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".into(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
    ];
    let (mut out, mut table) = (String::from("%PDF-1.4\n"), String::new());
    for (i, o) in objects.iter().enumerate() {
        table += &format!("{:010} 00000 n \n", out.len());
        out += &format!("{} 0 obj\n{o}\nendobj\n", i + 1);
    }
    let xref = out.len();
    out += &format!(
        "xref\n0 6\n0000000000 65535 f \n{table}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A window schedule gave the rules under 1200 and 900 as dimensions.
#[test]
fn the_rules_of_a_window_schedule_are_counted_and_not_listed() {
    let mut s = server();
    let xs = [100.0, 110.0, 122.0, 140.0, 150.0];
    let mut drawn: Vec<Line> = (0..=6)
        .map(|i| 200.0 + 6.0 * f64::from(i))
        .map(|y| ([100.0, y], [150.0, y]))
        .collect();
    drawn.extend(xs.map(|x| upright(x, 200.0, 236.0)));
    let (wide, high) = (
        ["1200", "900", "1200", "600", "1500", "1200"],
        ["1500", "1200", "1800", "900", "1800", "750"],
    );
    let mut texts = Vec::new();
    for i in 0..6 {
        let y = 204.5 + 6.0 * i as f64;
        texts.extend([("O", 102.0, y), (wide[i], 112.0, y), (high[i], 127.0, y)]);
        texts.push(("2", 144.0, y));
    }
    let path = file(&s, "schedule.pdf", &page(&drawn, &texts));
    let args = json!({ "path": path, "scale": 100 });
    let r = call(&mut s, "drawing_dimensions", args);
    assert_eq!(r["chains"], json!([]), "{r:#}");
    assert!(r["searched"]["table_lines"].as_u64() > Some(0), "{r:#}");
    let note = r["note"].as_str().unwrap();
    assert!(note.contains("lines are rules of tables"), "{note}");
    // Beside a plan only the plan is listed.
    drawn.extend(chain(&[40.0, 90.0, 160.0]));
    texts.extend([("5000", 61.0, 89.0), ("7000", 121.0, 89.0)]);
    let path = file(&s, "both.pdf", &page(&drawn, &texts));
    let args = json!({ "path": path, "scale": 100 });
    let r = call(&mut s, "drawing_dimensions", args);
    assert_eq!(r["chains"].as_array().unwrap().len(), 1, "{r:#}");
    assert!(r["chains"][0].get("by_numbers").is_none(), "{r:#}");
    let note = r["note"].as_str().unwrap();
    assert!(note.contains("lines are rules of tables"), "{note}");
    cleanup(&s);
}

/// A chain that exists only by its numbers is never silent, and a chain
/// without a number is not called a wall for sure.
#[test]
fn a_chain_read_from_its_numbers_is_flagged() {
    let mut s = server();
    let mut drawn = chain(&[40.0, 90.0, 160.0]);
    // Lines across the sheet are no marks by themselves.
    drawn.push(([40.0, 200.0], [160.0, 200.0]));
    drawn.extend([40.0, 120.0, 160.0].map(|x| upright(x, 160.0, 240.0)));
    let texts = [
        ("5000", 61.0, 89.0),
        ("7000", 121.0, 89.0),
        ("8000", 76.0, 199.0),
        ("4000", 136.0, 199.0),
    ];
    let path = file(&s, "by_numbers.pdf", &page(&drawn, &texts));
    let args = json!({ "path": path, "scale": 100 });
    let r = call(&mut s, "drawing_dimensions", args);
    let told: Vec<bool> = (r["chains"].as_array().unwrap().iter())
        .filter(|c| c.get("no_text").is_none())
        .map(|c| c["by_numbers"] == true)
        .collect();
    assert_eq!(told, [false, true], "{r:#}");
    let note = r["note"].as_str().unwrap();
    assert!(note.contains("read from the numbers beside it"), "{note}");
    let d = described("drawing_dimensions");
    for part in [
        "read from the numbers beside it, its marks were not recognised: look at the sheet",
        "it can also be a dimension not drawn to scale or one of a detail at another scale",
    ] {
        assert!(d.contains(part), "{d}");
    }
    cleanup(&s);
}
