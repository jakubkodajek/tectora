//! The shape of the answers: rounding, the warnings and calculation errors
//! in words, the quantities, heights and object counts of a job.

use serde_json::{Value, json};
use tectora_core::edit::Patches;
use tectora_core::quantities::{area_by_pitch_in, dacad_line_totals_of, roof_totals_of};
use tectora_core::roof::RoofGeometry;
use tectora_core::store::StoreError;
use tectora_core::{Project, RoofPart};

use crate::Server;

pub(crate) fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    // `+ 0.0`: a total a hair below zero (a roof an object took away
    // completely) rounds to -0.0, which JSON writes as "-0.0".
    (v * f).round() / f + 0.0
}

/// The objects on and off the roof by kind, as the Results panel counts them
/// ([`tectora_core::quantities::object_counts`]): `{total, on_roof, off_roof:
/// [indices], left_out: [indices]}`. A dormer the calculation left out is
/// listed as off the roof too (audit r22 HUNT-2101).
pub(crate) fn object_counts(
    p: &tectora_core::Project,
    geos: &[tectora_core::roof::RoofGeometry],
) -> Value {
    let mut counts = tectora_core::quantities::object_counts(p, geos);
    let d = &mut counts.dormers;
    d.off_roof.extend(&d.left_out);
    d.off_roof.sort_unstable();
    json!(counts)
}

/// Every object's placement (`edit::position`) merged with its facts
/// (`edit::facts`: host face, measured from eave or pitch break, plan and
/// slope area, a chimney's height above the roof, a window's outline, a
/// chimney's or opening's box), on one roof without objects (`bare`) and the
/// calculated one (`geos`). `null` for an object on no face.
pub(crate) fn placements_with_facts(
    p: &tectora_core::Project,
    bare: &[RoofGeometry],
    geos: &[RoofGeometry],
) -> Value {
    use tectora_core::edit::{facts, position};
    let pl = position::placements_on(p, bare);
    let fa = facts::facts_on(p, bare, geos);
    let merge = |a: &[Option<position::Placement>], b: &[Option<facts::ObjectFacts>]| -> Value {
        a.iter()
            .enumerate()
            .map(|(i, x)| {
                let mut v = json!(x);
                if let (Some(o), Some(f)) = (v.as_object_mut(), b.get(i).and_then(|f| f.as_ref()))
                    && let Value::Object(extra) = json!(f)
                {
                    o.extend(extra);
                }
                v
            })
            .collect()
    };
    json!({
        "dormers": merge(&pl.dormers, &fa.dormers),
        "chimneys": merge(&pl.chimneys, &fa.chimneys),
        "roof_openings": merge(&pl.roof_openings, &fa.roof_openings),
        "windows": merge(&pl.windows, &fa.windows),
    })
}

/// Edge table the agent can reason about (lengths are derived).
pub(crate) fn describe_part(part: &RoofPart) -> Value {
    let n = part.edges.len();
    let edges: Vec<Value> = part
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let b = part.edges[(i + 1) % n].start;
            let mut v = json!({
                "index": i,
                "from": [e.start.x, e.start.y],
                "to": [b.x, b.y],
                "length": round(e.start.distance(b), 3),
                "type": if e.is_gable() { "gable" } else { "eave" },
                "eave_height": e.eave_height,
                "overhang": e.overhang,
            });
            if !e.is_gable() {
                v["pitch_deg"] = json!(e.pitch_deg);
            }
            if let Some(h) = &e.half_hip {
                v["half_hip"] = json!(h);
            }
            if !e.breaks.is_empty() {
                v["breaks"] = json!(e.breaks);
            }
            if e.priority > 0 {
                v["priority"] = json!(e.priority);
            }
            if e.material != tectora_core::model::DEFAULT_MATERIAL {
                v["material"] = json!(e.material);
            }
            // The wall bar's "Clad gable" and a direction change's angle
            // (UI/MCP parity: both are shown and edited in the editor).
            if e.clad {
                v["clad"] = json!(true);
            }
            if e.roof_continues {
                v["roof_continues"] = json!(true);
            }
            if let Some(d) = e.direction_rad {
                v["direction_change"] = json!(true);
                v["direction_deg"] = json!(round(d.to_degrees().rem_euclid(360.0), 3));
            }
            v
        })
        .collect();
    json!({ "name": part.name, "building_height": part.building_height(), "edges": edges })
}

