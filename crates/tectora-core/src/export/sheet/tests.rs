//! What the plan sheet keeps to whatever the job holds (`PROD-014`): the
//! drawing between head and foot, texts every reader takes, bounded work.

use super::*;
use crate::examples::{StandardRoof, standard_roof};

/// A job of hip roofs, each `[x, y, length, width, pitch]`, overhang 0,5 m.
fn hips(name: &str, at: &[[f64; 5]]) -> Project {
    let mut p = Project::new(name);
    for &[x, y, l, w, pitch] in at {
        let mut part = standard_roof(StandardRoof::Hip, l, w, pitch, 3.0, 0.5);
        for e in &mut part.edges {
            e.start.x += x;
            e.start.y += y;
        }
        p.parts.push(part);
    }
    p
}

/// An octagonal tower on `p`: a pointed roof 4 m high.
fn with_tower(mut p: Project, x: f64, y: f64, width: f64) -> Project {
    p.towers.push(
        serde_json::from_value(serde_json::json!({
            "center": {"x": x, "y": y}, "width": width, "base_height": 8, "sides": 8,
            "shape": "polygon", "tiers": [{"rise": 4, "top_width": 0}], "label": "Věž"
        }))
        .unwrap(),
    );
    p
}

fn info() -> SheetInfo {
    SheetInfo {
        stamp: "31.12.2026 08:00".into(),
        decimals: 3,
    }
}

