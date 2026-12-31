//! Pure helper that resolves a grid item's `grid-area: <name>` against the
//! parent grid's `grid-template-areas`, Chrome 158 byte-for-byte.
//!
//! Called with the already-tokenised 2D cell grid (one inner slice per row,
//! one name per cell, `"."` for an empty cell), the helper returns `Some`
//! with 1-indexed grid lines when the queried name covers a non-empty axis-
//! aligned rectangle in the grid, and `None` otherwise (missing name,
//! unnamed `"."` query, or a non-rectangular footprint). It never allocates
//! past the two tiny bounds the pass holds.
//!
//! Chrome drops the entire `grid-template-areas` declaration when any named
//! area is non-rectangular (grid-template-areas computes to `none`), so a
//! caller passes the as-authored 2D grid in both the accept and reject
//! cases; the `None` result stays correct for either Chrome behaviour.

/// 1-indexed grid lines a named area resolves to, matching Chrome's
/// `grid-column-start / grid-column-end / grid-row-start / grid-row-end`
/// after the `grid-area: <name>` shorthand expansion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GridLines {
    pub column_start: u32,
    pub column_end: u32,
    pub row_start: u32,
    pub row_end: u32,
}

/// Resolve `grid-area: <area_name>` against the parent grid's
/// `grid-template-areas` cell grid. Returns `None` for an unnamed `"."`
/// query, a name that is not in the grid, or a name whose cells do not
/// form an axis-aligned rectangle.
#[must_use]
pub fn resolve_grid_area(area_name: &str, areas_grid: &[&[&str]]) -> Option<GridLines> {
    if !is_named_area(area_name) {
        return None;
    }
    let bounds = find_area_bounds(area_name, areas_grid)?;
    if !area_covers_bounds(area_name, areas_grid, bounds) {
        return None;
    }
    build_lines(bounds)
}

fn is_named_area(name: &str) -> bool {
    !name.is_empty() && name != "."
}

#[derive(Clone, Copy)]
struct Bounds {
    min_row: usize,
    max_row: usize,
    min_col: usize,
    max_col: usize,
}

fn find_area_bounds(area_name: &str, areas_grid: &[&[&str]]) -> Option<Bounds> {
    let mut bounds: Option<Bounds> = None;
    for (r, row) in areas_grid.iter().enumerate() {
        for (c, name) in row.iter().enumerate() {
            if *name == area_name {
                bounds = Some(expand_bounds(bounds, r, c));
            }
        }
    }
    bounds
}

fn expand_bounds(prev: Option<Bounds>, r: usize, c: usize) -> Bounds {
    match prev {
        None => Bounds {
            min_row: r,
            max_row: r,
            min_col: c,
            max_col: c,
        },
        Some(b) => Bounds {
            min_row: b.min_row.min(r),
            max_row: b.max_row.max(r),
            min_col: b.min_col.min(c),
            max_col: b.max_col.max(c),
        },
    }
}

fn area_covers_bounds(area_name: &str, areas_grid: &[&[&str]], b: Bounds) -> bool {
    for row in areas_grid.iter().take(b.max_row + 1).skip(b.min_row) {
        for name in row.iter().take(b.max_col + 1).skip(b.min_col) {
            if *name != area_name {
                return false;
            }
        }
    }
    true
}

fn build_lines(b: Bounds) -> Option<GridLines> {
    Some(GridLines {
        column_start: u32::try_from(b.min_col + 1).ok()?,
        column_end: u32::try_from(b.max_col + 2).ok()?,
        row_start: u32::try_from(b.min_row + 1).ok()?,
        row_end: u32::try_from(b.max_row + 2).ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_cell() {
        let grid: &[&[&str]] = &[&["a"]];
        assert_eq!(
            resolve_grid_area("a", grid),
            Some(GridLines {
                column_start: 1,
                column_end: 2,
                row_start: 1,
                row_end: 2,
            })
        );
    }

    #[test]
    fn missing_name_is_none() {
        let grid: &[&[&str]] = &[&["a", "b"], &["c", "d"]];
        assert_eq!(resolve_grid_area("x", grid), None);
    }

    #[test]
    fn dot_query_is_none() {
        let grid: &[&[&str]] = &[&["a", "."], &["a", "."]];
        assert_eq!(resolve_grid_area(".", grid), None);
    }

    #[test]
    fn empty_query_is_none() {
        let grid: &[&[&str]] = &[&["a"]];
        assert_eq!(resolve_grid_area("", grid), None);
    }

    #[test]
    fn rejects_l_shape() {
        let grid: &[&[&str]] = &[&["a", "a"], &["a", "b"]];
        assert_eq!(resolve_grid_area("a", grid), None);
    }

    #[test]
    fn rejects_split_rectangles() {
        let grid: &[&[&str]] = &[&["a", "b", "a"]];
        assert_eq!(resolve_grid_area("a", grid), None);
    }

    #[test]
    fn empty_grid_is_none() {
        let grid: &[&[&str]] = &[];
        assert_eq!(resolve_grid_area("a", grid), None);
    }
}