/// A plausibility warning of a calculated roof (`tectora_core::check`),
/// with what it means for whoever reads the result.
pub fn warning(w: &tectora_core::check::RoofWarning) -> Value {
    use tectora_core::check::{EAVE_HEIGHT, FAR, FLAT_ROOF, NO_FACE, ON_GROUND, WarningKind};
    let message = match w.kind {
        WarningKind::OutsideOutline => format!(
            "part of the roof lies up to {:.2} m outside the eave outline; check pitches and overhangs",
            w.value
        ),
        WarningKind::OverlappingFaces => format!(
            "roof faces pass through or overlap each other over {:.2} m2; quantities may be wrong",
            w.value
        ),
        WarningKind::AreaMismatch => format!(
            "reported area differs from the roof faces by {:.1} %; check the area",
            w.value * 100.0
        ),
        WarningKind::Covered => "no face of this part's roof is left after joining it with the other parts: another part covers it (a building drawn inside or on top of another); move or delete one of them".to_string(),
        WarningKind::CutExceedsFace => match w.item {
            Some(i) => format!(
                "roof window {i} (0-based), alone or with the other windows on its roof face, is {:.2} m2 larger than the face less what other objects take of it; what lies beyond the face is not taken off the roof area, but the price-sheet list books windows whole; check the window's size (cm typed as m, width and height swapped)",
                w.value
            ),
            None => format!(
                "more is deducted from a roof face than the face has ({:.2} m2 below zero), so the roof area is too small: usually a roof window larger than its face (cm typed as m, width and height swapped) or joined buildings; check the windows and the joins",
                w.value
            ),
        },
        WarningKind::DormerOffRoof => format!(
            "dormer {} (0-based) sits on no roof face, so it is left out of the result (no area, lines or material); move it onto the roof or delete it",
            w.dormer.unwrap_or(0)
        ),
        WarningKind::WindowOffRoof => format!(
            "roof window {} (0-based) sits on no roof face, so nothing is deducted for it and it is not in the result; move it onto the roof or delete it",
            w.item.unwrap_or(0)
        ),
        WarningKind::ChimneyOffRoof => format!(
            "chimney {} (0-based) lies on no roof face, so it cuts nothing and is not in the result; move it onto the roof or delete it",
            w.item.unwrap_or(0)
        ),
        WarningKind::OpeningOffRoof => format!(
            "roof opening {} (0-based) lies on no roof face, so it cuts nothing and is not in the result; move it onto the roof or delete it",
            w.item.unwrap_or(0)
        ),
        WarningKind::PlaneOverWall => {
            let (outer, inner) = (w.edges.first().map_or(0, |e| *e), w.edges.get(1).map_or(0, |e| *e));
            format!(
                "the roof plane of edge {outer} (0-based) is parallel to that of edge {inner} (same direction and pitch) and lies {:.2} m higher, so it runs on past edge {inner}'s eave as one plane: the part in front has no ridge of its own. If it should have one (a wing with a cross gable), make its side walls eaves and its front wall a gable or a hip",
                w.value
            )
        }
        WarningKind::MergedPlanes => {
            let (outer, inner) = (w.edges.first().map_or(0, |e| *e), w.edges.get(1).map_or(0, |e| *e));
            format!(
                "the roof planes of edges {outer} and {inner} (0-based) lie in one plane ({:.1} cm apart), so Tectora calculated them as one face, with edge {outer}'s eave in that plane. Tell the user; no change needed unless the planes were meant to differ",
                w.value * 100.0
            )
        }
        WarningKind::DormerNotCalculated => format!(
            "dormer {} (0-based) stops the roof calculation on its own (e.g. it reaches over a valley into another wing or past a roof edge), so the roof was calculated without it: its area, lines and material are missing. Tell the user; move or shrink the dormer",
            w.dormer.unwrap_or(0)
        ),
        WarningKind::HiddenUnderNeighbour => format!(
            "{:.2} m2 of this building's roof lies inside another building's walls, under that building's roof: hidden in its attic, yet counted in the area (usually the overhang of a wall standing on the other building's wall, where the join does not end the roof at that wall). The result is kept as calculated. Tell the user; setting that wall's overhang to 0 removes the hidden piece",
            w.value
        ),
        WarningKind::UncoveredPlan => format!(
            "{:.2} m2 of plan within this building's walls and overhangs has no roof face of any building over it, so the roof area is too small (the join of the roofs lost faces, e.g. two pyramid roofs in a row). The result is kept as calculated. Tell the user to check the roof at the join",
            w.value
        ),
        WarningKind::DoubledLine if w.line.is_some() => format!(
            "hand-drawn line {} (0-based) lies on a calculated roof line of its code or on another hand-drawn line, so {:.2} m of it is counted twice; the figures are kept. Tell the user; if it only traces the other line, remove it with set_manual (give the `lines` to keep)",
            w.line.unwrap_or(0),
            w.value
        ),
        WarningKind::ObjectPartlyOffRoof => format!(
            "{} (0-based) lies partly off the roof: {:.2} m2 of its plan has no roof under it, as after an edit of the walls. What it takes off the roof may not be what was meant; tell the user, and move it onto the roof, make it smaller or delete it",
            one_named(&w.objects),
            w.value
        ),
        WarningKind::WindowPastFace if w.code.as_deref() == Some(NO_FACE) => format!(
            "roof window {} (0-based) lies on no roof face, because its foot is on the ridge or the top edge of the roof: none of its {:.2} m2 is taken off the roof area, and export_list has no row for it either. Tell the user; move the window down the slope",
            w.item.unwrap_or(0),
            w.value
        ),
        WarningKind::WindowPastFace => format!(
            "roof window {} (0-based) runs past the roof face it lies on (over a ridge, hip or valley): {:.2} m2 of it is not taken off the roof area here, but the price-sheet list books the whole window, so export_list gives a smaller area than calc. Tell the user; move the window down the slope or make it smaller",
            w.item.unwrap_or(0),
            w.value
        ),
        WarningKind::TowerRoofBlocked => {
            let what = match w.towers.get(1) {
                Some(j) => format!("the shaft of {}, which goes on above it", towers_named(&[*j])),
                None => "this building beside it, whose roof is higher there".to_string(),
            };
            format!(
                "the roof of {} runs into {what} ({:.2} m higher), and all of it is counted; make its tiers or overhang narrower, raise its base_height or move it (set_tower), or tell the user",
                towers_named(&w.towers[..w.towers.len().min(1)]),
                w.value
            )
        }
        WarningKind::UnusualFaceSize if w.code.as_deref() == Some(FAR) => format!(
            "note: hand-drawn face {} (0-based) lies {:.0} m from every building, yet its area counts; check its corners (cm or mm typed as m)",
            w.face.unwrap_or(0),
            w.value
        ),
        WarningKind::UnusualFaceSize => format!(
            "note: hand-drawn face {} (0-based) has {:.0} m2, unusually large; check its corners (cm or mm typed as m)",
            w.face.unwrap_or(0),
            w.value
        ),
        WarningKind::UnusualFacePitch => format!(
            "note: hand-drawn face {} (0-based) has a pitch of {:.1} degrees, unusually steep: its area is many times its plan. Check it (percent typed as degrees)",
            w.face.unwrap_or(0),
            w.value
        ),
        WarningKind::LineNotLevel if w.code.as_deref() == Some(ON_GROUND) => format!(
            "note: hand-drawn line {} (0-based) runs from the roof down to an end at height 0, so its length counts {:.2} m of height too; give that end on the roof ([x, y] within 0.25 m of it, or [x, y, z])",
            w.line.unwrap_or(0),
            w.value
        ),
        WarningKind::LineNotLevel => format!(
            "note: hand-drawn line {} (0-based) is an eave (T) or a ridge (F), but one end lies {:.2} m above the other; these are level as a rule, so check its code and heights",
            w.line.unwrap_or(0),
            w.value
        ),
        WarningKind::LineBelowGround => format!(
            "note: hand-drawn line {} (0-based) goes down to {:.2} m, below the ground; check its heights",
            w.line.unwrap_or(0),
            w.value
        ),
        WarningKind::LineTypedLength => format!(
            "note: hand-drawn line {} (0-based) counts its typed length of {:.2} m, more than ten times the drawn one; check the decimal point",
            w.line.unwrap_or(0),
            w.value
        ),
        WarningKind::UnusualTowerHeight => format!(
            "note: the roof of {} starts {:.1} m above the ground or is itself that tall, which is unusual; check base_height and the rises of its tiers",
            towers_named(&w.towers),
            w.value
        ),
        WarningKind::TowerTierOnPoint => format!(
            "note: a tier up to {:.2} m wide stands on the point of the one under it on {} (`top_width` 0 there), where nothing carries it; the figures count it. Give the lower tier a width, or delete what is above it",
            w.value,
            towers_named(&w.towers)
        ),
        WarningKind::UnusualTowerSize => format!(
            "note: the roof of {} reaches {:.2} m beyond its shaft or is over three times as wide, which is unusual; check the `top_width`, `bulge` and `overhang` of its tiers (m against cm)",
            towers_named(&w.towers),
            w.value
        ),
        WarningKind::FlatRoofDormer => format!(
            "dormer {} (0-based) stands on a flat roof, which has no dormers: it stays in the job and is left out of the figures. Make the roof pitched (set_roof_options) or delete it",
            w.dormer.unwrap_or(0)
        ),
        WarningKind::ManualWithoutBuilding => format!(
            "{:.0} hand-drawn item(s) that count lie at no building (first: {}): each is farther from every one than it is large. Usually what was left when a building was deleted or moved; delete them if so (set_manual, delete_items)",
            w.value,
            [w.face.map(|i| format!("face {i}")), w.line.map(|i| format!("line {i}"))]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(", ")
        ),
        WarningKind::ManualOnly => format!(
            "note: this job has {:.0} hand-drawn face(s) and no building. The hand-drawn faces calculate no roof and give no 3D model: they only add their area, without a ridge, hip, valley, eave or height, and hand-drawn lines count just as they are given. To model the roof, build its walls: create_project or add_part with the outline and a roof definition per wall, or face_to_part for a footprint traced as a face (tectora_guide topic `roof-plan` for a plan that shows only roof faces). Keep it so only when the user asked for a flat take-off of areas, and tell the user",
            w.value
        ),
        WarningKind::ManualLineMaterial => {
            let lines: Vec<String> = w.lines.iter().map(usize::to_string).collect();
            let material = |i: usize| w.materials.get(i).copied().unwrap_or(1);
            format!(
                "note: hand-drawn line(s) {} (0-based) run along the outline of hand-drawn face {} (material {}) but count with material {}: a line counts with its own `material`, not its face's. If they bound that covering, send them again with `material` {} (set_manual); the figures are kept as counted",
                lines.join(", "),
                w.face.unwrap_or(0),
                material(1),
                material(0),
                material(1)
            )
        }
        WarningKind::TowerWithoutBuilding => format!(
            "{} stands on no building and at none (the nearest is {:.2} m away), and its roof counts in full. Move it to its building (set_tower) or delete it; a tower that stands free is right as it is",
            towers_named(&w.towers),
            w.value
        ),
        WarningKind::DoubledLine => format!(
            "roof lines of the joined roofs lie on top of each other, so {:.2} m is counted twice and one of the two lines usually has a code the roof does not have (a hip reported once more as an oblique verge where two hip roofs with different eave heights touch); the result is kept as calculated. Tell the user to check the line lengths at the join",
            w.value
        ),
        WarningKind::FarFromOrigin => format!(
            "the building stands {:.1} km from the origin of the drawing, which is usually a slip in a typed coordinate; the figures are not affected. Check the corners with the user, and move the building if it is one (transform_part)",
            w.value / 1000.0
        ),
        WarningKind::NoRoofArea if !w.towers.is_empty() => format!(
            "the roof of this building has no area (0.00 m2): the shaft of {} covers the whole building and took all of its roof; make the tower smaller (cm typed as m?) or move it",
            towers_named(&w.towers)
        ),
        WarningKind::NoRoofArea => "the roof of this building has no area (0.00 m2): a chimney or roof opening larger than the roof took all of it (cm typed as m), or the outline itself is only centimetres in size; check the chimneys and openings, the size of the outline and the eave heights".to_string(),
        WarningKind::ObjectsOverlap => format!(
            "{}{:.0} pair(s) of objects on this roof lie on top of each other in plan (windows, chimneys, roof openings, dormers, tower shafts, also a dormer running into a shaft); a roof window is still deducted whole, so what it shares is taken off twice; chimneys, openings and shafts that overlap are cut out once. Usually one object was added twice: delete the duplicate; a dormer in a shaft: move it clear of the tower",
            two_named(&w.objects),
            w.value
        ),
        WarningKind::DormerAboveRoof => match w.dormer {
            Some(d) => format!(
                "dormer {d} (0-based): its roof rises {:.2} m above the highest point of its building's roof; area and lines are as built (Tectora's own core). Tell the user",
                w.value
            ),
            None => format!(
                "a dormer rises {:.2} m above the highest point of the roof it sits on: its roof misses the roof face before the ridge, so the area and line lengths are too large; lower the dormer's pitch or eave height",
                w.value
            ),
        },
        WarningKind::InsideAnother => "this building's walls lie wholly within another building's walls and its roof, outside the other roof's planes, still adds area and lines; check whether it is a copy left on its original or a building added twice. A building that marks part of a roof face (for example another material) is meant: keep it and give it the pitch and eave height of the roof around it".to_string(),
        WarningKind::MergedMaterials if w.code.as_deref() == Some(FLAT_ROOF) => format!(
            "a flat roof has one covering, the material of edge 0: that of edge {} (0-based) is not used, so the area per material is not what was set. Tell the user; give all walls the covering meant (update_edges `all` with `material`)",
            w.edges.get(1).map_or(0, |e| *e)
        ),
        WarningKind::BuildingsCoincide => format!(
            "this building and another one each cover {:.0} % or more of the other's plan, and both roofs count: probably a copy left on its original. Move it clear or delete one",
            w.value.floor()
        ),
        WarningKind::MergedMaterials => {
            let (kept, lost) = (w.edges.first(), w.edges.get(1));
            format!(
                "edges {} and {} (0-based) are in line with the same eave height and overhang but have different roof materials; the calculation joins them into one roof plane in the material of edge {}, so edge {}'s material is not in the area per material. Tell the user: their area per material is not what they set",
                kept.map_or(0, |e| *e),
                lost.map_or(0, |e| *e),
                kept.map_or(0, |e| *e),
                lost.map_or(0, |e| *e),
            )
        }
        WarningKind::ManualFaceCrosses => format!(
            "hand-drawn face {} (0-based) has an outline that crosses itself (its corners are not in order around the face), so its area counts the difference of its two lobes, not the face; the area is kept as counted. Tell the user and set the face again with set_manual, corners in order",
            w.face.unwrap_or(0)
        ),
        WarningKind::ManualFacesOverlap => format!(
            "hand-drawn faces {} and {} (0-based) lie on each other over {:.2} m2 of plan, so that plan is counted twice in the area (a face drawn twice, or one traced inside another); the areas are kept as counted. Tell the user; if it is a mistake, remove or reshape one of them with set_manual",
            w.face.unwrap_or(0),
            w.other_face.unwrap_or(0),
            w.value
        ),
        WarningKind::ManualFaceOverRoof => format!(
            "note: hand-drawn face {} (0-based) lies over {:.2} m2 of the calculated roof in plan, and its area is added to the roof's. Right for a roof drawn by hand on top of the main roof (a dormer or porch roof); if it traces a roof that is already calculated, tell the user",
            w.face.unwrap_or(0),
            w.value
        ),
        WarningKind::TowerBaseBelowRoof => format!(
            "the roof of {} starts {:.2} m below this building's roof around its shaft (its base_height is under the roof, e.g. after the building was raised), so part of the tower's roof lies inside this roof yet is counted in full, and its shaft has no walls above the roof; raise the tower's base_height (set_tower) or tell the user",
            towers_named(&w.towers),
            w.value
        ),
        WarningKind::LineLengthNegative => format!(
            "the {} lines of this building come to {:.3} m net: a chimney, opening or tower shaft a few millimetres longer than the roof line its edge lies on takes off its whole edge, so the total is below zero (the figures are kept). Tell the user to check that object's size",
            w.code.as_deref().unwrap_or("?"),
            w.value
        ),
        WarningKind::TowerEaveBelowRoof => format!(
            "the eave of {} lies {:.2} m below this building's roof around it: its overhang carries the tower's first tier down and out under this roof, so that part of the tower's roof lies inside this roof yet is counted in full; reduce the tower's overhang or raise its base_height (set_tower), or tell the user",
            towers_named(&w.towers),
            w.value
        ),
        WarningKind::BreakOnGable => format!(
            "gable edges {:?} (0-based) have pitch breaks and no half-hip: the calculation takes the first break as a half-hip at its height, so the gable is hipped above it (the figures are kept). Tell the user; remove the breaks (update_edges breaks: null) or give the gable a half_hip if that was meant",
            w.edges
        ),
        WarningKind::BreakBelowHalfHip => format!(
            "gable edges {:?} (0-based) have a pitch break at or below their half-hip: the calculation takes the break too, so the gable's roof starts at the break or has its pitch, not the half-hip's (the figures are kept); a new one like it is refused. Tell the user; move the break above the half-hip or remove it (update_edges breaks)",
            w.edges
        ),
        WarningKind::LayerLeftOut => {
            let at = match w.dormer {
                Some(d) => format!("dormer {d} (0-based), at one of its walls"),
                None => format!("the walls with edges {:?} (0-based)", w.edges),
            };
            format!(
                "{at}: two roofs lie one above the other over the overhangs there (these walls' overhang is up to {:.2} m), and only one of them is calculated along part of the walls. The other is missing, so the area is too small; how much is not known. Tell the user before the area goes into an offer; overhangs or eave heights chosen so that the two roofs do not lie over each other remove it",
                w.value
            )
        }
        WarningKind::OverhangLeftOut => match w.dormer {
            Some(d) => format!(
                "dormer {d} (0-based): part or all of the overhang ({:.2} m) of one of the dormer's walls has no roof; that part is not in the area. A notice, the figures of the rest are right. Pass it on; setting that dormer wall's overhang to 0 removes it",
                w.value
            ),
            None => format!(
                "part or all of the overhang (up to {:.2} m) of the walls with edges {:?} (0-based) has no roof; that part is not in the area. A notice, the figures of the rest are right. Pass it on; setting their overhang to 0 removes it",
                w.value, w.edges
            ),
        },
        WarningKind::WallsNearLine if w.code.as_deref() == Some(EAVE_HEIGHT) => {
            // Never told as no gap at all.
            let mm = match w.value * 1000.0 {
                mm if mm < 0.1 => "less than 0.1".to_string(),
                mm => format!("{mm:.1}"),
            };
            let which = match w.edges[..] {
                [a] => format!(
                    "the eave of edge {a} (0-based) and an eave of the building beside it are {mm} mm apart in height"
                ),
                _ => format!(
                    "the roofs of edges {:?} (0-based) meet at heights {mm} mm apart (their eaves; for eaves drawn at other heights the roof of one edge, where it reaches the eave line of the other, against that eave, and there every millimetre can decide which roof goes on)",
                    w.edges
                ),
            };
            format!(
                "{which}: up to 5 mm eaves are calculated as level, and the two roofs meet; farther apart the lower roof goes under the overhang of the higher or, where the two walls are in one line, the flatter roof may go on along both. The difference can be many m2, and nothing says which is meant. A notice, the roof is sound as calculated. Ask the user, and set both to one eave_height if they are meant level, or a centimetre or more apart if not; for eaves drawn at other heights check eave_height, pitch_deg and overhang of both edges"
            )
        }
        WarningKind::WallsNearLine => {
            let drawn = "the plan is rounded to a grid after it was turned, so it does not say whether they are meant on one line or with a small step between them; the roof is calculated with the likelier of the two";
            let ask = "A notice, the roof is sound as calculated. Ask the user which is meant only if it matters: a step is drawn clearly by moving that wall at least three grid steps off the line, one line by drawing both walls along the axes or with exact corners";
            match w.edges[..] {
                [a, b] => format!(
                    "edges {a} and {b} (0-based) run {:.1} cm apart in one direction: {drawn}. {ask}",
                    w.value * 100.0
                ),
                _ => format!(
                    "edge {} (0-based) runs {:.1} cm beside a wall of another building in the same direction: {drawn}. {ask}",
                    w.edges.first().map_or(0, |e| *e),
                    w.value * 100.0
                ),
            }
        }
        WarningKind::DormerBesideBuilding => format!(
            "dormer {} (0-based): {:.2} m of its front lies beside the building, where no roof of the building is under it, so that part of the dormer has no roof and adds no area or lines. Tell the user; moving the dormer onto the roof or narrowing it removes it",
            w.dormer.map_or(0, |d| d),
            w.value
        ),
        WarningKind::DormerWithoutRoof => format!(
            "dormer {} (0-based, {:.2} m wide): no roof of it is built, because none of it lies above the roof plane it stands on (it stands wholly below that plane, e.g. its eave too low behind a ridge), so it adds no area or lines. Tell the user; raising its eave height or moving it removes it",
            w.dormer.map_or(0, |d| d),
            w.value
        ),
        WarningKind::DormerEndAboveRoof => format!(
            "dormer {} (0-based): its end, where its roof comes down to the roof it stands on, stands {:.2} m above the roof under it and is closed with an upright face; area and lines are as built. Tell the user",
            w.dormer.map_or(0, |d| d),
            w.value
        ),
        WarningKind::NoEaveWall => "no wall of this building carries a roof plane: every wall is a gable without a half-hip, so the roof cannot close. Make the walls the roof rises from eaves (update_edges gable: false), e.g. the long sides of a gable roof".to_string(),
        WarningKind::ManualFaceTooFewCorners => format!(
            "hand-drawn face {} (0-based) has {:.0} corner(s), fewer than three, so it has no area and is left out of the result. Tell the user; set it again with set_manual (three corners or more) or remove it",
            w.face.unwrap_or(0),
            w.value
        ),
    };
    let mut v = json!({ "kind": w.kind, "value": w.value, "message": message });
    if !w.edges.is_empty() {
        v["edges"] = json!(w.edges);
    }
    if let Some(d) = w.dormer {
        v["dormer"] = json!(d);
    }
    if let Some(i) = w.item {
        v["item"] = json!(i);
    }
    if let Some(f) = w.face {
        v["face"] = json!(f);
    }
    if let Some(f) = w.other_face {
        v["other_face"] = json!(f);
    }
    if let Some(l) = w.line {
        v["line"] = json!(l);
    }
    if !w.lines.is_empty() {
        v["lines"] = json!(w.lines);
    }
    if !w.materials.is_empty() {
        v["materials"] = json!(w.materials);
    }
    if !w.towers.is_empty() {
        v["towers"] = json!(w.towers);
    }
    if !w.objects.is_empty() {
        v["objects"] = json!(w.objects);
    }
    if let Some(c) = &w.code {
        v["code"] = json!(c);
    }
    v
}

