//! Tools for reading technical drawings (PDF): what the inbox holds, what a
//! sheet is made of, sharp crops to read numbers from, the drawn lines, and
//! measurements that check a read dimension against the drawing and give the
//! plot scale. Reading is done by [`tectora_drawing`]; nothing here writes a
//! design.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tectora_core::roof::LineKind;
use tectora_core::settings::Settings;
use tectora_drawing::{
    DimensionChain, DimensionSearch, Drawing, MAX_SHEET_MM, Overlay, OverlayFill, OverlayLine,
    RectMm, Trace, Turn, round,
};

use crate::Server;
use crate::args::{MAX_INDEX, arg, arg_f64, given, shown, whole_arg};
use crate::server::ToolResult;
use crate::tools::schema;

/// Default longest edge of a rendered crop, px. Clients downscale larger
/// images anyway (Claude: 1568 px, or 2576 px on newer models).
pub(crate) const DEFAULT_MAX_PX: u32 = 1568;
/// Relative difference between a read dimension and the drawn length
/// (at the stated scale) that still counts as a match.
pub(crate) const DIMENSION_TOLERANCE: f64 = 0.01;
/// Default snap radius on the sheet, mm.
pub(crate) const DEFAULT_SNAP_MM: f64 = 1.5;
/// Largest snap radius on the sheet, mm: over it a corner would jump to
/// another part of the drawing.
const MAX_SNAP_MM: f64 = 20.0;
/// Files listed from the drawings inbox at most, the newest ones.
pub(crate) const MAX_INBOX_FILES: usize = 500;
/// Folders below the inbox that are looked into.
const INBOX_DEPTH: usize = 3;
/// Files and folders looked at in the inbox at most: a whole drive chosen by
/// mistake must not hold the server.
const MAX_INBOX_ENTRIES: usize = 100_000;
/// Points in the `joined_over` of a line at most.
const MAX_JOINED_OVER: usize = 20;
/// Points in all `joined_over` of an answer at most: on a grid of crossing
/// lines they made it four times as long.
const MAX_JOINED_OVER_ALL: usize = 200;
/// What a drawing tool says about a file that ends too early.
const CUT_OFF: &str = "The PDF file is cut off before its end, so lines, texts or pages can be missing and texts can be garbage; ask the user for the whole file.";

/// Marks a tool result that carries its own MCP `content` (an image).
pub(crate) const CONTENT_KEY: &str = "$mcp_content";

pub(crate) fn source_props() -> Value {
    json!({
        "path": { "type": "string", "description": "Absolute path of the PDF (e.g. from list_drawings). Give either `path`, or `id` with `file`, not both. A file outside the jobs folder and the drawings inbox is refused until the user allows it in the app." },
        "id": { "type": "string", "description": "Job id, with `file`: read an attached drawing instead of `path`." },
        "file": { "type": "string", "description": "Name of the job's attached file (see list_files)." },
        "page": { "type": "integer", "description": "Page index from 0 (default 0)." },
    })
}

pub(crate) fn region_prop() -> Value {
    json!({
        "type": "array", "items": { "type": "number" }, "minItems": 4, "maxItems": 4,
        "description": "[x, y, width, height] on the sheet, mm; origin top left, y down (as in the image). Default: whole page."
    })
}

pub(crate) fn with(mut base: Value, extra: Value) -> Value {
    if let (Some(b), Value::Object(e)) = (base.as_object_mut(), extra) {
        b.extend(e);
    }
    base
}

