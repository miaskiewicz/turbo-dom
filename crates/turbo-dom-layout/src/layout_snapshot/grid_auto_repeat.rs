//! Pure helper that expands `repeat(auto-fill, ...)` / `repeat(auto-fit, ...)`
//! track lists in the inline axis, Chrome 158 byte-for-byte.
//!
//! The helper is pre-placement: it returns the natural track list a grid
//! container would start from before any `auto-fit` collapse pass. Callers
//! that need the post-collapse list run their own item placement over it.
//!
//! Only the inline-axis track list is expanded. Row tracks, intrinsic min /
//! max functions and nested `repeat()` are out of scope here.

/// Which `auto-*` repeat keyword a track list was declared with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutoRepeatKind {
    /// `repeat(auto-fill, ...)` keeps every repeated track at its natural
    /// size, even when the grid has no items in it.
    AutoFill,
    /// `repeat(auto-fit, ...)` natural-sizes the same way; the caller later
    /// collapses tracks that no item spans across.
    AutoFit,
}

/// One grid track sizing function the helper understands.
///
/// `Px(v)` is a definite length in CSS pixels; `Fr(v)` is a flexible length
/// (`1fr`, `2fr`, ...). Intrinsic functions (`min-content`, `max-content`,
/// `auto`) are out of scope for this pure, items-free helper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Length {
    Px(f32),
    Fr(f32),
}

/// Expand a single `repeat(auto-fill|auto-fit, minmax(min_track, max_track))`
/// column list for the given inline axis, matching Chrome 158's natural
/// (pre-collapse) track list byte-for-byte.
#[must_use]
pub fn repeat_track_list(
    _auto_fit_or_fill: AutoRepeatKind,
    min_track: Length,
    max_track: Length,
    gap: f32,
    available_inline_size: f32,
) -> Vec<f32> {
    if !available_inline_size.is_finite() || available_inline_size <= 0.0 {
        return Vec::new();
    }
    let gap = if gap.is_finite() && gap > 0.0 {
        gap
    } else {
        0.0
    };
    let (count_basis, min_px) = count_basis(min_track, max_track);
    let basis = if count_basis >= 1.0 { count_basis } else { 1.0 };
    let raw = (available_inline_size + gap) / (basis + gap);
    let n = usize_from_floor(raw);
    let n = if n == 0 { 1 } else { n };
    size_tracks(n, min_px, max_track, gap, available_inline_size)
}

fn count_basis(min_track: Length, max_track: Length) -> (f32, f32) {
    match (min_track, max_track) {
        (Length::Px(mn), Length::Px(mx)) => (mx, mn),
        (Length::Px(mn), Length::Fr(_)) => (mn, mn),
        (Length::Fr(_), Length::Px(mx)) => (mx, 0.0),
        (Length::Fr(_), Length::Fr(_)) => (1.0, 0.0),
    }
}

fn size_tracks(n: usize, min_px: f32, max_track: Length, gap: f32, available: f32) -> Vec<f32> {
    match max_track {
        Length::Px(mx) => vec![mx; n],
        Length::Fr(_) => {
            let total_gap = gap * ((n as f32) - 1.0).max(0.0);
            let per = (available - total_gap) / (n as f32);
            let per = if per > min_px { per } else { min_px };
            vec![snap_layout_unit(per); n]
        }
    }
}

/// Chrome lays grid tracks out on a 1/64 px (`LayoutUnit`) grid, truncating
/// toward zero. The helper mirrors that step so fr-resolved track sizes match
/// Chrome 158's `getComputedStyle(grid).gridTemplateColumns` output
/// byte-for-byte.
fn snap_layout_unit(v: f32) -> f32 {
    (v * 64.0).floor() / 64.0
}

