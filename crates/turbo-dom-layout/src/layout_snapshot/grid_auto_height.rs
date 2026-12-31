//! Pure helper that resolves `grid-template-rows: auto` and
//! `grid-template-rows: minmax(Npx, auto)` byte-for-byte with Chrome 158's
//! intrinsic row sizing.
//!
//! Callers measure each child's max-content outer height upstream (text
//! shaper, image intrinsic, nested grid resolve) and hand this helper the
//! resolved per-child intrinsic height tagged with the child's 0-indexed
//! row. The helper reduces to Chrome's `getComputedStyle(grid).gridTemplateRows`
//! answer: each `auto` row's used size is the max of its children's
//! intrinsic heights (empty rows resolve to 0), each `minmax(Npx, auto)`
//! row is `max(Npx, that)`, and definite `Npx` rows pass straight through.
//!
//! The helper is intrinsic-only. `fr` rows, named lines, `span N`, subgrid,
//! `grid-auto-rows`, `grid-template-areas` and spanning children stay out of
//! scope for this slice (sister helper `grid_auto_repeat` covers the inline
//! `repeat(auto-*, ...)` grammar; `fixed_containing::grid_placement_rects`
//! covers static placement). Row gaps shift subsequent row *positions*, not
//! row *sizes*, so the `_gap` argument is accepted (for API parity with the
//! inline-axis helper) and left unused.

/// One row track sizing function the helper understands.
///
/// `Auto` is the pure intrinsic row (`auto`). `MinmaxPxAuto(min)` is
/// `minmax(<min-px>, auto)`: lower bound a definite CSS-px length, upper
/// bound the max-content measurement. `Px(v)` is a definite length in CSS
/// pixels that bypasses the intrinsic pass entirely.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RowTrack {
    Auto,
    MinmaxPxAuto(f32),
    Px(f32),
}

/// One grid item pinned to a single explicit row.
///
/// `row` is 0-indexed into the caller's row-track list; a `row` past the
/// end is silently ignored (intrinsic row sizing is a measurement pass, not
/// a validation pass — out-of-range placement is the caller's resolver's
/// job). `intrinsic_height` is the child's max-content outer height in CSS
/// pixels; the helper itself never measures.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridChild {
    pub row: usize,
    pub intrinsic_height: f32,
}

/// Resolve each row's used size from its track kind and the max intrinsic
/// height among its children, Chrome 158 byte-for-byte.
#[must_use]
pub fn resolve_auto_rows(tracks: &[RowTrack], children: &[GridChild], _gap: f32) -> Vec<f32> {
    let mut max_intrinsic = vec![0.0f32; tracks.len()];
    for child in children {
        if child.row >= tracks.len() {
            continue;
        }
        let candidate = if child.intrinsic_height.is_finite() && child.intrinsic_height > 0.0 {
            child.intrinsic_height
        } else {
            0.0
        };
        if candidate > max_intrinsic[child.row] {
            max_intrinsic[child.row] = candidate;
        }
    }
    tracks
        .iter()
        .enumerate()
        .map(|(i, track)| row_size(*track, max_intrinsic[i]))
        .collect()
}

fn row_size(track: RowTrack, max_intrinsic: f32) -> f32 {
    let raw = match track {
        RowTrack::Auto => max_intrinsic,
        RowTrack::MinmaxPxAuto(min) => clamp_min_auto(min, max_intrinsic),
        RowTrack::Px(v) => v.max(0.0),
    };
    snap_layout_unit(raw)
}

fn clamp_min_auto(min: f32, max_intrinsic: f32) -> f32 {
    let floor = if min.is_finite() && min > 0.0 {
        min
    } else {
        0.0
    };
    if max_intrinsic > floor {
        max_intrinsic
    } else {
        floor
    }
}

