//! Three-way merge of project JSON, used to revert a recorded change while
//! keeping the edits made after it (`Store::revert_to`).
//!
//! `base` is the version the change produced, `ours` is the current file
//! (base plus the user's later edits), `theirs` is the version before the
//! change. Values only one side changed are taken from that side. Where both
//! sides changed the same value in different ways the merge refuses and
//! names the place: the later edit and the revert disagree, and neither may
//! win silently.
//!
//! In a list both sides changed, an item is told by where it stands, never by
//! its number alone ([`pair`]): walls are paired through a mirror, a turn or
//! another first wall, and the list keeps the order of the side that changed
//! it. Buildings, roof objects and other items merge one by one while each is
//! still the item of its number. A list that cannot be paired without a guess
//! (an item deleted and another added, a mirrored outline that does not tell
//! its walls apart, another length) is a conflict of the whole list.

use serde_json::{Map, Value};

mod pair;
use pair::{Fit, Walls};

/// Where both sides changed the same value: JSON paths such as
/// `parts[0].edges[3].pitch_deg`.
pub type Conflicts = Vec<String>;

/// [`merge3`] that always gives a value: where both sides changed the same
/// value `ours` stays, and the places are named (the review's baseline,
/// ADR 0007).
pub fn merge3_keep_ours(base: &Value, ours: &Value, theirs: &Value) -> (Value, Conflicts) {
    let m = merge3_moved(base, ours, theirs);
    (m.value, m.conflicts)
}

/// A list in a new order ([`Merged::moved`]).
pub type Moved = (String, Vec<Option<usize>>);

/// What [`merge3_moved`] made.
pub struct Merged {
    pub value: Value,
    /// The places where `ours` stayed ([`merge3_keep_ours`]), as they are in
    /// `value`.
    pub conflicts: Conflicts,
    /// The lists that took a new order from `theirs`: the path, and for each
    /// item of `ours` its number in `value`; `None` where that is not known
    /// but makes no difference to `value` (walls that are alike).
    pub moved: Vec<Moved>,
}

/// [`merge3_keep_ours`] that also says which lists came out in another order.
pub fn merge3_moved(base: &Value, ours: &Value, theirs: &Value) -> Merged {
    let mut m = Merger::default();
    let value = m.value(base, ours, theirs, "");
    Merged {
        value,
        conflicts: m.conflicts,
        moved: m.moved,
    }
}

pub fn merge3(base: &Value, ours: &Value, theirs: &Value) -> Result<Value, Conflicts> {
    let m = merge3_moved(base, ours, theirs);
    if m.conflicts.is_empty() {
        Ok(m.value)
    } else {
        Err(m.conflicts)
    }
}

/// Whether `path` leads to the same thing in `a` and in `b`: in every list on
/// the way its item is the one of that number in both. False where that cannot
/// be told.
pub fn same_path(a: &Value, b: &Value, path: &str) -> bool {
    path.match_indices('[').all(|(at, _)| {
        let list = &path[..at];
        let i = path[at + 1..].split(']').next().map(str::parse::<usize>);
        let (Some(x), Some(y), Some(Ok(i))) = (value_at(a, list), value_at(b, list), i) else {
            return false;
        };
        let (Some(xs), Some(ys)) = (x.as_array(), y.as_array()) else {
            return false;
        };
        if xs.len() != ys.len() {
            return false;
        }
        let (owner, name) = list.rsplit_once('.').unwrap_or(("/", list));
        if name == "edges" && !same(x, y) {
            let walls = |v| value_at(v, owner).and_then(Walls::of);
            if let (Some(p), Some(q)) = (walls(a), walls(b))
                && let Some(fits) = pair::fits(&p, &q)
            {
                return matches!(fits[..], [f] if f.in_order());
            }
        }
        pair::in_place(name, xs, ys, i)
    })
}