/// "chimney 0": the object a warning names.
fn one_named(objects: &[tectora_core::edit::transform::ItemRef]) -> String {
    use tectora_core::edit::onroof::kind_name;
    objects.first().map_or_else(
        || "an object".to_string(),
        |o| format!("{} {}", kind_name(o.kind), o.index),
    )
}

/// "roof window 0 lies on chimney 1 (0-based): " before the sentence that
/// counts the pairs; nothing without a pair.
fn two_named(objects: &[tectora_core::edit::transform::ItemRef]) -> String {
    use tectora_core::edit::onroof::kind_name;
    match objects {
        [a, b] => format!(
            "{} {} lies on {} {} (0-based): ",
            kind_name(a.kind),
            a.index,
            kind_name(b.kind),
            b.index
        ),
        _ => String::new(),
    }
}

/// "tower 2 (0-based)" or "towers 0, 3 (0-based)".
pub(crate) fn towers_named(towers: &[usize]) -> String {
    let list: Vec<String> = towers.iter().map(usize::to_string).collect();
    let noun = if towers.len() == 1 { "tower" } else { "towers" };
    format!("{noun} {} (0-based)", list.join(", "))
}

/// The roof line codes `line_details` filters by (DACAD's codes as
/// `RoofLine::dacad_code` gives them; O and W also match their kinds).
pub(crate) const LINE_CODES: [&str; 15] = [
    "T", "F", "G", "K", "O", "OL", "OR", "OS", "P", "c", "S", "W", "WV", "WH", "WS",
];

