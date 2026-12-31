//! Which item of a changed list is which item of the list it came from.
//!
//! The model gives walls, buildings and roof objects no id, so an item is
//! told by where it stands: a mirrored building lists its walls the other way
//! round, a deleted building moves the later ones up. What this module cannot
//! tell is a conflict of the whole list, never a guess by number.

use serde_json::Value;

use super::same;

#[derive(Debug, Clone, Copy, PartialEq)]
struct P(f64, f64);

/// Corners this near are one, m: exports and maps round to millimetres.
const SAME: f64 = 1e-6;

/// How far a corner may lie from where a turn or a mirror takes it, m: its own
/// rounding to millimetres and that of the two corners the motion is read from.
const FIT: f64 = 5e-3;

/// Walls whose directions differ by less than this sine run the same way.
const PARALLEL: f64 = 5e-3;

impl P {
    fn of(v: &Value) -> Option<P> {
        Some(P(v.get("x")?.as_f64()?, v.get("y")?.as_f64()?))
    }
    fn to(self, o: P) -> P {
        P(o.0 - self.0, o.1 - self.1)
    }
    fn len(self) -> f64 {
        self.0.hypot(self.1)
    }
    fn is(self, o: P) -> bool {
        self.to(o).len() <= SAME
    }
}

/// The walls of a building (a ring) or of a dormer (a chain with an `end`).
#[derive(Clone, Copy)]
pub(super) struct Walls<'a> {
    pub(super) list: &'a [Value],
    pub(super) end: Option<&'a Value>,
}

/// How the walls of a changed list lie to the ones they came from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Fit {
    /// In place, moved or resized: wall `i` is wall `i`.
    Same,
    /// Turned: wall `i` is wall `i`, its corners and direction are not.
    Turned,
    /// The same outline, its list begun this many walls later.
    Shifted(usize),
    /// Mirrored: the last wall is the first one.
    Mirrored,
}

impl Fit {
    /// The number wall `i` of `n` has now.
    pub(super) fn at(self, i: usize, n: usize) -> usize {
        match self {
            Fit::Same | Fit::Turned => i,
            Fit::Shifted(k) => (i + k) % n,
            Fit::Mirrored => n - 1 - i,
        }
    }
    pub(super) fn in_order(self) -> bool {
        matches!(self, Fit::Same | Fit::Turned)
    }
}

