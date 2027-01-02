//! Regression tests of the drawing reader from round 3 of the hunt
//! `2026-12-31-whole-mcp`.

use super::*;
use crate::r3_corpus::{
    Sheet, every_style, random_sheets, sheets, told_sheets, turned, verified_sheets,
};

/// The chains of a sheet, each from its smaller end as a text, sorted.
fn sorted(chains: impl IntoIterator<Item = Vec<f64>>) -> Vec<Vec<f64>> {
    let mut all: Vec<Vec<f64>> = chains
        .into_iter()
        .map(|c| {
            let c: Vec<f64> = c.iter().map(|v| round(*v, 1)).collect();
            let back: Vec<f64> = c.iter().rev().copied().collect();
            if back < c { back } else { c }
        })
        .collect();
    all.sort_by(|a, b| a.partial_cmp(b).expect("numbers"));
    all
}

fn lengths(c: &DimensionChain) -> Vec<f64> {
    c.dimensions.iter().map(|d| d.sheet_mm).collect()
}

fn read(c: &PageContent) -> Vec<Vec<f64>> {
    sorted(c.dimensions(None).iter().map(lengths))
}

/// The lines of `c` turned round the middle of the sheet and mirrored.
fn turned_round(c: &PageContent, deg: f64, mirrored: bool) -> PageContent {
    let (s, k) = deg.to_radians().sin_cos();
    let turn = |p: [f64; 2]| {
        let (x, y) = (p[0] - 200.0, p[1] - 140.0);
        let x = if mirrored { -x } else { x };
        [200.0 + x * k - y * s, 140.0 + x * s + y * k]
    };
    let turned = |l: &Segment| Segment {
        a: turn(l.a),
        b: turn(l.b),
        ..*l
    };
    let text = |t: &TextItem| {
        let (s, c) = t.angle_deg.to_radians().sin_cos();
        let run = dist(t.at, t.end);
        let to = |k: f64| turn([t.at[0] + k * c, t.at[1] + k * s]);
        // Mirrored, it is written from its other end.
        let (at, end) = if mirrored {
            (to(run + 0.8 * t.size), to(0.8 * t.size))
        } else {
            (to(0.0), to(run))
        };
        TextItem {
            at,
            end,
            angle_deg: (end[1] - at[1]).atan2(end[0] - at[0]).to_degrees(),
            ..t.clone()
        }
    };
    PageContent {
        segments: c.segments.iter().map(turned).collect(),
        numbers: c.numbers.iter().map(text).collect(),
        ..Default::default()
    }
}

/// What is wrong with the reading of sheet `s`, drawn as `c`.
fn misread(name: &str, s: &Sheet, c: &PageContent) -> Option<String> {
    let mut want = s.written.clone();
    for h in &s.hidden {
        let at = want.iter().position(|w| w == h).expect("written");
        want.remove(at);
    }
    want.extend(s.also.iter().cloned());
    let want = sorted(want);
    let got = read(c);
    (got != want).then(|| format!("{name}\n  drawn {want:?}\n  read  {got:?}"))
}

/// Only what is no dimension of the sheet, or closes a box as an eave does
/// with its own, is in doubt.
fn doubted(name: &str, s: &Sheet, c: &PageContent) -> Option<String> {
    let found = c.dimensions(None);
    let in_doubt = |c: &&DimensionChain| {
        c.possible_box_side || c.possible_pattern || c.no_text || !c.possible_marks.is_empty()
    };
    (found.iter().filter(in_doubt).count() != s.also.len() + s.doubts)
        .then(|| format!("{name} is in doubt: {found:?}"))
}

