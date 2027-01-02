//! The faces of the joined roof: each face cut by the solids of the
//! other buildings and by the blocks.

use crate::Refusal;
use crate::geom::boxes::{apart, boxed, span};
use crate::geom::lines::stretch;
use crate::geom::poly::{
    Plane, Poly, Tag, Where, area, clean, clip, common, locate, triangles, without,
};
use crate::geom::poly::{against, all_without, clip_meeting};
use crate::predicates::POINT_EPS_X16;
use crate::predicates::{
    BESIDE_EPS, DRAWN_EPS, PARALLEL_EPS, POINT_EPS, SURFACE_EPS, V2, flat, signed_area,
};
use crate::roof::{Line, LineKind, RoofError};

use super::hidden::{Filed, Hiders, Kept, Surface, ends_on_a_wall, on_a_roof, seen, sheets};
use super::pairs::{lying_on_each_other, once, one_as_built, side_by_side, without_stretches};
use super::prepare::{
    Part, above_host, corner_to_corner, ends_under, one_askew_surface, one_plane_measured_square,
    overhangs_meet, within,
};
use super::strips::{
    Carry, against_a_block, carried_stretch, ended, level_as_a_whole, onto_the_face_beyond, own_on,
    without_narrow_strips, without_strips_beside_blocks,
};
use super::{Block, BlockKind, Building, Joined, JoinedLine, Piece, Strip, Taken};

/// A face of a building in a step of
/// [`Joiner::each_dormer`](super::Joiner::each_dormer).
#[derive(Debug, Clone, Copy)]
pub struct FaceCut<'s> {
    pub part: usize,
    pub face: usize,
    /// Its pieces, as the join gives them.
    pub pieces: &'s [Piece],
    /// The box (lowest and highest `x` and `y`) of what the step's dormer
    /// took of it, `None` where it took nothing.
    pub took: Option<[f64; 4]>,
}

/// Of each line found where a face ends on another building: its
/// building, face, the other building, the line, its name as a whole and
/// the other's face it meets.
type Found = (usize, usize, usize, Line, Named, Option<(usize, usize)>);

/// What the face loop of [`joined`] finds besides the pieces.
#[derive(Default)]
struct FoundLines {
    /// The lines where a face ends on another building: the two buildings
    /// and the line; for a line where two planes meet or a face ends on a
    /// wall, its names if it is level and if not (it is named once it is
    /// known whole, `level_as_a_whole`); and the face of the other
    /// building the face meets, where it meets a plane.
    found: Vec<Found>,
    /// Of the lines found, those a strip taken out carried to the face
    /// beyond it.
    found_carried: Vec<bool>,
    /// The lines a roof has alone that run along a side of a strip taken
    /// out of a face (its building and face) go to the face beyond it.
    carried_own: Vec<(usize, usize, Carry)>,
}

/// The buildings of a join, prepared as parts, and its blocks.
#[derive(Clone, Copy)]
struct JoinIn<'a, 'b, 'c> {
    buildings: &'a [Building<'b>],
    parts: &'a [Part],
    blocks: &'a [Block<'c>],
}

/// A face of a building as the other buildings cut it, before the blocks
/// are cut out of it: its pieces, the sides that mark what cut them, and
/// what the narrow strips taken out of it carried. It depends on the
/// parts alone, not on the blocks.
pub(super) type FaceStart = (Vec<Poly>, Vec<(V2, V2, Tag)>, Vec<Carry>);

