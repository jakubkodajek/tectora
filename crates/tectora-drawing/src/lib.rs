//! Reading technical drawings (PDF) for the AI drawing-to-roof flow.
//!
//! The drawings TERRAN receives are CAD plots: almost all are vector PDFs,
//! most with their text converted to outlines (so there is no text layer to
//! extract), a few are scans. An AI model reads numbers and meaning well
//! from a sharp crop but cannot measure from pixels, so this crate gives it
//! the two things it lacks:
//!
//! - [`Drawing::render`]: a crop of a page at a chosen resolution, so small
//!   dimension text becomes legible (models downscale whole sheets until the
//!   text is a few pixels high);
//! - [`PageContent`]: the page's vector lines in sheet millimetres, so a read
//!   dimension can be checked against the drawn length and the plot scale can
//!   be derived from the drawing itself ([`PageContent::measure`]).
//!
//! Sheet coordinates are millimetres on the page as it is displayed (after
//! the PDF's own `/Rotate`), origin at the top left corner, x to the right,
//! y down, the same orientation as the rendered image.

use std::fmt;

mod analyze;
mod ending;
mod grid;
mod numbers;
mod overlay;
mod text;

pub use analyze::{Dimension, DimensionChain, DimensionSearch, MAX_CHAINS, Trace};
pub use grid::auto_step as grid_auto_step;
pub use overlay::{MAX_SHAPES as OVERLAY_MAX_SHAPES, Overlay, OverlayFill, OverlayLine};
pub use text::join_text_runs;

use hayro::hayro_interpret::font::GlyphRun;
use hayro::hayro_interpret::hayro_syntax::Pdf;
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
    InterpreterSettings, SoftMask, interpret_page,
};
use hayro::kurbo::{Affine, BezPath, PathEl, Point, Rect, Shape};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources, TargetInit};
use hayro::{RenderCache, RenderSettings, render_into};
use serde::Serialize;

/// Millimetres per PDF point.
pub const MM_PER_PT: f64 = 25.4 / 72.0;
/// Largest PDF accepted, bytes.
pub const MAX_PDF_BYTES: usize = 200 * 1024 * 1024;
/// Largest rendered image edge, pixels.
pub const MAX_RENDER_PX: u32 = 4096;
/// Smallest rendered image edge, pixels (models misread tiny images).
pub const MIN_RENDER_PX: u32 = 200;
/// Highest render resolution, dots per inch.
pub const MAX_DPI: f64 = 1200.0;
/// Longest side of a page and farthest sheet coordinate taken, mm.
pub const MAX_SHEET_MM: f64 = 100_000.0;
/// Pixels between the lines of a grid at least.
const MIN_GRID_PX: f64 = 8.0;
/// Segments kept per page; a dense A0 plot has about 200 000.
const MAX_SEGMENTS: usize = 2_000_000;
/// Filled paths smaller than this (mm, larger bbox side) are glyphs or
/// arrowheads, not drawn lines.
const MIN_FILL_EXTENT_MM: f64 = 8.0;
/// Lines are kept this far beyond the page box, mm, and cut there
/// (`INP-004`). More than the longest mark of a dimension: a longer line that
/// touches the sheet and is cut stays too long to be taken for a mark.
const SHEET_SLACK_MM: f64 = analyze::MARK_MAX_MM + 5.0;

#[derive(Debug, thiserror::Error)]
pub enum DrawingError {
    #[error("not a readable PDF file")]
    NotPdf,
    #[error("the PDF file is larger than {} MB", MAX_PDF_BYTES / 1024 / 1024)]
    TooLarge,
    #[error(
        "not a readable PDF file: it is cut off or damaged before its first page; ask the user for the whole file"
    )]
    CutOff,
    #[error("not a readable PDF file: it has no pages")]
    NoPages,
    #[error("page {0} does not exist (the drawing has {1} pages)")]
    NoPage(usize, usize),
    /// The page's displayed size is no finite size up to [`MAX_SHEET_MM`]
    /// (`INP-004`).
    #[error(
        "page {0} has no usable size: its page box in the PDF is no real sheet (at most {side} m a side)",
        side = MAX_SHEET_MM / 1000.0
    )]
    PageSize(usize),
    #[error("the region lies outside the page")]
    EmptyRegion,
    #[error("cannot encode the image: {0}")]
    Encode(String),
}

/// A rectangle on the sheet, mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct RectMm {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectMm {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    fn intersect(self, o: RectMm) -> Option<RectMm> {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = (self.x + self.width).min(o.x + o.width);
        let y1 = (self.y + self.height).min(o.y + o.height);
        (x1 > x0 && y1 > y0).then(|| RectMm::new(x0, y0, x1 - x0, y1 - y0))
    }

    /// Whether a part of `s` lies in the rectangle.
    fn touches(&self, s: &Segment) -> bool {
        let hi = [self.x + self.width, self.y + self.height];
        clip(s.a, s.b, [self.x, self.y], hi).is_some()
    }

    pub fn contains(&self, p: [f64; 2]) -> bool {
        p[0] >= self.x
            && p[0] <= self.x + self.width
            && p[1] >= self.y
            && p[1] <= self.y + self.height
    }
}

/// Clockwise rotation of a rendered image, to straighten sheets plotted sideways.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub enum Turn {
    #[default]
    None,
    Cw90,
    Cw180,
    Cw270,
}

impl Turn {
    pub fn from_degrees(deg: i64) -> Option<Turn> {
        match deg.rem_euclid(360) {
            0 => Some(Turn::None),
            90 => Some(Turn::Cw90),
            180 => Some(Turn::Cw180),
            270 => Some(Turn::Cw270),
            _ => None,
        }
    }

    pub fn degrees(self) -> u32 {
        match self {
            Turn::None => 0,
            Turn::Cw90 => 90,
            Turn::Cw180 => 180,
            Turn::Cw270 => 270,
        }
    }
}

/// What kind of content a page holds; decides how it can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PageKind {
    /// Vector lines and a text layer: text can be extracted directly.
    VectorWithText,
    /// Vector lines, text drawn as outlines: read text from renders, measure from vectors.
    VectorOutlinedText,
    /// A scan or a picture: read and estimate from renders only.
    Raster,
    /// Nothing recognisable.
    Empty,
}