/// The value at `path` in `v`, a path as [`merge3`] names its conflicts
/// (`parts[0].edges[3].pitch_deg`, `/` for the whole value). `None` when
/// the path does not parse or leads nowhere; a missing key is `Null`, as
/// the merge treats it.
pub fn value_at<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    const NULL: Value = Value::Null;
    if path == "/" {
        return Some(v);
    }
    let mut cur = v;
    for seg in path.split('.') {
        let (key, mut rest) = match seg.find('[') {
            Some(i) => (&seg[..i], &seg[i..]),
            None => (seg, ""),
        };
        if key.is_empty() && rest.is_empty() {
            return None;
        }
        if !key.is_empty() {
            cur = match cur {
                Value::Object(m) => m.get(key).unwrap_or(&NULL),
                Value::Null => &NULL,
                _ => return None,
            };
        }
        while !rest.is_empty() {
            let end = rest.find(']')?;
            let i: usize = rest.get(1..end)?.parse().ok()?;
            cur = cur.as_array()?.get(i)?;
            rest = &rest[end + 1..];
            if !rest.is_empty() && !rest.starts_with('[') {
                return None;
            }
        }
    }
    Some(cur)
}

/// Whether two values are the same for the merge: a missing key, `null`
/// and an empty list alike.
pub fn same_value(a: &Value, b: &Value) -> bool {
    same(a, b)
}

/// Treats a missing key, `null` and an empty list alike (the store leaves
/// them out of its files).
fn same(a: &Value, b: &Value) -> bool {
    fn empty(v: &Value) -> bool {
        v.is_null() || v.as_array().is_some_and(Vec::is_empty)
    }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let keys = x.keys().chain(y.keys());
            keys.into_iter().all(|k| {
                same(
                    x.get(k).unwrap_or(&Value::Null),
                    y.get(k).unwrap_or(&Value::Null),
                )
            })
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b))
        }
        _ => (empty(a) && empty(b)) || a == b,
    }
}

/// The new order of the `n` walls of `path` as far as both `ways` say it.
fn known(path: &str, n: usize, ways: [&[Moved]; 2]) -> Vec<Moved> {
    let at = |way: &[Moved], i: usize| match way.first() {
        Some((_, to)) => to.get(i).copied().flatten(),
        None => Some(i),
    };
    if ways.iter().all(|w| w.is_empty()) {
        return Vec::new();
    }
    let to = (0..n).map(|i| at(ways[0], i).filter(|a| at(ways[1], i) == Some(*a)));
    vec![(path.to_string(), to.collect())]
}

#[derive(Default)]
struct Merger {
    conflicts: Conflicts,
    moved: Vec<Moved>,
}

impl Merger {
    fn value(&mut self, base: &Value, ours: &Value, theirs: &Value, path: &str) -> Value {
        if same(ours, base) {
            return theirs.clone();
        }
        if same(theirs, base) || same(ours, theirs) {
            return ours.clone();
        }
        match (ours, theirs) {
            (Value::Object(o), Value::Object(t)) => {
                let empty = Map::new();
                let b = base.as_object().unwrap_or(&empty);
                let mut out = Map::new();
                let mut seen = std::collections::HashSet::new();
                for k in o.keys().chain(t.keys()) {
                    if !seen.insert(k) {
                        continue;
                    }
                    let at = if path.is_empty() {
                        k.clone()
                    } else {
                        format!("{path}.{k}")
                    };
                    let walls = (k == "edges")
                        .then(|| Some([Walls::of(base)?, Walls::of(ours)?, Walls::of(theirs)?]))
                        .flatten();
                    let v = match walls.and_then(|w| self.walls(w, &at)) {
                        Some(v) => v,
                        None => self.value(
                            b.get(k).unwrap_or(&Value::Null),
                            o.get(k).unwrap_or(&Value::Null),
                            t.get(k).unwrap_or(&Value::Null),
                            &at,
                        ),
                    };
                    if !v.is_null() {
                        out.insert(k.clone(), v);
                    }
                }
                Value::Object(out)
            }
            (Value::Array(o), Value::Array(t)) => {
                let name = path.rsplit('.').next().unwrap_or_default();
                let paired = |b: &&Vec<Value>| {
                    b.len() == o.len()
                        && b.len() == t.len()
                        && (0..b.len()).all(|i| {
                            same(&o[i], &b[i])
                                || same(&t[i], &b[i])
                                || (pair::in_place(name, b, o, i) && pair::in_place(name, b, t, i))
                        })
                };
                match base.as_array().filter(paired) {
                    Some(b) => Value::Array(self.items(b, o, t, path)),
                    None => self.conflict(ours, path),
                }
            }
            _ => self.conflict(ours, path),
        }
    }