/// The join of `buildings`, the last `dormers` of them dormers, prepared
/// as `parts`. `starts` holds the faces as the other buildings cut them
/// where an earlier join of the same parts found them (they are taken
/// from it), or is filled for a later one.
pub(super) fn joined(
    buildings: &[Building<'_>],
    dormers: usize,
    parts: &[Part],
    blocks: &[Block<'_>],
    starts: &mut Option<Vec<FaceStart>>,
) -> Result<Joined, RoofError> {
    let (holes, hole_tris) = hole_outlines(blocks)?;
    let mut out = Joined::default();
    let j = JoinIn {
        buildings,
        parts,
        blocks,
    };
    let mut acc = FoundLines::default();
    match starts {
        Some(found) => cut_faces(&j, &hole_tris, &mut out, &mut acc, Starts::Found(found))?,
        None => {
            let mut found = Vec::new();
            cut_faces(&j, &hole_tris, &mut out, &mut acc, Starts::Find(&mut found))?;
            *starts = Some(found);
        }
    }
    let FoundLines {
        mut found,
        found_carried,
        carried_own,
    } = acc;
    // A line carried over a strip lies on the edge of the face beyond it,
    // in that face's plane.
    for ((a, fi, _, line, _, _), carried) in found.iter_mut().zip(&found_carried) {
        if *carried {
            onto_the_face_beyond(&out.pieces, parts, (*a, *fi), line);
        }
    }
    let surface = surface_of(parts, &out.pieces);
    let sheets = sheets(&surface);
    let filed = Filed::new(parts, &holes, &surface, &sheets);
    let by = Hiders {
        parts,
        holes: &holes,
        surface: &surface,
        sheets: &sheets,
        filed: &filed,
    };
    let (met, met_of, met_faces) = met_lines(&by, blocks, &found);
    let (own, own_face) = own_lines(&by, &j, &carried_own, &out.pieces);
    // Of each such face, what of it is built and how high it lies: its
    // area and the height of its middle (MODEL-018, a left and a right
    // verge on one line).
    let mut built: std::collections::BTreeMap<(usize, usize), (f64, f64)> =
        std::collections::BTreeMap::new();
    for p in &out.pieces {
        let n = p.polygon.len().max(1) as f64;
        let e = built.entry((p.part, p.face)).or_default();
        e.0 += p.area;
        e.1 += p.area * p.polygon.iter().map(|q| q[2]).sum::<f64>() / n;
    }
    let built = |part: usize, face: usize| match built.get(&(part, face)) {
        Some(&(area, z)) if area > 0.0 => (area, z / area),
        _ => (0.0, f64::INFINITY),
    };
    let faces: Vec<Option<(f64, f64)>> = own
        .iter()
        .zip(&own_face)
        .map(|(l, f)| f.map(|f| built(l.part, f)))
        .collect();
    let own = lying_on_each_other(buildings, own, &faces);
    let of: Vec<(usize, Option<usize>)> =
        own.iter().map(|l| (l.part, None)).chain(met_of).collect();
    // The faces each line is a line of: of a line a roof has alone, its
    // building's faces of its walls.
    let line_faces: Vec<Vec<(usize, usize)>> = own
        .iter()
        .map(|l| {
            buildings[l.part]
                .roof
                .faces
                .iter()
                .enumerate()
                .filter(|(_, f)| l.line.walls.contains(&Some(f.wall)))
                .map(|(i, _)| (l.part, i))
                .collect()
        })
        .chain(met_faces)
        .collect();
    let mut lines = own;
    lines.extend(met);
    // Lines that lie on each other are one line, as built (MODEL-018).
    let (lines, of) = one_as_built(lines, of, &line_faces, &out.pieces);
    // Lines of two buildings side by side closer than drawn are one, and
    // the strip between them is not built (MODEL-018).
    let (lines, strips) = side_by_side(lines, &of);
    take_strips(parts, strips, &mut out);
    // A line found where a face ends on another building may be one a
    // roof has alone already: it is counted once.
    out.lines = lines;
    out.lines = once(std::mem::take(&mut out.lines));
    out.lines.retain(|l| l.line.length() > POINT_EPS);
    if out.pieces.iter().any(|p| !p.area.is_finite())
        || out
            .lines
            .iter()
            .any(|l| l.line.a.iter().chain(&l.line.b).any(|v| !v.is_finite()))
    {
        return Err(RoofError::NotFinite);
    }
    under_leans(buildings, dormers, &holes, &out)?;
    Ok(out)
}

/// The outline of every chimney and opening, counterclockwise, and its
/// triangles.
#[allow(clippy::type_complexity)]
fn hole_outlines(blocks: &[Block<'_>]) -> Result<(Vec<Vec<V2>>, Vec<Vec<Poly>>), RoofError> {
    let mut holes: Vec<Vec<V2>> = Vec::with_capacity(blocks.len());
    let mut hole_tris: Vec<Vec<Poly>> = Vec::with_capacity(blocks.len());
    for (k, b) in blocks.iter().enumerate() {
        let mut outline = clean(b.outline);
        if outline.len() < 3 || outline.iter().any(|q| !q.is_finite()) {
            return Err(RoofError::Input("a chimney or opening without an outline"));
        }
        if signed_area(&outline) < 0.0 {
            outline.reverse();
        }
        hole_tris.push(triangles(&outline, |_| Tag::Block(k))?);
        holes.push(outline);
    }
    Ok((holes, hole_tris))
}

/// Every face of the buildings cut by the other buildings and by the
/// blocks (`hole_tris`): its pieces and what each block took of it into
/// `out`, the lines along the sides of what cut it into `acc`.
fn cut_faces(
    j: &JoinIn<'_, '_, '_>,
    hole_tris: &[Vec<Poly>],
    out: &mut Joined,
    acc: &mut FoundLines,
    mut starts: Starts<'_>,
) -> Result<(), RoofError> {
    let parts = j.parts;
    // What is left of each face of the buildings gone through, before
    // chimneys and openings are cut out of it.
    let mut kept: Vec<Vec<Vec<Poly>>> = parts
        .iter()
        .map(|p| vec![Vec::new(); p.faces.len()])
        .collect();
    // The faces gone through so far.
    let mut count = 0;
    for (a, pa) in parts.iter().enumerate() {
        for (fi, (plan, plane)) in pa.faces.iter().enumerate() {
            if plan.len() < 3 {
                continue;
            }
            let (mut pieces, mut marks, carries) = match &mut starts {
                Starts::Found(found) => found[count].clone(),
                Starts::Find(found) => {
                    let (mut pieces, mut marks) = start(pa, fi)?;
                    // A face whose box lies clear of this one's cuts
                    // nothing from it and none of its sides lies against
                    // a piece of it. (A piece may reach past its face's
                    // box by the tolerance of the cut that made it, a
                    // little more at a sharp corner; the margin is wider
                    // than that for corners over a few degrees.)
                    for b in 0..parts.len() {
                        let _ = cut_by(parts, &kept, a, fi, b, &mut pieces, &mut marks);
                    }
                    let carries = without_narrow_strips(&mut pieces, &marks);
                    found.push((pieces.clone(), marks.clone(), carries.clone()));
                    (pieces, marks, carries)
                }
            };
            count += 1;
            for c in &carries {
                if c.tag == Tag::Own {
                    acc.carried_own.push((a, fi, *c));
                }
            }
            let carried: Vec<(V2, V2, Tag)> = carries
                .iter()
                .filter(|c| c.tag != Tag::Own)
                .map(|c| (c.to.1, c.to.0, c.tag))
                .collect();
            kept[a][fi] = pieces
                .iter()
                .map(|p| p.iter().map(|(q, _)| (*q, Tag::Inner)).collect())
                .collect();
            let rise = (1.0 + plane.g.dot(plane.g)).sqrt();
            let taken = out.taken.len();
            take_blocks(
                &mut pieces,
                &mut marks,
                hole_tris,
                a,
                fi,
                rise,
                &mut out.taken,
            );
            if out.taken.len() > taken {
                let goes_on = |p: V2, n: V2| goes_on_beside(parts, a, fi, p, n);
                for (strip, plan_area) in without_strips_beside_blocks(&mut pieces, &marks, goes_on)
                {
                    out.strips.push(Strip {
                        part: a,
                        face: fi,
                        outline: strip.iter().map(|(q, _)| *q).collect(),
                        area: plan_area * rise,
                        plan_area,
                    });
                }
            }
            let at = |q: V2| [q.x, q.y, plane.at(q)];
            for p in &pieces {
                out.pieces.push(Piece {
                    part: a,
                    face: fi,
                    polygon: p.iter().map(|(q, _)| at(*q)).collect(),
                    area: area(p) * rise,
                });
            }
            crate::work::tick(pieces.len());
            mark_lines(j, a, fi, &pieces, &marks, &carried, acc);
        }
    }
    Ok(())
}

/// Whether the roof goes on in one plane with face `fi` of part `a` just beside
/// its point `p` towards `n`: another face of it, or of another building, lies
/// there in that plane as drawn.
fn goes_on_beside(parts: &[Part], a: usize, fi: usize, p: V2, n: V2) -> bool {
    let (pa, q) = (&parts[a], p + n * BESIDE_EPS);
    let m = [q.x, q.y, q.x, q.y];
    crate::work::tick(parts.len());
    (parts.iter().enumerate())
        .filter(|(_, pb)| !apart(&m, &pb.around, POINT_EPS))
        .any(|(b, pb)| {
            crate::work::tick(pb.faces.len());
            (pb.faces.iter().enumerate()).any(|(gi, (plan, plane))| {
                (b, gi) != (a, fi)
                    && plan.len() >= 3
                    && !apart(&m, &pb.boxes[gi], POINT_EPS)
                    && locate(plan, q) != Where::Outside
                    && (one_plane_measured_square(&pa.faces[fi].1, plane, q)
                        || b != a && one_askew_surface(pa, fi, pb, gi))
            })
        })
}

/// The faces as the other buildings cut them: found by an earlier join
/// of the same parts, or to be found and kept, face by face in order.
enum Starts<'s> {
    Found(&'s [FaceStart]),
    Find(&'s mut Vec<FaceStart>),
}

/// Cuts the chimneys and openings (`hole_tris`) out of the pieces of face
/// `fi` of part `a`, marks their sides, and books what each took.
fn take_blocks(
    pieces: &mut Vec<Poly>,
    marks: &mut Vec<(V2, V2, Tag)>,
    hole_tris: &[Vec<Poly>],
    a: usize,
    fi: usize,
    rise: f64,
    taken: &mut Vec<Taken>,
) {
    for (k, tris) in hole_tris.iter().enumerate() {
        crate::work::tick(pieces.len());
        let before: f64 = pieces.iter().map(area).sum();
        for cutter in tris {
            let m = cutter.len();
            for i in 0..m {
                if matches!(cutter[i].1, Tag::Block(..)) {
                    marks.push((cutter[i].0, cutter[(i + 1) % m].0, cutter[i].1));
                }
            }
            all_without(pieces, cutter);
        }
        let left: f64 = pieces.iter().map(area).sum();
        if before - left > 0.0 {
            taken.push(Taken {
                block: k,
                part: a,
                face: fi,
                area: (before - left) * rise,
                plan_area: before - left,
            });
        }
    }
}

/// The lines along the marks of face `fi` of part `a` and along the sides
/// `carried` to it over a strip, named by what made them, into `acc`.
fn mark_lines(
    j: &JoinIn<'_, '_, '_>,
    a: usize,
    fi: usize,
    pieces: &[Poly],
    marks: &[(V2, V2, Tag)],
    carried: &[(V2, V2, Tag)],
    acc: &mut FoundLines,
) {
    let JoinIn {
        buildings,
        parts,
        blocks,
    } = *j;
    let pa = &parts[a];
    let plane = &pa.faces[fi].1;
    let FoundLines {
        found,
        found_carried,
        ..
    } = acc;
    let at = |q: V2| [q.x, q.y, plane.at(q)];
    let boxes: Vec<[f64; 4]> = pieces.iter().map(span).collect();
    for (k, &(ma, mb, tag)) in marks.iter().chain(carried).enumerate() {
        let is_carried = k >= marks.len();
        crate::work::tick(1);
        let Some(u) = (mb - ma).unit() else { continue };
        // The side the pieces lie on.
        let into = -u.left();
        // A side of a chimney or an opening is one line in the
        // plane, level or not as the whole side is (MODEL-019),
        // however the pieces of the face it runs along are cut.
        let whole = matches!(tag, Tag::Block(_))
            .then(|| flat(plane.at(ma) - plane.at(mb), (mb - ma).len()));
        let along = if is_carried {
            vec![(ma, mb)]
        } else {
            against(pieces, &boxes, ma, mb)
        };
        for (q, r) in along {
            let level = whole.unwrap_or_else(|| flat(plane.at(q) - plane.at(r), (r - q).len()));
            // Where the face meets another plane or its host: a
            // gutter where both planes rise away from it, else a
            // break (one goes on rising at another pitch), if it is
            // level; level or not as the whole line is.
            let if_level = |other: V2| {
                if plane.g.dot(into) > 0.0 && other.dot(into) < 0.0 {
                    LineKind::Gutter
                } else {
                    LineKind::Break
                }
            };
            let mut named_whole = None;
            let met_face = match tag {
                Tag::Plane(b, gi) => Some((b, gi)),
                _ => None,
            };
            let (kind, other) = match tag {
                Tag::Plane(b, gi) => {
                    let lk = if_level(parts[b].faces[gi].1.g);
                    named_whole = Some((lk, LineKind::Valley));
                    (if level { lk } else { LineKind::Valley }, b)
                }
                Tag::Host => {
                    let lk = if_level(pa.above.map_or(V2::new(0.0, 0.0), |h| h.g));
                    named_whole = Some((lk, LineKind::Valley));
                    (if level { lk } else { LineKind::Valley }, a)
                }
                Tag::Wall(b, _) | Tag::End(b) => {
                    let lk = if plane.g.dot(into) > 0.0 {
                        LineKind::WallRear
                    } else {
                        LineKind::WallFront
                    };
                    named_whole = Some((lk, LineKind::WallValley));
                    (if level { lk } else { LineKind::WallValley }, b)
                }
                Tag::Block(k) => {
                    let upright = blocks[k].kind == BlockKind::Chimney;
                    (ended(plane, into, level, upright), a)
                }
                _ => continue,
            };
            let line = Line {
                kind,
                a: at(q),
                b: at(r),
                walls: [Some(buildings[a].roof.faces[fi].wall), None],
            };
            found.push((a, fi, other, line, named_whole, met_face));
            found_carried.push(is_carried);
        }
    }
}

/// The pieces of the joined roof as `seen` asks of them.
fn surface_of(parts: &[Part], pieces: &[Piece]) -> Vec<Surface> {
    pieces
        .iter()
        .map(|p| {
            let plan: Vec<V2> = p.polygon.iter().map(|q| V2::new(q[0], q[1])).collect();
            let plane = parts[p.part].faces[p.face].1;
            Surface {
                span: boxed(&plan),
                poly: plan.iter().map(|q| (*q, Tag::Inner)).collect(),
                drawn: DRAWN_EPS * (1.0 + plane.g.dot(plane.g)).sqrt(),
                plan,
                plane,
                part: p.part,
                face: p.face,
            }
        })
        .collect()
}

/// What a third building hides of the lines `found`: the stretches left,
/// each with the building and face it is the edge of and the faces it is
/// a line of, named as a whole.
#[allow(clippy::type_complexity)]
fn met_lines(
    by: &Hiders<'_>,
    blocks: &[Block<'_>],
    found: &[Found],
) -> (
    Vec<JoinedLine>,
    Vec<(usize, Option<usize>)>,
    Vec<Vec<(usize, usize)>>,
) {
    // What a third building hides of them.
    let mut met: Vec<JoinedLine> = Vec::new();
    // For every line of `met`: the building and face it is the edge of.
    let mut met_of: Vec<(usize, Option<usize>)> = Vec::new();
    // For every line of `met`: its names if level and if not, where it is
    // named whole.
    let mut met_whole: Vec<Named> = Vec::new();
    // For every line of `met`: the faces it is a line of.
    let mut met_faces: Vec<Vec<(usize, usize)>> = Vec::new();
    let mut kept = Kept::default();
    for (a, fi, other, line, whole, met_face) in found {
        for (s, t) in seen(
            by,
            &mut kept,
            line,
            &[*a, *other],
            usize::MAX,
            &[],
            Some((*a, *fi)),
        ) {
            met.push(JoinedLine {
                part: *a.min(other),
                line: stretch(line, s, t),
            });
            met_of.push((*a, Some(*fi)));
            met_whole.push(*whole);
            met_faces.push(std::iter::once((*a, *fi)).chain(*met_face).collect());
        }
    }
    level_as_a_whole(&mut met, &met_whole);
    if blocks.is_empty() {
        return (met, met_of, met_faces);
    }
    // Where the side of a block lies on such a line the face on that side is
    // gone: the one it was found for ends on the block (MODEL-019).
    let (mut lines, mut of, mut faces) = (Vec::new(), Vec::new(), Vec::new());
    for ((l, o), f) in met.into_iter().zip(met_of).zip(met_faces) {
        let (a, fi) = (o.0, o.1.unwrap_or(usize::MAX));
        for (s, t, kind) in
            against_a_block((&by.parts[a], &[fi]), by.holes, blocks, &l.line, 0.0, 1.0)
        {
            let (mut part, mut line, mut met_by) = (l.part, l.line.clone(), f.clone());
            if (s, t) != (0.0, 1.0) {
                line = stretch(&line, s, t);
            }
            if let Some((kind, fi)) = kind {
                line.kind = kind;
                (part, met_by) = (a, vec![(a, fi)]);
            }
            lines.push(JoinedLine { part, line });
            of.push(o);
            faces.push(met_by);
        }
    }
    (lines, of, faces)
}

/// The lines each roof has alone, where no other building hides them, and
/// the one face beside each of them, where it has one.
fn own_lines(
    by: &Hiders<'_>,
    j: &JoinIn<'_, '_, '_>,
    carried_own: &[(usize, usize, Carry)],
    pieces: &[Piece],
) -> (Vec<JoinedLine>, Vec<Option<usize>>) {
    let JoinIn {
        buildings,
        parts,
        blocks,
    } = *j;
    let holes = by.holes;
    // The lines each roof has alone, where no other building hides them.
    let mut own: Vec<JoinedLine> = Vec::new();
    // The one face beside each of them, where it has one.
    let mut own_face: Vec<Option<usize>> = Vec::new();
    let mut kept = Kept::default();
    for (a, b) in buildings.iter().enumerate() {
        for l in &b.roof.lines {
            crate::work::tick(b.roof.faces.len());
            // The faces the line belongs to: those of its walls.
            let mine: Vec<usize> = b
                .roof
                .faces
                .iter()
                .enumerate()
                .filter(|(_, f)| l.walls.contains(&Some(f.wall)))
                .map(|(i, _)| i)
                .collect();
            let shown = seen(by, &mut kept, l, &[a], a, &mine, None);
            // Where a strip taken out of one of its faces had it on its
            // side and nothing else shows it: on the edge of the face
            // beyond the strip.
            let mut moved: Vec<Line> = Vec::new();
            for (_, f, c) in carried_own
                .iter()
                .filter(|(p, f, _)| *p == a && mine.contains(f))
            {
                for (u, v) in carried_stretch(l, c, &shown) {
                    let mut m = l.clone();
                    let (p, q) = (stretch(l, u, v), c);
                    let to = |x: [f64; 3]| {
                        let d = q.from.1 - q.from.0;
                        let k = (V2::new(x[0], x[1]) - q.from.0).dot(d) / d.dot(d);
                        let w = q.to.0 + (q.to.1 - q.to.0) * k;
                        [w.x, w.y, x[2]]
                    };
                    m.a = to(p.a);
                    m.b = to(p.b);
                    onto_the_face_beyond(pieces, parts, (a, *f), &mut m);
                    // Where another roof has a line of its own on that
                    // edge, nothing goes over (MODEL-018).
                    let taken = own_on(buildings, parts, a, *f, &m);
                    moved.extend(without_stretches(&m, taken));
                }
            }
            let mut each = vec![(l.clone(), shown)];
            for m in moved {
                let shown = seen(by, &mut kept, &m, &[a], a, &mine, None);
                each.push((m, shown));
            }
            for (l, shown) in &each {
                for &(s, t) in shown {
                    for (s, t, met) in on_a_roof(parts, a, &mine, l, s, t) {
                        for (s, t, wall) in ends_on_a_wall(parts, a, &mine, l, s, t) {
                            for (s, t, kind) in
                                against_a_block((&parts[a], &mine), holes, blocks, l, s, t)
                            {
                                let mut line = stretch(l, s, t);
                                // On a wall or a block it is the line of the one
                                // face that ends there.
                                let end = kind.or(wall);
                                if let Some(kind) = end.map(|e| e.0).or(met) {
                                    line.kind = kind;
                                }
                                if let Some((_, f)) = end {
                                    line.walls = [Some(b.roof.faces[f].wall), None];
                                }
                                own.push(JoinedLine { part: a, line });
                                own_face.push(match mine.as_slice() {
                                    [f] => Some(*f),
                                    _ => None,
                                });
                            }
                        }
                    }
                }
            }
        }
    }
    (own, own_face)
}

/// Takes the strips between lines of two buildings side by side closer
/// than drawn out of their faces and books them (MODEL-018).
fn take_strips(parts: &[Part], strips: Vec<(usize, usize, Poly)>, out: &mut Joined) {
    let before_strips: std::collections::BTreeSet<(usize, usize)> =
        out.pieces.iter().map(|p| (p.part, p.face)).collect();
    for (b, f, strip) in strips {
        let Some((_, plane)) = parts.get(b).and_then(|pb| pb.faces.get(f)) else {
            continue;
        };
        let rise = (1.0 + plane.g.dot(plane.g)).sqrt();
        let mut kept: Vec<Piece> = Vec::with_capacity(out.pieces.len());
        let mut plan_taken = 0.0;
        for p in std::mem::take(&mut out.pieces) {
            if p.part != b || p.face != f {
                kept.push(p);
                continue;
            }
            let poly: Poly = p
                .polygon
                .iter()
                .map(|q| (V2::new(q[0], q[1]), Tag::Inner))
                .collect();
            plan_taken += area(&poly);
            for rest in without(&poly, &strip) {
                plan_taken -= area(&rest);
                kept.push(Piece {
                    part: b,
                    face: f,
                    polygon: rest.iter().map(|(q, _)| [q.x, q.y, plane.at(*q)]).collect(),
                    area: area(&rest) * rise,
                });
            }
        }
        out.pieces = kept;
        if plan_taken > 0.0 {
            out.strips.push(Strip {
                part: b,
                face: f,
                outline: strip.iter().map(|(q, _)| *q).collect(),
                area: plan_taken * rise,
                plan_area: plan_taken,
            });
        }
    }
    // A face the strips took whole is not built: what a chimney or opening
    // took of it is not listed either, so the openings list what the
    // faces lose (MODEL-019). (A face a chimney took whole has no pieces
    // before the strips either, and keeps what it lists.)
    let built: std::collections::BTreeSet<(usize, usize)> =
        out.pieces.iter().map(|p| (p.part, p.face)).collect();
    out.taken.retain(|t| {
        let at = (t.part, t.face);
        built.contains(&at) || !before_strips.contains(&at)
    });
}

// Under a face that leans outward above a plane two planes of its
// own building lie over each other, and the join takes one roof over
// every point: no other building, nothing of a dormer and no block
// may lie there (MODEL-023). A dormer's own front that leans over
// its host has only the host under it.
fn under_leans(
    buildings: &[Building<'_>],
    dormers: usize,
    holes: &[Vec<V2>],
    out: &Joined,
) -> Result<(), RoofError> {
    let plan = |p: &[[f64; 3]]| -> Vec<V2> { p.iter().map(|q| V2::new(q[0], q[1])).collect() };
    let houses = buildings.len() - dormers;
    for (k, b) in buildings[..houses].iter().enumerate() {
        for u in &b.roof.uprights {
            crate::work::tick(houses + out.pieces.len() + holes.len());
            let lean = plan(&u.polygon);
            if signed_area(&lean) >= -POINT_EPS {
                continue;
            }
            let met = |other: &[V2]| crate::overlap::common(&lean, other, None).abs() > POINT_EPS;
            let house = (0..houses).any(|o| o != k && met(&buildings[o].roof.outline));
            let dormer = out
                .pieces
                .iter()
                .any(|p| p.part >= houses && met(&plan(&p.polygon)));
            if house || dormer || holes.iter().any(|h| met(h)) {
                return Err(RoofError::NotCovered(Refusal::UnderALean));
            }
        }
    }
    Ok(())
}

/// A met line's names as a whole: if level, and if not (`MODEL-010`).
pub(super) type Named = Option<(LineKind, LineKind)>;

/// The convex pieces of a face and the marks along its sides.
pub(super) type Started = (Vec<Poly>, Vec<(V2, V2, Tag)>);

/// The triangles of face `fi` of `pa` before any other building cuts
/// them: above its host for a dormer, without what lies under a face of
/// its own building that is one plane with it and lies over it; and the
/// sides of what was cut away that lie on its host.
pub(super) fn start(pa: &Part, fi: usize) -> Result<Started, RoofError> {
    let (plan, plane) = &pa.faces[fi];
    let mut pieces = triangles(plan, |_| Tag::Own)?;
    // The sides of what is cut away that lie on another roof or
    // on another building's wall.
    let mut marks: Vec<(V2, V2, Tag)> = Vec::new();
    if let Some(host) = &pa.above {
        pieces = above_host(&pieces, plane, host, Tag::Host);
        for piece in &pieces {
            let m = piece.len();
            for i in 0..m {
                if piece[i].1 == Tag::Host {
                    // As the side of what was cut away: the other way round.
                    marks.push((piece[(i + 1) % m].0, piece[i].0, Tag::Host));
                }
            }
        }
    }
    // A face of its own building that is one plane with it as
    // drawn and lies over it, no more than `DRAWN_EPS` above it
    // (an overhang over a lower roof, MODEL-017): what lies under
    // that face is not built, and no line runs where it ends.
    for (gi, (gplan, gplane)) in pa.faces.iter().enumerate() {
        if gi == fi
            || gplan.len() < 3
            || apart(&pa.boxes[fi], &pa.boxes[gi], POINT_EPS_X16)
            || !one_plane_measured_square(plane, gplane, gplan[0])
            || gplane.at(gplan[0]) - plane.at(gplan[0]) <= SURFACE_EPS
        {
            continue;
        }
        for t in &pa.whole[gi] {
            all_without(&mut pieces, t);
        }
    }
    Ok((pieces, marks))
}

/// The pieces of face `fi` of part `a` (`pieces`) without what part `b`
/// takes of them (MODEL-018, MODEL-020), and the sides of what it took
/// that lie on its roof or its walls added to `marks`. `kept` holds the
/// pieces of the faces of the parts before `a`. The box of what it took,
/// if it took anything.
#[allow(clippy::too_many_arguments)]
pub(super) fn cut_by(
    parts: &[Part],
    kept: &[Vec<Vec<Poly>>],
    a: usize,
    fi: usize,
    b: usize,
    pieces: &mut Vec<Poly>,
    marks: &mut Vec<(V2, V2, Tag)>,
) -> Option<[f64; 4]> {
    let (pa, pb) = (&parts[a], &parts[b]);
    let plane = &pa.faces[fi].1;
    let mine = pa.boxes[fi];
    crate::work::tick(1);
    if b == a || apart(&mine, &pb.around, POINT_EPS_X16) {
        return None;
    }
    let mut took: Option<[f64; 4]> = None;
    // Where the face ends below the edge of the other building's overhang, and
    // how high that is above it there.
    let mut below: Vec<(V2, V2, f64)> = Vec::new();
    for (gi, (gplan, gplane)) in pb.faces.iter().enumerate() {
        crate::work::tick(1);
        if gplan.len() < 3 || apart(&mine, &pb.boxes[gi], POINT_EPS_X16) {
            continue;
        }
        let cutters = cutters_of(parts, kept, a, fi, b, gi);
        // A dormer stands on the roof under it: what lies
        // under that roof in turn, under an overhang of its
        // own building (MODEL-017) or, for a building's face, of
        // another building, stays: it is not under the dormer
        // (MODEL-020).
        let cutters = if pb.above.is_some() {
            uncovered(parts, a, fi, cutters)
        } else {
            cutters
        };
        // How high the dormer's end stands above this face, asked of the
        // end as a whole: its sides on the one line where this dormer face
        // meets its host, at their outermost points (both are planes, so
        // the height is greatest at one of them), whatever pieces the
        // solid is parted into (MODEL-020).
        let end_above = end_height(parts, a, fi, b, &cutters);
        for cutter in &cutters {
            let m = cutter.len();
            for i in 0..m {
                let (p, q) = (cutter[i].0, cutter[(i + 1) % m].0);
                match cutter[i].1 {
                    Tag::Plane(..) | Tag::Wall(..) => marks.push((p, q, cutter[i].1)),
                    // The upright face under the dormer's end stands on this
                    // face from where the end comes off it, where the end
                    // as a whole rises more than `DRAWN_EPS` above it
                    // (MODEL-020): its foot is a wall abutment.
                    Tag::End(_) => {
                        if let Some(host) = &pb.above {
                            // From where the end comes off this face: its
                            // height there is nought.
                            let h = |v: V2| host.at(v) - plane.at(v);
                            let (hp, hq) = (h(p), h(q));
                            if end_above > DRAWN_EPS && hp.max(hq) > 0.0 {
                                let cut = |k: f64| p + (q - p) * k;
                                let (a, b) = if hp > 0.0 && hq > 0.0 {
                                    (p, q)
                                } else if hp > 0.0 {
                                    (p, cut(hp / (hp - hq)))
                                } else {
                                    (cut(hp / (hp - hq)), q)
                                };
                                if (b - a).len() > POINT_EPS {
                                    marks.push((a, b, cutter[i].1));
                                }
                            }
                        } else {
                            // The side of another building's overhang: where
                            // it is the last of that roof over this face, this
                            // one ends below it (`below_as_drawn`).
                            let above = |v: V2| gplane.at(v) - plane.at(v);
                            let high = above(p).max(above(q));
                            let ends = outside_of(pb, plane, p, q).into_iter();
                            below.extend(ends.map(|(p, q)| (p, q, high)));
                        }
                    }
                    _ => {}
                }
            }
            if all_without(pieces, cutter) {
                let m = span(cutter);
                took = Some(took.map_or(m, |t| {
                    [
                        t[0].min(m[0]),
                        t[1].min(m[1]),
                        t[2].max(m[2]),
                        t[3].max(m[3]),
                    ]
                }));
            }
        }
    }
    marks.extend((below_as_drawn(below).into_iter()).map(|(p, q)| (p, q, Tag::End(b))));
    took
}

/// The sides of `below` under an edge that stands above them by more than
/// `DRAWN_EPS` somewhere, asked of all that touch on one line together, however
/// the faces were cut: there the face ends as on a wall (MODEL-018). Lower, the
/// two are one surface as drawn and no line runs between them.
fn below_as_drawn(mut below: Vec<(V2, V2, f64)>) -> Vec<(V2, V2)> {
    let drawn = |h: f64| h > DRAWN_EPS + SURFACE_EPS;
    let one_line = |a: &(V2, V2, f64), b: &(V2, V2, f64)| {
        let near = |p: V2, q: V2| (p - q).len() <= POINT_EPS_X16;
        let (u, v) = ((a.1 - a.0).unit(), (b.1 - b.0).unit());
        (near(a.0, b.1) || near(a.1, b.0))
            && matches!((u, v), (Some(u), Some(v)) if u.dot(v) > 0.0 && u.cross(v).abs() <= PARALLEL_EPS)
    };
    let mut next: Vec<usize> = (0..below.len()).filter(|&i| drawn(below[i].2)).collect();
    while let Some(i) = next.pop() {
        crate::work::tick(below.len());
        for j in 0..below.len() {
            if !drawn(below[j].2) && one_line(&below[i], &below[j]) {
                below[j].2 = below[i].2;
                next.push(j);
            }
        }
    }
    (below.into_iter().filter(|s| drawn(s.2)))
        .map(|(p, q, _)| (p, q))
        .collect()
}

/// What of face `gi` of part `b` can cut face `fi` of part `a`, before
/// what lies under a dormer's host stays (see [`cut_by`]).
fn cutters_of(
    parts: &[Part],
    kept: &[Vec<Vec<Poly>>],
    a: usize,
    fi: usize,
    b: usize,
    gi: usize,
) -> Vec<Poly> {
    let (pa, pb) = (&parts[a], &parts[b]);
    let plane = &pa.faces[fi].1;
    let (gplan, gplane) = &pb.faces[gi];
    let d = gplane.g - plane.g;
    // What of the other face can cut this one: the part
    // over its building's solid, and where two overhangs
    // from eaves at one height, or of two dormers at any
    // heights, cross each other the other overhang: of
    // buildings corner to corner also as far as it comes
    // over this one's walls. Of two buildings from eaves at two heights each
    // runs on under the other to that building's wall.
    let buildings = pa.above.is_none() && pb.above.is_none();
    let over = |pb: &Part| -> Vec<Poly> {
        let mut all = pb.solid(gi).to_vec();
        let mut ends: Vec<Poly> = if overhangs_meet(pa, fi, pb, gi) {
            let mine = if corner_to_corner(pa, pb) {
                &pa.whole[fi]
            } else {
                pa.strip(fi)
            };
            mine.iter()
                .flat_map(|t| pb.strip(gi).iter().map(move |c| common(t, c)))
                .filter(|r| !r.is_empty())
                .collect()
        } else {
            ends_under(pa, fi, pb, gi).to_vec()
        };
        // Of two buildings there is a gap below the sides of the other one's
        // overhang, not a cut that is no line (see `outside_of`).
        if buildings {
            for side in ends.iter_mut().flatten() {
                side.1 = Tag::End(b);
            }
        }
        all.append(&mut ends);
        all
    };
    if one_plane_measured_square(plane, gplane, gplan[0]) || one_askew_surface(pa, fi, pb, gi) {
        // One surface: it is counted with the building
        // whose face lies within the other's, else with
        // the first of the two.
        let mine_within = within(&pa.whole[fi], &pb.whole[gi]);
        let other_within = within(&pb.whole[gi], &pa.whole[fi]);
        if b < a {
            // Only where that building's face is counted:
            // one that is itself one surface with a third
            // is no surface to be one with.
            if mine_within && !other_within {
                Vec::new()
            } else {
                kept[b][gi].clone()
            }
        } else if other_within && !mine_within {
            // The later building's face, all of it, lies
            // on this one: it is counted there.
            pb.whole[gi].clone()
        } else {
            Vec::new()
        }
    } else if d.len() <= PARALLEL_EPS {
        if gplane.at(gplan[0]) > plane.at(gplan[0]) {
            over(pb)
        } else {
            Vec::new()
        }
    } else {
        // Where the other plane is the higher one.
        let l = d.len();
        let n = d * (-1.0 / l);
        let c = (gplane.c - plane.c) / l;
        // Of two buildings a side on the line the two planes meet in is that
        // line, also one along which the walls were cut into triangles. Of
        // dormers only where they meet on a wall line of the other one
        // (elsewhere a cut that is no line stays one).
        let w = pb.walls.len();
        let on_its_wall = (0..w).any(|i| {
            let (p, q) = (pb.walls[i], pb.walls[(i + 1) % w]);
            (n.dot(p) - c).abs() <= POINT_EPS && (n.dot(q) - c).abs() <= POINT_EPS
        });
        // Nor does a wall of another building show where its roof, going on
        // over the wall, is there no more than `DRAWN_EPS` above this one: the
        // two planes meet in that wall. (Where the other roof has its
        // eave on the wall, that eave is the line.)
        let drawn = DRAWN_EPS + SURFACE_EPS;
        let level = |q: V2| (gplane.at(q) - plane.at(q)).abs() <= drawn;
        let over_the_wall = |q: V2| gplane.at(q) > pb.eave[gi] + drawn;
        // And no line at all where the other roof comes down below this one
        // again no more than `DRAWN_EPS` behind that wall: this face goes on
        // there, and the line is where the two meet (MODEL-018).
        let goes_on = |p: V2, q: V2| {
            (q - p).unit().is_some_and(|u| {
                let behind = u.left() * drawn;
                [p, q]
                    .iter()
                    .all(|v| gplane.at(*v + behind) <= plane.at(*v + behind))
            })
        };
        let no_wall = |mut s: Poly| -> Poly {
            for i in 0..if buildings { s.len() } else { 0 } {
                let (p, q) = (s[i], s[(i + 1) % s.len()]);
                if !matches!(p.1, Tag::Wall(..)) || !level(p.0) || !level(q.0) {
                    continue;
                }
                if goes_on(p.0, q.0) {
                    s[i].1 = Tag::Inner;
                } else if over_the_wall(p.0) && over_the_wall(q.0) {
                    s[i].1 = Tag::Plane(b, gi);
                }
            }
            s
        };
        over(pb)
            .iter()
            .map(|s| {
                if on_its_wall || buildings {
                    clip_meeting(s, n, c, Tag::Plane(b, gi))
                } else {
                    clip(s, n, c, Tag::Plane(b, gi))
                }
            })
            .filter(|s| !s.is_empty())
            .map(no_wall)
            .collect()
    }
}

/// The stretches of the side `p`-`q` of something cut from a face of the plane
/// `plane` under the roof of `pb` beside which, outside what is cut, no roof of
/// `pb` lies above that plane: there the face is seen from above.
fn outside_of(pb: &Part, plane: &Plane, p: V2, q: V2) -> Vec<(V2, V2)> {
    let Some(u) = (q - p).unit() else {
        return Vec::new();
    };
    let (d, out) = (q - p, u.left() * -BESIDE_EPS);
    let (a, b) = (p + out, q + out);
    let reach = boxed(&[a, b]);
    let mut shown = vec![(0.0f64, 1.0f64)];
    crate::work::tick(pb.faces.len());
    for (gi, (_, gplane)) in pb.faces.iter().enumerate() {
        if apart(&pb.boxes[gi], &reach, POINT_EPS) {
            continue;
        }
        for t in &pb.whole[gi] {
            crate::work::tick(t.len() + shown.len());
            let Some((v, w)) = segment_within_convex(a, b, t) else {
                continue;
            };
            let m = (v + w) * 0.5;
            if gplane.at(m) <= plane.at(m) + SURFACE_EPS {
                continue;
            }
            let at = |x: V2| (x - a).dot(d) / d.dot(d);
            let (lo, hi) = (at(v), at(w));
            shown = shown
                .iter()
                .flat_map(|&(s, e)| [(s, e.min(lo)), (s.max(hi), e)])
                .filter(|(s, e)| (e - s) * d.len() > POINT_EPS)
                .collect();
        }
    }
    shown.iter().map(|&(s, e)| (p + d * s, p + d * e)).collect()
}

/// The cutters of a dormer without what lies under the roof it stands on
/// in turn, under an overhang of its own building or, for a building's
/// face `fi` of part `a`, of another building.
fn uncovered(parts: &[Part], a: usize, fi: usize, cutters: Vec<Poly>) -> Vec<Poly> {
    let pa = &parts[a];
    let plane = &pa.faces[fi].1;
    let mine = pa.boxes[fi];
    let mut left = cutters;
    let covering = parts
        .iter()
        .enumerate()
        .filter(|&(h, ph)| {
            h == a
                || (pa.above.is_none()
                    && ph.above.is_none()
                    && !apart(&mine, &ph.around, POINT_EPS_X16))
        })
        .flat_map(|(h, ph)| {
            ph.faces
                .iter()
                .enumerate()
                .map(move |(hi, face)| (h, ph, hi, face))
        });
    for (h, ph, hi, (hplan, hplane)) in covering {
        crate::work::tick(1);
        if (h == a && hi == fi)
            || hplan.len() < 3
            || one_plane_measured_square(plane, hplane, hplan[0])
        {
            continue;
        }
        let e = hplane.g - plane.g;
        let covers: Vec<Poly> = if e.len() <= PARALLEL_EPS {
            if hplane.at(hplan[0]) > plane.at(hplan[0]) {
                ph.whole[hi].clone()
            } else {
                Vec::new()
            }
        } else {
            let l = e.len();
            ph.whole[hi]
                .iter()
                .map(|t| clip(t, e * (-1.0 / l), (hplane.c - plane.c) / l, Tag::Inner))
                .filter(|t| !t.is_empty())
                .collect()
        };
        for cover in &covers {
            all_without(&mut left, cover);
        }
    }
    left
}

/// How high the end of the dormer `b` stands above face `fi` of part `a`,
/// asked of the end as a whole (`NEG_INFINITY` for no dormer).
fn end_height(parts: &[Part], a: usize, fi: usize, b: usize, cutters: &[Poly]) -> f64 {
    let (pa, pb) = (&parts[a], &parts[b]);
    let plane = &pa.faces[fi].1;
    pb.above.as_ref().map_or(f64::NEG_INFINITY, |host| {
        cutters
            .iter()
            .flat_map(|c| {
                let m = c.len();
                (0..m).filter_map(move |i| {
                    matches!(c[i].1, Tag::End(_)).then_some((c[i].0, c[(i + 1) % m].0))
                })
            })
            .flat_map(|(p, q)| {
                pa.whole[fi]
                    .iter()
                    .filter_map(move |t| segment_within_convex(p, q, t))
            })
            .flat_map(|(p, q)| [p, q])
            .map(|v| host.at(v) - plane.at(v) - SURFACE_EPS)
            .fold(f64::NEG_INFINITY, f64::max)
    })
}

/// What of the segment `p`-`q` lies within the convex polygon `t`, if any.
pub(super) fn segment_within_convex(p: V2, q: V2, t: &Poly) -> Option<(V2, V2)> {
    let m = t.len();
    if m < 3 {
        return None;
    }
    let turn = area(t).signum();
    let d = q - p;
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for i in 0..m {
        let (a, b) = (t[i].0, t[(i + 1) % m].0);
        let e = b - a;
        // Inside is where `turn * e x (v - a) >= 0`.
        let at_p = turn * e.cross(p - a);
        let along = turn * e.cross(d);
        if along.abs() <= f64::EPSILON {
            if at_p < -POINT_EPS * e.len() {
                return None;
            }
            continue;
        }
        let k = -at_p / along;
        if along > 0.0 {
            lo = lo.max(k);
        } else {
            hi = hi.min(k);
        }
        if lo > hi {
            return None;
        }
    }
    Some((p + d * lo, p + d * hi))
}