#[derive(Clone, Debug, Serialize)]
pub struct PageInfo {
    pub index: usize,
    pub width_mm: f64,
    pub height_mm: f64,
    /// The PDF's own `/Rotate`, degrees (already applied to sheet coordinates).
    pub rotate: u32,
    pub kind: PageKind,
    pub segments: usize,
    pub text_items: usize,
    pub images: usize,
    /// ISO paper size name when the page matches one (either orientation).
    pub paper: Option<String>,
    /// The file ends before its end: see [`Drawing::is_truncated`]. Written
    /// only when it is so.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub file_truncated: bool,
}

/// Direction tolerance of [`PageContent::lines_along`], degrees.
pub const DIRECTION_TOL_DEG: f64 = 1.0;

/// A straight line on the sheet, mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Segment {
    pub a: [f64; 2],
    pub b: [f64; 2],
    /// Stroke width, mm (0 for edges of filled shapes).
    pub width: f64,
    pub dashed: bool,
}

impl Segment {
    pub fn length(&self) -> f64 {
        dist(self.a, self.b)
    }

    /// Direction angle in degrees, 0..180 (sheet orientation, y down).
    pub fn angle_deg(&self) -> f64 {
        let a = (self.b[1] - self.a[1])
            .atan2(self.b[0] - self.a[0])
            .to_degrees();
        a.rem_euclid(180.0)
    }
}

/// A line of [`PageContent::joined_lines`].
#[derive(Clone, Debug, PartialEq)]
pub struct JoinedLine {
    pub line: Segment,
    /// Where one of its pieces ends at a line of the same pen in another
    /// direction: a corner, where the line may really end and another one
    /// (the extension line of a dimension) go on.
    pub joined_over: Vec<[f64; 2]>,
}

/// What [`PageContent::find_lines`] found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineSearch {
    /// The longest lines, as many as were asked for.
    pub lines: Vec<JoinedLine>,
    /// How many there are.
    pub total: usize,
}

/// A piece of real text of the PDF's text layer.
#[derive(Clone, Debug, Serialize)]
pub struct TextItem {
    pub text: String,
    /// Position of the first glyph's origin, mm.
    pub at: [f64; 2],
    /// Approximate glyph height, mm.
    pub size: f64,
    /// Baseline direction, degrees (sheet orientation, y down).
    pub angle_deg: f64,
    /// Origin of the last glyph, mm (used to join runs into words).
    #[serde(skip)]
    pub end: [f64; 2],
}

/// The vector content of one page.
#[derive(Clone, Debug, Default)]
pub struct PageContent {
    pub segments: Vec<Segment>,
    pub texts: Vec<TextItem>,
    /// The texts with a digit, where those of two dimensions beside one
    /// another are not joined to one label.
    pub(crate) numbers: Vec<TextItem>,
    pub images: usize,
}

/// A rendered crop of a page.
#[derive(Clone, Debug)]
pub struct Rendered {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// The sheet area shown, mm.
    pub region: RectMm,
    pub px_per_mm: f64,
    pub turn: Turn,
    /// Maps an image pixel (u, v) to sheet mm: `x = m[0]*u + m[1]*v + m[2]`,
    /// `y = m[3]*u + m[4]*v + m[5]`.
    pub pixel_to_sheet: [f64; 6],
    /// The step of the grid drawn, mm: the one asked for, or the smallest
    /// whose labels can be read.
    pub grid_mm: Option<f64>,
}

impl Rendered {
    pub fn sheet_point(&self, u: f64, v: f64) -> [f64; 2] {
        let m = self.pixel_to_sheet;
        [m[0] * u + m[1] * v + m[2], m[3] * u + m[4] * v + m[5]]
    }
}

/// An opened PDF drawing.
pub struct Drawing {
    pdf: Pdf,
    truncated: bool,
}

impl fmt::Debug for Drawing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Drawing")
            .field("pages", &self.page_count())
            .finish()
    }
}

impl Drawing {
    pub fn open(bytes: Vec<u8>) -> Result<Self, DrawingError> {
        if bytes.len() > MAX_PDF_BYTES {
            return Err(DrawingError::TooLarge);
        }
        if !bytes.starts_with(b"%PDF") && !bytes.windows(4).take(1024).any(|w| w == b"%PDF") {
            return Err(DrawingError::NotPdf);
        }
        let truncated = ending::is_cut_off(&bytes);
        let repaired = with_valid_units(&bytes);
        let mut pdf = Pdf::new(bytes);
        if pdf.as_ref().is_ok_and(|p| p.pages().is_empty()) {
            // A page whose unit is no number is not read at all.
            if let Some(Ok(p)) = repaired.map(Pdf::new) {
                pdf = Ok(p);
            }
        }
        let pdf = match pdf {
            Ok(pdf) if truncated && pdf.pages().is_empty() => return Err(DrawingError::CutOff),
            Ok(pdf) if pdf.pages().is_empty() => return Err(DrawingError::NoPages),
            Ok(pdf) => pdf,
            Err(_) if truncated => return Err(DrawingError::CutOff),
            Err(_) => return Err(DrawingError::NotPdf),
        };
        Ok(Self { pdf, truncated })
    }

    /// Whether the file was cut off before its end (a broken download or
    /// copy). What is left of it is read all the same, but lines, texts and
    /// whole pages can be missing and a text can be garbage because its font
    /// is gone, so the caller has to say it.
    pub fn is_truncated(&self) -> bool {
        self.truncated
    }

    pub fn page_count(&self) -> usize {
        self.pdf.pages().len()
    }