fn usize_from_floor(v: f32) -> usize {
    if !v.is_finite() || v < 1.0 {
        return 0;
    }
    let floored = v.floor();
    if floored >= (usize::MAX as f32) {
        return usize::MAX;
    }
    floored as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_available_is_empty() {
        let got = repeat_track_list(
            AutoRepeatKind::AutoFill,
            Length::Px(100.0),
            Length::Fr(1.0),
            0.0,
            0.0,
        );
        assert!(got.is_empty());
    }

    #[test]
    fn fr_exact_three_tracks() {
        let got = repeat_track_list(
            AutoRepeatKind::AutoFill,
            Length::Px(100.0),
            Length::Fr(1.0),
            0.0,
            300.0,
        );
        assert_eq!(got, vec![100.0, 100.0, 100.0]);
    }

    #[test]
    fn fr_remainder_shared() {
        let got = repeat_track_list(
            AutoRepeatKind::AutoFill,
            Length::Px(100.0),
            Length::Fr(1.0),
            0.0,
            350.0,
        );
        // 350/3 = 116.6667, snapped to Chrome's 1/64 LayoutUnit grid.
        assert_eq!(got, vec![116.65625, 116.65625, 116.65625]);
    }

    #[test]
    fn fixed_max_floor_uses_max() {
        let got = repeat_track_list(
            AutoRepeatKind::AutoFill,
            Length::Px(100.0),
            Length::Px(150.0),
            0.0,
            500.0,
        );
        assert_eq!(got, vec![150.0, 150.0, 150.0]);
    }

    #[test]
    fn single_track_clamped_to_min() {
        let got = repeat_track_list(
            AutoRepeatKind::AutoFill,
            Length::Px(100.0),
            Length::Fr(1.0),
            0.0,
            99.0,
        );
        assert_eq!(got, vec![100.0]);
    }

    #[test]
    fn auto_fit_matches_auto_fill_pre_collapse() {
        let a = repeat_track_list(
            AutoRepeatKind::AutoFill,
            Length::Px(80.0),
            Length::Fr(1.0),
            5.0,
            400.0,
        );
        let b = repeat_track_list(
            AutoRepeatKind::AutoFit,
            Length::Px(80.0),
            Length::Fr(1.0),
            5.0,
            400.0,
        );
        assert_eq!(a, b);
    }

    #[test]
    fn negative_gap_coerces_to_zero() {
        let got = repeat_track_list(
            AutoRepeatKind::AutoFill,
            Length::Px(100.0),
            Length::Fr(1.0),
            -5.0,
            300.0,
        );
        assert_eq!(got, vec![100.0, 100.0, 100.0]);
    }

    #[test]
    fn non_finite_available_is_empty() {
        let got = repeat_track_list(
            AutoRepeatKind::AutoFill,
            Length::Px(100.0),
            Length::Fr(1.0),
            0.0,
            f32::NAN,
        );
        assert!(got.is_empty());
        let got = repeat_track_list(
            AutoRepeatKind::AutoFill,
            Length::Px(100.0),
            Length::Fr(1.0),
            0.0,
            f32::INFINITY,
        );
        assert!(got.is_empty());
    }

    #[test]
    fn min_fr_defaults_count_basis_to_one_px() {
        let got = repeat_track_list(
            AutoRepeatKind::AutoFill,
            Length::Fr(1.0),
            Length::Fr(1.0),
            0.0,
            4.0,
        );
        assert_eq!(got.len(), 4);
    }

    #[test]
    fn gap_bumps_count_down() {
        let got = repeat_track_list(
            AutoRepeatKind::AutoFill,
            Length::Px(100.0),
            Length::Fr(1.0),
            10.0,
            319.0,
        );
        assert_eq!(got.len(), 2);
        for size in got {
            assert!((size - (319.0 - 10.0) / 2.0).abs() < 1e-3);
        }
    }

    #[test]
    fn fractional_gap_stays_precise() {
        let got = repeat_track_list(
            AutoRepeatKind::AutoFit,
            Length::Px(80.0),
            Length::Fr(1.0),
            2.5,
            250.0,
        );
        // (250-5)/3 = 81.6667, snapped to Chrome's 1/64 LayoutUnit grid.
        assert_eq!(got, vec![81.65625, 81.65625, 81.65625]);
    }
}