    /// `ours`, with `path` named as a place both sides changed.
    fn conflict(&mut self, ours: &Value, path: &str) -> Value {
        self.conflicts.push(if path.is_empty() {
            "/".into()
        } else {
            path.to_string()
        });
        ours.clone()
    }

    /// Three lists merged item by item.
    fn items(&mut self, b: &[Value], o: &[Value], t: &[Value], path: &str) -> Vec<Value> {
        b.iter()
            .zip(o)
            .zip(t)
            .enumerate()
            .map(|(i, ((b, o), t))| self.value(b, o, t, &format!("{path}[{i}]")))
            .collect()
    }

    /// The walls of one building or dormer both sides changed, each merged with
    /// the wall it was. `None` where only one side changed them, their number
    /// is not the same or they have no places: merged as any list.
    fn walls(&mut self, [b, o, t]: [Walls; 3], path: &str) -> Option<Value> {
        let whole = |w: &Walls| Value::Array(w.list.to_vec());
        let (vb, vo, vt) = (whole(&b), whole(&o), whole(&t));
        let n = b.list.len();
        if same(&vo, &vb)
            || same(&vt, &vb)
            || same(&vo, &vt)
            || o.list.len() != n
            || t.list.len() != n
        {
            return None;
        }
        let (fits_o, fits_t) = (pair::fits(&b, &o)?, pair::fits(&b, &t)?);
        // Every way the walls can be paired; the answer counts only where it is
        // the same in all of them.
        let mut found: Option<(Merger, Value)> = None;
        for (fo, ft) in (fits_o.iter()).flat_map(|o| fits_t.iter().map(move |t| (*o, *t))) {
            let Some((m, v)) = Merger::paired([b, o, t], fo, ft, path) else {
                return Some(self.conflict(&vo, path));
            };
            match &mut found {
                Some((f, w)) if *w != v || f.conflicts != m.conflicts => {
                    return Some(self.conflict(&vo, path));
                }
                Some((f, _)) => f.moved = known(path, n, [&f.moved, &m.moved]),
                None => found = Some((m, v)),
            }
        }
        let Some((m, v)) = found else {
            return Some(self.conflict(&vo, path));
        };
        self.conflicts.extend(m.conflicts);
        self.moved.extend(m.moved);
        Some(v)
    }

