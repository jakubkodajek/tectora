//! Indices filed by place: boxes by the squares of a grid they reach,
//! and points by the cell they lie in.

/// Boxes by the squares of a grid they reach, so that what reaches a box
/// is found without asking everything: a box over more than `GRID_MOST`
/// squares (or not finite), or one that would take the grid past
/// `GRID_TOTAL` filings, is in every answer.
pub(crate) struct Grid {
    cells: std::collections::HashMap<(i64, i64), Vec<usize>>,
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

impl Grid {
    pub(crate) fn new() -> Self {
        Grid {
            cells: std::collections::HashMap::new(),
            big: Vec::new(),
            len: 0,
            filed: 0,
        }
    }

    /// The squares `m` reaches, or None when they are too many.
    fn squares(m: &[f64; 4]) -> Option<(i64, i64, i64, i64)> {
        if !m.iter().all(|v| v.is_finite() && v.abs() < 1e9) {
            return None;
        }
        let at = |v: f64| (v / GRID_CELL).floor() as i64;
        let (x0, y0, x1, y1) = (at(m[0]), at(m[1]), at(m[2]), at(m[3]));
        if x1 < x0 || y1 < y0 {
            return Some((0, 0, -1, -1));
        }
        ((x1 - x0 + 1).saturating_mul(y1 - y0 + 1) <= GRID_MOST).then_some((x0, y0, x1, y1))
    }

    /// Files `i` (the next number) under its box `m`.
    pub(crate) fn push(&mut self, m: &[f64; 4]) {
        let i = self.len;
        self.len += 1;
        let squares = Self::squares(m).and_then(|(x0, y0, x1, y1)| {
            let n = ((x1 - x0 + 1) * (y1 - y0 + 1)).max(0) as usize;
            (self.filed + n <= GRID_TOTAL).then_some((x0, y0, x1, y1, n))
        });
        match squares {
            None => self.big.push(i),
            Some((x0, y0, x1, y1, n)) => {
                crate::work::tick(n);
                self.filed += n;
                for x in x0..=x1 {
                    for y in y0..=y1 {
                        self.cells.entry((x, y)).or_default().push(i);
                    }
                }
            }
        }
    }

    /// In their order, every box that may reach `m`, and some that do not.
    pub(crate) fn near(&self, m: &[f64; 4]) -> Vec<usize> {
        let Some((x0, y0, x1, y1)) = Self::squares(m) else {
            crate::work::tick(self.len);
            return (0..self.len).collect();
        };
        let mut out = self.big.clone();
        for x in x0..=x1 {
            for y in y0..=y1 {
                if let Some(list) = self.cells.get(&(x, y)) {
                    out.extend_from_slice(list);
                }
            }
        }
        crate::work::tick(out.len() + ((x1 - x0 + 1) * (y1 - y0 + 1)).max(0) as usize);
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// Indices filed by the cell of a point, so that what lies near a point
/// is found by its cell and the eight around it, in the order filed.
#[derive(Default)]
pub struct Cells {
    cells: std::collections::HashMap<(i64, i64), Vec<usize>>,
}

impl Cells {
    /// No index filed.
    pub fn new() -> Self {
        Cells {
            cells: std::collections::HashMap::new(),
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

    /// Every index filed in `c` and the eight cells around it, sorted.
    pub(crate) fn around(&self, c: (i64, i64)) -> Vec<usize> {
        let (cx, cy) = c;
        let mut found: Vec<usize> = (-1..=1)
            .flat_map(|dx| (-1..=1).map(move |dy| (cx.saturating_add(dx), cy.saturating_add(dy))))
            .filter_map(|c| self.cells.get(&c))
            .flatten()
            .copied()
            .collect();
        found.sort_unstable();
        found
    }
}