    fn page(
        &self,
        index: usize,
    ) -> Result<&hayro::hayro_interpret::hayro_syntax::page::Page<'_>, DrawingError> {
        self.pdf
            .pages()
            .get(index)
            .ok_or(DrawingError::NoPage(index, self.page_count()))
    }

    /// Page size as displayed, mm: positive and at most [`MAX_SHEET_MM`] a
    /// side (`INP-004`).
    pub fn page_size_mm(&self, index: usize) -> Result<(f64, f64), DrawingError> {
        let (w, h) = self.finite_size_mm(index)?;
        if w > MAX_SHEET_MM || h > MAX_SHEET_MM {
            return Err(DrawingError::PageSize(index));
        }
        Ok((w, h))
    }

    /// The displayed size, mm, of a page whose box is made of numbers. A box
    /// number over the largest `f32` is read as infinite, and a box between
    /// two of them has no width that is a number.
    fn finite_size_mm(&self, index: usize) -> Result<(f64, f64), DrawingError> {
        let page = self.page(index)?;
        let b = page.intersected_crop_box();
        let (w, h) = page.render_dimensions();
        let mm = mm_per_unit(page);
        let (w, h) = (w as f64 * mm, h as f64 * mm);
        let finite = [b.x0, b.y0, b.x1, b.y1, w, h].iter().all(|v| v.is_finite());
        if !finite || w <= 0.0 || h <= 0.0 {
            return Err(DrawingError::PageSize(index));
        }
        Ok((w, h))
    }

    /// Size, kind and content counts of a page.
    pub fn page_info(&self, index: usize) -> Result<PageInfo, DrawingError> {
        let (width_mm, height_mm) = self.page_size_mm(index)?;
        let content = self.content(index)?;
        let page = self.page(index)?;
        let rotate = match page.rotation() {
            hayro::hayro_interpret::hayro_syntax::page::Rotation::None => 0,
            hayro::hayro_interpret::hayro_syntax::page::Rotation::Horizontal => 90,
            hayro::hayro_interpret::hayro_syntax::page::Rotation::Flipped => 180,
            hayro::hayro_interpret::hayro_syntax::page::Rotation::FlippedHorizontal => 270,
        };
        let text_chars: usize = content.texts.iter().map(|t| t.text.chars().count()).sum();
        let kind = if content.segments.len() >= 50 && content.texts.len() >= 10 && text_chars >= 100
        {
            PageKind::VectorWithText
        } else if content.segments.len() >= 50 {
            PageKind::VectorOutlinedText
        } else if content.images > 0 {
            PageKind::Raster
        } else {
            PageKind::Empty
        };
        Ok(PageInfo {
            index,
            width_mm: round(width_mm, 1),
            height_mm: round(height_mm, 1),
            rotate,
            kind,
            segments: content.segments.len(),
            text_items: content.texts.len(),
            images: content.images,
            paper: paper_name(width_mm, height_mm),
            file_truncated: self.truncated,
        })
    }

    /// The vector lines and text of a page in sheet mm. Of a page larger
    /// than [`MAX_SHEET_MM`] too: they are cut to its box in bounded steps.
    pub fn content(&self, index: usize) -> Result<PageContent, DrawingError> {
        let page = self.page(index)?;
        let (w, h) = self.finite_size_mm(index)?;
        let to_mm = Affine::scale(mm_per_unit(page)) * page.initial_transform(true).to_kurbo();
        let cache = hayro::hayro_interpret::InterpreterCache::new();
        let mut ctx = Context::new(
            to_mm,
            Rect::new(0.0, 0.0, w, h),
            &cache,
            page.xref(),
            InterpreterSettings::default(),
        );
        let mut collector = Collector::new(w, h);
        interpret_page(page, &mut ctx, &mut collector);
        let mut content = collector.content;
        content.numbers = text::join(collector.runs.clone(), text::NUMBER_GAP);
        content
            .numbers
            .retain(|t| t.text.contains(|c: char| c.is_ascii_digit()));
        content.texts = text::join(collector.runs, f64::INFINITY);
        Ok(content)
    }

    /// Renders `region` (default: the whole page) of a page to PNG.
    ///
    /// The resolution is `dpi` when given, otherwise the largest that keeps
    /// the longer image edge at `max_px`; it is always clamped so the image
    /// stays between [`MIN_RENDER_PX`] and [`MAX_RENDER_PX`]. With `grid_mm`
    /// a labelled grid of sheet coordinates is drawn over the image every
    /// that many mm.
    pub fn render(
        &self,
        index: usize,
        region: Option<RectMm>,
        dpi: Option<f64>,
        max_px: u32,
        turn: Turn,
        grid_mm: Option<f64>,
    ) -> Result<Rendered, DrawingError> {
        self.render_overlaid(index, region, dpi, max_px, turn, grid_mm, None)
    }

    /// [`Drawing::render`] with `overlay` (sheet mm) drawn over the page,
    /// under the grid.
    #[allow(clippy::too_many_arguments)]
    pub fn render_overlaid(
        &self,
        index: usize,
        region: Option<RectMm>,
        dpi: Option<f64>,
        max_px: u32,
        turn: Turn,
        grid_mm: Option<f64>,
        overlay: Option<&Overlay>,
    ) -> Result<Rendered, DrawingError> {
        let page = self.page(index)?;
        let (wmm, hmm) = self.page_size_mm(index)?;
        let full = RectMm::new(0.0, 0.0, wmm, hmm);
        let region = match region {
            Some(r) => r.intersect(full).ok_or(DrawingError::EmptyRegion)?,
            None => full,
        };
        let max_px = max_px.clamp(MIN_RENDER_PX, MAX_RENDER_PX) as f64;
        let long_mm = region.width.max(region.height);
        let fit = max_px / long_mm;
        let mut px_per_mm = match dpi {
            Some(d) if d.is_finite() && d > 0.0 => (d.min(MAX_DPI) / 25.4).min(fit),
            _ => fit,
        };
        let short_mm = region.width.min(region.height);
        if short_mm * px_per_mm < MIN_RENDER_PX as f64 {
            px_per_mm =
                (MIN_RENDER_PX as f64 / short_mm).min(fit.max(MAX_RENDER_PX as f64 / long_mm));
        }
        let wpx = (region.width * px_per_mm).round().max(1.0) as u16;
        let hpx = (region.height * px_per_mm).round().max(1.0) as u16;

        let transform = Affine::scale(px_per_mm)
            * Affine::translate((-region.x, -region.y))
            * Affine::scale(mm_per_unit(page))
            * page.initial_transform(true).to_kurbo();
        let mut rc = RenderContext::new(wpx, hpx);
        let cache = RenderCache::new();
        render_into(
            page,
            &cache,
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &mut rc,
            transform,
        );
        rc.flush();
        let mut pixmap = Pixmap::new(wpx, hpx);
        rc.render_with(
            &mut pixmap,
            &mut Resources::default(),
            RasterizerSettings {
                target_init: TargetInit::Clear(WHITE),
                ..Default::default()
            },
        );
        let mut pixmap = turn_pixmap(pixmap, turn);
        let (width, height) = (pixmap.width() as u32, pixmap.height() as u32);
        let s = 1.0 / px_per_mm;
        let (x0, y0) = (region.x, region.y);
        let (rw, rh) = (region.width, region.height);
        // Pixel (u, v) of the turned image back to the unturned crop, then to the sheet.
        let pixel_to_sheet = match turn {
            Turn::None => [s, 0.0, x0, 0.0, s, y0],
            Turn::Cw90 => [0.0, s, x0, -s, 0.0, y0 + rh],
            Turn::Cw180 => [-s, 0.0, x0 + rw, 0.0, -s, y0 + rh],
            Turn::Cw270 => [0.0, -s, x0 + rw, s, 0.0, y0],
        };
        if let Some(o) = overlay {
            // About 0.35 mm on the sheet, at least two pixels.
            overlay::draw(&mut pixmap, pixel_to_sheet, o, (0.35 * px_per_mm).max(2.0));
        }
        // Closer lines would run their labels into each other.
        let grid_mm = (grid_mm.filter(|g| g.is_finite() && *g > 0.0))
            .map(|step| step.max(MIN_GRID_PX / px_per_mm));
        if let Some(step) = grid_mm {
            grid::draw(&mut pixmap, pixel_to_sheet, step);
        }
        let png = pixmap
            .into_png()
            .map_err(|e| DrawingError::Encode(e.to_string()))?;
        Ok(Rendered {
            png,
            width,
            height,
            region,
            px_per_mm,
            turn,
            pixel_to_sheet,
            grid_mm,
        })
    }
}