/// R3-DRAW-01 to 05, 09 and 10 and what rounds 1 and 2 fixed: no change of
/// the reader may lose, merge or split a dimension of one of these sheets.
#[test]
fn every_sheet_is_read_as_written() {
    let all: Vec<_> = sheets().into_iter().chain(verified_sheets()).collect();
    let wrong: Vec<String> = (all.iter())
        .filter_map(|(name, s)| {
            let c = s.content();
            misread(name, s, &c).or_else(|| doubted(name, s, &c))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The same sheets plotted sideways, turned and mirrored.
#[test]
fn every_sheet_is_read_as_written_when_it_is_turned() {
    let mut wrong = Vec::new();
    for (name, s) in sheets().into_iter().chain(verified_sheets()) {
        for (deg, mirrored) in [(90.0, false), (180.0, true), (30.0, false), (0.01, false)] {
            let c = turned_round(&s.content(), deg, mirrored);
            let bad = misread(&name, &s, &c).or_else(|| doubted(&name, &s, &c));
            wrong.extend(bad.map(|w| format!("{deg} {mirrored} {w}")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Pens, gaps and slashes say nothing about what is written.
#[test]
fn no_style_of_drawing_changes_what_is_read() {
    let wrong: Vec<String> = (every_style().iter())
        .filter_map(|(name, s)| misread(name, s, &s.content()))
        .collect();
    assert!(wrong.is_empty(), "{}: {}", wrong.len(), wrong.join("\n"));
}

fn line(a: [f64; 2], b: [f64; 2], width: f64) -> Segment {
    Segment {
        a,
        b,
        width,
        dashed: false,
    }
}

fn drawn(segments: Vec<Segment>) -> PageContent {
    PageContent {
        segments,
        ..Default::default()
    }
}

/// R3-DRAW-11: the pieces of a wall on a turned plan were listed one by one.
#[test]
fn the_pieces_of_a_wall_are_one_line_on_a_turned_plan() {
    for deg in [0.0, 15.0, 30.0, 45.0, 90.01, 179.99] {
        for digits in [4, 2, 1] {
            let c = turned(deg, digits).content();
            let walls = c.lines(None, 2.0, 100);
            let walls: Vec<f64> = (walls.iter())
                .filter(|l| l.width == 0.5)
                .map(|l| round(l.length(), 1))
                .collect();
            assert_eq!(walls, [120.0; 9], "{deg} degrees, {digits} digits");
        }
    }
}

/// Lines of nearly one direction stay apart, each with its own ends.
#[test]
fn lines_at_a_small_angle_are_not_joined() {
    let c = drawn(vec![
        line([0.0, 50.0], [100.0, 50.0], 0.25),
        line([100.0, 50.0], [200.0, 50.5], 0.25),
        line([0.0, 50.2], [100.0, 50.2], 0.25),
    ]);
    assert_eq!(c.lines(None, 2.0, 10).len(), 3);
}

/// R3-DRAW-07: a line that only runs through the region was left out, and one
/// with an end in it was given without its pieces outside.
#[test]
fn a_line_that_runs_through_the_region_is_given_whole() {
    let c = drawn(vec![
        line([10.0, 200.0], [200.0, 200.0], 0.5),
        line([200.0, 200.0], [410.0, 200.0], 0.5),
        line([200.0, 180.0], [260.0, 180.0], 0.5),
    ]);
    let found = c.find_lines(Some(RectMm::new(210.0, 190.0, 20.0, 20.0)), 2.0, 10, &[]);
    assert_eq!((found.lines.len(), found.total), (1, 1));
    assert_eq!(found.lines[0].line.length(), 400.0);
    // Past a corner of the region is not in it.
    let slanted = drawn(vec![line([0.0, 30.0], [30.0, 0.0], 0.5)]);
    let found = slanted.lines(Some(RectMm::new(20.0, 20.0, 10.0, 10.0)), 2.0, 10);
    assert!(found.is_empty(), "{found:?}");
}

/// R3-DRAW-07: a chain of 12000 was given as one of 5000, and a dimension
/// line with both marks outside the region not at all.
#[test]
fn a_chain_that_touches_the_region_is_given_whole() {
    for (name, s) in sheets().iter().filter(|(n, _)| n.starts_with("bay15")) {
        for x in [90.0, 120.0, 160.0] {
            let region = Some(RectMm::new(x, 90.0, 5.0, 6.0));
            let found = s.content().find_dimensions(region);
            let want = vec![vec![40.0, 30.0, 50.0]];
            if x > 95.0 {
                let got = sorted(found.chains.iter().map(lengths));
                assert_eq!(got, want, "{name} at {x}");
            } else {
                assert!(found.chains.is_empty(), "{name}: {found:?}");
            }
            assert!(!found.truncated);
        }
    }
}

/// A crop round any dimension gives its chain as the whole sheet does, also
/// where only a line outside the crop tells what its marks are.
#[test]
fn every_chain_is_the_same_in_a_crop() {
    let styles = every_style().into_iter().step_by(7);
    for (name, s) in sheets().into_iter().chain(styles) {
        let c = s.content();
        for chain in c.dimensions(None) {
            for d in &chain.dimensions {
                let crop = RectMm::new(d.mid[0] - 0.5, d.mid[1] - 0.5, 1.0, 1.0);
                let found = c.find_dimensions(Some(crop));
                assert!(found.chains.contains(&chain), "{name}: {chain:?} {found:?}");
            }
        }
    }
}

/// R3-DRAW-06: the list was cut without a word.
#[test]
fn the_lines_left_out_are_counted() {
    let all = (0..30).map(|i| line([10.0 * i as f64, 0.0], [10.0 * i as f64, 50.0], 0.18));
    let c = drawn(all.collect());
    let found = c.find_lines(None, 2.0, 20, &[]);
    assert_eq!((found.lines.len(), found.total), (20, 30));
    assert_eq!(c.find_lines(None, 60.0, 20, &[]).total, 0);
}

/// R3-DRAW-09 and 10: where the reader cannot know whether a line divides a
/// dimension, the chain says where.
#[test]
fn a_line_that_may_divide_a_dimension_is_named() {
    let chain = |more: Segment| {
        let mut all = vec![line([100.0, 90.0], [220.0, 90.0], 0.18)];
        all.extend([100.0, 220.0].map(|x| line([x, 99.0], [x, 88.5], 0.18)));
        all.push(more);
        drawn(all).dimensions(None)
    };
    let named = |more: Segment| {
        let found = chain(more);
        assert_eq!(found.len(), 1, "{found:?}");
        (found[0].dimensions.len(), found[0].possible_marks.clone())
    };
    // An extension line from a wall set back, in the same pen: a mark.
    let long = |top: f64, pen: f64| line([165.0, 140.0], [165.0, top], pen);
    assert_eq!(named(long(88.5, 0.18)), (2, vec![]));
    // In another pen, or ending otherwise.
    assert_eq!(named(long(88.5, 0.35)), (1, vec![[165.0, 90.0]]));
    assert_eq!(named(long(90.0, 0.18)), (1, vec![[165.0, 90.0]]));
    // A short one that ends on the line, where the others cross it.
    let short = line([165.0, 99.0], [165.0, 90.0], 0.18);
    assert_eq!(named(short), (1, vec![[165.0, 90.0]]));
    // What crosses it with both ends far off passes.
    assert_eq!(named(long(40.0, 0.18)), (1, vec![]));
    // Neither do strokes of its text.
    let text = line([165.0, 90.0], [165.0, 87.5], 0.18);
    assert_eq!(named(text), (1, vec![]));
}

/// A4 in points of 1/72 inch, with `page` in the page's dictionary.
fn a4(content: &str, page: &str) -> Vec<u8> {
    let stream = format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    );
    let objs = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        &format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] {page} /Contents 4 0 R /Resources << >> >>"
        ),
        &stream,
    ];
    let (mut out, mut table) = (b"%PDF-1.6\n".to_vec(), String::new());
    for (i, o) in objs.iter().enumerate() {
        table += &format!("{:010} 00000 n \n", out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
    }
    let xref = out.len();
    let end = format!(
        "xref\n0 5\n0000000000 65535 f \n{table}trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.extend(end.as_bytes());
    out
}

/// R3-DRAW-16: a large sheet whose unit is more than a point was read at a
/// part of its size.
#[test]
fn the_unit_of_a_page_counts() {
    let read = |page: &str| {
        let d = Drawing::open(a4("72 72 m 288 72 l S", page)).expect("a pdf");
        let info = d.page_info(0).expect("a page");
        let length = d.content(0).expect("lines").segments[0].length();
        let whole = d.render(0, None, None, 800, Turn::None, None);
        let whole = whole.expect("an image");
        let corner = whole.sheet_point(whole.width.into(), whole.height.into());
        assert!((corner[0] - info.width_mm).abs() < 1.0, "{corner:?}");
        (info.paper, round(length, 2))
    };
    assert_eq!(read(""), (Some("A4".into()), 76.2));
    assert_eq!(read("/UserUnit 2"), (Some("A2".into()), 152.4));
    for no_unit in ["/UserUnit 0", "/UserUnit -3", "/UserUnit (x)"] {
        assert_eq!(read(no_unit), (Some("A4".into()), 76.2), "{no_unit}");
    }
}

/// The picture of a page with a unit shows what the lines say.
#[test]
fn a_crop_of_a_page_with_a_unit_shows_its_lines() {
    let content = "5 w 72 770 m 288 770 l S";
    let ink = |page: &str, k: f64| {
        let d = Drawing::open(a4(content, page)).expect("a pdf");
        let y = (842.0 - 770.0) * MM_PER_PT * k;
        let on = RectMm::new(40.0 * k, y - 5.0 * k, 40.0 * k, 10.0 * k);
        let off = RectMm::new(40.0 * k, y + 20.0 * k, 40.0 * k, 10.0 * k);
        [on, off].map(|r| {
            let image = d.render(0, Some(r), None, 400, Turn::None, None);
            image.expect("an image").png.len()
        })
    };
    let [on, off] = ink("", 1.0);
    assert!(on > off, "{on} {off}");
    assert_eq!(ink("/UserUnit 2", 2.0), [on, off]);
}

/// R3-DRAW-17: the step asked for was answered, not the one drawn.
#[test]
fn the_grid_step_told_is_the_one_drawn() {
    let d = Drawing::open(a4("", "")).expect("a pdf");
    let step = |asked: Option<f64>| {
        let crop = Some(RectMm::new(50.0, 50.0, 50.0, 50.0));
        let r = d.render(0, crop, None, 1000, Turn::None, asked);
        r.expect("an image").grid_mm
    };
    assert_eq!(step(Some(0.01)), Some(0.4));
    assert_eq!(step(Some(5.0)), Some(5.0));
    assert_eq!(step(None), None);
}

/// R3-DRAW-13: it said that page 0 does not exist.
#[test]
fn a_file_cut_before_its_first_page_is_told() {
    let whole = a4("72 72 m 288 72 l S", "");
    let page = whole.windows(6).position(|w| w == b"/Kids ").expect("kids");
    let e = Drawing::open(whole[..page].to_vec()).expect_err("no page");
    assert!(matches!(e, DrawingError::CutOff), "{e}");
    assert!(e.to_string().contains("ask the user for the whole file"));
}

/// A dimension beside `lines` long parallel lines, each crossed by `strokes`
/// short ones of every direction and length.
fn fan(lines: usize, strokes: usize) -> PageContent {
    let mut all = vec![line([100.0, 90.0], [220.0, 90.0], 0.18)];
    all.extend([100.0, 150.0, 220.0].map(|x| line([x, 99.0], [x, 88.5], 0.18)));
    for i in 0..lines {
        let y = 300.0 + 0.1 * i as f64;
        all.push(line([250.0, y], [830.0, y], 0.13));
    }
    // Multiples of irrational numbers never repeat and fill their range.
    let part = |i: usize, k: f64| (i as f64 * k).fract();
    for i in 0..strokes {
        let x = 250.0 + 580.0 * part(i, 0.618_033_988_7);
        let (s, c) = (0.6 + 1.9 * part(i, 0.414_213_562_4)).sin_cos();
        let half = 1.5 + 10.5 * part(i, 0.732_050_807_6);
        let y = 300.0 + 0.05 * lines as f64;
        let (from, to) = ([x - half * c, y - half * s], [x + half * c, y + half * s]);
        all.push(line(from, to, 0.13));
    }
    drawn(all)
}

/// The same dimension beside a grid of `n` long lines.
fn grid(n: usize) -> PageContent {
    let mut all = fan(0, 0).segments;
    for i in 0..n / 2 {
        let k = i as f64 / (n / 2) as f64;
        let (x, y) = (250.0 + 580.0 * k, 10.0 + 570.0 * k);
        all.push(line([250.0, y], [830.0, y], 0.13));
        all.push(line([x, 10.0], [x, 580.0], 0.13));
    }
    drawn(all)
}

/// Every mark was compared with every kind of mark: a minute for the first
/// sheet in a debug build, where it takes 8 s now.
#[test]
fn thousands_of_strokes_over_long_lines_are_read_in_time() {
    for (what, c) in [("fan", fan(20, 5000)), ("grid", grid(20_000))] {
        let start = std::time::Instant::now();
        let found = c.find_dimensions(None);
        let took = start.elapsed().as_secs_f64();
        assert!(took < 40.0, "{what}: {took:.0} s");
        let the_dimension = |k: &DimensionChain| lengths(k) == [50.0, 70.0];
        assert!(found.chains.iter().any(the_dimension), "{what}");
    }
}

/// Whatever is taken for a dash, a pattern or a side of a box: no chain that
/// the plainest reading finds is lost or shortened.
#[test]
fn no_chain_of_the_plain_reading_is_lost() {
    let all = sheets().into_iter().chain(verified_sheets());
    let all: Vec<_> = all.chain(every_style().into_iter().step_by(5)).collect();
    let (mut lost, mut left_out) = (Vec::new(), 0);
    for (name, s) in all {
        let c = s.content();
        let listed = c.dimensions(None);
        for (plain, may_go) in c.plain_chains() {
            let on = |k: &DimensionChain| {
                let line = Segment {
                    a: k.from,
                    b: k.to,
                    width: 0.0,
                    dashed: false,
                };
                [plain.from, plain.to]
                    .iter()
                    .all(|&p| seg_point_dist(&line, p) < 0.5)
            };
            let covered = listed.iter().any(on);
            left_out += usize::from(!covered && may_go);
            if !covered && !may_go {
                lost.push(format!("{name}: {plain:?}"));
            }
        }
    }
    assert!(lost.is_empty(), "{}: {}", lost.len(), lost.join("\n"));
    assert!(left_out > 0, "what may be left out is on these sheets");
}

/// Two spans of 2500 with one number 5 000 between their outer marks are one
/// dimension, and the number of each keeps them two.
#[test]
fn a_written_number_decides_between_two_readings() {
    let sheet = |numbers: &[(&str, f64)]| {
        let mut all = vec![line([100.0, 90.0], [220.0, 90.0], 0.18)];
        // The line at 125 is one of the plan, drawn as the marks are.
        all.extend([100.0, 125.0, 150.0, 220.0].map(|x| line([x, 99.0], [x, 88.5], 0.18)));
        let text = |&(t, mid): &(&str, f64)| {
            let run = 2.0 * (t.len() - 1) as f64;
            let at = mid - run / 2.0 - 1.0;
            TextItem {
                text: t.into(),
                at: [at, 89.0],
                size: 2.5,
                angle_deg: 0.0,
                end: [at + run, 89.0],
            }
        };
        PageContent {
            segments: all,
            numbers: numbers.iter().map(text).collect(),
            ..Default::default()
        }
    };
    let spans = |numbers: &[(&str, f64)]| read(&sheet(numbers));
    assert_eq!(spans(&[]), [[25.0, 25.0, 70.0]]);
    assert_eq!(spans(&[("5 000", 125.0), ("7 000", 185.0)]), [[50.0, 70.0]]);
    let each = [("2500", 112.5), ("2500", 137.5), ("7000", 185.0)];
    assert_eq!(spans(&each), [[25.0, 25.0, 70.0]]);
    // A number that fits no pair of marks changes nothing.
    assert_eq!(
        spans(&[("3100", 125.0), ("7000", 185.0)]),
        [[25.0, 25.0, 70.0]]
    );
}

/// What is wrong with a sheet whose dimensions all have their numbers: each
/// is read, none is said to be without a number, and nothing else is without
/// a flag.
fn untold(name: &str, s: &Sheet, c: &PageContent) -> Option<String> {
    let found = c.dimensions(None);
    let sure = found.iter().filter(|c| !c.no_text);
    let (got, want) = (sorted(sure.map(lengths)), sorted(s.written.clone()));
    (got != want).then(|| format!("{name}\n  drawn {want:?}\n  read  {got:?}"))
}

/// Column axes through the chains, numbers as near to the next line as to
/// their own, extension lines that end on the outermost of a stack, ribs and
/// the labels of roof windows.
#[test]
fn chains_that_only_their_numbers_tell_are_read() {
    let mut wrong = Vec::new();
    for (name, s) in told_sheets() {
        let c = s.content();
        wrong.extend(untold(&name, &s, &c));
        for deg in [1.0, 20.0, 90.0, 180.0] {
            let c = turned_round(&c, deg, false);
            wrong.extend(untold(&name, &s, &c).map(|w| format!("{deg} {w}")));
        }
    }
    assert!(wrong.is_empty(), "{}: {}", wrong.len(), wrong.join("\n"));
}

/// Whatever pens, axes, distances, text heights and sides a sheet has: every
/// chain with its numbers is read.
#[test]
fn every_chain_with_its_numbers_is_read() {
    let mut wrong = Vec::new();
    for (i, (name, s)) in random_sheets(400).into_iter().enumerate() {
        let c = turned_round(&s.content(), [0.0, 0.0, 90.0, 20.0][i % 4], false);
        wrong.extend(untold(&name, &s, &c));
    }
    assert!(wrong.is_empty(), "{}: {}", wrong.len(), wrong.join("\n"));
}

/// The ribs of a roof have no number, also where no chain of the sheet has
/// one; a page number and the like do not say that.
#[test]
fn a_page_with_numbers_tells_lines_without_one() {
    let ribs = |numbers: &[&str]| {
        let mut s = drawn(
            (0..12)
                .map(|i| {
                    let x = 100.0 + 6.0 * f64::from(i);
                    line([x, 100.0], [x, 124.0], 0.18)
                })
                .collect(),
        );
        for y in [100.0, 124.0] {
            s.segments.push(line([90.0, y], [180.0, y], 0.13));
        }
        s.numbers = (numbers.iter().enumerate())
            .map(|(i, t)| TextItem {
                text: (*t).into(),
                at: [300.0, 20.0 * i as f64],
                size: 2.5,
                angle_deg: 0.0,
                end: [306.0, 20.0 * i as f64],
            })
            .collect();
        s.find_dimensions(None)
    };
    for (numbers, no_text) in [
        (&["1", "2", "7", "2027"][..], false),
        (&["12000", "5000", "7000"][..], true),
    ] {
        let found = ribs(numbers);
        assert!(!found.chains.is_empty() && !found.numbers, "{found:?}");
        assert!(
            found.chains.iter().all(|c| c.no_text == no_text),
            "{found:?}"
        );
    }
}

/// `1e9` is no number of PDF: the page was not read at all ("it has no
/// pages").
#[test]
fn a_unit_that_is_no_number_counts_as_one() {
    for unit in ["1e9", "abc", "--2", "1.2.3"] {
        let d = Drawing::open(a4("72 72 m 288 72 l S", &format!("/UserUnit {unit}")));
        let info = d.expect("a pdf").page_info(0).expect("a page");
        assert_eq!(info.paper.as_deref(), Some("A4"), "{unit}");
    }
}

/// Lines that are marked as a dimension is, but have no number while others
/// have one, come last and say so.
#[test]
fn a_chain_without_a_number_comes_last_and_says_so() {
    let all = verified_sheets();
    let named = |n: &str| all.iter().find(|s| s.0 == n).expect("a sheet").1.content();
    let found = named("k_over1").find_dimensions(None);
    assert!(found.numbers);
    let no_text: Vec<bool> = found.chains.iter().map(|c| c.no_text).collect();
    assert_eq!(no_text, [false, false, true, true]);
    let found = named("k_over1 without numbers").find_dimensions(None);
    assert!(!found.numbers && found.chains.iter().all(|c| !c.no_text));
}

/// A long extension line that runs over by more than 3 mm is no mark, but the
/// place is named.
#[test]
fn a_long_mark_that_runs_far_over_is_named() {
    for (over, want) in [(2.9, 2), (3.2, 1), (9.5, 1)] {
        let mut all = vec![line([100.0, 90.0], [220.0, 90.0], 0.18)];
        all.extend([100.0, 220.0].map(|x| line([x, 99.0], [x, 90.0 - over], 0.18)));
        all.push(line([165.0, 120.0], [165.0, 90.0 - over], 0.18));
        let found = drawn(all).dimensions(None);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].dimensions.len(), want, "{over}");
        let named: &[[f64; 2]] = if want == 1 { &[[165.0, 90.0]] } else { &[] };
        assert_eq!(found[0].possible_marks, named, "{over}");
    }
}

/// A unit no sheet has was believed: a page of 0.0 x 0.0 mm.
#[test]
fn a_unit_no_sheet_has_counts_as_one() {
    for unit in ["0.0000000001", "0.009", "1001", "1000000000"] {
        let d = Drawing::open(a4("72 72 m 288 72 l S", &format!("/UserUnit {unit}")));
        let info = d.expect("a pdf").page_info(0).expect("a page");
        assert_eq!(info.paper.as_deref(), Some("A4"), "{unit}");
    }
}

/// "page 0 does not exist (the drawing has 0 pages)" for a whole file.
#[test]
fn a_file_without_pages_says_so() {
    let whole = String::from_utf8(a4("", "")).expect("text");
    // Of the same length, so that the table of the file stays right.
    let none = whole.replace("/Kids [3 0 R] /Count 1", "/Kids [     ] /Count 0");
    let none = none.replace("/Type /Page /Parent", "/Type /Nope /Parent");
    let e = Drawing::open(none.into_bytes()).expect_err("no page");
    assert!(matches!(e, DrawingError::NoPages), "{e}");
    assert!(e.to_string().ends_with("it has no pages"), "{e}");
}

/// Extension lines from both sides end on one line: those of the other side
/// are named, and with its numbers the chain is whole.
#[test]
fn marks_from_the_other_side_are_named_and_numbers_add_them() {
    let drawn = |numbers: bool| {
        let mut all = vec![line([100.0, 145.0], [230.0, 145.0], 0.18)];
        all.extend([100.0, 150.0].map(|x| line([x, 131.0], [x, 145.0], 0.18)));
        all.extend([170.0, 230.0].map(|x| line([x, 159.0], [x, 145.0], 0.18)));
        let number = |(text, mid): (&str, f64)| TextItem {
            text: text.into(),
            at: [mid - 4.0, 144.0],
            size: 2.5,
            angle_deg: 0.0,
            end: [mid + 2.0, 144.0],
        };
        let all_numbers = [("5000", 125.0), ("2000", 160.0), ("6000", 200.0)];
        PageContent {
            segments: all,
            numbers: if numbers {
                all_numbers.map(number).to_vec()
            } else {
                Vec::new()
            },
            ..Default::default()
        }
    };
    let found = drawn(false).dimensions(None);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        (found[0].dimensions.len(), found[0].possible_marks.len()),
        (1, 2)
    );
    let found = drawn(true).dimensions(None);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(lengths(&found[0]), [50.0, 20.0, 60.0]);
    assert!(found[0].possible_marks.is_empty(), "{found:?}");
}

/// A number lies as close to the line of its neighbour: it is of the chain it
/// lies over.
#[test]
fn a_number_is_of_the_dimension_it_lies_over() {
    let mut s = PageContent::default();
    for (from, to, text) in [
        (64.0, 82.0, "1800"),
        (84.0, 95.0, "1100"),
        (97.0, 118.0, "2100"),
    ] {
        s.segments.push(line([from, 90.0], [to, 90.0], 0.18));
        (s.segments).extend([from, to].map(|x| line([x, 99.0], [x, 88.5], 0.18)));
        let mid = (from + to) / 2.0;
        s.numbers.push(TextItem {
            text: text.into(),
            at: [mid - 4.0, 89.0],
            size: 2.5,
            angle_deg: 0.0,
            end: [mid + 2.0, 89.0],
        });
    }
    let found = s.dimensions(None);
    assert_eq!(found.len(), 3);
    assert!(found.iter().all(|c| !c.no_text), "{found:?}");
}

/// A level text 2.5 mm high whose middle is at `x`, on the line at `y`.
fn text(t: &str, x: f64, y: f64) -> TextItem {
    let run = 2.0 * (t.chars().count() - 1) as f64;
    let from = x - run / 2.0 - 1.0;
    TextItem {
        text: t.into(),
        at: [from, y],
        size: 2.5,
        angle_deg: 0.0,
        end: [from + run, y],
    }
}

/// Adds a chain 1:100 over a wall at y 100 with the numbers `told`, its
/// extension lines 1.5 mm over its line.
fn add_chain(c: &mut PageContent, marks: &[f64], y: f64, told: &[&str]) {
    let (first, last) = (marks[0], marks[marks.len() - 1]);
    c.segments.push(line([first, y], [last, y], 0.18));
    (c.segments).extend(marks.iter().map(|&x| line([x, 99.0], [x, y - 1.5], 0.18)));
    let mids = marks.windows(2).map(|w| (w[0] + w[1]) / 2.0);
    let texts = told.iter().zip(mids).filter(|(t, _)| !t.is_empty());
    c.numbers.extend(texts.map(|(t, x)| text(t, x, y - 1.0)));
}

/// A plan 1:100 with two chains, and its walls at 100.
fn small_plan() -> PageContent {
    let mut c = PageContent::default();
    add_chain(&mut c, &[100.0, 220.0], 73.0, &["12000"]);
    let parts = [100.0, 140.0, 180.0, 220.0];
    add_chain(&mut c, &parts, 82.0, &["4000", "4000", "4000"]);
    c
}

/// A table at (`x`, `y`) with columns `cols` wide and rows `row` high.
fn add_table(c: &mut PageContent, [x, y]: [f64; 2], cols: &[f64], row: f64, cells: &[&[&str]]) {
    let ends = |from: f64, steps: &mut dyn Iterator<Item = f64>| -> Vec<f64> {
        let mut all = vec![from];
        all.extend(steps.scan(from, |at, s| {
            *at += s;
            Some(*at)
        }));
        all
    };
    let xs = ends(x, &mut cols.iter().copied());
    let ys = ends(y, &mut cells.iter().map(|_| row));
    let (right, low) = (xs[xs.len() - 1], ys[ys.len() - 1]);
    (c.segments).extend(ys.iter().map(|&y| line([x, y], [right, y], 0.25)));
    (c.segments).extend(xs.iter().map(|&x| line([x, y], [x, low], 0.25)));
    for (r, cells) in cells.iter().enumerate() {
        for (w, t) in xs.windows(2).zip(*cells) {
            (c.numbers).push(text(t, (w[0] + w[1]) / 2.0, ys[r + 1] - 1.5));
        }
    }
}

/// A window schedule: 1200 in a column 12 mm wide and 900 in one of 18 mm are
/// as long as their cells at 1:100 and 1:50. A title block, a timber list.
fn tables() -> [(&'static str, PageContent); 3] {
    let none = PageContent::default;
    let mut windows = none();
    let rows: [&[&str]; 6] = [
        &["O1", "1200", "1500", "2", "1,80"],
        &["O2", "900", "1200", "4", "1,08"],
        &["O3", "1200", "1200", "1", "1,44"],
        &["O4", "600", "900", "2", "0,54"],
        &["O5", "1500", "1500", "3", "2,25"],
        &["O6", "1200", "750", "1", "0,90"],
    ];
    add_table(
        &mut windows,
        [300.0, 60.0],
        &[10.0, 12.0, 18.0, 8.0, 15.0],
        6.0,
        &rows,
    );
    let mut title = none();
    let rows: [&[&str]; 4] = [
        &["TERRAN", "2026", "1:50"],
        &["Strecha", "4500", "A3"],
        &["02", "06/2026", "1500"],
        &["Vykres", "3000", "7"],
    ];
    add_table(&mut title, [300.0, 200.0], &[30.0, 45.0, 15.0], 5.0, &rows);
    let mut timber = none();
    let rows: [&[&str]; 5] = [
        &["1", "80/160", "2500", "12"],
        &["2", "100/200", "4150", "8"],
        &["3", "120/120", "2500", "4"],
        &["4", "60/140", "3350", "22"],
        &["5", "80/200", "6400", "2"],
    ];
    add_table(
        &mut timber,
        [300.0, 60.0],
        &[12.0, 20.0, 25.0, 12.0],
        7.0,
        &rows,
    );
    [("windows", windows), ("title", title), ("timber", timber)]
}

/// The rules of a table became chains by the numbers in its cells, as the
/// dimensions of a sheet without one.
#[test]
fn a_table_is_no_dimension() {
    for (name, table) in tables() {
        for deg in [0.0, 90.0] {
            let c = turned_round(&table, deg, false);
            let found = c.find_dimensions(None);
            let sure: Vec<_> = (found.chains.iter()).filter(|c| !c.no_text).collect();
            assert!(sure.is_empty(), "{name} alone, {deg}: {sure:?}");
        }
        let mut c = small_plan();
        c.segments.extend(table.segments);
        c.numbers.extend(table.numbers);
        for deg in [0.0, 90.0] {
            let c = turned_round(&c, deg, false);
            let found = c.find_dimensions(None);
            let sure = found.chains.iter().filter(|c| !c.no_text);
            let got = sorted(sure.map(lengths));
            let want = sorted([vec![120.0], vec![40.0; 3]]);
            assert_eq!(got, want, "{name} beside a plan, {deg}");
            assert!(found.chains.iter().all(|c| !c.by_numbers), "{name}");
        }
    }
    let [(_, windows), ..] = tables();
    let found = windows.find_dimensions(None);
    assert!(
        found.chains.is_empty() && found.table_lines > 0,
        "{found:?}"
    );
}

/// A page whose texts are no lengths: the rules with marks of their own say
/// that nothing tells them.
#[test]
fn the_rules_of_a_table_without_numbers_are_in_doubt() {
    let mut c = PageContent::default();
    let rows: [&[&str]; 4] = [&["Strecha", "TERRAN", "A3"]; 4];
    add_table(&mut c, [300.0, 60.0], &[12.0, 15.0, 35.0], 5.0, &rows);
    let found = c.find_dimensions(None);
    assert!(!found.chains.is_empty());
    assert!(found.chains.iter().all(|c| c.no_text), "{found:?}");
}

/// Lines that only their numbers tell say so, and the others do not.
#[test]
fn a_chain_read_from_its_numbers_says_so() {
    let mut c = small_plan();
    // Its marks are 30 mm long and more: no marks by themselves.
    c.segments.push(line([60.0, 180.0], [60.0, 260.0], 0.18));
    (c.segments).extend([180.0, 230.0, 260.0].map(|y| line([20.0, y], [140.0, y], 0.13)));
    let upright = |t: &str, y: f64| TextItem {
        text: t.into(),
        at: [59.0, y + 4.0],
        size: 2.5,
        angle_deg: -90.0,
        end: [59.0, y - 2.0],
    };
    c.numbers
        .extend([upright("5000", 205.0), upright("3000", 245.0)]);
    let found = c.dimensions(None);
    let told: Vec<_> = (found.iter().filter(|c| c.by_numbers))
        .map(lengths)
        .collect();
    assert_eq!(sorted(told), [[30.0, 50.0]], "{found:?}");
    assert_eq!(
        found.iter().filter(|c| !c.by_numbers && !c.no_text).count(),
        2
    );
}

/// One number is no scale: a line between two others with a number that
/// happens to fit is no dimension.
#[test]
fn two_numbers_tell_no_chain_on_a_sheet_without_one() {
    let mut c = PageContent::default();
    for y in [60.0, 120.0] {
        c.segments.push(line([60.0, y], [110.0, y], 0.18));
        (c.segments).extend([60.0, 110.0].map(|x| line([x, y - 26.0], [x, y + 26.0], 0.13)));
        c.numbers.push(text("5000", 85.0, y - 1.0));
    }
    let found = c.dimensions(None);
    assert!(found.iter().all(|c| !c.by_numbers), "{found:?}");
}

/// A dimension without its number, with another one or with a word: the
/// extension line of the next chain that crosses it does not divide it.
#[test]
fn a_dimension_without_its_number_stays_whole() {
    for number in ["", "4350", "EQ", "4000"] {
        for cut in [150.0, 165.0, 175.5] {
            let mut c = PageContent::default();
            let inner = [100.0, 145.0, 185.0, 220.0];
            add_chain(&mut c, &inner, 80.0, &["4500", number, "3500"]);
            let outer = [cut - 100.0, 220.0 - cut].map(|v| format!("{:.0}", v * 100.0));
            let outer = [outer[0].as_str(), outer[1].as_str()];
            // Its extension line is too long for a mark of the inner chain.
            add_chain(&mut c, &[100.0, cut, 220.0], 72.0, &outer);
            for (marks, y) in [(&inner[..], 80.0), (&[100.0, cut, 220.0], 72.0)] {
                let slash = |&x: &f64| line([x - 1.1, y + 1.1], [x + 1.1, y - 1.1], 0.25);
                c.segments.extend(marks.iter().map(slash));
            }
            let found = c.dimensions(None);
            let got = sorted(found.iter().map(lengths));
            let want = sorted([vec![45.0, 40.0, 35.0], vec![cut - 100.0, 220.0 - cut]]);
            assert_eq!(got, want, "{number:?} cut at {cut}: {found:?}");
            let whole = found.iter().find(|c| c.dimensions.len() == 3);
            let named = &whole.expect("the inner one").possible_marks;
            if number != "4000" {
                assert_eq!(named.len(), 1, "{number:?} at {cut}: {found:?}");
            }
        }
    }
}

/// A number that fits one half of a dimension does not divide it: the other
/// half has none.
#[test]
fn a_number_for_one_part_divides_no_dimension() {
    let drawn = |more: &[(&str, f64)]| {
        let mut c = PageContent::default();
        add_chain(
            &mut c,
            &[100.0, 145.0, 185.0, 220.0],
            80.0,
            &["4500", "", "3500"],
        );
        // A line of the plan that is no mark by itself.
        c.segments.push(line([165.0, 60.0], [165.0, 140.0], 0.13));
        c.numbers
            .extend(more.iter().map(|(t, x)| text(t, *x, 79.0)));
        c.dimensions(None)
    };
    let found = drawn(&[("2000", 155.0)]);
    assert_eq!(sorted(found.iter().map(lengths)), [[35.0, 40.0, 45.0]]);
    assert_eq!(found[0].possible_marks, [[165.0, 80.0]], "{found:?}");
    let found = drawn(&[("2000", 155.0), ("2000", 175.0)]);
    assert_eq!(
        sorted(found.iter().map(lengths)),
        [[35.0, 20.0, 20.0, 45.0]]
    );
    assert!(found[0].possible_marks.is_empty(), "{found:?}");
}

/// A chain with slashes, whose extension lines end on it.
fn add_slashed(c: &mut PageContent, marks: &[f64], y: f64) {
    let (first, last) = (marks[0], marks[marks.len() - 1]);
    (c.segments).push(line([first - 1.5, y], [last + 1.5, y], 0.18));
    for w in marks.windows(2) {
        let number = format!("{:.0}", (w[1] - w[0]) * 100.0);
        // 10 pt Helvetica.
        let run = 1.985 * (number.len() - 1) as f64;
        let from = (w[0] + w[1] - run) / 2.0 - 1.0;
        c.numbers.push(TextItem {
            text: number,
            at: [from, y - 1.0],
            size: 3.57,
            angle_deg: 0.0,
            end: [from + run, y - 1.0],
        });
    }
    for &x in marks {
        c.segments.push(line([x, 99.0], [x, y], 0.18));
        (c.segments).push(line([x - 1.2, y + 1.2], [x + 1.2, y - 1.2], 0.35));
    }
}

/// A dimension as long as the chains are apart: its number went to the piece
/// of the extension line between two chains, and the chain lost a mm to a
/// mark of the outer one.
#[test]
fn a_short_dimension_keeps_its_length() {
    for apart in [5.0, 6.0, 7.0, 8.0] {
        for short in [apart, apart + 1.0] {
            let mut c = PageContent::default();
            add_slashed(&mut c, &[100.0, 150.0, 150.0 + short, 220.0], 80.0);
            add_slashed(&mut c, &[100.0, 150.0, 220.0], 80.0 - apart);
            let beside = 149.0 + short;
            add_slashed(&mut c, &[100.0, beside, 220.0], 80.0 - 2.0 * apart);
            for deg in [0.0, 90.0] {
                let found = turned_round(&c, deg, false).dimensions(None);
                let got = sorted(found.iter().map(lengths));
                let want = [
                    vec![50.0, short, 70.0 - short],
                    vec![50.0, 70.0],
                    vec![beside - 100.0, 220.0 - beside],
                ];
                assert_eq!(got, sorted(want), "{apart} {short} {deg}: {found:?}");
            }
        }
    }
}

/// A number is not of the axis it lies beside and is written across, though
/// two chains cut a span of its length off that.
#[test]
fn a_number_written_across_an_axis_is_not_of_it() {
    let mut c = PageContent::default();
    let marks = [210.0, 242.0, 262.0, 270.0];
    let ys = [130.0, 146.0, 226.0, 250.0, 290.0];
    // The axes, dash and dot, through the walls and the chains.
    for (along, from, to) in (marks.iter().map(|x| ([1.0, 0.0], [*x, 60.0], 242.0)))
        .chain(ys.iter().map(|y| ([0.0, -1.0], [340.0, *y], 142.0)))
    {
        let (mut t, mut dash) = (-0.3f64, 25.0);
        while t < to {
            let at = |t: f64| [from[0] + along[1] * t, from[1] + along[0] * t];
            c.segments
                .push(line(at(t.max(0.0)), at((t + dash).min(to)), 0.13));
            t += dash + 3.0;
            dash = 28.0 - dash;
        }
    }
    for (a, b) in [
        ([210.0, 130.0], [270.0, 290.0]),
        ([270.0, 290.0], [210.0, 130.0]),
    ] {
        c.segments.push(line(a, [b[0], a[1]], 0.7));
        c.segments.push(line(a, [a[0], b[1]], 0.7));
    }
    let ends = [130.0, 290.0];
    for (at, off, level) in [
        (&marks[..], 102.0, true),
        (&[210.0, 270.0], 94.0, true),
        (&ys, 298.0, false),
        (&[130.0, 226.0, 290.0], 306.0, false),
        (&ends, 314.0, false),
    ] {
        let p = |t: f64, off: f64| if level { [t, off] } else { [off, t] };
        let (base, over) = if level {
            (128.5, off - 1.0)
        } else {
            (271.5, off + 1.0)
        };
        (c.segments).push(line(p(at[0], off), p(at[at.len() - 1], off), 0.13));
        (c.segments).extend(at.iter().map(|&t| line(p(t, base), p(t, over), 0.13)));
        for w in at.windows(2) {
            let number = format!("{:.0}", (w[1] - w[0]) * 100.0);
            let run = 1.985 * (number.len() - 1) as f64;
            let half = if level {
                run / 2.0 + 1.0
            } else {
                -run / 2.0 - 1.0
            };
            let from = (w[0] + w[1]) / 2.0 - half;
            let to = from + if level { run } else { -run };
            c.numbers.push(TextItem {
                text: number,
                at: p(from, off - 1.0),
                size: 3.57,
                angle_deg: if level { 0.0 } else { -90.0 },
                end: p(to, off - 1.0),
            });
        }
    }
    let found = c.dimensions(None);
    let sure = found.iter().filter(|c| !c.no_text).map(lengths);
    let want = [
        vec![8.0, 20.0, 32.0],
        vec![40.0, 24.0, 80.0, 16.0],
        vec![60.0],
        vec![64.0, 96.0],
        vec![160.0],
    ];
    assert_eq!(sorted(sure), sorted(want), "{found:?}");
}

/// The spans of a chain follow each other from one end to the other and add
/// up to its length, whatever its numbers say.
#[test]
fn the_spans_of_a_chain_add_up_to_its_length() {
    let mut all = told_sheets();
    all.extend(random_sheets(200));
    for (name, s) in all {
        let c = s.content();
        let mut odd = c.clone();
        for (i, t) in odd
            .numbers
            .iter_mut()
            .enumerate()
            .filter(|(i, _)| i % 3 == 0)
        {
            t.text = if i % 2 == 0 {
                "EQ".into()
            } else {
                "4350".into()
            };
        }
        for c in [c, odd] {
            for chain in c.dimensions(None) {
                let d = &chain.dimensions;
                let sum: f64 = d.iter().map(|d| d.sheet_mm).sum();
                let whole = dist(d[0].from, d[d.len() - 1].to);
                assert!(
                    (sum - whole).abs() < 0.01 * d.len() as f64,
                    "{name}: {chain:?}"
                );
                let meet = d.windows(2).all(|w| dist(w[0].to, w[1].from) < 0.01);
                assert!(meet, "{name}: {chain:?}");
            }
        }
    }
}

/// Level numbers 2 mm beside an upright chain are of it.
#[test]
fn level_numbers_beside_an_upright_chain_count() {
    let mut c = PageContent::default();
    let marks = [90.0, 140.0, 152.0, 180.0];
    c.segments.push(line([88.0, 90.0], [88.0, 180.0], 0.18));
    (c.segments).extend(marks.map(|y| line([99.0, y], [86.5, y], 0.18)));
    for (t, y) in [("5000", 115.0), ("1200", 146.0), ("2800", 166.0)] {
        c.numbers.push(text(t, 88.0 - 2.0 - 4.0, y + 1.25));
    }
    let found = c.dimensions(None);
    assert_eq!(sorted(found.iter().map(lengths)), [[28.0, 12.0, 50.0]]);
    assert!(!found[0].no_text, "{found:?}");
}
