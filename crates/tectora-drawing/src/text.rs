//! Joining the glyph runs of a PDF's text layer into whole labels.

use hayro::hayro_interpret::font::{Glyph, GlyphRun};
use hayro::hayro_interpret::hayro_cmap::{BfString, WritingMode};
use hayro::kurbo::{Affine, Point};

use crate::{TextItem, round};

/// Glyph space units per em.
const UNITS_PER_EM: f64 = 1000.0;
/// Cap height, em; a text's `size`.
const CAP_HEIGHT_EM: f64 = 0.7;
/// A gap between two glyphs wider than this is a space, in cap heights
/// (0.175 em). The space of a narrow font is 0.23 em wide, kerning and spaced
/// lettering stay under it.
const WORD_GAP: f64 = 0.25;
/// Glyphs that overlap by more than this, in cap heights, have widths in the
/// file that do not fit the text.
const MAX_OVERLAP: f64 = 0.2;

/// The space within a number (`12 000`) is at most this wide, in cap heights
/// (0.42 em); further apart are two numbers.
pub(crate) const NUMBER_GAP: f64 = 0.6;

/// One glyph run as the file writes it: often a single glyph.
#[derive(Clone)]
pub(crate) struct Run {
    item: TextItem,
    /// Where the last glyph ends (its origin and its own advance), mm; `None`
    /// when the font does not tell.
    pen: Option<[f64; 2]>,
    /// The run itself starts or ends with a space.
    space_before: bool,
    space_after: bool,
}

impl Run {
    /// The text of a run; `None` when it has none to show.
    pub(crate) fn read(run: &GlyphRun<'_, '_>, to_sheet: Affine) -> Option<Run> {
        let mut text = String::new();
        for g in run.glyphs() {
            match g.as_unicode() {
                Some(BfString::Char(c)) => text.push(c),
                Some(BfString::String(u)) => text.push_str(&u),
                None => {}
            }
        }
        let shown = text.trim();
        if shown.is_empty() {
            return None;
        }
        let first = run.glyphs().first()?;
        let last = run.glyphs().last()?;
        let t = to_sheet * first.transform();
        let at = t * Point::ZERO;
        let x_dir = t * Point::new(1.0, 0.0) - at;
        let y_dir = t * Point::new(0.0, 1.0) - at;
        let size = y_dir.hypot() * UNITS_PER_EM * CAP_HEIGHT_EM;
        let end_t = to_sheet * last.transform();
        let end = end_t * Point::ZERO;
        let advance = match &**last {
            Glyph::Outline(g) => g.advance_width(),
            Glyph::Type3(g) => g.advance_width(),
        };
        let pen = advance
            .filter(|w| w.is_finite() && *w > 0.0 && run.writing_mode() == WritingMode::Horizontal)
            .map(|w| end_t * Point::new(w as f64, 0.0))
            .map(|p| [p.x, p.y]);
        Some(Run {
            space_before: text.starts_with(char::is_whitespace),
            space_after: text.ends_with(char::is_whitespace),
            item: TextItem {
                text: shown.to_string(),
                at: [round(at.x, 2), round(at.y, 2)],
                size: round(size, 2),
                angle_deg: round(x_dir.y.atan2(x_dir.x).to_degrees(), 1),
                end: [end.x, end.y],
            },
            pen,
        })
    }
}

/// Joins glyph runs that continue one another on the same baseline into
/// one text item. Many CAD exports write every glyph as its own run, so
/// without this a label like `hřeben +11,885` comes out as twelve items.
/// The widths of the glyphs are not known here, so a step clearly wider than
/// a glyph becomes a space; [`crate::Drawing::content`] knows them.
pub fn join_text_runs(items: Vec<TextItem>) -> Vec<TextItem> {
    join(
        items
            .into_iter()
            .map(|item| Run {
                item,
                pen: None,
                space_before: false,
                space_after: false,
            })
            .collect(),
        f64::INFINITY,
    )
}

/// [`join_text_runs`] with a space where the file has one or where the next
/// glyph starts clearly after the end of the last; runs more than `widest` cap
/// heights apart stay apart.
pub(crate) fn join(runs: Vec<Run>, widest: f64) -> Vec<TextItem> {
    let mut out: Vec<Run> = Vec::with_capacity(runs.len());
    for run in runs {
        if let Some(prev) = out.last_mut()
            && let Some(space) = continues(prev, &run, widest)
        {
            if space {
                prev.item.text.push(' ');
            }
            prev.item.text.push_str(&run.item.text);
            prev.item.end = run.item.end;
            prev.pen = run.pen;
            prev.space_after = run.space_after;
            continue;
        }
        out.push(run);
    }
    out.into_iter().map(|r| r.item).collect()
}

/// Whether `run` goes on with the label `prev`, and if so whether a space
/// lies between them.
fn continues(prev: &Run, run: &Run, widest: f64) -> Option<bool> {
    let (p, it) = (&prev.item, &run.item);
    let turn = (it.angle_deg - p.angle_deg).rem_euclid(360.0);
    let size = p.size.max(1e-6);
    if turn.min(360.0 - turn) > 1.0 || !(size * 0.8..=size * 1.25).contains(&it.size) {
        return None;
    }
    let a = p.angle_deg.to_radians();
    let (ux, uy) = (a.cos(), a.sin());
    let from = |o: [f64; 2]| (it.at[0] - o[0], it.at[1] - o[1]);
    let (dx, dy) = from(p.end);
    let step = dx * ux + dy * uy;
    let across = (dx * uy - dy * ux).abs();
    if !(across <= 0.25 * size && step > 0.1 * size && step <= 3.0 * size) {
        return None;
    }
    let gap = prev
        .pen
        .map(from)
        .map(|(gx, gy)| gx * ux + gy * uy)
        .filter(|g| *g >= -MAX_OVERLAP * size);
    if gap.is_some_and(|g| g > widest * size) {
        return None;
    }
    let apart = match gap {
        Some(g) => g > WORD_GAP * size,
        None => {
            // A wide last glyph advances further by itself.
            let wide = p.text.ends_with(['M', 'W', 'm', 'w', '@', '%']);
            step > if wide { 1.45 } else { 1.1 } * size
        }
    };
    Some(apart || prev.space_after || run.space_before)
}