/// The units of a page that are believed, points.
const USER_UNITS: std::ops::RangeInclusive<f64> = 0.01..=1000.0;

/// Millimetres per unit of the page's coordinates: a point, or as many of
/// them as its `/UserUnit` says (large sheets, PDF 1.6). A unit outside
/// [`USER_UNITS`] is an error of the file and counts as one point.
fn mm_per_unit(page: &hayro::hayro_interpret::hayro_syntax::page::Page<'_>) -> f64 {
    let unit = page.raw().get::<f32>(&b"UserUnit"[..]).map(f64::from);
    MM_PER_PT * unit.filter(|u| USER_UNITS.contains(u)).unwrap_or(1.0)
}

/// The file with each `/UserUnit` that is no number of PDF (`1e9`) as 1, in
/// the same length; `None` when there is none.
fn with_valid_units(bytes: &[u8]) -> Option<Vec<u8>> {
    const KEY: &[u8] = b"/UserUnit";
    let mut out: Option<Vec<u8>> = None;
    let mut from = 0;
    while let Some(k) = bytes[from..].windows(KEY.len()).position(|w| w == KEY) {
        let after = from + k + KEY.len();
        let space = bytes[after..]
            .iter()
            .take_while(|c| c.is_ascii_whitespace());
        let start = after + space.count();
        let in_token = |c: &&u8| !c.is_ascii_whitespace() && !b"/<>[](){}%".contains(c);
        let end = start + bytes[start..].iter().take_while(in_token).count();
        let token = &bytes[start..end];
        let digits = token.strip_prefix(b"-").or(token.strip_prefix(b"+"));
        let digits = digits.unwrap_or(token);
        let is_number = digits.iter().all(|c| c.is_ascii_digit() || *c == b'.')
            && digits.iter().filter(|c| **c == b'.').count() <= 1;
        // `/UserUnitX` is another key.
        if !is_number && start > after {
            let out = out.get_or_insert_with(|| bytes.to_vec());
            out[start..end].fill(b' ');
            out[start] = b'1';
        }
        from = end;
    }
    out
}

/// Rotates a pixmap clockwise by `turn`.
fn turn_pixmap(src: Pixmap, turn: Turn) -> Pixmap {
    if turn == Turn::None {
        return src;
    }
    let (w, h) = (src.width() as usize, src.height() as usize);
    let (nw, nh) = match turn {
        Turn::Cw180 => (w, h),
        _ => (h, w),
    };
    let mut out = Pixmap::new(nw as u16, nh as u16);
    let s = src.data();
    let d = out.data_mut();
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = match turn {
                Turn::Cw90 => (h - 1 - y, x),
                Turn::Cw180 => (w - 1 - x, h - 1 - y),
                Turn::Cw270 => (y, w - 1 - x),
                Turn::None => (x, y),
            };
            d[ny * nw + nx] = s[y * w + x];
        }
    }
    out
}

/// Collects lines, text and image counts while a page is interpreted.
struct Collector {
    /// The lines and the image count; the texts are joined from `runs`.
    content: PageContent,
    runs: Vec<text::Run>,
    /// The box lines are cut to: the page with [`SHEET_SLACK_MM`] around it.
    lo: [f64; 2],
    hi: [f64; 2],
}

impl Collector {
    /// For a page of this size as displayed, mm.
    fn new(width: f64, height: f64) -> Self {
        Self {
            content: PageContent::default(),
            runs: Vec::new(),
            lo: [-SHEET_SLACK_MM; 2],
            hi: [width + SHEET_SLACK_MM, height + SHEET_SLACK_MM],
        }
    }

    fn push_path(&mut self, path: &BezPath, transform: Affine, width: f64, dashed: bool) {
        let mut start = Point::ZERO;
        let mut last = Point::ZERO;
        for el in path.elements() {
            if self.content.segments.len() >= MAX_SEGMENTS {
                return;
            }
            match *el {
                PathEl::MoveTo(p) => {
                    start = transform * p;
                    last = start;
                }
                PathEl::LineTo(p) => {
                    let p = transform * p;
                    self.push(last, p, width, dashed);
                    last = p;
                }
                PathEl::QuadTo(_, p) | PathEl::CurveTo(_, _, p) => {
                    // Curves (arcs, circles) are not dimensioned lines; keep the
                    // pen position only.
                    last = transform * p;
                }
                PathEl::ClosePath => {
                    self.push(last, start, width, dashed);
                    last = start;
                }
            }
        }
    }