pub(crate) fn tools() -> Vec<Value> {
    vec![
        json!({
            "name": "list_drawings",
            "description": format!("PDF drawings in the user's drawings inbox (settings `drawings_dir`) and up to {INBOX_DEPTH} folders below it, newest first, with their paths; at most the {MAX_INBOX_FILES} newest. `truncated: true` (with `limit` and `total`): there are more than are listed. `skipped_deeper`: how many folders lie deeper and were not looked into. `skipped_links`: how many links to PDFs or folders were not followed. `inbox` is there when `files` is empty: `missing`, `unreadable`, `empty` (no PDF in it) or `nothing_listed` (something was skipped that may hold one); `note` says why and what to ask the user."),
            "inputSchema": schema(json!({}), &[]),
        }),
        json!({
            "name": "drawing_info",
            "description": "Pages of a PDF drawing: sheet size in mm, paper size, rotation and kind. `vector_with_text`: text can be read with drawing_lines; `vector_outlined_text`: read numbers from view_drawing crops, measure with measure_drawing; `raster` (scan): only view_drawing, measurements are estimates; `empty`: no picture and fewer than 50 line segments, which can still be a small drawing: `segments`, `text_items` and `images` beside it say what the page has, and drawing_lines, measure_drawing and trace_outline read its lines all the same. `file_truncated: true`: the file was cut off before its end; ask the user for the whole file. A page whose size in the file is no real sheet (over 100 m a side, or no number) has an `error` in place of its size and cannot be read; the other pages can.",
            "inputSchema": schema(source_props(), &[]),
        }),
        json!({
            "name": "view_drawing",
            "description": "Render a page or a region of it as an image. First look at the whole page, then request crops of the parts you need: a crop is sharp enough to read dimension text when it is about 300 dpi (whole sheets are not). An orange grid labelled with sheet mm is drawn over the image (turn it off with `grid: false` to read small text under it); read sheet coordinates for region, measure_drawing and trace_outline off that grid. Use `rotate` to straighten sheets plotted sideways (the grid labels stay sheet coordinates).",
            "inputSchema": schema(with(source_props(), json!({
                "region": region_prop(),
                "dpi": { "type": "number", "description": "Resolution in dots per inch, at most 1200 (a higher one counts as 1200; 0 or less counts as left out). Default: as sharp as fits `max_px`. It is lowered where the image would be longer than `max_px`, and raised where its shorter edge would be under 200 px, unless the longer edge would pass 4096 px; then the shorter edge may be smaller. The answer's `dpi` is the one used." },
                "max_px": { "type": "integer", "description": "Longest image edge, px (default 1568); below 200 it counts as 200, above 4096 as 4096. The shorter edge is kept at 200 px or more, unless the longer edge would pass 4096 px; then the shorter edge may be smaller. So a small `max_px` or a long narrow crop gives a longer image than `max_px` (never over 4096); `image_px` in the answer is the size." },
                "rotate": { "type": "integer", "enum": [0, 90, 180, 270], "description": "Turn the image clockwise, degrees." },
                "grid": { "description": "true (default): sheet-mm grid with a step that fits the crop; a number: grid step in mm, drawn no closer than 8 px, so a smaller one is raised (`grid_mm` in the answer is the step drawn); false: no grid.", "type": ["boolean", "number"] },
                "overlay": {
                    "type": "object",
                    "description": "Draw a design's calculated roof over the drawing, to check the model against the plan. Faces are tinted by material (tiles yellow, sheet metal blue), lines coloured by kind as in the app (ridge red, hip green, valley violet, eave blue, verge orange), roof openings and chimneys white with a dark outline, roof windows marked with a cross at their position point. Where a coloured line leaves the drawn one, the model or a reading is off. Without `region` the crop is the roof's extent. Refused with `no_roof_to_draw` on a job without a building or its walls (hand-drawn faces are not drawn).",
                    "properties": {
                        "id": { "type": "string", "description": "Design id." },
                        "scale": { "type": "number", "description": "The plot scale denominator the model was built with, e.g. 50 (the measured one when the sheet is not to scale)." },
                        "origin": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "Sheet point (mm) of the model's (0, 0): trace_outline returns it as `origin_sheet_mm`." },
                    },
                    "required": ["id", "scale", "origin"],
                },
            })), &[]),
        }),
        json!({
            "name": "drawing_dimensions",
            "description": "The dimension chains in a region of a vector PDF, found from the drawn dimension lines and their marks (extension lines or ticks): for each dimension its ends, its middle (where its text is) and its drawn length (`from`, `to`, `mid`, `sheet_mm`). With `scale` also `real_mm`, the real length, which is exact when the sheet is plotted to scale: read the text at `mid` yourself (view_drawing), and if it disagrees, the sheet is scaled (written value / `sheet_mm` is its plot scale) or the dimension is not to scale. A dimension whose marks are not recognised (extension lines that stop short of the line, arrowheads alone) and that no number tells is not listed: `note` says how many dimension-like lines were left out; measure those with measure_drawing. `possible_box_side: true`: the line and its marks close a box, so it is the dimension of an edge drawn with the same pen, or a side of a chimney or the like; look at the sheet before you use it. `possible_marks`: places [x, y] where another line meets the chain as an extension line drawn otherwise would, so a dimension may be divided there; measure its parts with measure_drawing. `no_text: true` (these chains come last): the page has its numbers as text, but no number beside this chain fits its length: most likely a wall, rafters, tiles or an edge; it can also be a dimension not drawn to scale or one of a detail at another scale. `by_numbers: true`: read from the numbers beside it, its marks were not recognised: look at the sheet. `possible_pattern: true`: eight or more equal spans without a number, an evenly divided dimension or the lines of a pattern. A chain that touches `region` is given whole, also its dimensions outside it. When no chain is found, `searched` counts the lines looked at and `note` says what to do. Prefer this to measuring dimensions one by one.",
            "inputSchema": schema(with(source_props(), json!({
                "region": region_prop(),
                "scale": { "type": "number", "description": "Scale denominator, e.g. 50 for 1:50." },
                "min_length_mm": { "type": "number", "description": "Skip dimensions shorter than this on the sheet, 0 or more (default 2 mm)." },
            })), &[]),
        }),
        json!({
            "name": "trace_outline",
            "description": "Snap a polygon to the drawing: give its corners roughly (sheet mm, read off the view_drawing grid), in order around the outline; each is snapped to the nearest drawn corner or line crossing. Returns the exact corners, the edge lengths, and with `scale` the polygon in metres ready for create_project (x right, y up, first corner at the origin, counter-clockwise), the real edge lengths and each edge's direction in degrees (the `angle_deg` for a dormer on that eave). Every list of the answer and its warning use one order, that of the returned `points`: edge i runs from point i to the next. It is counter-clockwise as the model needs; corners given clockwise are turned round (the first one stays first) and `order_turned: true` says so. Use it for the wall line or the eave line of a roof plan; check the edges against the dimensions. Corners that barely turn are reported: leave them out, the roof calculation fails on nearly straight neighbouring eaves. `edges_drawn` gives the share of each edge that lies on a drawn line; edges well under 1 mean a corner snapped to the wrong line. `origin_sheet_mm` is the sheet point of the model's (0, 0): pass it with the scale to view_drawing's `overlay` to draw the calculated roof over the plan.",
            "inputSchema": schema(with(source_props(), json!({
                "points": { "type": "array", "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }, "minItems": 3, "maxItems": 500, "description": "Corners [x, y] in sheet mm, in order around the outline; one that crosses itself (walls_cross), runs back over itself (walls_overlap) or is narrower than 5 cm somewhere, as with all corners on one line (outline_too_thin), is refused." },
                "snap_mm": { "type": "number", "description": "Snap radius, mm: 0 (no snapping) to 20, default 1.5." },
                "scale": { "type": "number", "description": "Scale denominator, e.g. 50 for 1:50." },
                "offset_m": { "type": "number", "description": "Move every edge outward by this many metres (negative: inward), e.g. -0.6 to get the wall line from an eave line with a 0.6 m overhang. Needs `scale`." },
            })), &["points"]),
        }),
        json!({
            "name": "drawing_lines",
            "description": "The straight lines drawn in a region of a vector PDF, in sheet mm, longest first (collinear pieces merged), each at its full length also where it runs out of the region or only through it, and the text of the PDF's text layer in that region. Use it to find wall lines and dimension lines. A line may run on over a crossing line of the same pen (a wall and the extension line at its corner become one line): `joined_over` names the points where it may really end, [x, y] in sheet mm (the first 20 of a line and 200 of an answer; `joined_over_total` when there are more). For the labels only, pass `limit: 0` and `text_contains`, e.g. [\"+\", \"°\"] for every height and pitch label of a sheet.",
            "inputSchema": schema(with(source_props(), json!({
                "region": region_prop(),
                "min_length_mm": { "type": "number", "description": "Shortest line returned, 0 or more (default 2 mm)." },
                "limit": { "type": "integer", "description": "Most lines returned, 0 or more (default 200; above 2000 counts as 2000; 0 = no lines, texts only). `lines_total` says how many there are, and `lines_truncated: true` that the shorter ones are left out: take a smaller region, a larger `min_length_mm` or `directions_deg`." },
                "text_limit": { "type": "integer", "description": "Most texts returned, 0 or more (default 1000; above 5000 counts as 5000; 0 = no texts, lines only). `texts_total` says how many the region has." },
                "text_contains": { "type": "array", "items": { "type": "string" }, "description": "Keep only texts that contain one of these strings (at most 8), e.g. [\"+\", \"°\"]." },
                "directions_deg": { "type": "array", "items": { "type": "number" }, "description": "Keep only lines within 1° of these sheet directions, e.g. [0, 90] for the walls and roof edges of a plan drawn square to the sheet. Use it on hatched or tiled roof plans, where the pattern otherwise fills the limit." },
            })), &["region"]),
        }),
        json!({
            "name": "measure_drawing",
            "description": "Measure between two sheet points (mm), each snapped to the nearest line end or crossing. With `scale` (e.g. 50 for 1:50) gives the real length; with `expected_mm` (the dimension you read) checks it: `implied_scale` shows the plot scale, and `matches` says whether the read value agrees with the drawing at `scale`. Check every dimension you use this way; a mismatch means a misread digit, a dimension not drawn to scale, or wrong points.",
            "inputSchema": schema(with(source_props(), json!({
                "from": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "[x, y] sheet mm." },
                "to": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2, "description": "[x, y] sheet mm." },
                "snap_mm": { "type": "number", "description": "Snap radius, mm: 0 (no snapping) to 20, default 1.5." },
                "scale": { "type": "number", "description": "Scale denominator of the drawing, e.g. 50 for 1:50." },
                "expected_mm": { "type": "number", "description": "The dimension as written on the drawing, mm (real size), above 0." },
            })), &["from", "to"]),
        }),
    ]
}

impl Server {
    pub(crate) fn call_drawing(&self, name: &str, args: &Value) -> Option<ToolResult> {
        Some(match name {
            "list_drawings" => list_drawings(),
            "drawing_info" => self.drawing_info(args),
            "view_drawing" => self.view_drawing(args),
            "drawing_lines" => self.drawing_lines(args),
            "measure_drawing" => self.measure_drawing(args),
            "drawing_dimensions" => self.drawing_dimensions(args),
            "trace_outline" => self.trace_outline(args),
            _ => return None,
        })
    }

    pub(crate) fn drawing_path(&self, args: &Value) -> Result<PathBuf, String> {
        if given(args, "path").is_some()
            && (given(args, "id").is_some() || given(args, "file").is_some())
        {
            return Err("give either `path`, or `id` with `file`, not both".into());
        }
        match (
            args.get("path").and_then(Value::as_str),
            args.get("id").and_then(Value::as_str),
        ) {
            (Some(p), _) => {
                let p = PathBuf::from(p);
                self.readable_path(&p, "read_drawing")?;
                Ok(p)
            }
            (None, Some(id)) => {
                if !self.store.exists(id) {
                    return Err(format!(
                        "no design with id `{id}`; call list_projects to see the ids"
                    ));
                }
                let file = args.get("file").and_then(Value::as_str).ok_or(
                    "with `id`, pass `file`: the name of the attached drawing (see list_files)",
                )?;
                self.store
                    .attachment_path(id, file)
                    .map_err(crate::present::coded_file)
            }
            (None, None) => Err("pass `path`, or `id` and `file`".into()),
        }
    }

