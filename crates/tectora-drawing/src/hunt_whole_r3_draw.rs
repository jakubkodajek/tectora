//! Regression tests of the drawing reader from round 3 of the hunt
//! `2026-12-31-whole-mcp`.

use super::*;
use crate::r3_corpus::sheets;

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

fn read(c: &PageContent) -> Vec<Vec<f64>> {
    let chains = c.dimensions(None);
    sorted(
        chains
            .iter()
            .map(|c| c.dimensions.iter().map(|d| d.sheet_mm).collect()),
    )
}

/// R3-DRAW-01 to 05, 09 and 10 and what rounds 1 and 2 fixed: no change of
/// the reader may lose, merge or split a dimension of one of these sheets.
#[test]
fn every_sheet_is_read_as_written() {
    let mut wrong = Vec::new();
    for (name, s) in sheets() {
        let mut want = s.written.clone();
        for h in &s.hidden {
            let at = want.iter().position(|w| w == h).expect("written");
            want.remove(at);
        }
        want.extend(s.also.iter().cloned());
        let want = sorted(want);
        let got = read(&s.content());
        let found = s.content().dimensions(None);
        // Only what is no dimension of the sheet, or closes a box as an eave
        // does with its own, is in doubt.
        let doubt = (found.iter().filter(|c| c.possible_box_side)).count();
        let boxes = usize::from(name.starts_with("slant"));
        if doubt != s.also.len() + boxes || found.iter().any(|c| !c.possible_marks.is_empty()) {
            wrong.push(format!("{name} is in doubt: {found:?}"));
        }
        if got != want {
            wrong.push(format!("{name}\n  drawn {want:?}\n  read  {got:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