    /// Keeps the part of the line on the sheet; a coordinate of the file can
    /// be any number, and everything after this walks along the lines.
    fn push(&mut self, a: Point, b: Point, width: f64, dashed: bool) {
        let Some((a, b)) = clip([a.x, a.y], [b.x, b.y], self.lo, self.hi) else {
            return;
        };
        if dist(a, b) < 1e-6 {
            return;
        }
        self.content.segments.push(Segment {
            a,
            b,
            width,
            dashed,
        });
    }
}

impl<'a> Device<'a> for Collector {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, draw_mode: &DrawMode) {
        let t = props.transform;
        match draw_mode {
            DrawMode::Stroke(sp) | DrawMode::FillAndStroke(_, sp) => {
                let width = sp.line_width as f64 * t.as_coeffs()[0].hypot(t.as_coeffs()[1]);
                self.push_path(path, t, width, !sp.dash_array.is_empty());
            }
            DrawMode::Fill(_) => {
                let bb = t.transform_rect_bbox(path.bounding_box());
                if bb.width().max(bb.height()) >= MIN_FILL_EXTENT_MM {
                    self.push_path(path, t, 0.0, false);
                }
            }
            DrawMode::Invisible => {}
        }
    }

    fn push_clip_path(&mut self, _clip_path: &ClipPath) {}

    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {}

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        self.runs.extend(text::Run::read(run, props.transform));
    }

    fn draw_image(&mut self, _image: Image<'a, '_>, _props: ImageDrawProps<'a>) {
        self.content.images += 1;
    }

    fn pop_clip(&mut self) {}

    fn pop_transparency_group(&mut self) {}
}

/// A measured distance between two snapped points.
#[derive(Clone, Debug, Serialize)]
pub struct Measurement {
    pub from: [f64; 2],
    pub to: [f64; 2],
    /// Whether each end was snapped to a line end or crossing.
    pub snapped: [bool; 2],
    /// Distance on the sheet, mm.
    pub sheet_mm: f64,
    /// Horizontal and vertical components on the sheet, mm.
    pub dx_mm: f64,
    pub dy_mm: f64,
}

impl PageContent {
    /// The lines that touch `region`, collinear pieces merged, longest first,
    /// each at its full length: a crop shows a part of a wall, and a part
    /// taken for the wall is a wrong length.
    pub fn lines(&self, region: Option<RectMm>, min_len_mm: f64, limit: usize) -> Vec<Segment> {
        self.lines_along(region, min_len_mm, limit, &[])
    }

    /// Like [`PageContent::lines`], keeping only lines within
    /// [`DIRECTION_TOL_DEG`] of one of `directions_deg` (sheet degrees,
    /// any sign; empty keeps all). Hatching and tile patterns in other
    /// directions then no longer crowd the outline out of the limit.
    pub fn lines_along(
        &self,
        region: Option<RectMm>,
        min_len_mm: f64,
        limit: usize,
        directions_deg: &[f64],
    ) -> Vec<Segment> {
        let (all, _) = self.joined_along(region, min_len_mm, limit, directions_deg);
        all.into_iter().map(|(line, _)| line).collect()
    }

    /// [`PageContent::lines_along`] with the corners each line runs over.
    pub fn joined_lines(
        &self,
        region: Option<RectMm>,
        min_len_mm: f64,
        limit: usize,
        directions_deg: &[f64],
    ) -> Vec<JoinedLine> {
        self.find_lines(region, min_len_mm, limit, directions_deg)
            .lines
    }

    /// [`PageContent::joined_lines`] with the number of lines there are.
    pub fn find_lines(
        &self,
        region: Option<RectMm>,
        min_len_mm: f64,
        limit: usize,
        directions_deg: &[f64],
    ) -> LineSearch {
        let (all, total) = self.joined_along(region, min_len_mm, limit, directions_deg);
        let lines = (analyze::met_by_a_line(&self.segments, all).into_iter())
            .map(|(line, joined_over)| JoinedLine { line, joined_over })
            .collect();
        LineSearch { lines, total }
    }

    /// The first `limit` lines of [`PageContent::lines_along`], each with
    /// every place where its pieces are joined, and how many there are.
    fn joined_along(
        &self,
        region: Option<RectMm>,
        min_len_mm: f64,
        limit: usize,
        directions_deg: &[f64],
    ) -> (Vec<Joined>, usize) {
        let along = |s: &Segment| {
            directions_deg.is_empty()
                || directions_deg.iter().any(|&d| {
                    let off = (s.angle_deg() - d).rem_euclid(180.0);
                    off.min(180.0 - off) <= DIRECTION_TOL_DEG
                })
        };
        let mut merged = merge_with_joints(&self.segments);
        merged.retain(|(s, _)| {
            s.length() >= min_len_mm && along(s) && region.is_none_or(|r| r.touches(s))
        });
        merged.sort_by(|(a, _), (b, _)| b.length().total_cmp(&a.length()));
        let total = merged.len();
        merged.truncate(limit);
        (merged, total)
    }

    /// Text items inside `region`.
    pub fn texts_in(&self, region: Option<RectMm>) -> Vec<&TextItem> {
        self.texts
            .iter()
            .filter(|t| region.is_none_or(|r| r.contains(t.at)))
            .collect()
    }