    /// The walls merged as `ours` lies to `base` by `fo` and `theirs` by `ft`.
    /// `None` where that cannot be done: both sides put them in another order,
    /// one turned or mirrored the building and the other moved its corners, or
    /// both changed one value of a wall that has another number now.
    fn paired([b, o, t]: [Walls; 3], fo: Fit, ft: Fit, path: &str) -> Option<(Merger, Value)> {
        let turns = |f: Fit| matches!(f, Fit::Turned | Fit::Mirrored);
        if (turns(fo) && !t.same_place(&b)) || (turns(ft) && !o.same_place(&b)) {
            return None;
        }
        let mut m = Merger::default();
        if fo.in_order() && ft.in_order() {
            let v = m.items(b.list, o.list, t.list, path);
            return Some((m, Value::Array(v)));
        }
        if !fo.in_order() && !ft.in_order() {
            return None;
        }
        let n = b.list.len();
        let mut out = vec![Value::Null; n];
        for (i, wall) in b.list.iter().enumerate() {
            let (io, it) = (fo.at(i, n), ft.at(i, n));
            let at = if fo.in_order() { it } else { io };
            out[at] = m.value(wall, &o.list[io], &t.list[it], path);
        }
        if !m.conflicts.is_empty() {
            return None;
        }
        m.moved.clear();
        if !ft.in_order() {
            let to = (0..n).map(|i| Some(ft.at(i, n))).collect();
            m.moved.push((path.to_string(), to));
        }
        Some((m, Value::Array(out)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn takes_each_side_where_only_it_changed() {
        let base = json!({ "a": 1, "b": [1, 2], "c": { "x": 1 } });
        let ours = json!({ "a": 1, "b": [1, 5], "c": { "x": 1 } });
        let theirs = json!({ "a": 2, "b": [1, 2], "c": { "x": 1, "y": 3 } });
        assert_eq!(
            merge3(&base, &ours, &theirs).unwrap(),
            json!({ "a": 2, "b": [1, 5], "c": { "x": 1, "y": 3 } })
        );
    }

    #[test]
    fn missing_null_and_empty_list_are_the_same() {
        let base = json!({ "a": 1 });
        let ours = json!({ "a": 1, "d": [] });
        let theirs = json!({ "a": 2, "d": null });
        assert_eq!(merge3(&base, &ours, &theirs).unwrap(), theirs);
        let ours = json!({ "a": 1, "d": [], "e": 5 });
        assert_eq!(
            merge3(&base, &ours, &theirs).unwrap(),
            json!({ "a": 2, "e": 5 })
        );
    }

    #[test]
    fn both_sides_changing_one_value_is_a_conflict() {
        let base = json!({ "parts": [{ "pitch": 44 }] });
        let ours = json!({ "parts": [{ "pitch": 40 }] });
        let theirs = json!({ "parts": [{ "pitch": 35 }] });
        assert_eq!(
            merge3(&base, &ours, &theirs).unwrap_err(),
            vec!["parts[0].pitch".to_string()]
        );
        // The same change on both sides is no conflict.
        assert_eq!(merge3(&base, &theirs, &theirs).unwrap(), theirs);
    }

    #[test]
    fn value_at_follows_the_paths_the_merge_names() {
        let v = json!({ "parts": [{ "edges": [{ "pitch_deg": 40 }, { "pitch_deg": 25 }] }], "notes": "n" });
        assert_eq!(
            value_at(&v, "parts[0].edges[1].pitch_deg"),
            Some(&json!(25))
        );
        assert_eq!(value_at(&v, "notes"), Some(&json!("n")));
        assert_eq!(value_at(&v, "missing"), Some(&Value::Null));
        assert_eq!(value_at(&v, "/"), Some(&v));
        for bad in [
            "parts[9].edges",
            "parts[x]",
            "parts[0",
            "notes.x.y",
            "",
            "parts[0]x",
        ] {
            assert_eq!(value_at(&v, bad), None, "{bad}");
        }
        // Each conflict the merge names leads to the value it kept.
        let base = json!({ "parts": [{ "pitch": 44 }], "d": [1, 2] });
        let ours = json!({ "parts": [{ "pitch": 40 }], "d": [1, 3] });
        let theirs = json!({ "parts": [{ "pitch": 35 }], "d": [1] });
        let (merged, conflicts) = merge3_keep_ours(&base, &ours, &theirs);
        for c in conflicts {
            assert_eq!(value_at(&merged, &c), value_at(&ours, &c), "{c}");
        }
    }

    #[test]
    fn a_list_resized_on_both_sides_is_a_conflict() {
        let base = json!({ "d": [1, 2] });
        let ours = json!({ "d": [1, 3] });
        let theirs = json!({ "d": [1] });
        assert_eq!(merge3(&base, &ours, &theirs).unwrap_err(), vec!["d"]);
    }

    fn wall(x: f64, y: f64, pitch: f64) -> Value {
        json!({ "start": { "x": x, "y": y }, "pitch_deg": pitch, "overhang": 0.5 })
    }

    /// The pitches of the walls of `v` in their order.
    fn pitches(v: &Value) -> Vec<f64> {
        let walls = v["edges"].as_array().unwrap();
        walls
            .iter()
            .map(|w| w["pitch_deg"].as_f64().unwrap())
            .collect()
    }

    /// The L-shaped outline has no symmetry: each wall is known.
    fn l_shape(pitches: [f64; 6]) -> Value {
        let c = [
            (0., 0.),
            (14., 0.),
            (14., 7.),
            (7., 7.),
            (7., 12.),
            (0., 12.),
        ];
        let walls = c.iter().zip(pitches).map(|(c, p)| wall(c.0, c.1, p));
        json!({ "name": "L", "edges": walls.collect::<Vec<_>>() })
    }

    #[test]
    fn walls_whose_list_begins_at_another_corner_are_paired_by_their_corners() {
        let base = l_shape([35., 60., 35., 35., 35., 35.]);
        let theirs = l_shape([35.; 6]);
        let mut ours = base.clone();
        let walls = ours["edges"].as_array_mut().unwrap();
        walls.rotate_left(2);
        walls[0]["overhang"] = 0.9.into();
        let m = merge3(&base, &ours, &theirs).unwrap();
        assert_eq!(pitches(&m), [35.; 6]);
        assert_eq!(m["edges"][0]["overhang"], json!(0.9));
        assert_eq!(m["edges"][0]["start"], ours["edges"][0]["start"]);
    }

    #[test]
    fn a_wall_both_sides_changed_in_a_mirrored_list_is_a_conflict_of_the_list() {
        // Mirrored at x = 7: the last wall first, each from its other end.
        let mirrored = |v: &Value| {
            let walls = v["edges"].as_array().unwrap();
            let n = walls.len();
            let back = (0..n).map(|i| {
                let (w, next) = (&walls[n - 1 - i], &walls[(n - i) % n]);
                let mut w = w.clone();
                w["start"] = next["start"].clone();
                w["start"]["x"] = (14.0 - w["start"]["x"].as_f64().unwrap()).into();
                w
            });
            json!({ "name": "L", "edges": back.collect::<Vec<_>>() })
        };
        let base = l_shape([35., 60., 35., 35., 35., 35.]);
        let theirs = l_shape([35.; 6]);
        assert_eq!(
            pitches(&merge3(&base, &mirrored(&base), &theirs).unwrap()),
            [35.; 6]
        );
        let ours = mirrored(&l_shape([35., 50., 35., 35., 35., 35.]));
        assert_eq!(merge3(&base, &ours, &theirs).unwrap_err(), ["edges"]);
        let (kept, _) = merge3_keep_ours(&base, &ours, &theirs);
        assert_eq!(kept, ours);
        // A corner one side moved has no place on the other's mirror image.
        let mut theirs = theirs;
        theirs["edges"][1]["start"]["x"] = 15.0.into();
        let r = merge3(&base, &mirrored(&base), &theirs);
        assert_eq!(r.unwrap_err(), ["edges"]);
    }

    #[test]
    fn the_walls_of_a_mirrored_dormer_are_paired_from_its_end() {
        let dormer = |p: [f64; 3], mirrored: bool| {
            let x = |x: f64| if mirrored { 12.0 - x } else { x };
            let mut c = [(4., 5.), (4., 1.), (6., 1.), (6., 5.)];
            let mut p = p;
            if mirrored {
                c.reverse();
                p.reverse();
            }
            let walls = c.iter().zip(p).map(|(c, p)| wall(x(c.0), c.1, p));
            json!({ "dormers": [{
                "edges": walls.collect::<Vec<_>>(), "end": { "x": x(c[3].0), "y": c[3].1 },
            }] })
        };
        let base = dormer([90., 40., 70.], false);
        let theirs = dormer([90., 40., 90.], false);
        let ours = dormer([90., 40., 70.], true);
        assert_eq!(
            merge3(&base, &ours, &theirs).unwrap(),
            dormer([90., 40., 90.], true)
        );
    }

    #[test]
    fn a_path_leads_to_the_same_thing_only_while_its_item_has_its_number() {
        let l = |p: f64| l_shape([35., p, 35., 35., 35., 35.]);
        let mut other = l(35.0);
        other["name"] = "M".into();
        for w in other["edges"].as_array_mut().unwrap() {
            w["start"]["x"] = (w["start"]["x"].as_f64().unwrap() + 40.0).into();
        }
        let a = json!({ "parts": [l(35.0), other.clone()], "notes": "a" });
        let edited = json!({ "parts": [l(60.0), other.clone()], "notes": "b" });
        let swapped = json!({ "parts": [other, l(35.0)] });
        for path in ["parts[0].edges[1].pitch_deg", "parts[1].name", "notes", "/"] {
            assert!(same_path(&a, &edited, path), "{path}");
        }
        assert!(!same_path(&a, &swapped, "parts[0].edges[1].pitch_deg"));
        for bad in ["parts[7].name", "parts[x]", "parts[", "notes[0]", "[[0]]"] {
            assert!(!same_path(&a, &edited, bad), "{bad}");
        }
    }
}