    pub(crate) fn open_drawing(&self, args: &Value) -> Result<(PathBuf, Drawing, usize), String> {
        let path = self.drawing_path(args)?;
        let max = tectora_drawing::MAX_PDF_BYTES as u64;
        // A named pipe or device in the inbox is refused before it is
        // opened: it held the worker until its deadline (ARCH-002).
        let file = tectora_core::store::open_regular(&path, max).map_err(|e| {
            if e.code == "too_large" {
                format!(
                    "{}: {}",
                    path.display(),
                    tectora_drawing::DrawingError::TooLarge
                )
            } else {
                crate::present::coded_file(e)
            }
        })?;
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut std::io::Read::take(file, max + 1), &mut bytes)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if bytes.len() as u64 > max {
            return Err(format!(
                "{}: {}",
                path.display(),
                tectora_drawing::DrawingError::TooLarge
            ));
        }
        let d = Drawing::open(bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        let page: usize = whole_arg(args, "page", 0, MAX_INDEX)?.unwrap_or(0);
        if page >= d.page_count() {
            return Err(tectora_drawing::DrawingError::NoPage(page, d.page_count()).to_string());
        }
        Ok((path, d, page))
    }

    /// [`Server::open_drawing`] for a tool that reads the page: one without
    /// a usable size is refused (`INP-004`).
    fn open_page(&self, args: &Value) -> Result<(Drawing, usize), String> {
        let (_, d, page) = self.open_drawing(args)?;
        d.page_size_mm(page).map_err(|e| e.to_string())?;
        Ok((d, page))
    }

    pub(crate) fn drawing_info(&self, args: &Value) -> ToolResult {
        let (path, d, _) = self.open_drawing(args)?;
        let read: Vec<_> = (0..d.page_count()).map(|i| d.page_info(i)).collect();
        // One page that cannot be read leaves the others usable (`INP-004`).
        if read.iter().all(Result::is_err)
            && let Some(Err(e)) = read.first()
        {
            return Err(e.to_string());
        }
        let pages: Vec<Value> = read
            .iter()
            .enumerate()
            .map(|(i, p)| match p {
                Ok(p) => json!(p),
                Err(e) => json!({ "index": i, "error": e.to_string() }),
            })
            .collect();
        Ok(json!({ "path": path.display().to_string(), "pages": pages }))
    }

    pub(crate) fn view_drawing(&self, args: &Value) -> ToolResult {
        let (d, page) = self.open_page(args)?;
        let overlay = match args.get("overlay") {
            None | Some(Value::Null) => None,
            Some(o) => Some(self.roof_overlay(o)?),
        };
        let region = match (region_on_page(&d, page, args)?, &overlay) {
            (Some(r), _) => Some(r),
            // The roof's extent with a margin.
            (None, Some((_, b, _))) => {
                let m = (0.06 * b.width.max(b.height)).max(5.0);
                Some(RectMm::new(
                    b.x - m,
                    b.y - m,
                    b.width + 2.0 * m,
                    b.height + 2.0 * m,
                ))
            }
            (None, None) => None,
        };
        let max_px = at_most(args, "max_px", tectora_drawing::MAX_RENDER_PX)?;
        let max_px = max_px.unwrap_or(DEFAULT_MAX_PX);
        let turn = match whole_arg(args, "rotate", 0, 270)? {
            None => Turn::None,
            Some(v) => Turn::from_degrees(v).ok_or("`rotate` must be 0, 90, 180 or 270")?,
        };
        let grid = match args.get("grid") {
            None | Some(Value::Null) | Some(Value::Bool(true)) => Some(0.0),
            Some(Value::Bool(false)) => None,
            Some(v) => Some(
                v.as_f64()
                    .filter(|g| g.is_finite() && *g > 0.0 && *g <= 10_000.0)
                    .ok_or("`grid` must be true, false or a step in mm")?,
            ),
        };
        let grid = match grid {
            // Default step: about ten lines over the crop's longer side.
            Some(0.0) => {
                let (w, h) = match region {
                    Some(r) => (r.width, r.height),
                    None => d.page_size_mm(page).map_err(|e| e.to_string())?,
                };
                Some(tectora_drawing::grid_auto_step(w.max(h)))
            }
            g => g,
        };
        let r = d
            .render_overlaid(
                page,
                region,
                arg_f64(args, "dpi")?,
                max_px,
                turn,
                grid,
                overlay.as_ref().map(|o| &o.0),
            )
            .map_err(|e| match (&overlay, e) {
                (Some(_), tectora_drawing::DrawingError::EmptyRegion) => {
                    "the roof lies outside the page: check the overlay's `origin` and `scale`"
                        .to_string()
                }
                (_, e) => e.to_string(),
            })?;
        let m = r.pixel_to_sheet.map(|v| round(v, 6));
        let mut info = json!({
            "page": page,
            "image_px": [r.width, r.height],
            "region_mm": [round(r.region.x, 2), round(r.region.y, 2), round(r.region.width, 2), round(r.region.height, 2)],
            "dpi": round(r.px_per_mm * 25.4, 1),
            "rotate": r.turn.degrees(),
            "pixel_to_sheet": m,
            "grid_mm": r.grid_mm.map(|g| round(g, 3)),
            "note": "sheet x = m0*u + m1*v + m2, y = m3*u + m4*v + m5 for image pixel (u, v)",
        });
        if let Some((_, _, summary)) = overlay {
            info["overlay"] = summary;
        }
        cut_off_into(&mut info, &d);
        Ok(json!({
            CONTENT_KEY: [
                { "type": "image", "data": base64(&r.png), "mimeType": "image/png" },
                { "type": "text", "text": serde_json::to_string_pretty(&info).unwrap_or_default() },
            ]
        }))
    }