/// Why the calculation gave no roof for a part, in English and without
/// the calculation's own (German) text: the AI passes it on to the user.
pub fn calc_error(e: &tectora_core::roof::CalcError) -> Value {
    calc_error_in(e, None)
}

/// Why Tectora's own core gives a building no roof (`DEP-006`), in words an
/// AI client can act on.
fn not_covered(reason: tectora_core::roof::NotCoveredReason) -> &'static str {
    use tectora_core::roof::NotCoveredReason as R;
    match reason {
        R::Overhang => {
            "the roof cannot be calculated: the overhang of a higher eave over a lower roof has no single solution here; reduce the overhang at the higher eave or level the eave heights of the neighbouring walls"
        }
        R::Lean => {
            "the roof cannot be calculated: a wall or its pitch break over 90° leans past its eave line, or over another building, a dormer, a chimney, an opening or a roof window; reduce the pitch or move the object"
        }
        R::Courtyard => {
            "the roof cannot be calculated: the overhangs close the building's courtyard; reduce the overhangs of the walls around it or widen it"
        }
        R::CladGable => {
            "the roof cannot be calculated: another building stands against a clad gable; set `clad` of that gable to false or move the buildings apart"
        }
        R::NoRoofPlane => {
            "the roof cannot be calculated: no wall carries a roof plane; make the walls the roof rises from eaves"
        }
        R::Open => {
            "the roof cannot be calculated: its faces do not close; adjust the pitch or length of the wall changed last"
        }
        R::Input => {
            "the roof cannot be calculated: the building's outline is not valid; walls must not cross or touch, and each needs a length and a pitch"
        }
        R::TooComplex => {
            "the roof cannot be calculated: the building is too complex; simplify its outline or split it into several buildings"
        }
        R::Internal => {
            "the roof cannot be calculated: the result failed the calculation's own check; undo the last change or adjust the pitches, and tell the user to report the job as a bug"
        }
    }
}

