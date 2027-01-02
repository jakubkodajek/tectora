//! The result tools: the calculation, its breakdown, the roof at a point,
//! the line details and the export list (read-only: no MCP tool writes or
//! shapes an export, the user exports from the app).

use serde_json::{Value, json};
use tectora_core::Project;
use tectora_core::lineinfo::LineDetail;
use tectora_core::result::RoofGeometry;

use crate::args::{arg_str, index_arg};
use crate::present::{LINE_CODES, object_counts, quantities_of, round};
use crate::server::{ROOF_TOO_LONG, ToolResult};
use crate::tools::{id_prop, schema};
use crate::{Server, warning};
use tectora_core::quantities::round_area;

pub(crate) fn calc_tool() -> Value {
    json!({
        "name": "calc",
        "description": "Compute the roof: area, ridge height and line lengths by line code (T eave, F ridge, G hip, K valley, OL/OR/OS verge left/right/oblique, P shed top edge, c pitch break), per part and in total (`line_groups_m`: the O and W rows, each the sum of its codes as listed); a part's line lengths are net of deductions like the totals. With tiles and another covering, `total` also has `covering_lines_m`, the line rows the app shows: `tiles` as the price list has them and `other`, one entry per other `material`. The verge (or shed top edge) along a gable with `roof_continues`, and the step between two such walls that follow each other (P, OL, OR, OS or T), is in none of these lengths: `uncounted_lines_m` has it (`codes`, `total`), only when there is one. Each part may carry `warnings` (`kind`, `value`, `message`, and `edges`, `dormer`, `item`, `face`, `other_face`, `line`, `lines`, `materials`, `objects`, `towers` or `code` where they apply): `outside_outline`, `overlapping_faces`, `area_mismatch` (the roof looks geometrically wrong), `merged_materials` (two walls in line of different materials joined into one plane that could not be split per wall, e.g. cut by another building: the area per material is off; normally such a plane is split square to the wall at the corner and each strip has its wall's material; with `code` `flat_roof`: a flat roof takes the material of its first wall alone), `covered` (no roof of its own: another part covers it; move or delete one), `cut_exceeds_face` (a face lost more than it has, e.g. a window larger than its face; with `item`, that window is `value` m2 larger than its face less what other objects take of it, and what lies beyond the face was not taken off), `dormer_off_roof` (a dormer on no roof face, left out of the result), `dormer_not_calculated` (a dormer that stops the roof calculation on its own, e.g. its front stands on a ridge and faces down neither slope; the roof is calculated without it), `window_off_roof`, `chimney_off_roof`, `opening_off_roof` (that object, `item` index, on no roof face, left out), `doubled_line` (joined roofs: a line lies on another one, `value` m counted twice), `no_roof_area` (roofed walls, 0 m² of roof, as where a chimney or opening took all of it: check their size, the outline's size and the eave heights), `objects_overlap` (`value` pairs of windows, chimneys, openings, dormers or tower shafts on top of each other, `objects` the first pair (`kind`, `index`), also a dormer whose roof runs into a tower's shaft; a roof window is still deducted whole, chimneys, openings and shafts that overlap are cut out once), `dormer_above_roof` (the top of `dormer` is `value` m above the highest point of its building's roof; area and lines are as built), `dormer_beside_building` (Tectora's own core: `value` m of the front of `dormer` lies beside its building and has no roof; move or narrow the dormer), `dormer_without_roof` (Tectora's own core: no roof of `dormer`, `value` m wide, is built because it stands wholly below the roof plane it stands on; raise its eave height or move it), `layer_left_out` (Tectora's own core: over the overhangs at the walls `edges`, or at a wall of `dormer`, two roofs lie one above the other and part of one is missing, so the area is too small; `value` is the overhang, not how much is missing: tell the user), `dormer_end_above_roof` (Tectora's own core: the end of `dormer`, where its roof comes down to the roof it stands on, stands `value` m above the roof under it and is closed with an upright face; area and lines are as built), `manual_face_crosses` (the hand-drawn face `face` index has an outline that crosses itself, corners out of order, so its area counts the difference of its two lobes; redraw it with the corners in order), `manual_faces_overlap` (hand-drawn faces `face` and `other_face` lie on each other over `value` m2 of plan, counted twice: ask whether one was drawn twice), `uncovered_plan` (joined buildings: `value` m2 of plan within this building's eave outline has no roof over it, the area is too small), `hidden_under_neighbour` (joined buildings: `value` m2 of this roof lies inside another building's walls under its roof, hidden yet counted; usually the overhang on a shared wall, which the user can set to 0), `buildings_coincide` (this building and another cover each other by `value` percent and both count: a copy left on its original), `inside_another` (a building wholly within another one's walls whose roof leaves the other roof's planes still adds area; keep a building that marks part of a face and give it the roof's pitch and eave height), `tower_base_below_roof` (the roof of the tower in `towers` starts `value` m below this building's roof around its shaft: part of it lies inside the roof yet is counted; raise its base_height), `tower_eave_below_roof` (the eave of the tower in `towers`, which its overhang carries down and out, lies `value` m below this building's roof around it: that part of it lies inside the roof yet is counted; reduce its overhang or raise its base_height), `object_partly_off_roof` (the one object of `objects`: `value` m2 of its plan has no roof under it, as after an edit of the walls; move, shrink or delete it), `window_past_face` (roof window `item` runs over a ridge, hip or valley: `value` m2 of it is not taken off here while export_list books the whole window; move it down the slope or make it smaller; with `code` `no_face` it lies on no face, its foot on the ridge or the top edge of the roof: nothing is taken off here and export_list has no row for it either; move it down the slope), `tower_roof_blocked` (the roof of the first tower in `towers` runs into the shaft of the second, or with one tower into this building beside it, `value` m higher there, and is counted in full: narrower tiers or overhang, or a higher base_height), `line_length_negative` (the lines of `code` on this building come to `value` m net, below zero: a chimney, opening or tower shaft a few millimetres longer than the roof line its edge lies on takes off its whole edge; the figures are kept, tell the user to check that object's size), `break_on_gable` (gable walls `edges` with pitch breaks and no half-hip: the first break is calculated as a half-hip; remove the breaks or set the half-hip meant), `break_below_half_hip` (gable walls `edges` with a pitch break at or below their half-hip: the calculation takes the break too, so the roof is not the half-hip's; move it above the half-hip or remove it), `no_eave_wall` (beside an `error`: every wall is a gable without a half-hip, so no roof plane rises; make the walls the roof rises from eaves), `manual_face_too_few_corners` (hand-drawn face `face` has `value` corners, fewer than three: no area, left out; set it again or remove it), `flat_roof_dormer` (`dormer` on a roof made flat: kept in the job, left out of the figures), `manual_without_building` (`value` hand-drawn items lie at no building yet count; `face`, `line`: the first of each; usually left behind by a deleted or moved building), `tower_without_building` (the tower in `towers` stands on no building and at none, the nearest `value` m away, yet counts); and these notices, which say the roof is sound as calculated: `far_from_origin` (the building is `value` m, 2.5 km or more, from the origin of the drawing, usually a slip in a typed coordinate; the figures are not affected), `manual_face_over_roof` (the hand-drawn face `face` lies over `value` m2 of the calculated roof and adds its area: right for a roof drawn over the main roof), `plane_over_wall` (a wing's plane runs on over the house's eave: no ridge of its own), `overhang_left_out` (part or all of the overhang, up to `value` m, of the walls `edges`, or of a wall of `dormer`, has no roof; that part is not in the area), `walls_near_line` (a plan turned and then rounded does not say whether the walls `edges`, `value` m apart in one direction, are meant on one line or with a small step; the likelier is calculated; with `code` `eave_height`: the eaves of the two walls, or the roof of one and the eave of the other where it gets there, are `value` m apart in height, less than 1 cm, and nothing says whether they are meant level), `merged_planes` (a wing's plane within 10 cm of the house's, calculated with it as one face), `unusual_face_size` (hand-drawn face `face` has `value` m2, over 10 000; with `code` `distance` it lies `value` m, over 1000, from every building: cm or mm typed as m), `unusual_face_pitch` (hand-drawn face `face`, steeper than 75°), `line_not_level` (hand-drawn eave or ridge `line`: one end `value` m above the other), `line_below_ground` (hand-drawn `line` goes down to `value` m), `line_typed_length` (hand-drawn `line`: its typed length of `value` m is over ten times the drawn one), `unusual_tower_height` (the roof of the tower in `towers` starts over 30 m up or is itself over 30 m tall), `tower_tier_on_point` (a tier up to `value` m wide stands on the point of the one under it on the tower in `towers`: nothing carries it), `unusual_tower_size` (the roof of the tower in `towers` reaches `value` m, over 3, beyond its shaft or is over three times as wide: m against cm). Two more notices are about a roof drawn by hand: `manual_only` (`value` hand-drawn faces and no building, `face` the first: they calculate no roof and give no 3D model; build the walls unless a flat take-off was asked for) and `manual_line_material` (the hand-drawn `lines` run along the outline of `face` but count with `materials`[0], while the face has `materials`[1]: set their `material` if they belong to it; a line that also runs along its own covering is not told). Tell the user about every warning and notice. A part the calculation gave no roof for carries `error` (`kind`, `message`; with kind `not_covered` a `reason`, e.g. `overhang`, `lean`, `courtyard`, and the `edges` at fault where known). `joined_with` lists the parts (`part` index, `name`) the calculation actually joined this part's roof with. A `warnings` list beside `parts` holds the warnings that belong to no building (a hand-drawn face whose outline crosses itself, or two lying on each other, or an odd hand-drawn line or face, or `manual_only`, in a job without a building). `input_notices` (also in get_project) lists what the wall bar marks and the results list: `unusual_overhang` (over 3 m), `unusual_height` (an eave height over 30 m), `unusual_length` (a wall over 200 m), `unusual_pitch` (a plane steeper than 75 degrees, `break` when it is a pitch break), `steep_pitch` (an eave without a break from 60 degrees: percent typed as degrees?), `unusual_size` (a building whose shorter side is under 1 m or longer one over 200 m), `unusual_building_height` (over 30 m), `unusual_line_length` (the hand-drawn line `line`, index as get_project lists it, counts over 200 m: its typed `length`, else its drawn length), each usually a lost decimal comma, `direction_change_stored` (the building was stored with walls without length that say a direction, `edge` the first, `value` how many: the roof is calculated with them, none can be added; say so when you delete one, the roof changes), and `half_hip_above_ridge` / `break_above_ridge` (`edge`, `break`, `value` = the ridge height: it changes nothing; a new half-hip starts halfway between eave and ridge at 50°, a new break 1.5 m above the last one but below the ridge at the pitch below less 20°); and with `object` (`kind`, `index`) `unusual_object_size` (a window or chimney with a side over 3 m, or any that takes over half its face; `value` m2 of roof), `unusual_pitch` (a dormer over 75°), `chimney_below_roof` and `dormer_below_roof` (`value` m under the roof), `chimney_too_high` (its top `value` m above the roof, over 20: check its height), `dormer_direction` (its front is turned `value` degrees off the fall line: turn it down the slope), `object_on_taller_building` (a window or opening within the walls of the lower building `part`, cut out of the taller roof over it: ask which roof it belongs to). `manual_faces` gives each hand-drawn face's area. `objects` counts the dormers, chimneys, windows and openings on and off the roof (`off_roof` indices, all of them where no building has a roof; `left_out` indices: not calculated because of a problem of their own, listed in `problems`, or a dormer left out of the roof calculation, which counts as off the roof too). A chimney or opening with an inward corner is cut out as drawn: leave it one outline. `problems` lists input left out of the calculation (`item`, `index`, `code`), e.g. a chimney or opening with `outline_crosses`: its outline crosses itself, so it is cut out of nothing; set it again with its corners in order, a hand-drawn line with `line_length` (a negative typed length) or a hand-drawn face with `face_pitch` (outside 0-89.9 degrees).",
        "inputSchema": schema(json!({ "id": { "type": "string" } }), &["id"]),
    })
}

