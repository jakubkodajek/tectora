//! Indices filed by place: boxes by the squares of a grid they reach,
//! and points by the cell they lie in.

/// Boxes by the squares of a grid they reach, so that what reaches a box
/// is found without asking everything: a box over more than `GRID_MOST`
/// squares (or not finite), or one that would take the grid past
/// `GRID_TOTAL` filings, is in every answer.
pub(crate) struct Grid {
    /// The first boxes, no more than `FEW`, each by the squares it
    /// reaches; empty once there are more and they are filed in `cells`.
    few: Vec<Reach>,
    cells: Squares,
    big: Vec<usize>,
    len: usize,
    /// The filings in `cells`, all lists together.
    filed: usize,
}

/// The side of a square of `Grid`, in metres.
const GRID_CELL: f64 = 2.0;
/// The most squares a box is filed under, and a question asks of.
const GRID_MOST: i64 = 4096;
/// The most filings of one grid: its memory, whatever the boxes (200
/// buildings of 120 m, inside every count limit, held 206 MB at once in
/// the grids unbounded, 22 MB so). Past it a box is in every answer, as
/// before the grid.
const GRID_TOTAL: usize = 1 << 16;
/// Up to so many boxes are asked one by one, by their squares: the same
/// answer, for less than filing them.
pub(crate) const FEW: usize = 32;

/// The squares of a box, `x0, y0, x1, y1`.
type Reach = (i64, i64, i64, i64);
/// Of a box that is in every answer, and of a box or question without a
/// square.
const EVERY: Reach = (i64::MIN, i64::MIN, i64::MAX, i64::MAX);
const NONE: Reach = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);

impl Grid {
    pub(crate) fn new() -> Self {
        Grid {
            few: Vec::new(),
            cells: Squares::Window {
                x0: 0,
                y0: 0,
                w: 0,
                h: 0,
                lists: Vec::new(),
            },
            big: Vec::new(),
            len: 0,
            filed: 0,
        }
    }

    /// The squares `m` reaches, or None when they are too many.
    fn squares(m: &[f64; 4]) -> Option<Reach> {
        if !m.iter().all(|v| v.is_finite() && v.abs() < 1e9) {
            return None;
        }
        // (Rounded down: the cast rounds towards zero.)
        let at = |v: f64| {
            let q = v / GRID_CELL;
            let t = q as i64;
            t - i64::from(t as f64 > q)
        };
        let (x0, y0, x1, y1) = (at(m[0]), at(m[1]), at(m[2]), at(m[3]));
        if x1 < x0 || y1 < y0 {
            return Some((0, 0, -1, -1));
        }
        ((x1 - x0 + 1).saturating_mul(y1 - y0 + 1) <= GRID_MOST).then_some((x0, y0, x1, y1))
    }

    /// Files the next number under its box `m`.
    pub(crate) fn push(&mut self, m: &[f64; 4]) {
        let i = self.len;
        self.len += 1;
        let squares = Self::squares(m).and_then(|(x0, y0, x1, y1)| {
            let n = ((x1 - x0 + 1) * (y1 - y0 + 1)).max(0) as usize;
            (self.filed + n <= GRID_TOTAL).then_some((x0, y0, x1, y1, n))
        });
        self.filed += squares.map_or(0, |s| s.4);
        let reach = match squares {
            None => EVERY,
            Some((.., 0)) => NONE,
            Some((x0, y0, x1, y1, _)) => (x0, y0, x1, y1),
        };
        if i < FEW {
            crate::work::tick(1);
            self.few.push(reach);
            return;
        }
        for (k, of) in std::mem::take(&mut self.few).into_iter().enumerate() {
            self.file(k, of);
        }
        self.file(i, reach);
    }