/// [`calc_error`] of the building `part`: one none of whose walls carries a
/// roof plane (all gables, no half-hip) is told so instead of the advice
/// about pitches and lengths, which cannot help (audit r24 HUNT-2305).
pub fn calc_error_in(
    e: &tectora_core::roof::CalcError,
    part: Option<&tectora_core::RoofPart>,
) -> Value {
    use tectora_core::roof::CalcErrorKind;
    let mut v = json!({ "kind": e.kind });
    // Why the own core gives no roof (`DEP-006`).
    if let Some(reason) = e.reason {
        v["reason"] = json!(reason);
    }
    if let Some(w) = part.and_then(tectora_core::check::no_eave_wall) {
        v["message"] = warning(&w)["message"].clone();
        if !e.parts.is_empty() {
            v["failing_parts"] = json!(e.parts);
        }
        return v;
    }
    let message = match e.kind {
        CalcErrorKind::OpenFaces => {
            "the roof cannot be calculated: its faces do not close; adjust the pitch or length of the wall changed last (a very low pitch or a pitch break above the ridge often does it)"
        }
        CalcErrorKind::NoSolution => {
            "no roof fits these walls and pitches; check pitches and eave heights (very different pitches on neighbouring walls often have no solution)"
        }
        CalcErrorKind::NonConvexOpening => {
            "a chimney or roof opening is not convex, so no roof is calculated; give it no inward corners or split it"
        }
        CalcErrorKind::Cut => {
            "two roof planes never meet, so no roof is calculated; check pitches and short walls"
        }
        CalcErrorKind::Geometry => {
            "the roof geometry is invalid (a wall too short or an extreme pitch), so no roof is calculated"
        }
        CalcErrorKind::NoEnd => {
            "the roof calculation does not finish for this roof; undo the last change or adjust the pitches"
        }
        CalcErrorKind::NotCovered => {
            "the roof cannot be calculated; undo the last change or adjust the pitches, eave heights and overhangs"
        }
    };
    let message = e.reason.map_or(message, not_covered);
    // The sentences add up: each says something the others do not
    // (review ERR-005: the second used to overwrite the first).
    let mut text = message.to_string();
    // A tower's shaft is cut out like a chimney: name the tower, not a
    // chimney the job may not have (audit 2026-11-28 ERR-005).
    if !e.towers.is_empty() {
        v["towers"] = json!(e.towers);
        if e.kind == CalcErrorKind::NonConvexOpening {
            text = format!(
                "the shaft of {} is not convex where it is cut out of the roof, so no roof is calculated; change its corner radius or number of sides",
                towers_named(&e.towers)
            );
        }
    }
    // The walls at fault.
    if e.reason.is_some() {
        if !e.edges.is_empty() {
            v["edges"] = json!(e.edges);
            let edges: Vec<String> = e.edges.iter().map(|i| i.to_string()).collect();
            text.push_str(&format!(
                ". At fault: edges {} (0-based) of this building",
                edges.join(", ")
            ));
        }
    } else if let [outer, inner] = e.edges[..] {
        v["edges"] = json!(e.edges);
        text.push_str(&format!(
            ". The roof planes of edges {outer} and {inner} (0-based) are parallel (same direction and pitch) and edge {outer}'s lies in or a little below edge {inner}'s, so they never meet: raise edge {outer}'s eave, make the side walls beside edge {outer} gables (one shared plane), or, for a wing with its own ridge, make its side walls eaves and its front wall a gable or a hip"
        ));
    }
    // Which buildings end with the error on their own too: fix those; the
    // others are calculated without them (review ARCH-002).
    if !e.parts.is_empty() {
        v["failing_parts"] = json!(e.parts);
        text.push_str(if e.reason.is_some() {
            ". The building(s) in failing_parts (indices) have no roof for this reason; the other buildings are calculated without them"
        } else {
            ". The building(s) in failing_parts (indices) fail on their own; the other buildings are calculated without them"
        });
    }
    v["message"] = text.into();
    v
}

