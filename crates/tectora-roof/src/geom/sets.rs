//! Disjoint sets of indices (union-find) over a slice of parents.

/// The root of `k`'s set in `parent`, halving the path on the way.
pub(crate) fn root(parent: &mut [usize], mut k: usize) -> usize {
    while parent[k] != k {
        parent[k] = parent[parent[k]];
        k = parent[k];
    }
    k
}