/// The user's names of the codes, for the legend.
fn names() -> BTreeMap<String, String> {
    [("T", "Okapy"), ("F", "Hřebeny"), ("G", "Nároží")]
        .into_iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

/// An attribute of an SVG element, as a number.
fn attr(element: &str, name: &str) -> Option<f64> {
    let from = element.find(&format!(" {name}=\""))? + name.len() + 3;
    element[from..].split('"').next()?.parse().ok()
}

/// What an SVG sheet draws between its head line and its foot line.
struct Drawing {
    /// The y of the head line and of the foot line.
    head: f64,
    foot: f64,
    lines: Vec<[[f64; 2]; 2]>,
    /// The texts, with the box each covers.
    texts: Vec<(String, Quad)>,
    /// The texts under the foot line, with theirs.
    foot_texts: Vec<(String, Quad)>,
}

/// Reads the sheet back from its SVG. The head and the foot line are the two
/// lines from margin to margin; the drawing is what the document has between
/// them.
fn drawing(svg: &str) -> Drawing {
    let mut rules = Vec::new();
    let (mut lines, mut texts, mut foot_texts) = (Vec::new(), Vec::new(), Vec::new());
    for el in svg.lines() {
        if el.starts_with("<line") {
            let [x1, y1, x2, y2] = ["x1", "y1", "x2", "y2"].map(|n| attr(el, n).unwrap());
            if x1 == 28.0 && x2 == 813.89 && y1 == y2 {
                rules.push(y1);
            } else {
                lines.push([[x1, y1], [x2, y2]]);
            }
        } else if el.starts_with("<text") {
            let body = &el[el.find('>').unwrap() + 1..el.rfind("</text>").unwrap()];
            let angle = el
                .split("rotate(")
                .nth(1)
                .and_then(|r| r.split(' ').next()?.parse::<f64>().ok());
            let s = Shape::Text {
                at: ["x", "y"].map(|n| attr(el, n).unwrap()),
                angle: -angle.unwrap_or(0.0),
                size: attr(el, "font-size").unwrap(),
                color: INK,
                bold: el.contains("font-weight"),
                anchor: match () {
                    _ if el.contains("\"start\"") => 0.0,
                    _ if el.contains("\"end\"") => 1.0,
                    _ => 0.5,
                },
                text: body.replace("&amp;", "&"),
            };
            let item = (body.to_string(), text_quad(&s).unwrap());
            match rules.len() {
                1 => texts.push(item),
                2 => foot_texts.push(item),
                _ => {}
            }
        }
    }
    let [head, foot] = rules[..] else {
        panic!("not one head line and one foot line: {rules:?}");
    };
    Drawing {
        head,
        foot,
        lines,
        texts,
        foot_texts,
    }
}

/// Everything drawn lies on the page between the head line and the foot
/// line, and the foot under it on the page.
fn assert_between_head_and_foot(name: &str, shapes: &[Shape]) -> Drawing {
    let d = drawing(&sheet_svg(shapes));
    // A hundredth of a point is what the SVG rounds to.
    let inside = |p: &[f64; 2], y0: f64, y1: f64| {
        p[0] >= -0.02 && p[0] <= PAGE_W + 0.02 && p[1] >= y0 - 0.02 && p[1] <= y1 + 0.02
    };
    assert!(d.foot - d.head > 100.0, "{name}: no room for the drawing");
    for l in &d.lines {
        assert!(
            l.iter().all(|p| inside(p, d.head, d.foot)),
            "{name}: line {l:?} leaves the drawing ({}..{})",
            d.head,
            d.foot
        );
    }
    for (t, q) in &d.texts {
        assert!(
            q.iter().all(|p| inside(p, d.head, d.foot)),
            "{name}: `{t}` {q:?} leaves the drawing ({}..{})",
            d.head,
            d.foot
        );
    }
    for (t, q) in &d.foot_texts {
        assert!(
            q.iter().all(|p| inside(p, d.foot, PAGE_H)),
            "{name}: `{t}` leaves the foot"
        );
    }
    d
}

#[test]
fn a_tower_past_the_roof_is_drawn_between_head_and_foot() {
    // PLAN-01: a 3 m tower on the south corner stood over the totals.
    let house = || hips("Rodinný dům s věží", &[[0.0, 0.0, 12.0, 9.0, 40.0]]);
    for (name, p) in [
        ("south corner", with_tower(house(), 0.0, 0.0, 3.0)),
        ("north bay", with_tower(house(), 6.0, 9.0, 4.0)),
        ("beside the house", with_tower(house(), 20.0, -6.0, 4.0)),
        (
            "tower only",
            with_tower(Project::new("Věž"), 30.0, 5.0, 4.0),
        ),
    ] {
        let d = assert_between_head_and_foot(name, &plan_sheet(&p, &info()));
        // Its label is on the plan too.
        let q = crate::tower::quantities(&p);
        let area = format!("{}m²", num(q.roof_area, 3));
        assert!(
            d.texts.iter().any(|(t, _)| *t == area),
            "{name}: no {area} on the plan"
        );
    }
}

#[test]
fn every_label_lies_between_head_and_foot() {
    // PLAN-02: labels of small faces were printed over the totals or cut at
    // the page's edge.
    let row = |n: usize, per: usize, dx: f64, dy: f64| -> Vec<[f64; 5]> {
        (0..n)
            .map(|i| {
                let (c, r) = ((i % per) as f64, (i / per) as f64);
                [c * dx, r * dy, 3.0, 6.0, 25.0]
            })
            .collect()
    };
    let house_and_garages = [
        [0.0, 14.0, 9.0, 9.0, 35.0],
        [0.0, 0.0, 3.0, 6.0, 25.0],
        [3.0, 0.0, 3.0, 6.0, 25.0],
    ];
    for (name, p) in [
        (
            "house and garages",
            hips("Dům a garáže", &house_and_garages),
        ),
        ("two rows of four", hips("g8", &row(8, 4, 3.0, 12.0))),
        ("three rows of six", hips("g16", &row(16, 6, 3.0, 6.0))),
        ("row of 24", hips("g24", &row(24, 24, 3.0, 6.0))),
    ] {
        let geos = crate::calc::generate_project(&p);
        let faces: usize = geos.iter().map(|g| g.faces.len()).sum();
        for names in [BTreeMap::new(), names()] {
            let shapes = plan_sheet_named_of(&p, &geos, &info(), &names);
            let d = assert_between_head_and_foot(name, &shapes);
            let pitches = d.texts.iter().filter(|(t, _)| t.ends_with('°')).count();
            assert_eq!(pitches, faces, "{name}: every face is labelled");
            // Kept off the foot, a label goes to a free place farther off,
            // not onto another label.
            if p.parts.len() <= 8 {
                for (i, (t, q)) in d.texts.iter().enumerate() {
                    for (u, r) in &d.texts[i + 1..] {
                        assert!(!convex_overlap(q, r), "{name}: {t} over {u}");
                    }
                }
            }
        }
    }
    for ex in crate::examples::EXAMPLES {
        assert_between_head_and_foot(ex.id, &plan_sheet_named(&ex.project(), &info(), &names()));
    }
}

/// `n` hip houses of 11 x 9 m, eight in a row, each of a covering of its own.
fn coverings(n: usize) -> Project {
    let at: Vec<[f64; 5]> = (0..n)
        .map(|i| {
            let (c, r) = ((i % 8) as f64, (i / 8) as f64);
            [c * 13.0, r * 11.0, 11.0, 9.0, 35.0]
        })
        .collect();
    let mut p = hips("Krytiny", &at);
    for (i, part) in p.parts.iter_mut().enumerate() {
        for e in &mut part.edges {
            e.material = i as u8 + 1;
        }
    }
    p.material_names = (0..n).map(|i| format!("Krytina {i}")).collect();
    p
}

#[test]
fn many_coverings_leave_room_for_the_drawing_and_keep_every_total() {
    // PLAN-06: from 32 coverings on the box was of negative height and the
    // roof drawn mirrored over head and foot.
    for n in [2, 18, 32, 60] {
        let p = coverings(n);
        let d = assert_between_head_and_foot(
            &format!("{n} coverings"),
            &plan_sheet_named(&p, &info(), &names()),
        );
        // Not mirrored: the first house is the lowest and leftmost one.
        let dashed_y = d.lines.iter().take(4).map(|l| l[0][1]).fold(0.0, f64::max);
        let all_y = d.lines.iter().map(|l| l[0][1]).fold(0.0, f64::max);
        assert!(all_y - dashed_y < 20.0, "{n}: the plan is upside down");
        // Every covering's area and lines are in the foot, no text over
        // another.
        let foot: Vec<&str> = d.foot_texts.iter().map(|t| t.0.as_str()).collect();
        let all = foot.join(" · ");
        let geos = crate::calc::generate_project(&p);
        let areas = crate::quantities::roof_totals_of(&geos, &p).area_by_material;
        assert_eq!(areas.len(), n);
        for (m, a) in areas {
            let head = format!("Krytina {}: {} m²", m - 1, num(a, 3));
            assert_eq!(all.matches(&head).count(), 1, "{n}: {head} in {all}");
        }
        let split = covering_lines_of(&p, &geos).unwrap();
        for o in &split.other {
            let name = format!("Krytina {}: ", o.material - 1);
            let from = all.find(&name).unwrap() + name.len();
            let its = all[from..].split("Krytina").next().unwrap();
            for (code, v) in o.lines.codes.iter().filter(|(_, v)| v.abs() > 1e-9) {
                let item = format!("{code} {} m", num(*v, 3));
                assert!(its.contains(&item), "{n}: {name}{item} not in {its}");
            }
        }
        for (i, (t, q)) in d.foot_texts.iter().enumerate() {
            for (u, r) in &d.foot_texts[i + 1..] {
                assert!(!convex_overlap(q, r), "{n}: {t} over {u}");
            }
        }
    }
}

#[test]
fn the_most_coverings_a_job_can_name_fit_the_foot() {
    // 255 materials of the longest names, each with an area and four codes.
    let row = |m: usize| format!("{}: 1234,567 m²", format!("{m:03}").repeat(14));
    let codes = ["F 123,456 m", "G 123,456 m", "T 123,456 m", "OL 123,456 m"];
    let wrap = |width: f64, size: f64| -> Vec<Vec<String>> {
        let mut all: Vec<Vec<String>> = Vec::new();
        for m in 1..=255 {
            let mut rows = vec![row(m)];
            for code in codes {
                let longer = format!("{} · {code}", rows.last().unwrap());
                if text_width(&ansi(&longer), size, false) <= width {
                    *rows.last_mut().unwrap() = longer;
                } else {
                    rows.push(code.to_string());
                }
            }
            all.push(rows);
        }
        all
    };
    let room = 140.0;
    let foot = CoveringFoot::fitting(room, wrap);
    assert!(foot.height() <= room, "{} pt high", foot.height());
    let size = foot.size;
    let placed: Vec<([f64; 2], String)> = foot.placed().collect();
    let all: Vec<&str> = placed.iter().map(|p| p.1.as_str()).collect();
    let all = all.join(" · ");
    for m in 1..=255 {
        assert_eq!(all.matches(&row(m)).count(), 1, "{m}");
    }
    assert_eq!(all.matches("G 123,456 m").count(), 255);
    for ([x, y], text) in &placed {
        let end = x + text_width(&ansi(text), size, false);
        assert!(
            end <= FOOT_W && *y <= room + 1e-9,
            "{text} ends at {end}, {y}"
        );
    }
}

/// A character XML 1.0 allows in a document (its production 2).
fn in_xml(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' '..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)
}