    /// Files `i` under the squares `reach`.
    fn file(&mut self, i: usize, reach: Reach) {
        if reach == NONE {
            return;
        }
        if reach == EVERY {
            self.big.push(i);
            return;
        }
        let (x0, y0, x1, y1) = reach;
        crate::work::tick(((x1 - x0 + 1) * (y1 - y0 + 1)) as usize);
        self.cells.fit(x0, y0, x1, y1);
        match &mut self.cells {
            Squares::Window {
                x0: wx,
                y0: wy,
                h,
                lists,
                ..
            } => {
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        lists[((x - *wx) * *h + (y - *wy)) as usize].push(i);
                    }
                }
            }
            Squares::Hashed(cells) => {
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        cells.entry((x, y)).or_default().push(i);
                    }
                }
            }
        }
    }

    /// In their order, every box that may reach `m`, and some that do not.
    pub(crate) fn near(&self, m: &[f64; 4]) -> Vec<usize> {
        let mut out = Vec::new();
        self.near_into(m, &mut out);
        out
    }

    /// `near` into `out`, whatever it held before.
    pub(crate) fn near_into(&self, m: &[f64; 4], out: &mut Vec<usize>) {
        out.clear();
        let Some((x0, y0, x1, y1)) = Self::squares(m) else {
            crate::work::tick(self.len);
            out.extend(0..self.len);
            return;
        };
        if self.len <= FEW {
            crate::work::tick(self.len);
            let (x0, y0, x1, y1) = if x1 < x0 || y1 < y0 {
                NONE
            } else {
                (x0, y0, x1, y1)
            };
            out.extend(
                (0..)
                    .zip(&self.few)
                    .filter(|(_, b)| b.0 <= x1 && x0 <= b.2 && b.1 <= y1 && y0 <= b.3)
                    .map(|(i, _)| i),
            );
            return;
        }
        match &self.cells {
            // Every square filed lies in the window: of the squares asked,
            // only those in it can hold anything.
            Squares::Window {
                x0: wx,
                y0: wy,
                w,
                h,
                lists,
            } => {
                let (xs, ys) = (
                    x0.max(*wx)..=x1.min(wx + w - 1),
                    y0.max(*wy)..=y1.min(wy + h - 1),
                );
                let at = |x: i64, y: i64| &lists[((x - wx) * h + (y - wy)) as usize];
                let mut n = self.big.len();
                for x in xs.clone() {
                    for y in ys.clone() {
                        n += at(x, y).len();
                    }
                }
                out.reserve(n);
                out.extend_from_slice(&self.big);
                for x in xs {
                    for y in ys.clone() {
                        out.extend_from_slice(at(x, y));
                    }
                }
            }
            Squares::Hashed(cells) => {
                out.extend_from_slice(&self.big);
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        if let Some(list) = cells.get(&(x, y)) {
                            out.extend_from_slice(list);
                        }
                    }
                }
            }
        }
        crate::work::tick(out.len() + ((x1 - x0 + 1) * (y1 - y0 + 1)).max(0) as usize);
        out.sort_unstable();
        out.dedup();
    }
}

/// The most squares of the window of `Squares` (a list each, empty or
/// not): past it the squares are hashed.
const WINDOW_MOST: i64 = 4096;

/// The lists of a `Grid`, by square: in a window of squares, a list for
/// each, while the box of the squares filed spans no more than
/// `WINDOW_MOST` of them (a square is then found by its place, not by a
/// hash), and in a hash map once it would span more. Either way a
/// square's list holds what was filed under it, in the order filed.
enum Squares {
    /// The squares `x0..x0 + w` by `y0..y0 + h`, column by column; no
    /// square is filed outside it.
    Window {
        x0: i64,
        y0: i64,
        w: i64,
        h: i64,
        lists: Vec<Vec<usize>>,
    },
    Hashed(std::collections::HashMap<(i64, i64), Vec<usize>>),
}