/// Refuses an export while a building has no roof or input is left out:
/// its figures would be missing from the sheet, as the editor's Export is
/// blocked then too. `geos` are the roofs of `project`.
pub(crate) fn export_ready_of(geos: &[RoofGeometry], project: &Project) -> Result<(), String> {
    // No building and no hand-drawn face: no figures, as `store_result`
    // and the CLI say (HUNT-305 item 4).
    if tectora_core::export::ready::is_empty(project) {
        return Err("not exported: the job has no building, so there are no figures to export; nothing was written".into());
    }
    let Some(t) = roof_trouble_of(geos, project) else {
        // What is left out and is no problem of the job: a hand-drawn face
        // without an outline (`DATA-006`).
        return tectora_core::export::ready::check_input(project).map_err(|why| {
            format!("not exported: {why}. Fix the job first; nothing was written.")
        });
    };
    // Its own sentence, nothing of the write path's "Saved, but … revert"
    // (ERR-008): nothing was saved, and there is nothing to revert.
    let mut why: Vec<String> = Vec::new();
    for e in t["roof_errors"].as_array().into_iter().flatten() {
        why.push(format!(
            "building {} has no roof ({}: {})",
            e["part"],
            e["error"]["kind"].as_str().unwrap_or("error"),
            e["error"]["message"].as_str().unwrap_or("")
        ));
    }
    for p in t["problems"].as_array().into_iter().flatten() {
        let edge = p["edge"]
            .as_u64()
            .map(|e| format!(", wall {e}"))
            .unwrap_or_default();
        why.push(format!(
            "{} {}{edge} is left out ({})",
            p["item"].as_str().unwrap_or("item"),
            p["index"],
            p["code"].as_str().unwrap_or("problem")
        ));
    }
    for c in t["cut_exceeds_face"].as_array().into_iter().flatten() {
        why.push(format!(
            "building {}: {}",
            c["part"],
            c["message"]
                .as_str()
                .unwrap_or("a face lost more than it has")
        ));
    }
    Err(format!(
        "not exported: {}. Fix the job first (calc lists the details); nothing was written.",
        why.join("; ")
    ))
}

/// The buildings without a roof after a write, and the input problems that
/// left a building out, so an AI learns at once that its change broke a
/// roof instead of reading "Saved" (review ERR-003). Empty when all is well.
pub(crate) fn roof_trouble_of(geos: &[RoofGeometry], project: &Project) -> Option<Value> {
    // One rule for the app's export, the offer and this answer (`DATA-006`).
    let b = tectora_core::export::ready::blocks(geos, project)?;
    let errors: Vec<Value> = (b.without_roof.iter())
        .filter_map(|&i| {
            let e = geos.get(i)?.error.as_ref()?;
            let part = project.parts.get(i);
            Some(json!({ "part": i, "name": part.map(|p| p.name.as_str()), "error": calc_error_in(e, part) }))
        })
        .collect();
    let problems: Vec<Value> = (b.problems.iter())
        .map(|p| serde_json::to_value(p).unwrap_or(Value::Null))
        .collect();
    // A face that lost more than it has: a negative area reaches the totals
    // (HUNTC-003).
    let cut: Vec<Value> = (b.cuts.iter())
        .map(|(i, w)| {
            let mut v = warning(w);
            v["part"] = json!(i);
            v
        })
        .collect();
    let mut out = json!({
        "message": "Saved, but some roofs are not calculated or have a negative face; fix them (or revert this change) before you continue",
        "roof_errors": errors,
        "problems": problems,
    });
    if !cut.is_empty() {
        out["cut_exceeds_face"] = Value::Array(cut);
    }
    Some(out)
}

/// A store error as a tool's refusal: every one begins with its code
/// (`StoreError::code`), where a client looks for it, and not with the job's
/// id. A text that begins with a code of its own is left as it is
/// (`objects_overlap`, and the rule a revert would break, `INP-007`). A tool
/// that has better words for a case gives those instead.
pub(crate) fn coded(e: StoreError) -> String {
    let text = e.to_string();
    let rule = matches!(e, StoreError::NotBuildable { .. });
    let own = (text.split_once(':'))
        .is_some_and(|(c, _)| c == e.code() || (rule && crate::protocol::known_code(c)));
    if own {
        text
    } else {
        format!("{}: {text}", e.code())
    }
}

/// A file error of a tool as text that begins with its code (`not_a_file:
/// /path/x.pdf: not a regular file …`), as [`coded`] gives the check
/// session's refusals: the AI reads why, and the log keeps the core's code
/// instead of guessing it from the text, which begins with a path (review
/// 2026-12-12 ARCH-002). A detail that already begins with its code is
/// left as it is.
pub(crate) fn coded_file(e: tectora_core::store::FileError) -> String {
    if e.detail
        .strip_prefix(e.code)
        .is_some_and(|r| r.starts_with(':'))
    {
        e.detail
    } else {
        format!("{}: {}", e.code, e.detail)
    }
}

/// A revert that wrote over a job file another program had made
/// unreadable says so, for the AI to tell the user (audit 2026-11-23
/// ERR-1502).
pub(crate) fn replaced_note(out: &mut Value, repaired: bool) {
    if repaired {
        out["replaced_unreadable_file"] = json!(true);
        out["note"] = json!(
            "the job file could not be read (another program had damaged it or nested it too deep); it was replaced with the restored version: tell the user"
        );
    }
}