    /// The calculated roof of a design as shapes in sheet mm, its extent on
    /// the sheet and a short summary.
    pub(crate) fn roof_overlay(&self, o: &Value) -> Result<(Overlay, RectMm, Value), String> {
        let scale = scale_arg(o)?
            .ok_or("`overlay.scale` is required: the scale denominator the model was built with")?;
        let origin = point_arg(o, "origin")?;
        let (id, p) = self.load(o)?;
        self.live(
            "comparing",
            Some(&p.name),
            format!("Comparing “{}” with the drawing", p.name),
            Some(&id),
        );
        let k = 1000.0 / scale;
        let to_sheet = |x: f64, y: f64| [origin[0] + x * k, origin[1] - y * k];
        let mut ov = Overlay::default();
        let mut lo = [f64::MAX; 2];
        let mut hi = [f64::MIN; 2];
        let mut grow = |q: [f64; 2]| {
            for i in 0..2 {
                lo[i] = lo[i].min(q[i]);
                hi[i] = hi[i].max(q[i]);
            }
        };
        let mut errors = Vec::new();
        // Within the bound of a write (HUNT-1802): a job too complex to
        // calculate gives no overlay, said at once.
        let geos = self.roof_of(&p).ok_or(
            "the roof of this job takes too long to calculate here, so it cannot be drawn over the drawing; call view_drawing without `overlay`, call calc on the job and tell the user",
        )?;
        for (part, g) in p.parts.iter().zip(geos) {
            if let Some(e) = &g.error {
                errors.push(calc_error_line(&part.name, e));
            }
            for f in &g.faces {
                let pts: Vec<[f64; 2]> = f.polygon.iter().map(|v| to_sheet(v[0], v[1])).collect();
                pts.iter().for_each(|q| grow(*q));
                // Faces carry the parts other roofs hide (as deductions), so
                // only the highest face is tinted at each point.
                let z_plane = face_plane(&f.polygon)
                    .map(|[a, b, c]| [a / k, -b / k, c - a * origin[0] / k + b * origin[1] / k]);
                ov.fills.push(OverlayFill {
                    points: pts,
                    color: material_color(f.material),
                    alpha: 0.22,
                    z_plane,
                });
            }
            for l in &g.lines {
                ov.lines.push(OverlayLine {
                    a: to_sheet(l.a[0], l.a[1]),
                    b: to_sheet(l.b[0], l.b[1]),
                    color: line_color(l.kind),
                });
            }
            // The edge past which the roof goes on (PROD-013): no line of the
            // roof as it is built.
            for l in &g.uncounted_lines {
                ov.lines.push(OverlayLine {
                    a: to_sheet(l.a[0], l.a[1]),
                    b: to_sheet(l.b[0], l.b[1]),
                    color: UNCOUNTED,
                });
            }
            // A part that did not calculate still shows its walls.
            if g.faces.is_empty() {
                let n = part.edges.len();
                for i in 0..n {
                    let (a, b) = (part.edges[i].start, part.edges[(i + 1) % n].start);
                    let (a, b) = (to_sheet(a.x, a.y), to_sheet(b.x, b.y));
                    grow(a);
                    ov.lines.push(OverlayLine {
                        a,
                        b,
                        color: OUTLINE,
                    });
                }
            }
        }
        for c in p.chimneys.iter().chain(&p.roof_openings) {
            // Cleared above every face: no roof there.
            ov.fills.push(OverlayFill {
                points: c.corners.iter().map(|q| to_sheet(q.x, q.y)).collect(),
                color: [0xff, 0xff, 0xff],
                alpha: 0.55,
                z_plane: Some([0.0, 0.0, 1e9]),
            });
            let n = c.corners.len();
            for i in 0..n {
                let (a, b) = (c.corners[i], c.corners[(i + 1) % n]);
                ov.lines.push(OverlayLine {
                    a: to_sheet(a.x, a.y),
                    b: to_sheet(b.x, b.y),
                    color: OUTLINE,
                });
            }
        }
        // Windows: a cross of 0.3 m at the position point.
        for w in &p.windows {
            for (dx, dy) in [(0.15, 0.15), (0.15, -0.15)] {
                ov.lines.push(OverlayLine {
                    a: to_sheet(w.x - dx, w.y - dy),
                    b: to_sheet(w.x + dx, w.y + dy),
                    color: OUTLINE,
                });
            }
        }
        if ov.fills.len() + ov.lines.len() > tectora_drawing::OVERLAY_MAX_SHAPES {
            return Err("the design has too many faces and lines to draw".into());
        }
        if lo[0] > hi[0] {
            return Err(if p.parts.is_empty() {
                "no_roof_to_draw: this job has no building, so there is no calculated roof to draw over the drawing; hand-drawn faces and lines are not drawn in the overlay. Build the walls first (create_project or add_part; face_to_part for a traced footprint), or call view_drawing without `overlay`"
            } else {
                "no_roof_to_draw: this job has no calculated roof, and not one wall to draw over the drawing in its place. Give the building its outline (set_outline), or delete it and add one with walls (delete_items, add_part); calc says what is wrong with it. Or call view_drawing without `overlay`"
            }
            .into());
        }
        let extent = RectMm::new(
            lo[0],
            lo[1],
            (hi[0] - lo[0]).max(1.0),
            (hi[1] - lo[1]).max(1.0),
        );
        let widest = extent.width.max(extent.height);
        if widest > MAX_SHEET_MM {
            return Err(format!(
                "`overlay.scale` {} is too small: the roof would be {:.0} m wide on the sheet; give the denominator, e.g. 50 for 1:50",
                shown(&o["scale"]),
                widest / 1000.0
            ));
        }
        let mut summary = json!({
            "id": id,
            "faces": ov.fills.len(),
            "lines": ov.lines.len(),
            "roof_extent_mm": [round(extent.x, 1), round(extent.y, 1), round(extent.width, 1), round(extent.height, 1)],
        });
        if !errors.is_empty() {
            summary["calc_errors"] = json!(errors);
        }
        Ok((ov, extent, summary))
    }

    pub(crate) fn drawing_lines(&self, args: &Value) -> ToolResult {
        let (d, page) = self.open_page(args)?;
        let region = region_on_page(&d, page, args)?.ok_or("missing argument `region`")?;
        let min_len = min_length_arg(args)?;
        let limit = at_most(args, "limit", 2000)?.unwrap_or(200) as usize;
        let text_limit = at_most(args, "text_limit", 5000)?.unwrap_or(1000) as usize;
        let contains: Vec<String> = match args.get("text_contains") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(a)) if a.len() <= 8 => a
                .iter()
                .map(|v| {
                    v.as_str()
                        .filter(|s| !s.is_empty() && s.len() <= 64)
                        .map(str::to_owned)
                })
                .collect::<Option<Vec<String>>>()
                .ok_or("`text_contains` must be non-empty strings of at most 64 bytes")?,
            Some(_) => return Err("`text_contains` must be an array of at most 8 strings".into()),
        };
        let directions: Vec<f64> = match args.get("directions_deg") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(a)) if a.len() <= 8 => a
                .iter()
                .map(|v| v.as_f64().filter(|x| x.is_finite()))
                .collect::<Option<Vec<f64>>>()
                .ok_or("`directions_deg` must be numbers")?,
            Some(_) => return Err("`directions_deg` must be an array of at most 8 numbers".into()),
        };
        let content = d.content(page).map_err(|e| e.to_string())?;
        let found = match limit {
            0 => tectora_drawing::LineSearch::default(),
            _ => content.find_lines(Some(region), min_len, limit, &directions),
        };
        let mut points_left = MAX_JOINED_OVER_ALL;
        let lines: Vec<Value> = (found.lines.iter())
            .map(|l| {
                let s = &l.line;
                let mut v = json!({
                    "a": [round(s.a[0], 2), round(s.a[1], 2)],
                    "b": [round(s.b[0], 2), round(s.b[1], 2)],
                    "length_mm": round(s.length(), 2),
                    "angle_deg": round(s.angle_deg(), 2),
                    "width_mm": round(s.width, 2),
                    "dashed": s.dashed,
                });
                let over = &l.joined_over;
                let given = over.len().min(MAX_JOINED_OVER).min(points_left);
                points_left -= given;
                if given > 0 {
                    let at: Vec<_> = (over[..given].iter())
                        .map(|p| p.map(|x| round(x, 2)))
                        .collect();
                    v["joined_over"] = json!(at);
                }
                if over.len() > given {
                    v["joined_over_total"] = json!(over.len());
                }
                v
            })
            .collect();
        let labels = select_texts(content.texts_in(Some(region)), &contains);
        let total = labels.len();
        let texts: Vec<Value> = labels
            .into_iter()
            .take(text_limit)
            .map(|t| json!(t))
            .collect();
        let mut out = json!({ "page": page, "lines": lines, "texts": texts, "texts_total": total });
        if limit > 0 {
            out["lines_total"] = json!(found.total);
        }
        if found.total > found.lines.len() {
            out["lines_truncated"] = json!(true);
        }
        if total > text_limit {
            out["texts_truncated"] = json!(true);
        }
        cut_off_into(&mut out, &d);
        Ok(out)
    }

    pub(crate) fn measure_drawing(&self, args: &Value) -> ToolResult {
        let (d, page) = self.open_page(args)?;
        let from = point_arg(args, "from")?;
        let to = point_arg(args, "to")?;
        let snap = snap_arg(args)?;
        let scale = scale_arg(args)?;
        let expected = arg_f64(args, "expected_mm")?;
        if expected.is_some_and(|e| !(e.is_finite() && e > 0.0)) {
            return Err(
                "`expected_mm` must be the dimension as written, above 0 (out_of_range)".into(),
            );
        }
        let content = d.content(page).map_err(|e| e.to_string())?;
        let m = content.measure(from, to, snap);
        if m.sheet_mm <= 0.0 {
            return Err("`from` and `to` are the same point of the drawing, so there is nothing to measure; give the two ends more exactly or use a smaller snap_mm (out_of_range)".into());
        }
        let mut out = json!(m);
        out["page"] = json!(page);
        if let Some(s) = scale {
            real_enough(args, m.sheet_mm, s)?;
            out["real_m"] = json!(round(m.sheet_mm * s / 1000.0, 3));
        }
        if let Some(e) = expected {
            out["implied_scale"] = json!(round(e / m.sheet_mm, 2));
            if let Some(s) = scale {
                let drawn = m.sheet_mm * s;
                let dev = (drawn - e) / e;
                out["deviation_pct"] = json!(round(dev * 100.0, 2));
                out["matches"] = json!(dev.abs() <= DIMENSION_TOLERANCE);
            }
        }
        if !m.snapped[0] || !m.snapped[1] {
            out["warning"] = json!(
                "an end was not snapped to a drawn line; the length is only as exact as the points given"
            );
        }
        cut_off_into(&mut out, &d);
        Ok(out)
    }
}

