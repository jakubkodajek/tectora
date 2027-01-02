//! Regression tests of the drawing reader from the hunt
//! `2026-12-31-whole-mcp`: RES-01, RES-02, RES-13 and RES-22.

use super::*;

/// 1 mm in pt.
const MM: f64 = 1.0 / MM_PER_PT;
/// Height of the A4 sheet, mm.
const H: f64 = 297.0;

/// The bytes of an A4 sheet with this content; `/F1` is Helvetica.
fn sheet_bytes(content: &str) -> Vec<u8> {
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_string(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
    ];
    // The page is object 3, the font 4 and the content 5.
    let page = format!(
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {} {}] /Contents 5 0 R /Resources << /Font << /F1 4 0 R >> >> >>",
        210.0 * MM,
        H * MM
    );
    let objs = [&objs[0], &objs[1], &page, &objs[2], &objs[3]];
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut table = "xref\n0 6\n0000000000 65535 f \n".to_string();
    for (i, o) in objs.iter().enumerate() {
        table += &format!("{:010} 00000 n \n", out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    out.extend(table.as_bytes());
    out.extend(
        format!("trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n").as_bytes(),
    );
    out
}

fn sheet(content: &str) -> PageContent {
    let d = Drawing::open(sheet_bytes(content)).expect("valid pdf");
    d.content(0).expect("content")
}

/// A line in sheet mm (y down) with this pen.
fn line(a: [f64; 2], b: [f64; 2], width: f64) -> String {
    format!(
        "{} w {} {} m {} {} l S\n",
        width * MM,
        a[0] * MM,
        (H - a[1]) * MM,
        b[0] * MM,
        (H - b[1]) * MM
    )
}

/// The marks at the ends of a dimension line besides its extension lines.
#[derive(Clone, Copy, PartialEq)]
enum End {
    Plain,
    Slash,
    FilledArrow,
}

/// A 100 x 60 mm house drawn with a 0.7 mm pen and its width dimensioned 8 mm
/// above it with a 0.18 mm pen; the extension lines start `gap` mm above the
/// wall corners and end `over` mm over the dimension line (negative: under it).
fn dimensioned_wall(gap: f64, over: f64, end: End) -> String {
    let mut c = String::new();
    let p = [[40.0, 60.0], [140.0, 60.0], [140.0, 120.0], [40.0, 120.0]];
    for i in 0..4 {
        c += &line(p[i], p[(i + 1) % 4], 0.7);
    }
    c += &line([38.0, 52.0], [142.0, 52.0], 0.18);
    for (x, inward) in [(40.0, 1.0), (140.0, -1.0)] {
        c += &line([x, 60.0 - gap], [x, 52.0 - over], 0.18);
        match end {
            End::Plain => {}
            End::Slash => c += &line([x - 1.0, 53.0], [x + 1.0, 51.0], 0.35),
            End::FilledArrow => {
                let back = (x + 3.0 * inward) * MM;
                c += &format!(
                    "{} {} m {back} {} l {back} {} l f\n",
                    x * MM,
                    (H - 52.0) * MM,
                    (H - 51.5) * MM,
                    (H - 52.5) * MM
                );
            }
        }
    }
    c
}

/// The lines as (length, width), mm to 0.01.
fn sizes(lines: &[Segment]) -> Vec<(f64, f64)> {
    lines
        .iter()
        .map(|l| (round(l.length(), 2), round(l.width, 2)))
        .collect()
}

fn piece(from: f64, to: f64, width: f64, dashed: bool) -> Segment {
    Segment {
        a: [from, 5.0],
        b: [to, 5.0],
        width,
        dashed,
    }
}

/// RES-01: the wall came as one 70 mm line of width 0.7.
#[test]
fn a_wall_ends_at_its_corner_when_an_extension_line_runs_on() {
    let wall = line([40.0, 60.0], [40.0, 120.0], 0.7);
    let c = sheet(&(wall + &line([40.0, 60.0], [40.0, 50.0], 0.18)));
    assert_eq!(
        sizes(&c.lines(None, 2.0, 10)),
        vec![(60.0, 0.7), (10.0, 0.18)]
    );
}

#[test]
fn every_wall_of_a_dimensioned_house_has_its_own_length() {
    let c = sheet(&dimensioned_wall(0.0, 2.0, End::Plain));
    let mut walls = sizes(&c.lines(None, 2.0, 50));
    walls.retain(|l| l.1 == 0.7);
    assert_eq!(
        walls,
        vec![(100.0, 0.7), (100.0, 0.7), (60.0, 0.7), (60.0, 0.7)]
    );
}

/// CAD programs cut one line into many pieces, solid and dashed.
#[test]
fn pieces_of_one_pen_still_become_one_line() {
    for dashed in [false, true] {
        let cut: Vec<Segment> = (0..20)
            .map(|i| {
                // The pen differs by rounding only.
                let pen = 0.25 + if i % 2 == 0 { 0.004 } else { 0.0 };
                piece(i as f64, i as f64 + 1.0, pen, dashed)
            })
            .collect();
        let merged = merge_collinear(cut);
        assert_eq!(sizes(&merged), vec![(20.0, 0.25)], "dashed: {dashed}");
        assert_eq!(merged[0].dashed, dashed);
    }
}

#[test]
fn a_thin_line_under_a_wide_one_is_not_a_second_line() {
    let merged = merge_collinear(vec![
        piece(0.0, 50.0, 0.7, false),
        piece(10.0, 30.0, 0.0, false),
        piece(0.0, 50.0, 0.18, false),
    ]);
    assert_eq!(sizes(&merged), vec![(50.0, 0.7)]);
    // One that runs on past the wall keeps its own ends.
    let merged = merge_collinear(vec![
        piece(10.0, 50.0, 0.7, false),
        piece(0.0, 60.0, 0.18, false),
    ]);
    assert_eq!(sizes(&merged), vec![(60.0, 0.18), (40.0, 0.7)]);
}

/// The one chain of the sheet: its line at y = 52, 100 mm long.
fn assert_only_the_dimension(content: &str, what: &str) {
    let found = sheet(content).find_dimensions(None);
    assert_eq!(found.chains.len(), 1, "{what}: {found:?}");
    let c = &found.chains[0];
    assert_eq!((c.from, c.to), ([40.0, 52.0], [140.0, 52.0]), "{what}");
    assert_eq!(c.dimensions.len(), 1, "{what}");
    assert!((c.sheet_mm - 100.0).abs() < 1e-3, "{what}: {c:?}");
}

/// RES-02: without a gap no chain was found; with one of 0.1 mm a second one
/// came on the wall itself.
#[test]
fn a_dimension_is_found_whatever_the_gap_to_the_wall_and_the_wall_is_none() {
    for gap in [0.0, 0.1, 0.3, 1.0] {
        for end in [End::Plain, End::Slash, End::FilledArrow] {
            let what = format!("gap {gap}, arrow {}", end == End::FilledArrow);
            assert_only_the_dimension(&dimensioned_wall(gap, 2.0, end), &what);
        }
    }
    // Extension lines that end on the dimension line.
    assert_only_the_dimension(&dimensioned_wall(0.0, 0.0, End::Plain), "no overshoot");
}

/// Extension lines that stop 2 mm short of the dimension line mark nothing:
/// not the dimension, and not the wall they start at.
#[test]
fn an_empty_list_of_dimensions_tells_why() {
    let c = sheet(&dimensioned_wall(0.0, -2.0, End::Plain));
    let found = c.find_dimensions(None);
    assert!(found.chains.is_empty(), "{found:?}");
    // The four walls, the dimension line and the two extension lines.
    assert_eq!((found.candidate_lines, found.lines_without_marks), (7, 7));
    assert_eq!((found.pattern_lines, found.box_sides), (0, 0));
    assert!(!found.truncated);
    let nothing = sheet("").find_dimensions(None);
    assert_eq!(nothing, DimensionSearch::default());
}

/// A section line that is written dash by dash crosses the dimension line.
#[test]
fn a_dashed_line_does_not_divide_a_dimension() {
    let mut c = dimensioned_wall(0.0, 2.0, End::Plain);
    for i in 0..30 {
        let y = 45.0 + 3.0 * i as f64;
        c += &line([110.0, y], [110.0, y + 2.0], 0.25);
    }
    assert_only_the_dimension(&c, "dashes at 51 to 53 mm");
    // A tick at the same place does.
    let c = dimensioned_wall(0.0, 2.0, End::Plain) + &line([110.0, 50.0], [110.0, 60.0], 0.18);
    let chains = sheet(&c).dimensions(None);
    assert_eq!(chains.len(), 1);
    assert_eq!(chains[0].dimensions.len(), 2);
}

/// A wall in section, 4 x 33.5 mm, standing on the ground line.
#[test]
fn a_closed_box_is_no_dimension() {
    let p = [[60.0, 66.5], [64.0, 66.5], [64.0, 100.0], [60.0, 100.0]];
    let mut c = line([35.0, 100.0], [165.0, 100.0], 0.25);
    for i in 0..4 {
        c += &line(p[i], p[(i + 1) % 4], 0.7);
    }
    let found = sheet(&c).find_dimensions(None);
    assert!(found.chains.is_empty(), "{found:?}");
    assert_eq!(found.box_sides, 2);
}

#[test]
fn a_line_crossed_by_a_pattern_is_counted_as_one() {
    let mut c = line([20.0, 50.0], [120.0, 50.0], 0.2);
    for i in 0..20 {
        let x = 22.0 + 4.0 * i as f64;
        c += &line([x, 48.0], [x, 52.0], 0.2);
    }
    let found = sheet(&c).find_dimensions(None);
    assert!(found.chains.is_empty(), "{found:?}");
    assert_eq!(found.pattern_lines, 1);
}

/// The advances of Helvetica, 1/1000 em.
fn advance(c: char) -> f64 {
    match c {
        'O' | 'G' | 'Q' => 778.0,
        'M' | 'm' => 833.0,
        'R' | 'D' | 'N' | 'C' => 722.0,
        'A' | 'P' | 'K' | 'E' | 'Y' => 667.0,
        'Z' => 611.0,
        'i' | 'l' | 'j' => 222.0,
        'I' | '.' | ' ' | 't' | ',' => 278.0,
        's' | 'k' | 'v' => 500.0,
        _ => 556.0,
    }
}

/// `text` in 3 mm letters, each glyph a run of its own as Chromium and CAD
/// programs write it. A space is a glyph too, or with `spaces` false only a
/// wider step.
fn glyph_by_glyph(text: &str, y: f64, spaces: bool) -> String {
    let (mut c, mut x) = (String::new(), 50.0);
    for g in text.chars() {
        if g != ' ' || spaces {
            let (x, y) = (x * MM, (H - y) * MM);
            c += &format!("BT /F1 {} Tf {x} {y} Td ({g}) Tj ET\n", 3.0 * MM);
        }
        x += 3.0 * advance(g) / 1000.0;
    }
    c
}

fn texts(content: &str) -> Vec<String> {
    sheet(content).texts.into_iter().map(|t| t.text).collect()
}

/// RES-13: "O KAP", "G ARAD", "LO ZNICE", "mm.Kotovan".
#[test]
fn words_written_glyph_by_glyph_stay_whole_and_apart() {
    for text in [
        "OKAP",
        "GARAD",
        "LOZNICE",
        "RODINNY DOM",
        "mm. Kotovan",
        "sklon 30",
        "vnejsi licu, 12 000",
        "MOQGD WOW",
    ] {
        for spaces in [true, false] {
            let got = texts(&glyph_by_glyph(text, 150.0, spaces));
            assert_eq!(got, [text], "spaces drawn: {spaces}");
        }
    }
}

/// The same on a label that runs up the sheet, and with narrow letters.
#[test]
fn words_stay_whole_on_turned_and_narrowed_labels() {
    for matrix in ["0 1 -1 0 400 100", "0.7 0 0 1 60 0", "0 0.8 -1.2 0 500 60"] {
        let c = format!(
            "q {matrix} cm {} Q",
            glyph_by_glyph("OKAP mm. Kota", 200.0, true)
        );
        assert_eq!(texts(&c), ["OKAP mm. Kota"], "{matrix}");
    }
}

/// A run that ends or starts with its space loses it no more.
#[test]
fn a_space_at_the_end_of_a_run_is_kept() {
    let at = |x: f64, text: &str| {
        let (x, y) = (x * MM, (H - 150.0) * MM);
        format!("BT /F1 {} Tf {x} {y} Td ({text}) Tj ET\n", 3.0 * MM)
    };
    // "li" is 1.332 mm wide, a space 0.834 mm.
    assert_eq!(texts(&(at(50.0, "li ") + &at(52.166, "li"))), ["li li"]);
    assert_eq!(texts(&(at(50.0, "li") + &at(51.332, " li"))), ["li li"]);
    assert_eq!(texts(&(at(50.0, "li") + &at(51.332, "li"))), ["lili"]);
}

/// Whether a file of these bytes is told to be cut off; `None` when it is
/// refused.
fn cut_off(bytes: &[u8]) -> Option<bool> {
    let d = Drawing::open(bytes.to_vec()).ok()?;
    if let Ok(info) = d.page_info(0) {
        assert_eq!(info.file_truncated, d.is_truncated());
    }
    Some(d.is_truncated())
}

/// RES-22: every such file was read as a whole one.
#[test]
fn a_file_cut_off_in_the_middle_is_never_read_as_whole() {
    let whole = sheet_bytes(&dimensioned_wall(0.0, 2.0, End::Plain));
    assert_eq!(cut_off(&whole), Some(false));
    let mut opened = 0;
    // Up to the last digits of `startxref`: with these the file is whole.
    let end = whole.len() - "9\n%%EOF\n".len();
    for len in (0..end).step_by(7).chain([end]) {
        let told = cut_off(&whole[..len]);
        assert_ne!(told, Some(false), "cut to {len} of {} bytes", whole.len());
        opened += usize::from(told.is_some());
    }
    assert!(opened > 10, "a cut file is still read: {opened}");
}

/// The first part of a file made for the web, and an older version of a
/// file, end as a whole file does.
#[test]
fn a_file_cut_off_after_an_earlier_end_is_told() {
    let mut two = sheet_bytes("10 10 m 100 10 l S");
    two.extend(b"6 0 obj\n<< /Length 900 >>\nstream\n1 1 m 5 5 l S");
    assert_eq!(cut_off(&two), Some(true));
}

#[test]
fn a_whole_file_with_other_bytes_around_its_end_is_not_cut_off() {
    let whole = sheet_bytes("10 10 m 100 10 l S");
    for tail in [
        &b"\0\0\0\0"[..],
        b"\r\n\r\n",
        b"<html>an object of no meaning</html>",
        &[0x1a; 3000],
    ] {
        let mut bytes = whole.clone();
        bytes.extend(tail);
        assert_eq!(cut_off(&bytes), Some(false));
    }
    // Without `%%EOF`, but with the cross-reference named.
    let no_mark = &whole[..whole.len() - "\n%%EOF\n".len()];
    assert_eq!(cut_off(no_mark), Some(false));
}