/// What `calc` says about the roof beside its figures, on the answer of a
/// write (PAR-001): `roof_trouble`, `warnings` (each with `part`; one that
/// belongs to no building without it) and `input_notices`. `geos` are the
/// job's roofs, `None` when they take too long to calculate here: then only
/// the notices that need no roof are given.
pub(crate) fn roof_notes_into(out: &mut Value, geos: Option<&[RoofGeometry]>, project: &Project) {
    let notices = match geos {
        Some(geos) => {
            if let Some(t) = roof_trouble_of(geos, project) {
                out["roof_trouble"] = t;
            }
            // An AI hears about a roof that looks wrong at the write that
            // made it (HUNT-106).
            let mut warnings: Vec<Value> = geos
                .iter()
                .enumerate()
                .flat_map(|(i, g)| {
                    g.warnings.iter().map(move |w| {
                        let mut v = warning(w);
                        v["part"] = json!(i);
                        v
                    })
                })
                .collect();
            let job = tectora_core::check::job_warnings(project, geos);
            warnings.extend(job.iter().map(warning));
            if !warnings.is_empty() {
                out["warnings"] = Value::Array(warnings);
            }
            tectora_core::notices::input_notices(project, geos)
        }
        None => tectora_core::notices::unusual_input(project),
    };
    if !notices.is_empty() {
        out["input_notices"] = json!(notices);
    }
    low_buildings_into(out, project);
}

/// `building_height_below_eave` on the answer of a write and of
/// `get_project`: the buildings whose own height lies under their highest
/// eave, as where the eaves were raised alone. No figure of the roof depends on
/// it, so nothing is refused. A height nobody set follows the lowest eave and
/// is not told.
pub(crate) fn low_buildings_into(out: &mut Value, project: &Project) {
    let low: Vec<Value> = (project.parts.iter().enumerate())
        .filter_map(|(i, part)| {
            let height = part.height?;
            let eaves = part.edges.iter().filter(|e| !e.is_gable());
            let eave = eaves.map(|e| e.eave_height).reduce(f64::max)?;
            (height < eave - 0.005).then(|| {
                json!({
                    "part": i,
                    "building_height": height,
                    "highest_eave": eave,
                    "message": format!(
                        "the building height {height} m is under the highest eave at {eave} m: the top of the walls is usually at the eave or above it. No roof figure depends on it. Where the drawing gives the wall top, set it: set_part_height with `height`, which moves the roof along, then give the eave heights again"
                    ),
                })
            })
        })
        .collect();
    if !low.is_empty() {
        out["building_height_below_eave"] = Value::Array(low);
    }
}