impl Server {
    pub(crate) fn drawing_dimensions(&self, args: &Value) -> ToolResult {
        let (d, page) = self.open_page(args)?;
        let region = region_on_page(&d, page, args)?;
        let scale = scale_arg(args)?;
        let min_len = min_length_arg(args)?;
        let content = d.content(page).map_err(|e| e.to_string())?;
        let mut search = content.find_dimensions(region);
        let found = search.chains.len();
        let mut chains = std::mem::take(&mut search.chains);
        for c in &mut chains {
            c.dimensions.retain(|x| x.sheet_mm >= min_len);
        }
        chains.retain(|c| !c.dimensions.is_empty());
        if let Some(s) = scale {
            for c in &chains {
                real_enough(args, c.sheet_mm, s)?;
            }
        }
        let out: Vec<Value> = chains
            .iter()
            .map(|c| {
                let dims: Vec<Value> = c
                    .dimensions
                    .iter()
                    .map(|x| {
                        let mut v = json!({ "from": x.from, "to": x.to, "mid": x.mid, "sheet_mm": x.sheet_mm });
                        if let Some(s) = scale {
                            v["real_mm"] = json!(round(x.sheet_mm * s, 0));
                        }
                        v
                    })
                    .collect();
                let mut v = json!({
                    "angle_deg": c.angle_deg, "from": c.from, "to": c.to,
                    "sheet_mm": c.sheet_mm, "dimensions": dims,
                });
                if let Some(s) = scale {
                    v["real_mm"] = json!(round(c.sheet_mm * s, 0));
                }
                if c.possible_box_side {
                    v["possible_box_side"] = json!(true);
                }
                if !c.possible_marks.is_empty() {
                    v["possible_marks"] = json!(c.possible_marks);
                }
                if c.possible_pattern {
                    v["possible_pattern"] = json!(true);
                }
                if c.by_numbers {
                    v["by_numbers"] = json!(true);
                }
                if c.no_text {
                    v["no_text"] = json!(true);
                }
                v
            })
            .collect();
        let mut answer = json!({
            "page": page,
            "chains": out,
            "truncated": search.truncated,
            "note": format!(
                "real_mm = sheet_mm x scale; it equals the written value only on a sheet plotted to scale. Compare with the text you read at `mid`; written / sheet_mm is the plot scale.{}",
                left_out(&search, &chains)
            ),
        });
        if chains.is_empty() {
            answer["searched"] = json!({
                "candidate_lines": search.candidate_lines,
                "lines_without_marks": search.lines_without_marks,
                "pattern_lines": search.pattern_lines,
                "table_lines": search.table_lines,
                "box_sides": search.box_sides,
            });
            answer["note"] = json!(if found > 0 {
                format!(
                    "Every dimension found is shorter than `min_length_mm` {min_len} on the sheet; call again with a smaller one."
                )
            } else {
                format!(
                    "No dimension was found: {} lines were looked at and {} of them have fewer than two marks (extension lines or ticks of 1.2 to 25 mm that cross the line or end on it; a longer one counts only where it runs over the line by at most 3 mm, or ends at it as short ones beside it do); an extension line drawn with the wall's pen and without a gap is part of the wall here.{}{}{} Find the ends of the dimension with drawing_lines or on the grid of view_drawing and measure it with measure_drawing instead.",
                    search.candidate_lines,
                    search.lines_without_marks,
                    patterns_left_out(&search),
                    tables_left_out(&search),
                    boxes_left_out(&search)
                )
            });
        }
        cut_off_into(&mut answer, &d);
        Ok(answer)
    }

    pub(crate) fn trace_outline(&self, args: &Value) -> ToolResult {
        let (d, page) = self.open_page(args)?;
        let pts: Vec<[f64; 2]> = arg(args, "points")?
            .as_array()
            .filter(|a| (3..=500).contains(&a.len()))
            .ok_or("`points` must be 3 to 500 corners [x, y] in sheet mm")?
            .iter()
            .map(|p| {
                p.as_array()
                    .filter(|a| a.len() == 2)
                    .and_then(|a| Some([a[0].as_f64()?, a[1].as_f64()?]))
                    .filter(|p| p.iter().all(|x| x.is_finite() && x.abs() <= MAX_SHEET_MM))
                    .ok_or_else(|| "each point must be [x, y] in sheet mm".to_string())
            })
            .collect::<Result<_, _>>()?;
        let snap = snap_arg(args)?;
        let scale = scale_arg(args)?;
        let offset = arg_f64(args, "offset_m")?;
        if offset.is_some() && scale.is_none() {
            return Err("`offset_m` needs `scale`".into());
        }
        if offset.is_some_and(|o| o.abs() > 5.0) {
            return Err("`offset_m` must be within ±5 m".into());
        }
        let content = d.content(page).map_err(|e| e.to_string())?;
        let mut t = content.trace(&pts, snap);
        if t.edges_sheet_mm.iter().any(|e| *e < 1e-6) {
            return Err(
                "two neighbouring corners snapped to the same point; give the corners more exactly or use a smaller snap_mm".into(),
            );
        }
        if let Some(s) = scale {
            let longest = t.edges_sheet_mm.iter().copied().fold(0.0, f64::max);
            real_enough(args, longest, s)?;
        }
        // Sheet y is down, the model's y is up, and its walls run
        // counter-clockwise. The whole answer has that order, so a number in
        // the warning names the same edge as in `edges_m`.
        let turned = signed_area(&t.points) > 0.0;
        if turned {
            turn_round(&mut t);
        }
        // A building drawn from it is refused or left out, so it is no
        // answer; without a scale judged as a plan 1:100.
        let to_m = scale.unwrap_or(100.0) / 1000.0;
        check_traced(
            &(t.points.iter())
                .map(|p| [p[0] * to_m, -p[1] * to_m])
                .collect::<Vec<_>>(),
        )?;
        let mut out = json!(t);
        out["page"] = json!(page);
        if let Some(s) = scale {
            let mut m: Vec<[f64; 2]> = t
                .points
                .iter()
                .map(|p| [p[0] * s / 1000.0, -p[1] * s / 1000.0])
                .collect();
            if let Some(o) = offset {
                m = offset_polygon(&m, o).ok_or("the outline is too small for this offset")?;
                check_traced(&m)
                    .map_err(|e| format!("{e}; the outline is too small for this offset"))?;
            }
            let (x0, y0) = (m[0][0], m[0][1]);
            let m: Vec<[f64; 2]> = m
                .iter()
                .map(|p| [round(p[0] - x0, 3), round(p[1] - y0, 3)])
                .collect();
            let n = m.len();
            let edges: Vec<f64> = (0..n)
                .map(|i| {
                    let (a, b) = (m[i], m[(i + 1) % n]);
                    round((b[0] - a[0]).hypot(b[1] - a[1]), 3)
                })
                .collect();
            // Model directions of the edges, degrees counter-clockwise from +x:
            // the `angle_deg` a dormer on that eave needs.
            let dirs: Vec<f64> = (0..n)
                .map(|i| {
                    let (a, b) = (m[i], m[(i + 1) % n]);
                    round(
                        (b[1] - a[1])
                            .atan2(b[0] - a[0])
                            .to_degrees()
                            .rem_euclid(360.0),
                        2,
                    )
                })
                .collect();
            out["outline_m"] = json!(m);
            // Where the model's (0, 0) lies on the sheet: view_drawing's overlay.
            out["origin_sheet_mm"] = json!([round(x0 * 1000.0 / s, 3), round(-y0 * 1000.0 / s, 3)]);
            out["edges_m"] = json!(edges);
            out["edge_directions_deg"] = json!(dirs);
            out["area_m2"] = json!(round(signed_area(&m), 3));
        }
        if turned {
            out["order_turned"] = json!(true);
            out["note"] = json!(format!(
                "You gave the corners clockwise; the answer has them counter-clockwise, as the model needs. Your first corner is still points[0], and points[i] is your corner {n} - i. Every list of this answer and the corner and edge numbers in `warning` use the order of `points`.",
                n = t.points.len()
            ));
        }
        let mut warnings = Vec::new();
        if t.snapped.iter().any(|s| !s) {
            let missed: Vec<usize> = t
                .snapped
                .iter()
                .enumerate()
                .filter(|(_, s)| !**s)
                .map(|(i, _)| i)
                .collect();
            warnings.push(format!(
                "corners {missed:?} did not snap to a drawn corner; give them more exactly or check the view"
            ));
        }
        let loose: Vec<usize> = t
            .edges_drawn
            .iter()
            .enumerate()
            .filter(|(_, d)| **d < EDGE_DRAWN_MIN)
            .map(|(i, _)| i)
            .collect();
        if !loose.is_empty() {
            warnings.push(format!(
                "edges {loose:?} lie on a drawn line for less than half their length (`edges_drawn`): a corner of each snapped to a pattern or a parallel line (gutter, wall); read those corners from a sharp crop and trace again"
            ));
        }
        let shallow = shallow_corners(&t.points, SHALLOW_CORNER_DEG);
        if !shallow.is_empty() {
            warnings.push(format!(
                "corners {shallow:?} turn by less than {SHALLOW_CORNER_DEG}°: leave them out (straight edge) unless the walls really kink there; where the walls have an overhang and different pitches, an inward corner this small may get no roof"
            ));
        }
        if !warnings.is_empty() {
            out["warning"] = json!(warnings.join("; "));
        }
        cut_off_into(&mut out, &d);
        Ok(out)
    }
}