#[test]
fn a_text_with_characters_xml_forbids_gives_a_well_formed_sheet() {
    // PLAN-03, ERR-08: no preview, PNG or copied image of such a job.
    let forbidden = (0..0x20u32)
        .filter(|c| ![9, 10, 13].contains(c))
        .chain([0xfffe, 0xffff])
        .map(|c| char::from_u32(c).unwrap());
    for c in forbidden {
        assert_eq!(esc_xml(&format!("a{c}b & <c>")), "ab &amp; &lt;c&gt;");
        assert_eq!(ansi(&format!("a{c}b")), b"ab", "{c:?} in the PDF");
        assert_eq!(ascii_fold(&format!("a{c}b")), "ab", "{c:?} in the title");
        let mut p = hips(&format!("a{c}b dům"), &[[0.0, 0.0, 10.0, 8.0, 35.0]]);
        p.job.number = format!("1{c}");
        p.job.customer = format!("Nov{c}ák");
        p.job.address = format!("Ulice 1{c}\nPraha");
        p.parts[0].edges[0].material = 2;
        p.material_names = vec![format!("Taš{c}ka"), format!("Ple{c}ch")];
        let names = [("T".to_string(), format!("Oka{c}py"))].into();
        let stamped = SheetInfo {
            stamp: format!("31.12.{c}2026"),
            decimals: 3,
        };
        let svg = sheet_svg(&plan_sheet_named(&p, &stamped, &names));
        assert!(svg.chars().all(in_xml), "{c:?}");
        for shown in ["ab dům", "Novák, ", "Taška", "Plech", "Okapy", "31.12.2026"] {
            assert!(svg.contains(shown), "{c:?}: {shown}");
        }
    }
    // What else XML allows stays, and a line break is a space in the PDF, as
    // an SVG shows it.
    let odd = "a\tb\nc\rd\u{fdd0}\u{1fffe}\u{10ffff}";
    assert_eq!(esc_xml(odd), odd);
    assert_eq!(ansi("a\tb\nc\rd"), b"a b c d");
}