impl Squares {
    /// Makes room for the squares `x0..=x1` by `y0..=y1` (not empty, each
    /// number below 1e9 in size): the window grows over them, by as much
    /// again where it grows while it stays within `WINDOW_MOST`, or the
    /// squares go into a hash map.
    fn fit(&mut self, x0: i64, y0: i64, x1: i64, y1: i64) {
        let Squares::Window {
            x0: wx,
            y0: wy,
            w,
            h,
            lists,
        } = self
        else {
            return;
        };
        let (wx, wy, w, h) = (*wx, *wy, *w, *h);
        if w > 0 && x0 >= wx && y0 >= wy && x1 < wx + w && y1 < wy + h {
            return;
        }
        let (ux0, uy0, ux1, uy1) = if w > 0 {
            (
                x0.min(wx),
                y0.min(wy),
                x1.max(wx + w - 1),
                y1.max(wy + h - 1),
            )
        } else {
            (x0, y0, x1, y1)
        };
        let (uw, uh) = (ux1 - ux0 + 1, uy1 - uy0 + 1);
        if uw * uh > WINDOW_MOST {
            let mut cells = std::collections::HashMap::new();
            for (k, list) in std::mem::take(lists).into_iter().enumerate() {
                if !list.is_empty() {
                    let k = k as i64;
                    cells.insert((wx + k / h, wy + k % h), list);
                }
            }
            *self = Squares::Hashed(cells);
            return;
        }
        // Grown by as much again on each side it grows, if that fits.
        let grow = |lo: i64, hi: i64, was: Option<(i64, i64)>, by: i64| match was {
            Some((a, b)) => (
                if lo < a { lo - by } else { lo },
                if hi > b { hi + by } else { hi },
            ),
            None => (lo, hi),
        };
        let had = |a: i64, n: i64| (w > 0).then_some((a, a + n - 1));
        let (gx0, gx1) = grow(ux0, ux1, had(wx, w), uw);
        let (gy0, gy1) = grow(uy0, uy1, had(wy, h), uh);
        let (nx0, ny0, nw, nh) = if (gx1 - gx0 + 1) * (gy1 - gy0 + 1) <= WINDOW_MOST {
            (gx0, gy0, gx1 - gx0 + 1, gy1 - gy0 + 1)
        } else {
            (ux0, uy0, uw, uh)
        };
        let mut next: Vec<Vec<usize>> = Vec::new();
        next.resize_with((nw * nh) as usize, Vec::new);
        for (k, list) in std::mem::take(lists).into_iter().enumerate() {
            let k = k as i64;
            let (x, y) = (wx + k / h, wy + k % h);
            next[((x - nx0) * nh + (y - ny0)) as usize] = list;
        }
        *self = Squares::Window {
            x0: nx0,
            y0: ny0,
            w: nw,
            h: nh,
            lists: next,
        };
    }
}

/// Indices filed by the cell of a point, so that what lies near a point
/// is found by its cell and the eight around it, in the order filed.
#[derive(Default)]
pub struct Cells {
    /// By cell, in the order of the cells (x, then y): the three cells
    /// of a column around a point are one range, and no key is hashed.
    cells: std::collections::BTreeMap<(i64, i64), Vec<usize>>,
}

impl Cells {
    /// No index filed.
    pub fn new() -> Self {
        Cells {
            cells: std::collections::BTreeMap::new(),
        }
    }

    /// Files `i` under the cell `c`.
    pub fn push(&mut self, c: (i64, i64), i: usize) {
        self.cells.entry(c).or_default().push(i);
    }

    /// The indices filed in the cell `c`, in the order filed.
    pub fn at(&self, c: (i64, i64)) -> Option<&[usize]> {
        self.cells.get(&c).map(Vec::as_slice)
    }

    /// Takes `i` out of the cell `c`.
    pub(crate) fn remove(&mut self, c: (i64, i64), i: usize) {
        if let Some(v) = self.cells.get_mut(&c) {
            v.retain(|&x| x != i);
        }
    }