/// Chrome lays out grid tracks on the 1/64 px `LayoutUnit` grid, truncating
/// toward zero. The helper mirrors that step so a row size round-trips
/// `getComputedStyle(grid).gridTemplateRows` byte-for-byte.
fn snap_layout_unit(v: f32) -> f32 {
    (v * 64.0).floor() / 64.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_auto_rows_equal() {
        let got = resolve_auto_rows(
            &[RowTrack::Auto, RowTrack::Auto],
            &[
                GridChild {
                    row: 0,
                    intrinsic_height: 30.0,
                },
                GridChild {
                    row: 1,
                    intrinsic_height: 30.0,
                },
            ],
            0.0,
        );
        assert_eq!(got, vec![30.0, 30.0]);
    }

    #[test]
    fn two_auto_rows_different() {
        let got = resolve_auto_rows(
            &[RowTrack::Auto, RowTrack::Auto],
            &[
                GridChild {
                    row: 0,
                    intrinsic_height: 20.0,
                },
                GridChild {
                    row: 1,
                    intrinsic_height: 50.0,
                },
            ],
            0.0,
        );
        assert_eq!(got, vec![20.0, 50.0]);
    }

    #[test]
    fn minmax_min_wins() {
        let got = resolve_auto_rows(
            &[RowTrack::MinmaxPxAuto(80.0)],
            &[GridChild {
                row: 0,
                intrinsic_height: 30.0,
            }],
            0.0,
        );
        assert_eq!(got, vec![80.0]);
    }

    #[test]
    fn minmax_content_wins() {
        let got = resolve_auto_rows(
            &[RowTrack::MinmaxPxAuto(30.0)],
            &[GridChild {
                row: 0,
                intrinsic_height: 80.0,
            }],
            0.0,
        );
        assert_eq!(got, vec![80.0]);
    }

    #[test]
    fn mixed_auto_px_rows_skip_empty_px() {
        let got = resolve_auto_rows(
            &[RowTrack::Auto, RowTrack::Px(100.0), RowTrack::Auto],
            &[
                GridChild {
                    row: 0,
                    intrinsic_height: 30.0,
                },
                GridChild {
                    row: 2,
                    intrinsic_height: 20.0,
                },
            ],
            0.0,
        );
        assert_eq!(got, vec![30.0, 100.0, 20.0]);
    }

    #[test]
    fn two_children_same_row_takes_max() {
        let got = resolve_auto_rows(
            &[RowTrack::Auto],
            &[
                GridChild {
                    row: 0,
                    intrinsic_height: 20.0,
                },
                GridChild {
                    row: 0,
                    intrinsic_height: 60.0,
                },
            ],
            0.0,
        );
        assert_eq!(got, vec![60.0]);
    }

    #[test]
    fn empty_auto_row_is_zero() {
        let got = resolve_auto_rows(
            &[RowTrack::Auto, RowTrack::Auto, RowTrack::Auto],
            &[
                GridChild {
                    row: 0,
                    intrinsic_height: 30.0,
                },
                GridChild {
                    row: 2,
                    intrinsic_height: 40.0,
                },
            ],
            0.0,
        );
        assert_eq!(got, vec![30.0, 0.0, 40.0]);
    }

    #[test]
    fn row_past_end_is_ignored() {
        let got = resolve_auto_rows(
            &[RowTrack::Auto],
            &[
                GridChild {
                    row: 0,
                    intrinsic_height: 15.0,
                },
                GridChild {
                    row: 5,
                    intrinsic_height: 400.0,
                },
            ],
            0.0,
        );
        assert_eq!(got, vec![15.0]);
    }

    #[test]
    fn non_finite_intrinsic_coerces_to_zero() {
        let got = resolve_auto_rows(
            &[RowTrack::Auto, RowTrack::MinmaxPxAuto(10.0)],
            &[
                GridChild {
                    row: 0,
                    intrinsic_height: f32::NAN,
                },
                GridChild {
                    row: 1,
                    intrinsic_height: f32::INFINITY,
                },
            ],
            0.0,
        );
        assert_eq!(got, vec![0.0, 10.0]);
    }

    #[test]
    fn negative_px_row_clamps_to_zero() {
        let got = resolve_auto_rows(&[RowTrack::Px(-5.0)], &[], 0.0);
        assert_eq!(got, vec![0.0]);
    }

    #[test]
    fn gap_is_ignored_for_row_sizes() {
        let a = resolve_auto_rows(
            &[RowTrack::Auto, RowTrack::Auto],
            &[
                GridChild {
                    row: 0,
                    intrinsic_height: 25.0,
                },
                GridChild {
                    row: 1,
                    intrinsic_height: 25.0,
                },
            ],
            0.0,
        );
        let b = resolve_auto_rows(
            &[RowTrack::Auto, RowTrack::Auto],
            &[
                GridChild {
                    row: 0,
                    intrinsic_height: 25.0,
                },
                GridChild {
                    row: 1,
                    intrinsic_height: 25.0,
                },
            ],
            10.0,
        );
        assert_eq!(a, b);
    }

    #[test]
    fn snap_fraction_lands_on_layout_unit_grid() {
        let got = resolve_auto_rows(
            &[RowTrack::Auto],
            &[GridChild {
                row: 0,
                intrinsic_height: 30.5 + 1.0 / 128.0,
            }],
            0.0,
        );
        assert_eq!(got, vec![30.5]);
    }
}