/// [`coverings`] drawn by hand: `n` faces of 10 x 8 m, each with its ridge,
/// eave and verges of a covering of its own, `name` and its number.
fn hand_coverings(n: usize, name: &str) -> Project {
    let at = |i: usize| ((i % 8 * 12) as f64, (i / 8 * 10) as f64);
    let corners = |i: usize| {
        let (x, y) = at(i);
        [[x, y], [x + 10.0, y], [x + 10.0, y + 8.0], [x, y + 8.0]]
    };
    let faces: Vec<_> = (0..n)
        .map(|i| {
            let points = corners(i).map(|[x, y]| serde_json::json!({"x": x, "y": y}));
            serde_json::json!({"pitch_deg": 35, "material": i + 1, "points": points})
        })
        .collect();
    let lines: Vec<_> = (0..n)
        .flat_map(|i| {
            let c = corners(i);
            ["T", "OR", "F", "OL"].into_iter().enumerate().map(move |(k, code)| {
                let ([ax, ay], [bx, by]) = (c[k], c[(k + 1) % 4]);
                serde_json::json!({"a": [ax, ay, 3], "b": [bx, by, 3], "code": code, "material": i + 1})
            })
        })
        .collect();
    let mut p = Project::new("Krytiny");
    p.manual_faces = serde_json::from_value(faces.into()).unwrap();
    p.manual_lines = serde_json::from_value(lines.into()).unwrap();
    p.material_names = (1..=n).map(|i| format!("{name} {i}")).collect();
    p
}