pub(crate) fn calc_breakdown_tool() -> Value {
    json!({
        "name": "calc_breakdown",
        "description": "How the roof's quantities were calculated, step by step, as the app's Calculation tab shows it: per part the walls entered (length, pitch, eave height, overhang, material), every roof face as plan_area / cos(pitch) = gross, minus windows/chimneys = area (`engine_gross` is set where the core's own area differs from that formula by over 1 dm²), clad gables and openings; area per material with the faces it sums; every line by code as sqrt(dx²+dy²+dz²), minus deductions = total (with tiles and another covering, `coverings` gives how much of each code and of each line counts for each `material`); `uncounted` has the verges and shed top edges along gables with `roof_continues` and the steps between two such walls (also T), which no total holds. Use it to explain or check a result for the user. `part` (index from 0) limits the parts listed; totals stay for the whole roof.",
        "inputSchema": schema(json!({
            "id": { "type": "string" },
            "part": { "type": "integer", "minimum": 0, "description": "Only this part's walls, faces and lines." }
        }), &["id"]),
    })
}

pub(crate) fn roof_at_tool() -> Value {
    json!({
        "name": "roof_at",
        "description": "Heights of the calculated roof at plan points, as the editor uses them when it places an object or shows a chimney's height above the roof: per point `roof_height` (the highest roof face over it, dormers included), `host_height` and `pitch_deg` (the building's roof without dormer faces: what a chimney or dormer stands on), or null off the roof or inside a tower's shaft. A point inside the walls of a building whose roof is not calculated gives `roof: \"not_calculated\"` with the building (`part`, `name`) and calc's reason (`error`): there is no height to read, so correct the building first. Saves nothing.",
        "inputSchema": schema(json!({
            "id": { "type": "string" },
            "points": { "type": "array", "minItems": 1, "maxItems": 200, "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }, "description": "Plan points [x, y], m." }
        }), &["id", "points"]),
    })
}

pub(crate) fn line_details_tool() -> Value {
    json!({
        "name": "line_details",
        "description": "Details of every calculated roof line, as the editor shows them when the user points at or clicks a line in the plan or 3D: `kind` (eave, verge, ridge, hip, valley, pult, knick, gorge, abutment…), line `code`, end points `a`/`b` (x, y, z in m), true `length` and `plan_length`, the line's own `slope_deg`, the heights `z_low`/`z_high` of its ends above the ground, and the roof `faces` it bounds (`part`, `face`, `wall` index, `pitch_deg`, `material`). `part` (index from 0) limits the parts, `code` the line codes (e.g. \"F\" for ridges; \"O\" matches OL, OR and OS, \"W\" all abutments). `length` is the line as drawn; `counted_length` is what the results count (less the parts on or under chimneys, openings and dormers), and summed per code it gives `calc`'s line totals without hand-drawn lines. Each tower's roof lines follow the buildings' with `tower` and `tier` (index from 0) instead of `part` and `faces`, and `closed` for a ring around the tower (eave T, pitch break c, P; `a` = `b`, its first point) as against a hip G; giving `part` leaves them out. Buildings the calculation gave no roof are listed in `not_calculated` (`part`, `name`, `error`); when no line is left the call fails with that reason. `uncounted` (only when there is one) lists apart, with the same fields and `counted_length` 0, the edges along gables with `roof_continues` and the steps between two such walls, which the plan draws as not counted: these lines are in no total; their `length` summed per code is `calc`'s `uncounted_lines_m`.",
        "inputSchema": schema(json!({
            "id": { "type": "string" },
            "part": { "type": "integer", "minimum": 0, "description": "Only this part's lines." },
            "code": { "type": "string", "description": format!("Only lines of this line code, one of {}; \"O\" also matches OL, OR and OS, \"W\" also WV, WH and WS.", LINE_CODES.join(", ")) }
        }), &["id"]),
    })
}

pub(crate) fn export_list_tool() -> Value {
    let id = id_prop();
    json!({
        "name": "export_list",
        "description": "The roof as the text list TERRAN's Excel price sheet reads (the text the user copies with the copy button in the app's Export dialog): faces with pitch, area and rafter length, wall area and area by material, and line lengths by line type. On a roof with tiles and another covering (sheet metal on one wall, a tower), the face rows and the line totals are the tiles' only, so they differ from `calc`'s totals by the other coverings. Read-only, and the only export over MCP: its text follows fixed rules (the price sheet parses it) and nothing an AI passes changes it; the header date is the time of the call. Give it to the user verbatim; do not translate or reformat it. Files (the roof sheet as PDF, SVG or PNG) are exported by the user in the app's Export dialog. `summary` holds the same figures as data, as the Export dialog's tables show them (faces with pitch, area, deducted area and rafter length, windows, wall area, materials, lines).",
        "inputSchema": schema(json!({ "id": id }), &["id"]),
    })
}

/// The `part` a result is limited to: one the design has.
fn part_of(args: &Value, p: &Project) -> Result<Option<usize>, String> {
    let only = index_arg(args, "part", "a part index")?;
    match only {
        Some(i) if i >= p.parts.len() => Err(format!(
            "`part` {i} out of range: the design has {} parts",
            p.parts.len()
        )),
        _ => Ok(only),
    }
}

/// Why building `i` has no roof (`calc`'s error, or the input it is left out
/// for); `None` for one with a roof.
fn no_roof(p: &Project, geo: &RoofGeometry, i: usize) -> Option<Value> {
    use tectora_core::model::ProblemItem;
    if let Some(e) = &geo.error {
        return Some(crate::present::calc_error_in(e, p.parts.get(i)));
    }
    let input: Vec<String> = p
        .problems()
        .iter()
        .filter(|q| q.item == ProblemItem::Part && q.index == i)
        .map(|q| p.describe(q))
        .collect();
    if !input.is_empty() {
        // Left out for its input, as `calc.problems` says.
        return Some(json!({
            "kind": "input",
            "message": format!("the building is left out because of its input: {}", input.join("; ")),
        }));
    }
    geo.faces.is_empty().then(|| {
        json!({
            "message": "no roof faces: every wall is a gable, or the roof is covered by another building"
        })
    })
}

/// The lines of `geos` that are drawn and in no total (`PROD-013`), as the
/// counted ones are described.
fn uncounted_details(p: &Project, geos: &[RoofGeometry]) -> Vec<LineDetail> {
    if geos.iter().all(|g| g.uncounted_lines.is_empty()) {
        return Vec::new();
    }
    let alone: Vec<RoofGeometry> = geos
        .iter()
        .map(|g| RoofGeometry {
            faces: g.faces.clone(),
            lines: g.uncounted_lines.clone(),
            ..Default::default()
        })
        .collect();
    let mut out = tectora_core::lineinfo::line_details_of(p, &alone);
    out.iter_mut().for_each(|l| l.counted_length = 0.0);
    out
}

impl Server {
    pub(crate) fn calc(&self, args: &Value) -> ToolResult {
        let (id, p) = self.load(args)?;
        self.live(
            "calculating",
            Some(&p.name),
            format!("Calculating “{}”", p.name),
            Some(&id),
        );
        let geos = tectora_core::calc::generate_project(&p);
        let parts: Vec<Value> = p
            .parts
            .iter()
            .zip(&geos)
            .map(|(part, geo)| {
                // Net of the core's negative lines, as the totals.
                let q = tectora_core::quantities::part_quantities(geo);
                let mut v = json!({ "name": part.name, "quantities": q });
                if !geo.warnings.is_empty() {
                    v["warnings"] = geo.warnings.iter().map(warning).collect();
                }
                if let Some(e) = &geo.error {
                    v["error"] = crate::present::calc_error_in(e, Some(part));
                }
                if !geo.joined_with.is_empty() {
                    v["joined_with"] = geo
                        .joined_with
                        .iter()
                        .map(|&j| json!({ "part": j, "name": p.parts.get(j).map(|x| x.name.as_str()) }))
                        .collect();
                }
                v
            })
            .collect();
        let mut out = json!({
            "id": id,
            "total": quantities_of(&geos, &p),
            "parts": parts,
            "engine_version": tectora_core::snapshot::ENGINE_VERSION,
            "stored_result": tectora_core::snapshot::status_of(&geos, &p),
        });
        // Towers: each one's roof (already in the totals), walls,
        // tiers and shaft, without the rings the editor draws.
        if !p.towers.is_empty() {
            out["towers"] = p
                .towers
                .iter()
                .map(|t| {
                    let r = t.calculate();
                    let sh = tectora_core::tower::shaft(t, &p, &geos);
                    json!({
                        "label": t.label,
                        "roof_area_m2": r.as_ref().map(|r| round_area(r.roof_area())),
                        "wall_area_m2": r.as_ref().map(|r| round_area(r.wall_area())),
                        "top_height_m": r.as_ref().map(|r| round(r.top_height, 3)),
                        "tiers": r.as_ref().map(|r| r.tiers.iter().map(|k| {
                            let mut v = json!({
                                "kind": k.kind,
                                "pitch_deg": round(k.pitch_deg, 2),
                                "area_m2": round_area(k.area),
                                "material": k.material,
                                "top_height_m": round(k.top_height, 3),
                            });
                            // A rectangle's other pair of sides
                            // (audit r2 MATH-006); `pitch_deg` is
                            // then that of the width's sides.
                            if let Some(d) = k.depth_sides {
                                v["depth_sides"] = json!({
                                    "pitch_deg": round(d.pitch_deg, 2),
                                    "area_m2": round_area(d.area),
                                });
                            }
                            v
                        }).collect::<Vec<_>>()),
                        "flat_top_m2": r.as_ref().and_then(|r| r.cap.as_ref()).map(|c| round_area(c.area)),
                        // In a building whose roof failed the
                        // shaft's walls have no figure (ERR-005).
                        "shaft": {
                            "wall_area_m2": (!sh.roof_failed).then(|| round_area(sh.wall_area)),
                            "on_roof": sh.on_roof,
                            "roof_failed": sh.roof_failed,
                            "base_below_roof": sh.base_below_roof,
                        },
                    })
                })
                .collect();
        }
        // Input the calculation left out (a building with a wall
        // under 1 cm, …): its figures are missing from the totals.
        let problems = p.problems();
        if !problems.is_empty() {
            out["problems"] = serde_json::to_value(&problems).unwrap_or(Value::Null);
        }
        // Each hand-drawn face's area (in the totals already) and
        // the objects on and off the roof, as the Results panel
        // lists them.
        if !p.manual_faces.is_empty() {
            out["manual_faces"] = p
                .manual_faces
                .iter()
                .enumerate()
                .map(|(i, f)| json!({ "index": i, "label": f.label, "pitch_deg": f.pitch_deg, "area_m2": round_area(f.area()), "material": tectora_core::result::counted_material(f.material) }))
                .collect();
        }
        out["objects"] = object_counts(&p, &geos);
        // Chimneys and openings the calculation stopped on (not convex), by
        // index: only the former core did (ADR-0015), so none is listed.
        // One whose outline crosses itself is left out, listed in `problems`.
        let stopped = geos
            .iter()
            .filter_map(|g| g.error.as_ref())
            .any(|e| e.kind == tectora_core::result::CalcErrorKind::NonConvexOpening);
        let bad: Vec<Value> = [("chimney", &p.chimneys), ("roof_opening", &p.roof_openings)]
            .into_iter()
            .flat_map(|(kind, list)| {
                list.iter()
                    .enumerate()
                    .filter(|(_, c)| {
                        stopped
                            && c.corners.len() >= 3
                            && !tectora_core::planar::turns_one_way(&c.corners)
                            && !c.crosses()
                    })
                    .map(move |(i, _)| json!({ "kind": kind, "index": i }))
            })
            .collect();
        if !bad.is_empty() {
            out["non_convex_openings"] = Value::Array(bad);
        }
        // What the wall bar marks and the Results panel lists:
        // unusually large values (a lost decimal comma) and
        // half-hips / pitch breaks at or above the ridge.
        let notices = tectora_core::notices::input_notices(&p, &geos);
        if !notices.is_empty() {
            out["input_notices"] = json!(notices);
        }
        // Warnings that belong to no building (ERR-1901).
        let job = tectora_core::check::job_warnings(&p, &geos);
        if !job.is_empty() {
            out["warnings"] = job.iter().map(warning).collect();
        }
        // The one rule of the CLI, `calc` and the library card:
        // hand-drawn faces are a roof (audit 2026-11-21 ERR-202).
        let failed = tectora_core::quantities::parts_without_roof(&geos, &p);
        out["roof_state"] = json!(tectora_core::quantities::RoofCoverage::of(&p, failed));
        Ok(out)
    }

    pub(crate) fn calc_breakdown(&self, args: &Value) -> ToolResult {
        let (id, p) = self.load(args)?;
        let only = part_of(args, &p)?;
        self.live(
            "explaining",
            Some(&p.name),
            format!("Explaining the calculation of “{}”", p.name),
            Some(&id),
        );
        let b = tectora_core::breakdown::breakdown(&p);
        let mut v = serde_json::to_value(&b).map_err(|e| e.to_string())?;
        if let Some(i) = only {
            v["parts"] = json!([{ "index": i, "part": v["parts"][i].take() }]);
            for g in v["lines"].as_array_mut().into_iter().flatten() {
                if let Some(items) = g["items"].as_array_mut() {
                    items.retain(|l| l["part"].as_u64() == Some(i as u64));
                }
            }
        }
        v["id"] = json!(id);
        Ok(v)
    }

    pub(crate) fn roof_at(&self, args: &Value) -> ToolResult {
        let (id, p) = self.load(args)?;
        let pts: Vec<Vec<f64>> =
            serde_json::from_value(args.get("points").cloned().unwrap_or(Value::Null))
                .map_err(|_| "`points` must be a list of [x, y]".to_string())?;
        if pts.is_empty() || pts.len() > 200 {
            return Err("`points` must hold 1 to 200 points".into());
        }
        let mut plan = Vec::with_capacity(pts.len());
        for q in &pts {
            let [x, y] = q[..] else {
                return Err("each point must be [x, y]".into());
            };
            if !(x.is_finite() && y.is_finite())
                || x.abs() > tectora_core::model::MAX_COORD
                || y.abs() > tectora_core::model::MAX_COORD
            {
                return Err("a point is out of range".into());
            }
            plan.push(tectora_core::geom::Point2::new(x, y));
        }
        let geos = self.roof_of(&p).ok_or(ROOF_TOO_LONG)?;
        use tectora_core::edit::probe::{host_plane_at, roof_height_at};
        use tectora_core::edit::transform::inside_outline;
        // Inside a tower's shaft there is no roof: the buildings'
        // faces under it do not count (MATH-003).
        let shafts = tectora_core::edit::probe::tower_shafts(&p);
        let at: Vec<Value> = plan
            .iter()
            .map(|&q| match roof_height_at(&geos, q) {
                Some(_) if tectora_core::edit::probe::tower_at(&shafts, q).is_some() => {
                    Value::Null
                }
                None if tectora_core::edit::probe::tower_at(&shafts, q).is_some() => Value::Null,
                // Not "off the roof": the building under the point has none.
                None => (p.parts.iter().zip(&geos).enumerate())
                    .filter(|(_, (part, _))| inside_outline(part, q))
                    .find_map(|(i, (part, geo))| {
                        let why = no_roof(&p, geo, i)?;
                        Some(json!({
                            "x": q.x, "y": q.y, "roof": "not_calculated",
                            "part": i, "name": part.name, "error": why,
                        }))
                    })
                    .unwrap_or(Value::Null),
                Some(z) => {
                    let host = host_plane_at(&geos, q);
                    json!({
                        "x": q.x, "y": q.y,
                        "roof_height": round(z, 3),
                        "host_height": host.map(|(h, _)| round(h, 3)),
                        "pitch_deg": host.map(|(_, g)| round(g[0].hypot(g[1]).atan().to_degrees(), 2)),
                    })
                }
            })
            .collect();
        Ok(json!({ "id": id, "points": at }))
    }

    pub(crate) fn line_details(&self, args: &Value) -> ToolResult {
        let (id, p) = self.load(args)?;
        let only = part_of(args, &p)?;
        let code = match args.get("code") {
            None | Some(Value::Null) => None,
            Some(_) => {
                let c = arg_str(args, "code")?;
                // Case does not matter ("t" is T); an unknown code is
                // refused rather than answered with no lines.
                let known = LINE_CODES
                    .iter()
                    .find(|k| k.eq_ignore_ascii_case(c))
                    .ok_or_else(|| {
                        format!(
                            "`code` {c:?} is no line code; use one of {}",
                            LINE_CODES.join(", ")
                        )
                    })?;
                Some(known.to_string())
            }
        };
        self.live(
            "calculating",
            Some(&p.name),
            format!("Reading the roof lines of “{}”", p.name),
            Some(&id),
        );
        let (geos, lines, tower_lines, uncounted) = tectora_core::model::guarded(|| {
            let geos = tectora_core::calc::generate_project(&p);
            let lines = tectora_core::lineinfo::line_details_of(&p, &geos);
            let uncounted = uncounted_details(&p, &geos);
            let towers = tectora_core::lineinfo::tower_line_details(&p);
            (geos, lines, towers, uncounted)
        })?;
        // Buildings without a roof have no lines: say so instead of
        // an empty list that reads as "no such lines".
        let missing: Vec<Value> = geos
            .iter()
            .enumerate()
            .filter(|(i, _)| only.is_none_or(|k| k == *i))
            .filter_map(|(i, g)| {
                let why = no_roof(&p, g, i)?;
                Some(json!({
                    "part": i,
                    "name": p.parts.get(i).map(|x| x.name.clone()),
                    "error": why,
                }))
            })
            .collect();
        let keep = |c: &str| code.as_deref().is_none_or(|k| c.starts_with(k));
        let asked = |lines: Vec<LineDetail>| -> Vec<Value> {
            lines
                .into_iter()
                .filter(|l| only.is_none_or(|i| l.part == i))
                .filter(|l| keep(l.code))
                .map(|l| serde_json::to_value(l).unwrap_or(Value::Null))
                .collect()
        };
        let mut lines = asked(lines);
        let uncounted = asked(uncounted);
        // The towers' lines (audit MATH-013), with their tower and
        // tier and no part: a tower belongs to no building.
        if only.is_none() {
            lines.extend(
                tower_lines
                    .into_iter()
                    .filter(|l| keep(l.code))
                    .map(|l| serde_json::to_value(l).unwrap_or(Value::Null)),
            );
        }
        if lines.is_empty() && !missing.is_empty() {
            return Err(format!(
                "the roof is not calculated, so it has no lines: {}",
                missing
                    .iter()
                    .map(|m| format!(
                        "part {}: {}",
                        m["part"],
                        m["error"]["message"].as_str().unwrap_or("")
                    ))
                    .collect::<Vec<_>>()
                    .join("; ")
            ));
        }
        let mut out = json!({ "id": id, "lines": lines });
        if !uncounted.is_empty() {
            out["uncounted"] = json!(uncounted);
        }
        if !missing.is_empty() {
            out["not_calculated"] = Value::Array(missing);
        }
        Ok(out)
    }

    pub(crate) fn export_list(&self, args: &Value) -> ToolResult {
        let (id, p) = self.load(args)?;
        // The date of the call, never one an AI passes: the list's text is
        // fixed by the price sheet's rules (Jakub, 2026-12-18).
        let stamp = tectora_core::export::utc_stamp(tectora_core::store::now_ms());
        let title = if p.name.is_empty() {
            id.clone()
        } else {
            p.name.clone()
        };
        let opts = tectora_core::export::ListOptions::new(title, stamp);
        p.check_limits()?;
        // One calculation, looked at and written from (`INP-004`).
        let geos = tectora_core::work::calculate(|| tectora_core::calc::generate_project(&p))?;
        crate::present::export_ready_of(&geos, &p)?;
        // The list alone: the sheet is not drawn (HUNTC-001).
        // With the tables the Export dialog shows beside it.
        let (list, summary) = tectora_core::export::list_with_summary_from(&p, &geos, &opts)?;
        Ok(json!({ "id": id, "list": list, "summary": summary }))
    }
}