    /// Every index filed in `c` and the eight cells around it, sorted (a
    /// cell asked twice where the numbers saturate counts twice).
    pub(crate) fn around(&self, c: (i64, i64)) -> Vec<usize> {
        let (cx, cy) = c;
        let mut lists: [&[usize]; 9] = [&[]; 9];
        let mut n = 0;
        let inner = |v: i64| v > i64::MIN && v < i64::MAX;
        for (k, dx) in (-1..=1).enumerate() {
            if inner(cx) && inner(cy) {
                let x = cx + dx;
                for (l, (_, list)) in self.cells.range((x, cy - 1)..=(x, cy + 1)).enumerate() {
                    lists[3 * k + l] = list;
                    n += list.len();
                }
                continue;
            }
            for (l, dy) in (-1..=1).enumerate() {
                let c = (cx.saturating_add(dx), cy.saturating_add(dy));
                if let Some(list) = self.cells.get(&c) {
                    lists[3 * k + l] = list;
                    n += list.len();
                }
            }
        }
        let mut found: Vec<usize> = Vec::with_capacity(n);
        for list in lists {
            found.extend_from_slice(list);
        }
        found.sort_unstable();
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every box that reaches `m` by its squares, as the grid without its
    /// window would answer: the boxes not filed and those filed under a
    /// square `m` reaches.
    fn by_hand(boxes: &[[f64; 4]], m: &[f64; 4]) -> Vec<usize> {
        let Some((x0, y0, x1, y1)) = Grid::squares(m) else {
            return (0..boxes.len()).collect();
        };
        let mut filed = 0;
        let mut out = Vec::new();
        for (i, b) in boxes.iter().enumerate() {
            let sq = Grid::squares(b).and_then(|(a0, b0, a1, b1)| {
                let n = ((a1 - a0 + 1) * (b1 - b0 + 1)).max(0) as usize;
                (filed + n <= GRID_TOTAL).then_some((a0, b0, a1, b1, n))
            });
            match sq {
                None => out.push(i),
                Some((a0, b0, a1, b1, n)) => {
                    filed += n;
                    if n > 0 && a0 <= x1 && x0 <= a1 && b0 <= y1 && y0 <= b1 {
                        out.push(i);
                    }
                }
            }
        }
        out
    }

    #[test]
    fn cells_around_a_point_are_its_cell_and_the_eight_beside() {
        let mut cells = Cells::new();
        let keys = [
            (0, 0),
            (1, 1),
            (-1, 0),
            (2, 0),
            (0, 2),
            (1, -1),
            (i64::MAX, 3),
            (i64::MAX - 1, 3),
        ];
        for (i, &c) in keys.iter().enumerate() {
            cells.push(c, i);
            cells.push(c, i + 100);
        }
        cells.remove((1, -1), 105);
        assert_eq!(cells.around((0, 0)), vec![0, 1, 2, 5, 100, 101, 102]);
        assert_eq!(cells.around((1, 1)), vec![0, 1, 3, 4, 100, 101, 103, 104]);
        // Past the last cell the same cell is asked again.
        assert_eq!(cells.around((i64::MAX, 3)), vec![6, 6, 7, 106, 106, 107]);
        assert_eq!(cells.at((1, 1)), Some(&[1, 101][..]));
        assert_eq!(cells.at((5, 5)), None);
    }

    #[test]
    fn the_window_answers_as_the_squares_do() {
        let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
        let mut unit = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        // Small jobs stay in the window, spread ones go past it.
        for spread in [10.0, 60.0, 300.0, 5000.0] {
            for _ in 0..20 {
                let mut grid = Grid::new();
                let mut boxes: Vec<[f64; 4]> = Vec::new();
                for _ in 0..60 {
                    let (x, y) = ((unit() - 0.5) * spread, (unit() - 0.5) * spread);
                    let (w, h) = (unit() * 9.0, unit() * 9.0);
                    let b = if unit() < 0.05 {
                        [x, y, x - 1.0, y]
                    } else {
                        [x, y, x + w, y + h]
                    };
                    grid.push(&b);
                    boxes.push(b);
                    let (qx, qy) = ((unit() - 0.5) * spread, (unit() - 0.5) * spread);
                    let q = [qx, qy, qx + unit() * 20.0, qy + unit() * 20.0];
                    assert_eq!(grid.near(&q), by_hand(&boxes, &q));
                }
            }
        }
    }
}