/// The page's text of a PDF as its string literals have it.
fn pdf_text(pdf: &[u8]) -> String {
    let s: String = pdf.iter().map(|&b| char::from(b)).collect();
    (s.lines().filter_map(|l| l.strip_suffix(") Tj ET")))
        .filter_map(|l| l.split_once(" Tm (").map(|t| t.1))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn characters_nobody_sees_are_in_neither_the_svg_nor_the_pdf() {
    // R3-OUT-06: each printed as "?" in the PDF.
    let dropped = [
        '\u{ad}', '\u{7f}', '\u{80}', '\u{9f}', '\u{200b}', '\u{200d}', '\u{200e}', '\u{202e}',
        '\u{2060}', '\u{2066}', '\u{feff}',
    ];
    let spaces = ['\u{85}', '\u{2028}', '\u{2029}'];
    let cases = (dropped.iter().map(|c| (c, "")))
        .chain(spaces.iter().map(|c| (c, " ")))
        .chain([(&'\u{fe0f}', "")]);
    for (c, shown) in cases {
        let mut p = hips(&format!("Dum{c}A"), &[[0.0, 0.0, 10.0, 8.0, 35.0]]);
        p.job.customer = format!("Nov{c}ak");
        p.parts[0].edges[0].material = 2;
        p.material_names = vec!["Taska".into(), format!("Ple{c}ch")];
        let names = [("T".to_string(), format!("Oka{c}py"))].into();
        let shapes = plan_sheet_named(&p, &info(), &names);
        let (svg, pdf) = (sheet_svg(&shapes), pdf_text(&sheet_pdf(&shapes, "x")));
        for (a, b) in [("Dum", "A"), ("Nov", "ak"), ("Ple", "ch:"), ("Oka", "py")] {
            assert!(pdf.contains(&format!("{a}{shown}{b}")), "{c:?}: {pdf}");
            // A variation selector chooses the look of the sign before it.
            if *c != '\u{fe0f}' {
                assert!(svg.contains(&format!("{a}{shown}{b}")), "{c:?}: {svg}");
            }
        }
        assert!(!pdf.contains('?'), "{c:?}: {pdf}");
    }
    // Left out before the accents are composed.
    assert_eq!(ansi("Nova\u{200b}\u{301}k"), ansi("Novák"));
}

#[test]
fn a_covering_named_with_nothing_to_see_has_its_default_name() {
    // R3-OUT-07: the row read ": 55,643 m² · F ...".
    let sheet = |own: &str, given: Option<&str>| -> Vec<String> {
        let mut p = hips("h", &[[0.0, 0.0, 10.0, 8.0, 35.0]]);
        p.parts[0].edges[0].material = 6;
        p.material_names = vec![String::new(); 5];
        p.material_names.push(own.to_string());
        let mut names = names();
        names.insert("K".into(), "x".into());
        names.insert("G".into(), own.to_string());
        names.extend(given.map(|n| ("material.6".to_string(), n.to_string())));
        (plan_sheet_named(&p, &info(), &names).into_iter())
            .filter_map(|s| match s {
                Shape::Text { text, .. } => Some(text),
                _ => None,
            })
            .collect()
    };
    for blank in [
        "\u{1}\u{2}",
        "\u{200b}",
        "\u{feff} \u{2028}",
        "\u{7f}",
        "\u{3164}",
    ] {
        for (given, shown) in [(Some("Krytina 6"), "Krytina 6"), (None, "material 6")] {
            let texts = sheet(blank, given);
            assert_eq!(texts, sheet("", given));
            let rows = texts
                .iter()
                .filter(|t| t.starts_with(&format!("{shown}: ")));
            assert_eq!(rows.count(), 1, "{blank:?}: {texts:?}");
            // A code named so is one without a name in the legend.
            assert!(
                texts.contains(&"F Hřebeny · T Okapy".to_string()),
                "{texts:?}"
            );
        }
        let texts = sheet(blank, Some(blank));
        assert!(
            texts.iter().any(|t| t.starts_with("material 6: ")),
            "{texts:?}"
        );
    }
}

#[test]
fn a_coverings_lengths_stand_under_its_name_in_one_column() {
    // R3-OUT-04: with 28 coverings the lengths of one began a column.
    let mut split = 0;
    for n in [12, 20, 23, 28, 32, 36, 40] {
        let p = hand_coverings(n, "Krytina příliš žluťoučký kůň číslo");
        let shapes = plan_sheet_named(&p, &info(), &names());
        let d = assert_between_head_and_foot(&format!("{n}"), &shapes);
        let rows: Vec<_> = (d.foot_texts.iter())
            .skip_while(|(t, _)| !t.contains("číslo 1: "))
            .take_while(|(t, _)| !t.starts_with("1 : "))
            .collect();
        assert!(rows.len() >= n, "{n}");
        for w in rows.windows(2) {
            let (above, (text, at)) = (&w[0].1, w[1]);
            if !text.starts_with("Krytina") {
                split += 1;
                assert!((at[0][0] - above[0][0]).abs() < 0.01, "{n}: {text}");
                assert!(at[0][1] > above[0][1], "{n}: {text}");
            }
        }
    }
    assert!(split > 50, "{split} rows of lengths");
}

#[test]
fn covering_names_in_wide_letters_keep_to_their_column() {
    // R3-OUT-05: each was measured as the "?" the PDF prints for it. A CJK
    // letter is 1 em wide, an emoji 1.37 em at the widest (Segoe UI Emoji).
    let wide = |c: char| match c {
        '屋' | '根' | '瓦' => 1.0,
        '🏠' | '☂' => 1.37,
        '—' | '…' => 1.0,
        _ => 0.0,
    };
    for name in [
        "屋根瓦屋根瓦屋根瓦屋根瓦屋根瓦屋根瓦",
        "🏠🏠🏠☂🏠🏠🏠🏠🏠🏠",
        "——————————…",
    ] {
        for n in [6, 28, 60] {
            let p = hand_coverings(n, name);
            let shapes = plan_sheet_named(&p, &info(), &names());
            let boxes: Vec<(&str, [f64; 4])> = (shapes.iter())
                .filter_map(|s| match s {
                    Shape::Text { at, size, text, .. } => Some((text, at, size)),
                    _ => None,
                })
                .skip_while(|(t, ..)| !t.starts_with(name))
                .take_while(|(t, ..)| !t.starts_with("1 : "))
                .map(|(t, at, size)| {
                    let signs: f64 = t.chars().map(wide).sum();
                    let rest: String = t.chars().filter(|c| wide(*c) == 0.0).collect();
                    let end = at[0] + signs * size + text_width(&ansi(&rest), *size, false);
                    (t.as_str(), [at[0], at[1] - 0.7 * size, end, at[1]])
                })
                .collect();
            assert!(boxes.len() >= n, "{n}");
            for (i, (t, b)) in boxes.iter().enumerate() {
                assert!(b[2] <= PAGE_W - MARGIN + 0.01, "{n}: {t} ends at {}", b[2]);
                for (u, c) in &boxes[i + 1..] {
                    let apart = b[2] <= c[0] || c[2] <= b[0] || b[3] <= c[1] || c[3] <= b[1];
                    assert!(apart, "{n}: {t} over {u}");
                }
            }
        }
    }
}

#[test]
fn decomposed_accents_print_as_their_letters_in_the_pdf() {
    // PLAN-04: a name from a macOS file name printed "Nova?k R?i?ha".
    let composed = "ěščřžýáíéúůďťňóľĺŕôäöüßőű ĚŠČŘŽÝÁÍÉÚŮĎŤŇÓĽĹŔÔÄÖÜŐŰ";
    let split: String = composed.chars().fold(String::new(), |mut s, c| {
        let mark = |base: char, mark: char| [base, mark];
        let parts: Vec<char> = (0x300..=0x30cu32)
            .filter_map(char::from_u32)
            .flat_map(|m| {
                crate::nfc::base_letter(c)
                    .map(|b| mark(b, m))
                    .into_iter()
                    .filter(|p| *crate::nfc::nfc(&String::from_iter(p)) == *c.to_string())
                    .collect::<Vec<_>>()
            })
            .flatten()
            .collect();
        if parts.is_empty() {
            s.push(c);
        } else {
            s.extend(parts);
        }
        s
    });
    assert!(split.chars().count() > composed.chars().count() + 40);
    assert_eq!(ansi(&split), ansi(composed));
    assert!(!ansi(&split).contains(&b'?'));
    let name = "Nova\u{301}k R\u{30c}i\u{301}ha";
    let p = hips(name, &[[0.0, 0.0, 10.0, 8.0, 35.0]]);
    let pdf = sheet_pdf(&plan_sheet(&p, &info()), &p.name);
    let s: String = pdf.iter().map(|&b| char::from(b)).collect();
    // á is octal 341, Ř is the 14th extra letter (octal 016), í is 355.
    assert!(s.contains("(Nov\\341k \\016\\355ha) Tj"), "{s}");
    assert!(!s.contains("Nova?k") && !s.contains("i?ha"));
    // A mark that makes no letter with its base is left out, and the capital
    // sharp s, which no sheet font has, is spelt as German spells it.
    assert_eq!(ansi("m\u{30c}"), b"m");
    assert_eq!(ansi("GRO\u{1e9e}E"), b"GROSSE");
    // The ohm sign composes to the Greek letter and is spelt the same.
    assert_eq!(ansi("\u{2126} \u{3a9}"), b"Ohm Ohm");
}

/// `n` hand-drawn faces, diamonds all in one place, under `n` lines 6 cm
/// apart: no face has room for its label.
fn stacked_diamonds(n: usize) -> Project {
    let mut p = Project::new("diamond");
    let faces = vec![
        serde_json::json!({"pitch_deg": 30, "points": [
            {"x": 27, "y": 10}, {"x": 15, "y": 19.6}, {"x": 3, "y": 10}, {"x": 15, "y": 0.4}]});
        n
    ];
    p.manual_faces = serde_json::from_value(faces.into()).unwrap();
    let lines: Vec<_> = (0..n)
        .map(|i| {
            let x = i as f64 * 0.06;
            serde_json::json!({"a": [x, 0, 0], "b": [x, 20, 0], "code": "T"})
        })
        .collect();
    p.manual_lines = serde_json::from_value(lines.into()).unwrap();
    p
}

/// The labels of `p`'s sheet, and the steps placing them took.
fn placed(p: &Project) -> (Vec<Shape>, u64) {
    draw(p, &crate::calc::generate_project(p), &info(), &names())
}

#[test]
fn placing_the_labels_takes_a_bounded_number_of_steps() {
    // PLAN-07: over a minute of a release build; nothing counted it.
    let p = stacked_diamonds(500);
    let limit = PLACE_STEPS + PLACE_STEPS_PER_LABEL * 1000;
    let (shapes, steps) = placed(&p);
    // The job uses the bound up. What is over it is one place for each
    // label left.
    assert!(steps > limit, "{steps} steps: the job tests nothing");
    assert!(steps < 2 * limit, "{steps} steps");
    // No face loses its label, and none leaves the drawing.
    let d = assert_between_head_and_foot("500 diamonds", &shapes);
    let pitches = d.texts.iter().filter(|(t, _)| t.ends_with('°')).count();
    assert_eq!(pitches, 500);
}

/// `n` houses of 12 x 8 m with streets between them, `row` in a row.
fn houses_in_rows(n: i32, row: i32) -> Vec<[f64; 5]> {
    (0..n)
        .map(|i| [f64::from(i % row) * 18.0, f64::from(i / row) * 14.0])
        .map(|[x, y]| [x, y, 12.0, 8.0, 40.0])
        .collect()
}

#[test]
fn ordinary_jobs_stay_far_below_the_bound_on_placing() {
    let mut jobs: Vec<Project> = (crate::examples::EXAMPLES.iter())
        .map(|ex| ex.project())
        .collect();
    jobs.push(hips("30 domů", &houses_in_rows(30, 8)));
    for p in jobs {
        let (_, steps) = placed(&p);
        assert!(steps * 5 < PLACE_STEPS, "{}: {steps} steps", p.name);
    }
}

/// A large ordinary job, 100 houses, stays below the bound of its 400 face
/// labels alone (`PROD-014`): 181 million steps of 230. (200 houses reach
/// theirs in some layouts.)
#[test]
fn a_hundred_houses_stay_below_the_bound_on_placing() {
    let limit = PLACE_STEPS + PLACE_STEPS_PER_LABEL * 400;
    let (shapes, steps) = placed(&hips("100 domů", &houses_in_rows(100, 8)));
    assert!(steps < limit, "{steps} steps");
    let d = assert_between_head_and_foot("100 houses", &shapes);
    let pitches = d.texts.iter().filter(|(t, _)| t.ends_with('°')).count();
    assert_eq!(pitches, 400);
}

/// A gable house 10 x 8 m of 40 degrees without overhang, two slopes of
/// `40 / cos 40` = 52.216 m².
fn plain_gable(name: &str) -> Project {
    let mut p = Project::new(name);
    p.parts.push(standard_roof(
        StandardRoof::Gable,
        10.0,
        8.0,
        40.0,
        3.0,
        0.0,
    ));
    p
}

/// R3-TEST-09, `GEO-009`: the sheet's total is the job's, hand-drawn faces
/// and towers in it. House `80 / cos 40` = 104.433, face 3 x 2 = 6, octagon
/// `8 tan 22.5 · ((2² - 1.5²) √5 + 1.5²)` = 20.423: 130.855 m².
#[test]
fn the_sheets_total_has_hand_drawn_faces_and_towers() {
    let mut p = plain_gable("total");
    p.manual_faces = serde_json::from_value(serde_json::json!([{ "points": [
        {"x": 0, "y": -9}, {"x": 3, "y": -9}, {"x": 3, "y": -7}, {"x": 0, "y": -7}],
        "pitch_deg": 0, "material": 1 }]))
    .unwrap();
    p.towers = serde_json::from_value(serde_json::json!([{
        "center": {"x": 20, "y": 4}, "shape": "polygon", "width": 4, "sides": 8,
        "base_height": 3, "tiers": [{"rise": 1, "top_width": 3, "material": 1}] }]))
    .unwrap();
    let d = assert_between_head_and_foot("total", &plan_sheet(&p, &info()));
    let totals: Vec<&str> = (d.foot_texts.iter().map(|t| t.0.as_str()))
        .filter(|t| t.starts_with("A = "))
        .collect();
    assert_eq!(totals, ["A = 130,855 m²"]);
}

/// R3-TEST-17 and 19, `PROD-014`: a window off the roof is drawn between head
/// and foot too; it takes nothing off, so only the one on the roof, of
/// 0.78 x 1.18 m, has an area.
#[test]
fn a_window_off_the_roof_is_on_the_page_without_an_area() {
    let mut p = plain_gable("window");
    p.windows = serde_json::from_value(serde_json::json!([
        {"x": 20, "y": 20, "width": 0.78, "height": 1.18},
        {"x": 3, "y": 1, "width": 0.78, "height": 1.18}]))
    .unwrap();
    let d = assert_between_head_and_foot("window", &plan_sheet(&p, &info()));
    let taken: Vec<&str> = (d.texts.iter().map(|t| t.0.as_str()))
        .filter(|t| t.starts_with('-'))
        .collect();
    assert_eq!(taken, ["-0,920m²"]);
}

/// R3-TEST-17, `PROD-014`: hand-drawn lines outside the roof, a counted one
/// and a dimension line, lie between head and foot with their lengths.
#[test]
fn hand_drawn_lines_outside_the_roof_are_on_the_page() {
    for (code, y) in [("T", -30.0), ("M", -30.0), ("T", 40.0)] {
        let mut p = plain_gable("line");
        p.manual_lines = serde_json::from_value(serde_json::json!([
            {"a": [0, y, 0], "b": [3, y, 0], "code": code, "material": 1}]))
        .unwrap();
        let d = assert_between_head_and_foot(code, &plan_sheet(&p, &info()));
        assert!(d.texts.iter().any(|t| t.0 == "3,000m"), "{code} at {y}");
    }
}

/// R3-TEST-18, `PROD-014`: a label lies inside the margins, and off the
/// others, whole: its box holds the letters as high as Helvetica's capitals
/// (0.718 em) and as deep as its descenders (0.207 em, Adobe's AFM), however
/// it is turned.
#[test]
fn a_labels_box_holds_its_letters() {
    for angle in [0.0, 37.0, 90.0, -60.0] {
        let (size, at): (f64, [f64; 2]) = (10.0, [300.0, 200.0]);
        let quad = text_quad(&Shape::Text {
            at,
            angle,
            size,
            color: INK,
            bold: false,
            anchor: 0.5,
            text: "10,000m".into(),
        })
        .unwrap();
        // Five digits, a comma and an m.
        let half = (5.0 * 556.0 + 278.0 + 833.0) / 2000.0 * size - 1e-6;
        let (s, c) = f64::to_radians(angle).sin_cos();
        for (x, up) in [
            (-half, 0.718),
            (half, 0.718),
            (-half, -0.207),
            (half, -0.207),
        ] {
            let up = up * size;
            // The page's y points down, the text turns counter-clockwise.
            let p = [at[0] + x * c - up * s, at[1] - x * s - up * c];
            let side = |i: usize| {
                let (a, b) = (quad[i], quad[(i + 1) % 4]);
                (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
            };
            let sides: Vec<f64> = (0..4).map(side).collect();
            assert!(
                sides.iter().all(|v| *v > 0.0) || sides.iter().all(|v| *v < 0.0),
                "{angle}: {p:?} outside {quad:?}"
            );
        }
    }
}

/// R3-TEST-20, `PROD-014`: the scale printed is the one the roof is drawn at:
/// a front wall of `l` m that is `w` pt long is drawn at 1 : `l` / `w`, a
/// point being 25.4 / 72 mm, given to the nearest 5.
#[test]
fn the_scale_on_the_sheet_is_the_one_it_is_drawn_at() {
    let (mut up, mut down) = (0, 0);
    for l in [3.0, 5.0, 8.0, 10.0, 14.0, 23.0, 31.0, 47.0, 80.0] {
        let p = hips("scale", &[[0.0, 0.0, l, 7.0, 30.0]]);
        let d = assert_between_head_and_foot("scale", &plan_sheet(&p, &info()));
        // The walls are drawn first, the front one first of them.
        let [[x1, y1], [x2, y2]] = d.lines[0];
        assert_eq!(y1, y2, "the front wall");
        let n = l * 1000.0 / ((x2 - x1).abs() * 25.4 / 72.0);
        let nearest = (n / 5.0).round() * 5.0;
        *(if nearest > n { &mut up } else { &mut down }) += 1;
        let want = format!("1 : {nearest}");
        let shown: Vec<&str> = (d.foot_texts.iter().map(|t| t.0.as_str()))
            .filter(|t| t.starts_with("1 : "))
            .collect();
        assert_eq!(shown, [want.as_str()], "{l} m at 1 : {n}");
    }
    assert!(up > 1 && down > 1, "rounded up {up}, down {down}");
}

/// R3-TEST-21: the head names the job's number before its name, and no
/// number leaves no mark. (Today's output, no rule names the head's text.)
#[test]
fn the_sheets_head_has_the_job_number() {
    let head = |number: &str| {
        let mut p = plain_gable("head");
        p.job.number = number.into();
        match &plan_sheet(&p, &info())[0] {
            Shape::Text { text, .. } => text.clone(),
            s => panic!("{s:?}"),
        }
    };
    assert_eq!(head("2027/014"), "2027/014 · head");
    assert_eq!(head(" "), "head");
}