impl<'a> Walls<'a> {
    /// The walls of `owner`, a building or a dormer.
    pub(super) fn of(owner: &'a Value) -> Option<Walls<'a>> {
        Some(Walls {
            list: owner.get("edges")?.as_array()?,
            end: owner.get("end"),
        })
    }

    /// The corners, a chain's end last. `None` where one has no place.
    fn corners(&self) -> Option<Vec<P>> {
        let starts = self.list.iter().map(|w| w.get("start").and_then(P::of));
        let end = self.end.map(P::of);
        starts.chain(end).collect()
    }

    /// Whether the walls are where `other` has them, their directions too.
    pub(super) fn same_place(&self, other: &Walls) -> bool {
        const NULL: Value = Value::Null;
        let key = |w: &'a Value, k: &str| w.get(k).cloned().unwrap_or(NULL);
        self.list.len() == other.list.len()
            && same(self.end.unwrap_or(&NULL), other.end.unwrap_or(&NULL))
            && (self.list.iter().zip(other.list)).all(|(a, b)| {
                ["start", "direction_rad"]
                    .iter()
                    .all(|k| same(&key(a, k), b.get(k).unwrap_or(&NULL)))
            })
    }
}

/// How many corners of `a` lie where one motion, turned over when `flip`, puts
/// them: corner `k` of `a` on corner `to(k)` of `b`.
fn matched(a: &[P], b: &[P], flip: bool, to: impl Fn(usize) -> usize) -> usize {
    let m = a.len();
    let mut most = 0;
    for k in 0..m {
        let far = (k + m / 2) % m;
        let (p, q) = (a[k], b[to(k)]);
        let (u, v) = (p.to(a[far]), q.to(b[to(far)]));
        let (long, new) = (u.len(), v.len());
        if !(long > SAME && (long - new).abs() <= FIT) {
            continue;
        }
        // The turn that takes u (its y turned over by `flip`) to v.
        let sign = if flip { -1.0 } else { 1.0 };
        let (ux, uy) = (u.0, sign * u.1);
        let (cos, sin) = (
            (ux * v.0 + uy * v.1) / (long * new),
            (ux * v.1 - uy * v.0) / (long * new),
        );
        let fits = |i: &usize| {
            let d = p.to(a[*i]);
            let (x, y) = (d.0, sign * d.1);
            let at = P(q.0 + x * cos - y * sin, q.1 + x * sin + y * cos);
            at.to(b[to(*i)]).len() <= FIT * (d.len() / long).max(1.0)
        };
        most = most.max((0..m).filter(fits).count());
        if most == m {
            break;
        }
    }
    most
}

/// Whether every wall runs the way the wall of its number did.
fn same_ways(a: &[P], b: &[P], ring: bool) -> bool {
    let m = a.len();
    let walls = if ring { m } else { m.saturating_sub(1) };
    (0..walls).all(|i| {
        let j = (i + 1) % m;
        let (u, v) = (a[i].to(a[j]), b[i].to(b[j]));
        let both = u.len() * v.len();
        if both <= SAME * SAME {
            return u.len() <= SAME && v.len() <= SAME;
        }
        u.0 * v.0 + u.1 * v.1 > 0.0 && (u.0 * v.1 - u.1 * v.0).abs() <= PARALLEL * both
    })
}

/// How many values of the walls differ, but for where they stand.
fn edits(base: &[Value], side: &[Value], fit: Fit) -> usize {
    let n = base.len();
    let keys = |a: &Value, b: &Value| {
        let (Some(a), Some(b)) = (a.as_object(), b.as_object()) else {
            return usize::from(a != b);
        };
        let null = Value::Null;
        a.keys()
            .chain(b.keys().filter(|k| !a.contains_key(*k)))
            .filter(|k| !matches!(k.as_str(), "start" | "direction_rad" | "source"))
            .filter(|k| !same(a.get(*k).unwrap_or(&null), b.get(*k).unwrap_or(&null)))
            .count()
    };
    (base.iter().enumerate())
        .map(|(i, w)| keys(w, &side[fit.at(i, n)]))
        .sum()
}

/// The ways the walls `side` can have come from as many walls `base`, the ones
/// that take the fewest edits: more than one where the outline does not tell
/// them apart, none where it is another one. Walls that stand where they stood
/// are always among the answers, with what would explain the edits better. `None`: the walls
/// have no places to tell them by.
pub(super) fn fits(base: &Walls, side: &Walls) -> Option<Vec<Fit>> {
    let n = base.list.len();
    let ring = base.end.is_none() && side.end.is_none();
    let (a, b) = (base.corners()?, side.corners()?);
    let m = a.len();
    if n == 0 || side.list.len() != n || b.len() != m {
        return Some(Vec::new());
    }
    let most = |count: usize| 2 * count > m;
    let stay = a.iter().zip(&b).filter(|(p, q)| p.is(**q)).count();
    let stands = 2 * stay >= m;

    let mut ways = Vec::new();
    if stands || same_ways(&a, &b, ring) {
        ways.push(Fit::Same);
    } else if most(matched(&a, &b, false, |k| k)) {
        ways.push(Fit::Turned);
    }
    if ring
        && let Some(j) = (1..n).max_by_key(|k| shifted(&a, &b, *k))
        && most(shifted(&a, &b, j))
    {
        ways.push(Fit::Shifted(j));
    }
    if most(matched(&a, &b, true, |k| (n - k) % m)) {
        ways.push(Fit::Mirrored);
    }
    let cost = |f: &Fit| edits(base.list, side.list, *f);
    if stands {
        let own = cost(&Fit::Same);
        ways.retain(|f| *f == Fit::Same || cost(f) < own);
    } else {
        let least = ways.iter().map(cost).min();
        ways.retain(|f| Some(cost(f)) == least);
    }
    Some(ways)
}

/// How many corners of `a` are corners of `b` counted `by` later.
fn shifted(a: &[P], b: &[P], by: usize) -> usize {
    let n = a.len();
    (0..n).filter(|&i| a[i].is(b[(i + by) % n])).count()
}

/// The lists whose items have a place of their own.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Buildings and dormers, told by the corners of their walls.
    Walled,
    /// Roof objects, told by these values.
    Placed(&'static [&'static str]),
    /// Anything else: told by all it is.
    Plain,
}