    /// The nearest line end or line crossing to `p` within `radius` mm.
    pub fn snap(&self, p: [f64; 2], radius: f64) -> Option<[f64; 2]> {
        let mut best: Option<([f64; 2], f64)> = None;
        let mut consider = |q: [f64; 2]| {
            let d = dist(p, q);
            if d <= radius && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((q, d));
            }
        };
        let near: Vec<&Segment> = self
            .segments
            .iter()
            .filter(|s| seg_point_dist(s, p) <= radius)
            .take(5000)
            .collect();
        for s in &near {
            consider(s.a);
            consider(s.b);
        }
        for (i, s) in near.iter().enumerate() {
            for t in &near[i + 1..] {
                if let Some(x) = intersect(s, t) {
                    consider(x);
                }
            }
        }
        best.map(|(q, _)| q)
    }

    /// Snaps the corner `p` of a traced polygon whose edges arrive from
    /// `before` and leave towards `after`: the crossing of a drawn line along
    /// the incoming edge with a drawn line along the outgoing edge, nearest
    /// to `p` within `radius`. Lines in other directions (hatching, tile
    /// patterns, dimension ticks) are ignored, and the lines are extended to
    /// meet, so a corner drawn with a small gap or overlap still snaps.
    pub fn snap_corner(
        &self,
        p: [f64; 2],
        before: [f64; 2],
        after: [f64; 2],
        radius: f64,
    ) -> Option<[f64; 2]> {
        const DIR_TOL_DEG: f64 = 6.0;
        const MIN_LEN_MM: f64 = 1.0;
        const MIN_TURN_DEG: f64 = 15.0;
        let dir = |a: [f64; 2], b: [f64; 2]| {
            (b[1] - a[1])
                .atan2(b[0] - a[0])
                .to_degrees()
                .rem_euclid(180.0)
        };
        let off = |a: f64, b: f64| {
            let d = (a - b).rem_euclid(180.0);
            d.min(180.0 - d)
        };
        let (d_in, d_out) = (dir(before, p), dir(p, after));
        if off(d_in, d_out) < MIN_TURN_DEG {
            return None;
        }
        let near: Vec<&Segment> = self
            .segments
            .iter()
            .filter(|s| s.length() >= MIN_LEN_MM && seg_point_dist(s, p) <= radius)
            .take(5000)
            .collect();
        let along_in: Vec<&&Segment> = near
            .iter()
            .filter(|s| off(s.angle_deg(), d_in) <= DIR_TOL_DEG)
            .collect();
        let along_out: Vec<&&Segment> = near
            .iter()
            .filter(|s| off(s.angle_deg(), d_out) <= DIR_TOL_DEG)
            .collect();
        let mut best: Option<([f64; 2], f64)> = None;
        for s in &along_in {
            for t in &along_out {
                if let Some(x) = line_intersection(s, t) {
                    let d = dist(p, x);
                    if d <= radius && best.is_none_or(|(_, bd)| d < bd) {
                        best = Some((x, d));
                    }
                }
            }
        }
        best.map(|(q, _)| q)
    }

    /// Share (0–1) of the line from `a` to `b` that lies on drawn lines:
    /// solid or dashed segments running along it within `tol_mm`. An outline
    /// edge between two well-snapped corners lies on a drawn edge almost
    /// entirely; a low share means a corner snapped to something else (a
    /// tile pattern, a parallel gutter line).
    pub fn drawn_share(&self, a: [f64; 2], b: [f64; 2], tol_mm: f64) -> f64 {
        const DIR_TOL_DEG: f64 = 1.5;
        let len = dist(a, b);
        if len < 1e-9 {
            return 0.0;
        }
        let (ux, uy) = ((b[0] - a[0]) / len, (b[1] - a[1]) / len);
        let along = |p: [f64; 2]| (p[0] - a[0]) * ux + (p[1] - a[1]) * uy;
        let across = |p: [f64; 2]| ((p[0] - a[0]) * uy - (p[1] - a[1]) * ux).abs();
        let dir = uy.atan2(ux).to_degrees().rem_euclid(180.0);
        let mut spans: Vec<(f64, f64)> = self
            .segments
            .iter()
            .filter(|s| {
                let d = (s.angle_deg() - dir).rem_euclid(180.0);
                d.min(180.0 - d) <= DIR_TOL_DEG && across(s.a) <= tol_mm && across(s.b) <= tol_mm
            })
            .map(|s| {
                let (t0, t1) = (along(s.a), along(s.b));
                (t0.min(t1).max(0.0), t0.max(t1).min(len))
            })
            .filter(|(t0, t1)| t1 > t0)
            .collect();
        spans.sort_by(|p, q| p.0.total_cmp(&q.0));
        let (mut covered, mut end) = (0.0, 0.0_f64);
        for (t0, t1) in spans {
            if t1 > end {
                covered += t1 - t0.max(end);
                end = t1;
            }
        }
        (covered / len).clamp(0.0, 1.0)
    }

    /// Distance between `from` and `to`, each snapped to the drawing within `snap_mm`.
    pub fn measure(&self, from: [f64; 2], to: [f64; 2], snap_mm: f64) -> Measurement {
        let a = self.snap(from, snap_mm);
        let b = self.snap(to, snap_mm);
        let (pa, pb) = (a.unwrap_or(from), b.unwrap_or(to));
        Measurement {
            from: [round(pa[0], 3), round(pa[1], 3)],
            to: [round(pb[0], 3), round(pb[1], 3)],
            snapped: [a.is_some(), b.is_some()],
            sheet_mm: round(dist(pa, pb), 3),
            dx_mm: round((pb[0] - pa[0]).abs(), 3),
            dy_mm: round((pb[1] - pa[1]).abs(), 3),
        }
    }
}

/// Whether a stroke `a` mm wide is clearly wider than one of `b` mm: by more
/// than 15 % and 0.01 mm. Pens of a drawing differ by at least a quarter
/// (0.13, 0.18, 0.25, 0.35, 0.5, 0.7 mm), pieces drawn with one pen only by
/// rounding.
pub(crate) fn clearly_wider(a: f64, b: f64) -> bool {
    a > b * 1.15 + 0.01
}

/// Merges overlapping or touching collinear segments drawn with one pen: of
/// one stroke width (see [`clearly_wider`]) and all solid or all dashed. So
/// a wall ends where the wall ends, also when a thin extension line runs on
/// from its corner. A piece that lies wholly under a wider line of its kind
/// is part of that line.
pub fn merge_collinear(segs: Vec<Segment>) -> Vec<Segment> {
    let all = merge_with_joints(&segs);
    all.into_iter().map(|(line, _)| line).collect()
}

/// A line with the places where its pieces are joined.
pub(crate) type Joined = (Segment, Vec<[f64; 2]>);