/// The status of a job as its file names it.
pub(crate) fn status_name(project: &Project) -> String {
    serde_json::to_value(project.job.status)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Puts `stored_result` on the answer when the figures the offer was made
/// with differ from the roof now, and says so in a sentence.
pub(crate) fn stored_differs_into(
    out: &mut Value,
    geos: &[RoofGeometry],
    project: &Project,
) -> Option<String> {
    let st =
        tectora_core::snapshot::status_of(geos, project).filter(|st| !st.differences.is_empty())?;
    let status = status_name(project);
    let area = st.differences.iter().find(|d| d.key == "roof_area");
    let figures = area.map_or(String::new(), |d| {
        format!(
            " (roof area stored {} m², now {} m²)",
            round(d.stored, 2),
            round(d.current, 2)
        )
    });
    out["stored_result"] = json!({ "status": status, "differences": st.differences });
    Some(format!(
        "The job is `{status}` and its stored offer figures differ from the roof now{figures}: tell the user, and call store_result only if they want the offer figures replaced."
    ))
}

/// What a revert did to the job beside its roof: `job_state` with the status
/// and the stored roof area before and after, where one of them changed, and
/// a sentence that says so.
fn job_state_into(out: &mut Value, before: &Project, after: &Project) -> Option<String> {
    let (was, now) = (status_name(before), status_name(after));
    // The figures alone: the same ones stored again at another time are no
    // other offer.
    let figures = |p: &Project| {
        p.result_snapshot.clone().map(|mut r| {
            (r.taken_ms, r.engine_version) = (0, String::new());
            r
        })
    };
    let (had, has) = (figures(before), figures(after));
    if was == now && had == has {
        return None;
    }
    let area = |p: &Project| p.result_snapshot.as_ref().map(|r| round(r.roof_area, 2));
    out["job_state"] = json!({
        "status": { "before": was, "after": now },
        "stored_area_m2": { "before": area(before), "after": area(after) },
    });
    let mut said = Vec::new();
    if was != now {
        said.push(format!("the job is `{now}` now, it was `{was}`"));
    }
    match (&had, &has) {
        (Some(_), None) => said.push("its stored offer figures are gone".to_string()),
        (None, Some(_)) => said.push("it has stored offer figures again".to_string()),
        (a, b) if a != b => said.push("its stored offer figures are other ones".to_string()),
        _ => {}
    }
    Some(format!(
        "The revert changed more than the design: {}. Tell the user.",
        said.join(", ")
    ))
}

impl Server {
    /// [`roof_notes_into`] of job `id` as a tool put it into the library (a
    /// copy, a restore, an import): what calc would say about the roof that
    /// came with it.
    pub(crate) fn stored_notes_into(&self, out: &mut Value, id: &str) {
        let job = self.store.load(id).ok();
        if let Some(p) = job.filter(|p| p.check_limits().is_ok()) {
            roof_notes_into(out, self.roof_of(&p).as_deref(), &p);
        }
    }

    /// The answer of a revert from `before` to `after`: the figures, what
    /// `calc` says about the roof ([`roof_notes_into`]), and in `note` what
    /// became of the job's status and stored result, as a write says it.
    pub(crate) fn revert_answer(
        &self,
        id: &str,
        before: &Project,
        done: &tectora_core::store::RevertedChanges,
    ) -> Value {
        let (after, repaired) = (&done.project, done.repaired);
        let mut out = json!({ "id": id, "reverted": true });
        let geos = self.roof_of(after);
        roof_notes_into(&mut out, geos.as_deref(), after);
        self.quantities_into(&mut out, after, geos.as_deref());
        replaced_note(&mut out, repaired);
        let mut said: Vec<String> = Vec::new();
        said.extend(out["note"].as_str().map(str::to_string));
        said.extend(job_state_into(&mut out, before, after));
        said.extend(geos.and_then(|g| stored_differs_into(&mut out, &g, after)));
        if !said.is_empty() {
            out["note"] = json!(said.join(" "));
        }
        review_not_written_into(&mut out, done.review_not_written, id);
        out
    }

    /// The job's quantities for an answer, or null with a note when the
    /// roof takes too long to calculate here (`geos` of [`Server::roof_of`]).
    fn quantities_into(&self, out: &mut Value, project: &Project, geos: Option<&[RoofGeometry]>) {
        match geos {
            Some(geos) => out["quantities"] = crate::tools::library::job_quantities(geos, project),
            None => {
                out["quantities"] = Value::Null;
                out["calculation_note"] = json!(
                    "the roof of this job takes too long to calculate here, so no figures are given. Call calc on it (it has its own limit) and tell the user."
                );
            }
        }
    }
}

/// `review_not_written` and the words for it in `note`, for a write whose
/// review state beside the job could not be written (`DATA-004`); nothing else.
pub(crate) fn review_not_written_into(out: &mut Value, not_written: bool, id: &str) {
    not_written_into(
        out,
        not_written,
        "review_not_written",
        &format!(
            "The change is in the job, but the review state beside it could not be written (.activity/{id}.baseline.json in the jobs folder); Tectora catches it up from the change log at the next read. Tell the user that this file cannot be written."
        ),
    );
}

/// Sets `key` and adds `told` to the answer's `note` when a file beside the
/// job could not be written, for a write that is done (`DATA-004`).
pub(crate) fn not_written_into(out: &mut Value, not_written: bool, key: &str, told: &str) {
    if !not_written {
        return;
    }
    out[key] = json!(true);
    let note = out["note"].as_str().map(|n| format!("{n} {told}"));
    out["note"] = json!(note.unwrap_or_else(|| told.to_string()));
}

/// What a delete or a restore answers when the trash note of a file removed
/// from the job earlier could not be updated.
pub(crate) const TRASH_NOTE_NOT_WRITTEN: &str = "The note of a file that was removed from this job earlier could not be updated in the trash (.trash in the jobs folder): the file is kept there and may not go back into the job. Tell the user that this folder cannot be written.";

/// What a restore answers when the job is back but cannot be opened
/// (`DATA-003`): why, and where its file is.
pub(crate) fn restored_unreadable_note(
    id: &str,
    broken: &tectora_core::store::BrokenFile,
) -> String {
    let why = match broken.code {
        "newer_format" => "was saved by a newer Tectora, which alone can open it",
        "unreadable" => "is damaged and could not be read",
        _ => "could not be read",
    };
    format!(
        "The job is back in the library, but its file {id}.tectora in the jobs folder {why} ({}): tell the user, no tool can open this job.",
        broken.detail
    )
}

/// `quantities` of roofs already calculated: one request calculates the
/// roof once and hands it to every total (review ARCH-006).
pub(crate) fn quantities_of(geos: &[RoofGeometry], project: &Project) -> Value {
    let t = roof_totals_of(geos, project);
    let codes = dacad_line_totals_of(geos, project);
    let groups = tectora_core::quantities::line_group_totals(&codes, &t);
    let mut q = json!({
        "roof_area_m2": round(t.roof_area, 2),
        "ridge_height_m": round(t.ridge_height, 2),
        "hip_count": t.hip_count,
        "valley_count": t.valley_count,
        "lines_by_dacad_code_m": codes,
        // The app's O and W rows: the sums of their codes above (audit r24
        // ARCH-2304).
        "line_groups_m": groups,
        "area_by_pitch_m2": area_by_pitch_in(geos, project)
            .iter()
            .map(|&(p, a)| json!({ "pitch_deg": p, "area": a }))
            .collect::<Vec<_>>(),
        "area_by_material_m2": t
            .area_by_material
            .iter()
            .map(|&(m, a)| json!({ "material": m, "name": project.material_label(m), "area": round(a, 2) }))
            .collect::<Vec<_>>(),
    });
    // With more than one material: the lines each one's offer needs.
    let by_line = tectora_core::quantities::lines_by_material_in(geos, project);
    if by_line.len() > 1 {
        q["lines_by_material_m"] = by_line
            .into_iter()
            .map(|(m, lines)| json!({ "material": m, "name": project.material_label(m), "lines_by_dacad_code_m": lines }))
            .collect();
    }
    // Tiles and another covering: the app's line rows, the tiles' lines (as
    // the price list gives them) apart from each other covering's (PROD-007).
    if let Some(c) = tectora_core::export::covering_lines_of(project, geos) {
        q["covering_lines_m"] = json!(c);
    }
    // The verges past which the roof goes on: in none of the lengths above
    // (PROD-013).
    if let Some(u) = tectora_core::quantities::uncounted_lines_of(geos) {
        q["uncounted_lines_m"] = json!(u);
    }
    q["heights_m"] = heights(geos, project);
    q
}

/// The heights a section drawing labels, per part
/// ([`tectora_core::quantities::heights_of`]), as `calc` lists them.
pub(crate) fn heights(geos: &[RoofGeometry], project: &Project) -> Value {
    tectora_core::quantities::heights_of(geos, project)
        .into_iter()
        .map(|h| {
            json!({
                "part": h.part,
                "name": h.name,
                "eaves": h.eaves,
                "pitch_breaks": h.pitch_breaks,
                "top": h.top.map_or(Value::Null, |t| json!(round(t, 2))),
            })
        })
        .collect()
}

pub(crate) fn patches_json(patches: &Patches) -> Value {
    json!(
        patches
            .iter()
            .map(|(k, p)| json!({ "edge": k, "set": p }))
            .collect::<Vec<_>>()
    )
}

/// The `lines_off_roof` of a write's answer (`GEO-012`, `INP-007`).
pub(crate) fn lines_off_roof(off: &[tectora_core::check::LineOffRoof]) -> Value {
    let one = |l: &tectora_core::check::LineOffRoof| {
        if l.beside_roof {
            return json!({
                "kind": "line_off_roof",
                "line": l.line,
                "value": l.value,
                "beside_roof": true,
                "message": format!(
                    "note: hand-drawn line {} (0-based) lay on the roof of a tower that is gone from there, and no roof is under an end of it now; its length still counts. Remove it with delete_items or draw it anew (set_manual)",
                    l.line
                ),
            });
        }
        json!({
            "kind": "line_off_roof",
            "line": l.line,
            "value": l.value,
            "message": format!(
                "note: hand-drawn line {} (0-based) lay on the roof, and after this change an end of it lies {:.2} m above or under the roof; its length still counts as drawn. Set its ends again as [x, y] (set_manual) to lay it on the roof",
                l.line, l.value
            ),
        })
    };
    off.iter().map(one).collect()
}

/// Most readings a write's answer lists of those it moved, and of those it
/// dropped.
const MAX_READINGS_TOLD: usize = 20;

/// Names the readings the edit from `before` to `after` moved with their walls
/// and those it took out (`PAR-014`), each list cut with its `_total`; `why`:
/// the reason of the latter. Nothing where none moved.
pub(crate) fn readings_told_into(
    out: &mut Value,
    before: &Project,
    after: &Project,
    why: impl Fn(&tectora_core::model::Reading) -> tectora_core::edit::follow::Why,
) {
    let told = tectora_core::edit::follow::told(before, after, why);
    let short = |n: usize| n.min(MAX_READINGS_TOLD);
    let (moved, dropped) = (told.moved.len(), told.dropped.len());
    for (key, total, n, list) in [
        (
            "readings_moved",
            "readings_moved_total",
            moved,
            json!(told.moved[..short(moved)]),
        ),
        (
            "readings_dropped",
            "readings_dropped_total",
            dropped,
            json!(told.dropped[..short(dropped)]),
        ),
    ] {
        if n > 0 {
            out[key] = list;
        }
        if n > MAX_READINGS_TOLD {
            out[total] = json!(n);
        }
    }
}