/// What the note of a list of dimensions says about the chains that may be
/// none and the lines that are not in it; empty when there is nothing to say.
pub(crate) fn left_out(search: &DimensionSearch, chains: &[DimensionChain]) -> String {
    let mut out = String::new();
    if chains.iter().any(|c| c.possible_box_side) {
        out += " A chain with `possible_box_side` is the dimension of an edge drawn with the same pen, or the side of a box such as a chimney: look at the sheet before you use it.";
    }
    if chains.iter().any(|c| !c.possible_marks.is_empty()) {
        out += " At `possible_marks` another line meets the chain, so the dimension there may be two: look at the sheet and measure its parts with measure_drawing.";
    }
    if chains.iter().any(|c| c.possible_pattern) {
        out += " A chain with `possible_pattern` has eight or more equal spans and no number: an evenly divided dimension, or the lines of a pattern such as tiles.";
    }
    if chains.iter().any(|c| c.by_numbers) {
        out += " A chain with `by_numbers` was read from the numbers beside it, its marks were not recognised: look at the sheet.";
    }
    if !search.numbers && chains.iter().any(|c| c.no_text) {
        out += " The page has numbers in its text, but none lies beside one of these chains and is as long as one of its spans (`no_text`): most likely they are walls, tiles, the rules of a table or the like, or the page's dimension texts are drawn as lines. Compare each with the sheet.";
    } else if chains.iter().any(|c| c.no_text) {
        out += " A chain with `no_text` has no number beside it that fits its length, though others have: most likely a wall, rafters, tiles or an edge; it can also be a dimension not drawn to scale or one of a detail at another scale.";
    } else if !search.numbers && !chains.is_empty() {
        out += " No number of a text layer lies beside these chains (most CAD exports draw their text as lines), so it could not be checked which of them are written dimensions: compare each with the sheet.";
    }
    if search.unlisted_lines > 0 {
        out += &format!(
            " {} more dimension-like lines have fewer than two marks and are not listed: most are walls and other lines, but some can be dimensions whose extension lines stop short of the line or are over 25 mm long; measure a dimension you see on the sheet and miss here with measure_drawing.",
            search.unlisted_lines
        );
    }
    out + &patterns_left_out(search) + &tables_left_out(search) + &boxes_left_out(search)
}

fn tables_left_out(search: &DimensionSearch) -> String {
    match search.table_lines {
        0 => String::new(),
        n => format!(
            " {n} lines are rules of tables (a schedule, a list or a title block) with numbers in the cells and are not listed."
        ),
    }
}

fn patterns_left_out(search: &DimensionSearch) -> String {
    match search.pattern_lines {
        0 => String::new(),
        n => format!(
            " {n} lines are crossed at equal steps under 5 mm without a number (a hatch or tiles) and are not listed."
        ),
    }
}

fn boxes_left_out(search: &DimensionSearch) -> String {
    match search.box_sides {
        0 => String::new(),
        n => format!(
            " {n} lines are sides of closed boxes under 5 mm wide drawn with a wide pen (a wall in section) and are not listed."
        ),
    }
}

/// Says in an answer that the drawing's file ends too early.
fn cut_off_into(out: &mut Value, d: &Drawing) {
    if d.is_truncated() {
        out["file_truncated"] = json!(true);
        out["file_note"] = json!(CUT_OFF);
    }
}

/// The corners of `t` in the other direction round the outline, the first
/// one still first.
fn turn_round(t: &mut Trace) {
    t.points.reverse();
    t.points.rotate_right(1);
    t.snapped.reverse();
    t.snapped.rotate_right(1);
    // Edge i leaves corner i, so the last edge is now the first.
    t.edges_sheet_mm.reverse();
    t.edges_angle_deg.reverse();
    t.edges_drawn.reverse();
}

/// Refuses a traced outline (corners in m) no building can have, with the
/// tests of a building's own walls: one that crosses itself (two rooms that
/// touch at a corner are one), runs back over itself, or has a place under
/// 5 cm wide, as with all corners on one line.
fn check_traced(points: &[[f64; 2]]) -> Result<(), String> {
    use tectora_core::{edit::buildable, geom::Point2, model};
    let wall = crate::args::default_edge(&json!({}))?;
    let edges = (points.iter())
        .map(|p| model::EdgeDef {
            start: Point2::new(p[0], p[1]),
            ..wall.clone()
        })
        .collect();
    let part = model::RoofPart::new("", edges);
    if model::crossing_walls(&part).is_empty() && !model::overlapping_walls(&part).is_empty() {
        return Err("walls_overlap: the outline runs back over itself; give the corners in order around it, or use a smaller snap_mm".into());
    }
    let mut job = tectora_core::Project::new("");
    job.parts.push(part);
    match buildable::first_unbuildable(&[], None, &job) {
        Some(r) if r.code == "walls_cross" => Err("walls_cross: the outline crosses itself; give the corners in order around it, or use a smaller snap_mm".into()),
        Some(r) if r.code == "walls_touch" => Err("walls_touch: a corner of the outline lies on another of its walls; give the corners in order around the building itself, or use a smaller snap_mm".into()),
        Some(r) => Err(format!("{}: the outline, or a piece or gap of it, is narrower than 5 cm between two walls; give the corners of the building itself, or use a smaller snap_mm", r.code)),
        None => Ok(()),
    }
}

/// Traced edges that lie on drawn lines for less than this share are reported.
pub(crate) const EDGE_DRAWN_MIN: f64 = 0.5;

/// Openings, chimneys, windows and walls of a part that did not calculate.
pub(crate) const OUTLINE: [u8; 3] = [0x26, 0x26, 0x26];
/// A line that is drawn and not counted: the plan sheet's muted colour.
const UNCOUNTED: [u8; 3] = [0x5c, 0x5b, 0x5a];

