//! Regression tests of the drawing reader from round 2 of the hunt
//! `2026-12-31-whole-mcp`: CODE-001, CODE-002, R2-D3, R2-D4 and R2-D5.

use super::*;

fn line(a: [f64; 2], b: [f64; 2], width: f64) -> Segment {
    Segment {
        a,
        b,
        width,
        dashed: false,
    }
}

fn sheet(segments: Vec<Segment>) -> PageContent {
    PageContent {
        segments,
        ..Default::default()
    }
}

/// The thin pen of the reviewer's sheets.
const P: f64 = 0.18;

/// `n` dimension lines `step` mm apart over a wall. Each has marks at its two
/// ends and at x = 140 that start `below` mm under it and end `above` mm over
/// it; its ends lie `widen` mm further out than those of the line under it.
fn stack(n: usize, step: f64, above: f64, below: f64, widen: f64) -> Vec<Segment> {
    (0..n)
        .flat_map(|i| {
            let (y, out) = (100.0 - step * i as f64, widen * i as f64);
            let (a, b) = (100.0 - out, 200.0 + out);
            let mark = |x: f64| line([x, y - above], [x, y + below], P);
            [line([a, y], [b, y], P), mark(a), mark(140.0), mark(b)]
        })
        .collect()
}

/// Its dashes cross every dimension line of the stack, at x = 170.
fn section_line() -> Vec<Segment> {
    (0..40)
        .map(|i| 40.0 + 2.5 * i as f64)
        .map(|y| line([170.0, y], [170.0, y + 1.5], P))
        .collect()
}

/// The spans of every chain, top to bottom, mm to 0.01.
fn spans(found: &DimensionSearch) -> Vec<Vec<f64>> {
    (found.chains.iter())
        .map(|c| c.dimensions.iter().map(|d| round(d.sheet_mm, 2)).collect())
        .collect()
}

/// CODE-001, sheets B and F: five and more extension lines in a row were
/// taken for the dashes of one line and no chain was left.
#[test]
fn stacked_dimension_lines_with_the_same_ends_keep_their_marks() {
    for (n, step, above, below) in [
        (4, 7.0, 1.0, 3.5),
        (6, 7.0, 1.0, 3.5),
        (5, 6.0, 1.5, 2.5),
        (12, 7.0, 1.0, 3.5),
    ] {
        let found = sheet(stack(n, step, above, below, 0.0)).find_dimensions(None);
        assert_eq!(spans(&found), vec![vec![40.0, 60.0]; n], "{n} lines");
    }
}

/// CODE-001, sheet E: the shared mark was lost, so each chain came as one
/// length.
#[test]
fn stacked_dimension_lines_keep_the_mark_they_share() {
    let want: Vec<Vec<f64>> = (0..5)
        .rev()
        .map(|i| vec![40.0 + 2.0 * i as f64, 60.0 + 2.0 * i as f64])
        .collect();
    assert_eq!(want[0], [48.0, 68.0]);
    let plain = stack(5, 7.0, 1.25, 3.25, 2.0);
    assert_eq!(
        spans(&sheet(plain.clone()).find_dimensions(None)),
        want,
        "sheet E"
    );
    // The wall under the marks goes on in their row.
    let mut wall = plain.clone();
    wall.push(line([140.0, 105.0], [140.0, 125.0], 0.5));
    assert_eq!(spans(&sheet(wall).find_dimensions(None)), want, "a wall");
    // The dashes of a real dashed line still divide none of them.
    let mut dashed = plain;
    dashed.extend(section_line());
    assert_eq!(spans(&sheet(dashed).find_dimensions(None)), want, "dashes");
}

/// CODE-002, sheet A: a plain dimension in the pen of the edge it measures is
/// a closed box as drawn. It is listed and says what it can be.
#[test]
fn a_dimension_that_closes_a_box_is_listed_as_a_possible_box_side() {
    let drawn = |over: f64, edge: f64| {
        sheet(vec![
            line([100.0, 150.0], [200.0, 150.0], edge),
            line([100.0, 150.0], [100.0, 135.0 - over], P),
            line([200.0, 150.0], [200.0, 135.0 - over], P),
            line([100.0, 135.0], [200.0, 135.0], P),
        ])
        .find_dimensions(None)
    };
    let the_line = |found: &DimensionSearch| -> DimensionChain {
        let on = |c: &&DimensionChain| (c.from, c.to) == ([100.0, 135.0], [200.0, 135.0]);
        found.chains.iter().find(on).expect("the dimension").clone()
    };
    let a = drawn(0.0, P);
    assert!(a.chains.iter().all(|c| c.possible_box_side), "{a:?}");
    assert_eq!(the_line(&a).sheet_mm, 100.0);
    assert_eq!(a.box_sides, 0, "none is left out");
    // Sheets A2 and G: no box, so there is no doubt.
    for (over, edge) in [(1.5, P), (0.0, 0.5)] {
        let found = drawn(over, edge);
        assert!(!the_line(&found).possible_box_side, "{found:?}");
    }
}

/// Boxes never take the place of dimensions in a full list.
#[test]
fn dimensions_come_before_the_sides_of_boxes_when_the_list_is_full() {
    let mut all = Vec::new();
    for i in 0..30 {
        for j in 0..10 {
            let (x, y) = (300.0 + 12.0 * i as f64, 10.0 + 12.0 * j as f64);
            let p = [[x, y], [x + 8.0, y], [x + 8.0, y + 6.0], [x, y + 6.0]];
            all.extend((0..4).map(|k| line(p[k], p[(k + 1) % 4], P)));
        }
    }
    all.extend(stack(3, 20.0, 1.0, 3.5, 0.0));
    let found = sheet(all).find_dimensions(None);
    assert!(found.truncated);
    assert_eq!(found.chains.len(), MAX_CHAINS);
    let sure = found.chains.iter().filter(|c| !c.possible_box_side);
    assert_eq!(sure.count(), 3);
}