fn kind(list: &str) -> Kind {
    match list {
        "parts" | "dormers" => Kind::Walled,
        "windows" => Kind::Placed(&["x", "y"]),
        "chimneys" | "roof_openings" => Kind::Placed(&["corners"]),
        "towers" => Kind::Placed(&["center"]),
        "manual_lines" => Kind::Placed(&["a", "b"]),
        "manual_faces" => Kind::Placed(&["points"]),
        _ => Kind::Plain,
    }
}

/// How many corners the walls `a` share with `b`, and the fewer of the two
/// numbers of corners.
fn shared(a: &Value, b: &Value) -> Option<(usize, usize)> {
    let (a, b) = (Walls::of(a)?.corners()?, Walls::of(b)?.corners()?);
    crate::work::tick(a.len());
    let on = a.iter().filter(|p| b.iter().any(|q| p.is(*q))).count();
    Some((on, a.len().min(b.len())))
}

/// Whether `b` stands where `a` does.
fn one_place(kind: Kind, a: &Value, b: &Value) -> bool {
    match kind {
        // Terraced houses share the two corners of their common wall.
        Kind::Walled => match shared(a, b) {
            Some((on, of)) => 2 * on > of,
            None => same(a, b),
        },
        Kind::Placed(keys) => keys.iter().all(|k| {
            let v = |x: &Value| x.get(k).cloned().unwrap_or(Value::Null);
            same(&v(a), &v(b))
        }),
        Kind::Plain => same(a, b),
    }
}

/// Whether `now` can be `was` after an edit, not another item put in its
/// place: one that was both moved and changed otherwise is not told from it.
fn one_thing(kind: Kind, was: &Value, now: &Value) -> bool {
    let key = |x: &Value, k: &str| x.get(k).cloned().unwrap_or(Value::Null);
    if !same(&key(was, "id"), &key(now, "id")) {
        return false;
    }
    match kind {
        Kind::Plain => true,
        Kind::Placed(place) => {
            let moved = place.iter().all(|k| !same(&key(was, k), &key(now, k)));
            let (Some(a), Some(b)) = (was.as_object(), now.as_object()) else {
                return true;
            };
            // A turned or mirrored object has another turn too, and a
            // mirrored verge the other side's code.
            let changed = a.keys().chain(b.keys()).any(|k| {
                !place.contains(&k.as_str())
                    && !matches!(k.as_str(), "rotation_deg" | "code")
                    && !same(&key(was, k), &key(now, k))
            });
            !(moved && changed)
        }
        Kind::Walled => {
            let Some((on, of)) = shared(was, now) else {
                return true;
            };
            if 2 * on >= of {
                return true;
            }
            let (Some(a), Some(b)) = (Walls::of(was), Walls::of(now)) else {
                return true;
            };
            let (Some(p), Some(q)) = (a.corners(), b.corners()) else {
                return true;
            };
            if a.list.len() != b.list.len() || p.len() != q.len() {
                return false;
            }
            let (n, m) = (a.list.len(), p.len());
            let half = |count: usize| 2 * count >= m;
            same(&key(was, "name"), &key(now, "name"))
                && ((on > 0 && same_ways(&p, &q, a.end.is_none()))
                    || half(matched(&p, &q, false, |k| k))
                    || half(matched(&p, &q, true, |k| (n - k) % m)))
        }
    }
}

/// Whether item `i` of `side` is item `i` of `base`, an equally long list named
/// `list`: edited or moved, but no other item that took its number.
pub(super) fn in_place(list: &str, base: &[Value], side: &[Value], i: usize) -> bool {
    let (Some(was), Some(now)) = (base.get(i), side.get(i)) else {
        return false;
    };
    // Plain values (names of materials, coordinates) are known by number.
    if same(was, now) || !(was.is_object() && now.is_object()) {
        return true;
    }
    let kind = kind(list);
    let place = |a: &Value, b: &Value| one_place(kind, a, b);
    let others = || (0..base.len()).filter(|&j| j != i);
    let elsewhere = !place(was, now)
        && others()
            .any(|j| place(was, side.get(j).unwrap_or(&Value::Null)) || place(&base[j], now));
    !elsewhere && one_thing(kind, was, now)
}