/// The plane of a roof face as `z = a*x + b*y + c` (Newell normal); `None`
/// for a vertical or degenerate face.
pub(crate) fn face_plane(poly: &[[f64; 3]]) -> Option<[f64; 3]> {
    let n = poly.len();
    let mut nv = [0.0f64; 3];
    for i in 0..n {
        let (p, q) = (poly[i], poly[(i + 1) % n]);
        nv[0] += (p[1] - q[1]) * (p[2] + q[2]);
        nv[1] += (p[2] - q[2]) * (p[0] + q[0]);
        nv[2] += (p[0] - q[0]) * (p[1] + q[1]);
    }
    let len = (nv[0] * nv[0] + nv[1] * nv[1] + nv[2] * nv[2]).sqrt();
    if n < 3 || !len.is_finite() || nv[2].abs() < 1e-6 * len.max(1e-12) {
        return None;
    }
    let c = poly[0];
    let (a, b) = (-nv[0] / nv[2], -nv[1] / nv[2]);
    Some([a, b, c[2] - a * c[0] - b * c[1]])
}

/// Overlay tint of a roof material: tiles, sheet metal, anything else.
pub(crate) fn material_color(material: u8) -> [u8; 3] {
    match material {
        1 => [0xf2, 0xb7, 0x05],
        2 => [0x2f, 0x6f, 0xd6],
        _ => [0x6b, 0x6b, 0x6b],
    }
}

/// Line colours of the app's 3D view (`Roof3D.svelte`).
pub(crate) fn line_color(kind: LineKind) -> [u8; 3] {
    let c: u32 = match kind {
        LineKind::Eave => 0x2f6fd6,
        LineKind::Verge => 0xe39b2b,
        LineKind::Ridge => 0xd6402f,
        LineKind::Hip => 0x2c9a5b,
        LineKind::Valley => 0x8a46c9,
        LineKind::Pult => 0xc2417a,
        LineKind::Knick => 0x1f9aa8,
        LineKind::Gorge => 0x6b4fd8,
        LineKind::Abutment
        | LineKind::AbutmentFront
        | LineKind::AbutmentBack
        | LineKind::AbutmentSide => 0x8b5a3c,
    };
    [(c >> 16) as u8, (c >> 8) as u8, c as u8]
}

/// The texts that contain one of `contains` (all of them when it is empty),
/// in reading order: top to bottom, then left to right. A large sheet has
/// more labels than one answer can hold, and a filter such as `+` (heights)
/// or `°` (pitches) gets every label of one kind at once.
pub(crate) fn select_texts<'a>(
    mut texts: Vec<&'a tectora_drawing::TextItem>,
    contains: &[String],
) -> Vec<&'a tectora_drawing::TextItem> {
    if !contains.is_empty() {
        texts.retain(|t| contains.iter().any(|c| t.text.contains(c.as_str())));
    }
    texts.sort_by(|a, b| {
        (a.at[1] / 2.0)
            .floor()
            .total_cmp(&(b.at[1] / 2.0).floor())
            .then(a.at[0].total_cmp(&b.at[0]))
    });
    texts
}

/// Corners whose walls turn by less than this are reported: an inward
/// corner this small between walls of different pitches with an overhang may
/// get no roof (`not_covered`, reason `overhang`).
pub(crate) const SHALLOW_CORNER_DEG: f64 = 3.0;

/// Indices of the corners of a closed polygon where the direction changes by
/// less than `limit_deg`.
pub(crate) fn shallow_corners(p: &[[f64; 2]], limit_deg: f64) -> Vec<usize> {
    let n = p.len();
    if n < 3 {
        return Vec::new();
    }
    (0..n)
        .filter(|&i| {
            let (a, b, c) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
            let (d1, d2) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
            let turn = (d1[0] * d2[1] - d1[1] * d2[0]).atan2(d1[0] * d2[0] + d1[1] * d2[1]);
            turn.abs().to_degrees() < limit_deg
        })
        .collect()
}

pub(crate) fn scale_arg(args: &Value) -> Result<Option<f64>, String> {
    let scale = arg_f64(args, "scale")?;
    if scale.is_some_and(|s| s.is_nan() || s <= 0.0 || s > 10_000.0) {
        return Err(format!(
            "`scale` must be the denominator, e.g. 50 for 1:50: above 0 and at most 10000, not {}",
            shown(&args["scale"])
        ));
    }
    Ok(scale)
}

/// Refuses a `scale` at which `sheet_mm` of the sheet is under half a
/// millimetre, which the answer would give as a length of 0.
fn real_enough(args: &Value, sheet_mm: f64, scale: f64) -> Result<(), String> {
    if sheet_mm * scale >= 0.5 {
        return Ok(());
    }
    Err(format!(
        "`scale` {} is too small: {} mm on the sheet would be 0 m; give the denominator, e.g. 50 for 1:50",
        shown(&args["scale"]),
        round(sheet_mm, 2)
    ))
}

/// A limit, from 0; one above `max` counts as `max`, however large it is.
fn at_most(args: &Value, key: &str, max: u32) -> Result<Option<u32>, String> {
    let above = |v: &Value| (v.as_f64()).is_some_and(|f| f > f64::from(max) && f.fract() == 0.0);
    if given(args, key).is_some_and(above) {
        return Ok(Some(max));
    }
    whole_arg(args, key, 0, max.into())
}

/// The shortest length `min_length_mm` asked for, mm on the sheet.
fn min_length_arg(args: &Value) -> Result<f64, String> {
    let min = arg_f64(args, "min_length_mm")?.unwrap_or(2.0);
    if min >= 0.0 {
        return Ok(min);
    }
    Err(format!(
        "`min_length_mm` must be 0 or more (mm on the sheet), not {}",
        shown(&args["min_length_mm"])
    ))
}

/// The snap radius `snap_mm`, from 0 (no snapping) to [`MAX_SNAP_MM`].
fn snap_arg(args: &Value) -> Result<f64, String> {
    let snap = arg_f64(args, "snap_mm")?.unwrap_or(DEFAULT_SNAP_MM);
    if (0.0..=MAX_SNAP_MM).contains(&snap) {
        return Ok(snap);
    }
    Err(format!(
        "`snap_mm` must be from 0 (no snapping) to {MAX_SNAP_MM} mm on the sheet, not {}; give the points more exactly instead (read them off a view_drawing crop)",
        shown(&args["snap_mm"])
    ))
}

pub(crate) fn signed_area(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

/// Moves every edge of a counter-clockwise polygon outward by `d` (inward
/// when negative) and intersects neighbouring edges. `None` when a corner
/// would run away (an edge shorter than the offset needs).
pub(crate) fn offset_polygon(p: &[[f64; 2]], d: f64) -> Option<Vec<[f64; 2]>> {
    let n = p.len();
    // Outward normal of a CCW edge (a -> b) is (dy, -dx).
    let line = |i: usize| {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dy);
        let (nx, ny) = (dy / l, -dx / l);
        ([a[0] + nx * d, a[1] + ny * d], [dx / l, dy / l])
    };
    let mut out = Vec::with_capacity(n);
    for (i, c) in p.iter().enumerate() {
        let (p1, d1) = line((i + n - 1) % n);
        let (p2, d2) = line(i);
        let den = d1[0] * d2[1] - d1[1] * d2[0];
        if den.abs() < 1e-9 {
            // Collinear neighbours: the corner just moves along the normal.
            out.push(p2);
            continue;
        }
        let t = ((p2[0] - p1[0]) * d2[1] - (p2[1] - p1[1]) * d2[0]) / den;
        let q = [p1[0] + t * d1[0], p1[1] + t * d1[1]];
        if !(q[0].is_finite() && q[1].is_finite())
            || (q[0] - c[0]).hypot(q[1] - c[1]) > d.abs() * 20.0 + 1e-9
        {
            return None;
        }
        out.push(q);
    }
    (signed_area(&out) > 0.0).then_some(out)
}