/// [`merge_collinear`] with the places where the pieces of each line are
/// joined: the ends of pieces inside it.
fn merge_with_joints(segs: &[Segment]) -> Vec<Joined> {
    let mut out: Vec<Joined> = Vec::with_capacity(segs.len());
    for row in along_one_line(segs) {
        // The longest piece has the truest direction.
        let (dx, dy) = direction(&segs[row[0]]);
        let along = |p: [f64; 2]| p[0] * dx + p[1] * dy;
        for dashed in [false, true] {
            let pieces: Vec<Span> = (row.iter().map(|&i| &segs[i]))
                .filter(|s| s.dashed == dashed)
                .map(|s| {
                    let (a, b) = (Place::new(along(s.a), s.a), Place::new(along(s.b), s.b));
                    let (from, to) = if a.t <= b.t { (a, b) } else { (b, a) };
                    Span {
                        from,
                        to,
                        width: s.width,
                        joints: Vec::new(),
                    }
                })
                .collect();
            out.extend(merge_spans(pieces).into_iter().map(|s| {
                let line = Segment {
                    a: s.from.at,
                    b: s.to.at,
                    width: s.width,
                    dashed,
                };
                (line, s.joints)
            }));
        }
    }
    out
}

/// The direction of a segment as a unit vector with an angle from 0 to 180.
pub(crate) fn direction(s: &Segment) -> (f64, f64) {
    let r = s.angle_deg().to_radians();
    (r.cos(), r.sin())
}

/// Ends and middles of pieces this far off a line still lie on it, mm.
const ON_LINE_MM: f64 = 0.05;

/// The segments by the straight line they lie on, the longest of each line
/// first. On a plan turned on the sheet the file's rounding turns every
/// piece a little, a short one most, so a piece has the direction of the
/// longest lines it can have by its own length, and its place is measured
/// across that direction.
pub(crate) fn along_one_line(segs: &[Segment]) -> Vec<Vec<usize>> {
    // Directions by their angle in 1e-7 degrees.
    const TURN: i64 = 1_800_000_000;
    let key = |deg: f64| ((deg * 1e7).round() as i64).rem_euclid(TURN);
    let apart = |a: i64, b: i64| {
        let d = (a - b).rem_euclid(TURN);
        d.min(TURN - d)
    };
    let mut order: Vec<(f64, usize)> = (segs.iter().map(Segment::length).zip(0..)).collect();
    order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut known: std::collections::BTreeMap<i64, Vec<(f64, usize)>> = Default::default();
    for &(len, i) in &order {
        let own = key(segs[i].angle_deg());
        let slack = (ON_LINE_MM / len.max(1e-9)).atan().to_degrees().min(3.0);
        let next = known.range(own..).next().or_else(|| known.iter().next());
        let last = known.range(..own).next_back();
        let last = last.or_else(|| known.iter().next_back());
        let near = [next, last].into_iter().flatten().map(|(k, _)| *k);
        let near = near.min_by_key(|k| apart(*k, own));
        let near = near.filter(|k| apart(*k, own) <= key(slack));
        known.entry(near.unwrap_or(own)).or_default().push((0.0, i));
    }
    let mut out = Vec::new();
    for mut group in known.into_values() {
        let (dx, dy) = direction(&segs[group[0].1]);
        for (off, i) in &mut group {
            let s = &segs[*i];
            *off = (s.a[1] + s.b[1]) / 2.0 * dx - (s.a[0] + s.b[0]) / 2.0 * dy;
        }
        // Stable: the longest stay first among those of one place.
        group.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Over a long line the pieces wander off by little steps.
        let mut line: Vec<(f64, usize)> = Vec::new();
        for (k, &piece) in group.iter().enumerate() {
            line.push(piece);
            let goes_on = group.get(k + 1).is_some_and(|next| {
                next.0 - piece.0 <= ON_LINE_MM && next.0 - line[0].0 <= 3.0 * ON_LINE_MM
            });
            if !goes_on {
                line.sort_by(|a, b| segs[b.1].length().total_cmp(&segs[a.1].length()));
                out.push(line.drain(..).map(|(_, i)| i).collect());
            }
        }
    }
    out
}

/// A point of a straight line and how far along the line it lies, mm.
#[derive(Clone, Copy)]
struct Place {
    t: f64,
    at: [f64; 2],
}

impl Place {
    fn new(t: f64, at: [f64; 2]) -> Self {
        Place { t, at }
    }
}

/// A piece of one straight line: where it runs along it and its stroke width.
struct Span {
    from: Place,
    to: Place,
    width: f64,
    /// Where pieces end inside it.
    joints: Vec<[f64; 2]>,
}

/// [`merge_collinear`] for the pieces of one line.
fn merge_spans(mut pieces: Vec<Span>) -> Vec<Span> {
    const GAP_TOL: f64 = 0.05; // mm
    pieces.sort_by(|a, b| a.width.total_cmp(&b.width));
    // One pen after the other, each from its thinnest piece up.
    let mut pens: Vec<Vec<Span>> = Vec::new();
    for p in pieces {
        match pens.last_mut() {
            Some(pen) if !clearly_wider(p.width, pen[0].width) => pen.push(p),
            _ => pens.push(vec![p]),
        }
    }
    for pen in &mut pens {
        // Of pieces that start together the longest first: it covers the others.
        pen.sort_by(|a, b| (a.from.t.total_cmp(&b.from.t)).then(b.to.t.total_cmp(&a.to.t)));
        let mut merged: Vec<Span> = Vec::with_capacity(pen.len());
        for p in pen.drain(..) {
            match merged.last_mut() {
                Some(cur) if p.from.t <= cur.to.t + GAP_TOL => {
                    if p.to.t > cur.to.t + GAP_TOL && p.from.t > cur.from.t + GAP_TOL {
                        cur.joints.push(p.from.at);
                        if cur.to.t > p.from.t + GAP_TOL {
                            cur.joints.push(cur.to.at);
                        }
                    }
                    if p.to.t > cur.to.t {
                        cur.to = p.to;
                    }
                    cur.width = cur.width.max(p.width);
                }
                _ => merged.push(p),
            }
        }
        *pen = merged;
    }
    let mut out = Vec::new();
    while !pens.is_empty() {
        let pen = pens.remove(0);
        out.extend(pen.into_iter().filter(|p| {
            // The lines of one pen are apart and in order, so only the last
            // one that starts before the piece can cover it.
            !pens.iter().any(|wider| {
                let n = wider.partition_point(|w| w.from.t <= p.from.t + GAP_TOL);
                n > 0 && wider[n - 1].to.t >= p.to.t - GAP_TOL
            })
        }));
    }
    out
}