/// R2-D4: the lines that may be dimensions without marks are counted beside
/// the chains found; the marks of these chains are none of them.
#[test]
fn lines_left_out_are_counted_beside_the_chains_found() {
    let mut drawn = stack(1, 7.0, 1.0, 3.5, 0.0);
    let found = sheet(drawn.clone()).find_dimensions(None);
    assert_eq!((found.chains.len(), found.unlisted_lines), (1, 0));
    // A dimension whose extension lines stop 2 mm short of it.
    drawn.push(line([100.0, 200.0], [200.0, 200.0], P));
    drawn.push(line([100.0, 202.0], [100.0, 205.0], P));
    drawn.push(line([200.0, 202.0], [200.0, 205.0], P));
    let found = sheet(drawn).find_dimensions(None);
    assert_eq!((found.chains.len(), found.unlisted_lines), (1, 1));
}

/// R2-D5: a wall thinner than its dimensions' pen got a chain of its own from
/// the extension lines that start at it.
#[test]
fn a_wall_thinner_than_its_extension_lines_is_no_dimension() {
    let house = |wall: f64, dim: f64| {
        let p = [
            [100.0, 100.0],
            [220.0, 100.0],
            [220.0, 180.0],
            [100.0, 180.0],
        ];
        let mut all: Vec<Segment> = (0..4).map(|i| line(p[i], p[(i + 1) % 4], wall)).collect();
        all.push(line([98.0, 92.0], [222.0, 92.0], dim));
        all.extend([100.0, 140.0, 220.0].map(|x| line([x, 100.0], [x, 90.0], dim)));
        all.push(line([92.0, 98.0], [92.0, 182.0], dim));
        all.extend([100.0, 180.0].map(|y| line([100.0, y], [90.0, y], dim)));
        sheet(all).find_dimensions(None)
    };
    for (wall, dim) in [(0.18, 0.35), (0.7, 0.18)] {
        let found = house(wall, dim);
        assert_eq!(
            spans(&found),
            vec![vec![40.0, 80.0], vec![80.0]],
            "wall {wall}, dimensions {dim}"
        );
    }
    // Extension lines of a wider pen that end on their dimension line and
    // mark no other one still count.
    let mut plain = vec![line([100.0, 92.0], [220.0, 92.0], 0.18)];
    plain.extend([100.0, 220.0].map(|x| line([x, 99.0], [x, 92.0], 0.35)));
    assert_eq!(spans(&sheet(plain).find_dimensions(None)), [[120.0]]);
}

/// R2-D3: a wall and the extension line at its corner drawn with one pen are
/// one line on the sheet; the corner it runs over is told.
#[test]
fn a_line_joined_over_a_corner_names_the_corner() {
    let drawn = |wall: f64, ext: f64| {
        sheet(vec![
            line([100.0, 100.0], [100.0, 180.0], wall),
            line([100.0, 100.0], [220.0, 100.0], wall),
            line([100.0, 180.0], [220.0, 180.0], wall),
            line([100.0, 100.0], [100.0, 90.0], ext),
            line([100.0, 182.0], [100.0, 180.0], ext),
        ])
    };
    let left = |c: &PageContent, dirs: &[f64]| {
        let all = c.joined_lines(None, 50.0, 10, dirs);
        let on = |l: &&JoinedLine| l.line.a[0] == 100.0 && l.line.b[0] == 100.0;
        all.iter().find(on).expect("the left wall").clone()
    };
    for (wall, ext) in [(0.25, 0.25), (0.0, 0.0), (0.7, 0.65)] {
        // The lines across are left out of the list, not out of the drawing.
        for dirs in [&[][..], &[90.0]] {
            let l = left(&drawn(wall, ext), dirs);
            assert!((l.line.length() - 92.0).abs() < 1e-9, "{l:?}");
            let got: Vec<_> = l
                .joined_over
                .iter()
                .map(|p| p.map(|v| round(v, 6)))
                .collect();
            assert_eq!(got, [[100.0, 100.0], [100.0, 180.0]], "{wall}/{ext}");
        }
    }
    let l = left(&drawn(0.7, 0.18), &[]);
    assert_eq!((l.line.length(), l.joined_over.len()), (80.0, 0));
}

/// A line drawn in one piece runs on for sure, and so do pieces that meet
/// where nothing else is drawn.
#[test]
fn a_line_that_surely_runs_on_names_no_point() {
    let across = line([50.0, 0.0], [50.0, 40.0], 0.25);
    let whole = vec![line([0.0, 20.0], [100.0, 20.0], 0.25), across];
    let pieces = vec![
        line([0.0, 20.0], [30.0, 20.0], 0.25),
        line([30.0, 20.0], [100.0, 20.0], 0.25),
        across,
    ];
    for drawn in [whole, pieces] {
        let all = sheet(drawn).joined_lines(None, 2.0, 10, &[]);
        assert_eq!(all[0].line.length(), 100.0);
        assert!(all.iter().all(|l| l.joined_over.is_empty()), "{all:?}");
    }
    // Pieces that lie over one another end where the first of them ends.
    let over = vec![
        line([0.0, 20.0], [55.0, 20.0], 0.25),
        line([50.0, 20.0], [100.0, 20.0], 0.25),
        across,
    ];
    let all = sheet(over).joined_lines(None, 60.0, 10, &[]);
    assert_eq!(all[0].joined_over, [[50.0, 20.0]]);
}