pub(crate) fn list_drawings() -> ToolResult {
    let dir = Settings::load().drawings_dir();
    let mut out = json!({ "drawings_dir": dir.display().to_string(), "files": [] });
    crate::args::settings_error_into(&mut out);
    let mut found = Inbox::new(MAX_INBOX_ENTRIES);
    if let Err(e) = found.collect(&dir, 0) {
        use std::io::ErrorKind;
        let (inbox, note) = match e.kind() {
            ErrorKind::NotFound => (
                "missing",
                format!(
                    "The drawings inbox {} does not exist (never made, moved, renamed, or its drive is not connected). Ask the user to bring the folder back or to make it and put the PDF drawings there, or to choose another drawings folder in the app's Settings; then call list_drawings again.",
                    dir.display()
                ),
            ),
            kind => {
                let why = match kind {
                    _ if dir.is_file() => "it is a file, not a folder".to_string(),
                    ErrorKind::PermissionDenied => "Tectora is not allowed to read it".to_string(),
                    _ => e.to_string(),
                };
                (
                    "unreadable",
                    format!(
                        "The drawings inbox {} cannot be read: {why}. Tell the user; they can choose another drawings folder in the app's Settings.",
                        dir.display()
                    ),
                )
            }
        };
        out["inbox"] = json!(inbox);
        out["note"] = json!(note);
        return Ok(out);
    }
    let Inbox {
        mut files,
        deeper,
        links,
        unreadable,
        full,
        ..
    } = found;
    let total = files.len();
    files.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    files.truncate(MAX_INBOX_FILES);
    out["files"] = files.iter().map(|(p, modified, size)| json!({
        "path": p.display().to_string(),
        "folder": p.parent().and_then(|f| f.strip_prefix(&dir).ok()).map(|f| f.display().to_string()).unwrap_or_default(),
        "name": p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        "modified_ms": modified, "size": size,
    })).collect();
    let mut notes = Vec::new();
    if full {
        notes.push(format!(
            "The inbox holds more than {MAX_INBOX_ENTRIES} files and folders, so not all were looked at and a new drawing can be missing here: ask the user for a smaller drawings folder."
        ));
    }
    if total > MAX_INBOX_FILES {
        notes.push(format!(
            "Only the {MAX_INBOX_FILES} newest of {total} PDF files are listed; ask the user for the path of an older one."
        ));
    }
    if full || total > MAX_INBOX_FILES {
        out["truncated"] = json!(true);
        out["limit"] = json!(MAX_INBOX_FILES);
        out["total"] = json!(total);
    }
    if deeper > 0 {
        out["skipped_deeper"] = json!(deeper);
        notes.push(format!(
            "Folders more than {INBOX_DEPTH} levels below the inbox are not looked into ({deeper} here), so a PDF in them is not listed; ask the user to move it up."
        ));
    }
    if unreadable > 0 {
        out["skipped_unreadable"] = json!(unreadable);
        notes.push(format!(
            "Folders in the inbox that could not be read: {unreadable}; their PDFs are not listed. Tell the user."
        ));
    }
    if links > 0 {
        out["skipped_links"] = json!(links);
        notes.push(format!(
            "Links in the inbox are not followed ({links} here), so the PDFs they lead to are not listed; ask the user to put the files themselves there, or for the path of the drawing."
        ));
    }
    if total == 0 && !notes.is_empty() {
        out["inbox"] = json!("nothing_listed");
    } else if total == 0 {
        out["inbox"] = json!("empty");
        notes.push(format!(
            "No PDF is in the drawings inbox: ask the user to put the PDF drawings into {} and call list_drawings again.",
            dir.display()
        ));
    }
    if !notes.is_empty() {
        out["note"] = json!(notes.join(" "));
    }
    Ok(out)
}

/// What a walk through the drawings inbox finds.
pub(crate) struct Inbox {
    /// Path, modified time (ms) and size of each PDF.
    pub(crate) files: Vec<(PathBuf, u128, u64)>,
    /// Folders too deep to look into.
    pub(crate) deeper: usize,
    /// Links to PDFs or folders, which are not followed.
    links: usize,
    /// Folders below the inbox that could not be read.
    unreadable: usize,
    /// Files and folders that may still be looked at.
    left: usize,
    /// Whether the walk ended before everything was looked at.
    pub(crate) full: bool,
}

impl Inbox {
    pub(crate) fn new(entries: usize) -> Self {
        Self {
            files: Vec::new(),
            deeper: 0,
            links: 0,
            unreadable: 0,
            left: entries,
            full: false,
        }
    }

    /// Takes the PDFs of `dir`, `depth` folders below the inbox, and of the
    /// folders in it. An error when `dir` itself cannot be read.
    pub(crate) fn collect(&mut self, dir: &Path, depth: usize) -> std::io::Result<()> {
        for e in fs::read_dir(dir)?.flatten() {
            if self.left == 0 {
                self.full = true;
                break;
            }
            self.left -= 1;
            let p = e.path();
            let Ok(t) = e.file_type() else { continue };
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let pdf = p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf"));
            if t.is_symlink() {
                self.links += usize::from(pdf || p.is_dir());
            } else if t.is_dir() {
                if depth == INBOX_DEPTH {
                    self.deeper += 1;
                } else if self.collect(&p, depth + 1).is_err() {
                    self.unreadable += 1;
                }
            } else if t.is_file() && pdf {
                let meta = e.metadata().ok();
                let modified = meta
                    .as_ref()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_millis());
                self.files.push((p, modified, meta.map_or(0, |m| m.len())));
            }
        }
        Ok(())
    }
}

/// [`region_arg`] of a tool that reads `page`: a region that does not touch
/// the page is refused, never answered with nothing.
fn region_on_page(d: &Drawing, page: usize, args: &Value) -> Result<Option<RectMm>, String> {
    let region = region_arg(args)?;
    if let Some(r) = region {
        let (w, h) = d.page_size_mm(page).map_err(|e| e.to_string())?;
        if r.x >= w || r.y >= h || r.x + r.width <= 0.0 || r.y + r.height <= 0.0 {
            return Err(format!(
                "the region lies outside the page: [{}, {}, {}, {}] does not touch the sheet, which is {} x {} mm",
                r.x,
                r.y,
                r.width,
                r.height,
                round(w, 1),
                round(h, 1)
            ));
        }
    }
    Ok(region)
}

pub(crate) fn region_arg(args: &Value) -> Result<Option<RectMm>, String> {
    let Some(v) = args.get("region").filter(|v| !v.is_null()) else {
        return Ok(None);
    };
    let a: Vec<f64> = v
        .as_array()
        .filter(|a| a.len() == 4)
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .filter(|a: &Vec<f64>| a.len() == 4 && a.iter().all(|x| x.is_finite()))
        .ok_or("`region` must be [x, y, width, height] in mm")?;
    if a[2] <= 0.0 || a[3] <= 0.0 || a.iter().any(|x| x.abs() > MAX_SHEET_MM) {
        return Err("`region` needs a positive width and height within the sheet".into());
    }
    Ok(Some(RectMm::new(a[0], a[1], a[2], a[3])))
}

pub(crate) fn point_arg(args: &Value, key: &str) -> Result<[f64; 2], String> {
    arg(args, key)?
        .as_array()
        .filter(|a| a.len() == 2)
        .and_then(|a| Some([a[0].as_f64()?, a[1].as_f64()?]))
        .filter(|p| p.iter().all(|x| x.is_finite() && x.abs() <= MAX_SHEET_MM))
        .ok_or_else(|| format!("`{key}` must be [x, y] in sheet mm"))
}

/// Standard base64 (RFC 4648) with padding.
pub(crate) fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// One line of the overlay summary's `calc_errors`: the building and why
/// it has no roof, in the words of [`crate::calc_error`]. Never the
/// calculation's own text, which is German (audit ERR-005).
pub(crate) fn calc_error_line(part: &str, e: &tectora_core::roof::CalcError) -> String {
    let v = crate::calc_error(e);
    format!("{part}: {}", v["message"].as_str().unwrap_or("no roof"))
}