pub(crate) fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The part of the segment a-b in the rectangle [lo, hi] (Liang-Barsky);
/// `None` when there is none or an end is not finite. An end inside stays
/// exactly as it is, and a cut end lies exactly on the border, however far
/// away the segment came from.
pub(crate) fn clip(
    a: [f64; 2],
    b: [f64; 2],
    lo: [f64; 2],
    hi: [f64; 2],
) -> Option<([f64; 2], [f64; 2])> {
    let d = [b[0] - a[0], b[1] - a[1]];
    if !a.iter().chain(&b).chain(&d).all(|v| v.is_finite()) {
        return None;
    }
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    // The axis and the border each end is cut at.
    let (mut cut0, mut cut1) = (None, None);
    for k in 0..2 {
        if d[k] == 0.0 {
            if a[k] < lo[k] || a[k] > hi[k] {
                return None;
            }
            continue;
        }
        let (enter, leave) = if d[k] > 0.0 {
            (lo[k], hi[k])
        } else {
            (hi[k], lo[k])
        };
        let (te, tl) = ((enter - a[k]) / d[k], (leave - a[k]) / d[k]);
        if te > t0 {
            (t0, cut0) = (te, Some((k, enter)));
        }
        if tl < t1 {
            (t1, cut1) = (tl, Some((k, leave)));
        }
    }
    if t0 > t1 {
        return None;
    }
    let end = |p: [f64; 2], t: f64, cut: Option<(usize, f64)>| match cut {
        None => p,
        Some((k, border)) => {
            let o = 1 - k;
            let mut q = [border; 2];
            q[o] = (a[o] + t * d[o]).clamp(lo[o], hi[o]);
            q
        }
    };
    Some((end(a, t0, cut0), end(b, t1, cut1)))
}

fn seg_point_dist(s: &Segment, p: [f64; 2]) -> f64 {
    let (vx, vy) = (s.b[0] - s.a[0], s.b[1] - s.a[1]);
    let len2 = vx * vx + vy * vy;
    if len2 == 0.0 {
        return dist(s.a, p);
    }
    let t = (((p[0] - s.a[0]) * vx + (p[1] - s.a[1]) * vy) / len2).clamp(0.0, 1.0);
    dist([s.a[0] + t * vx, s.a[1] + t * vy], p)
}

/// Crossing of the infinite lines through two segments.
fn line_intersection(s: &Segment, t: &Segment) -> Option<[f64; 2]> {
    let (x1, y1, x2, y2) = (s.a[0], s.a[1], s.b[0], s.b[1]);
    let (x3, y3, x4, y4) = (t.a[0], t.a[1], t.b[0], t.b[1]);
    let den = (x1 - x2) * (y3 - y4) - (y1 - y2) * (x3 - x4);
    if den.abs() < 1e-9 {
        return None;
    }
    let u = ((x1 - x3) * (y3 - y4) - (y1 - y3) * (x3 - x4)) / den;
    Some([x1 + u * (x2 - x1), y1 + u * (y2 - y1)])
}

fn intersect(s: &Segment, t: &Segment) -> Option<[f64; 2]> {
    let (x1, y1, x2, y2) = (s.a[0], s.a[1], s.b[0], s.b[1]);
    let (x3, y3, x4, y4) = (t.a[0], t.a[1], t.b[0], t.b[1]);
    let den = (x1 - x2) * (y3 - y4) - (y1 - y2) * (x3 - x4);
    if den.abs() < 1e-9 {
        return None;
    }
    let u = ((x1 - x3) * (y3 - y4) - (y1 - y3) * (x3 - x4)) / den;
    let v = -((x1 - x2) * (y1 - y3) - (y1 - y2) * (x1 - x3)) / den;
    ((-1e-6..=1.0 + 1e-6).contains(&u) && (-1e-6..=1.0 + 1e-6).contains(&v))
        .then_some([x1 + u * (x2 - x1), y1 + u * (y2 - y1)])
}

/// Rounds to `d` decimals.
pub fn round(v: f64, d: i32) -> f64 {
    let f = 10f64.powi(d);
    (v * f).round() / f
}

/// ISO 216 A-series name of a page size, within 2 % (either orientation).
pub fn paper_name(w: f64, h: f64) -> Option<String> {
    let (s, l) = (w.min(h), w.max(h));
    const A: [(f64, f64); 7] = [
        (841.0, 1189.0),
        (594.0, 841.0),
        (420.0, 594.0),
        (297.0, 420.0),
        (210.0, 297.0),
        (148.0, 210.0),
        (105.0, 148.0),
    ];
    A.iter().enumerate().find_map(|(n, &(ps, pl))| {
        ((s / ps - 1.0).abs() < 0.02 && (l / pl - 1.0).abs() < 0.02).then(|| format!("A{n}"))
    })
}

/// Parses a scale like `1:50`, `M 1:100` or `50`; returns the denominator.
pub fn parse_scale(s: &str) -> Option<f64> {
    let t = s.trim().trim_start_matches(['M', 'm']).trim();
    let den = match t.split_once(':') {
        Some((one, den)) if one.trim() == "1" => den.trim(),
        Some(_) => return None,
        None => t,
    };
    let v: f64 = den.replace(',', ".").parse().ok()?;
    (v.is_finite() && v > 0.0 && v <= 10_000.0).then_some(v)
}

#[cfg(test)]
mod hunt_whole_p6;
#[cfg(test)]
mod hunt_whole_r2_draw;
#[cfg(test)]
mod hunt_whole_r3_draw;
#[cfg(test)]
mod r3_corpus;
#[cfg(test)]
mod tests;
