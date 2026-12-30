//! Byte-exact Chrome 158 parity for `DOMMatrix.inverse()` on a 2D affine and
//! for the CSS Transforms 1 §B.2 2D unmatrix decomposition
//! ([miaskiewicz/turbo-dom#667]). These are pure math; the module reads the
//! composed CTM for each admitted SVG element (produced by
//! `crate::live::svg_ctm` and stored on [`LayoutSnapshot::svg_ctm`]) and
//! surfaces the inverse and the decomposition through
//! [`LayoutSnapshot::svg_matrix_inverse`] and
//! [`LayoutSnapshot::svg_matrix_decompose`].
//!
//! [miaskiewicz/turbo-dom#667]: https://github.com/miaskiewicz/turbo-dom/issues/667
//! [`LayoutSnapshot::svg_ctm`]: crate::layout_snapshot::LayoutSnapshot::svg_ctm
//! [`LayoutSnapshot::svg_matrix_inverse`]: crate::layout_snapshot::LayoutSnapshot::svg_matrix_inverse
//! [`LayoutSnapshot::svg_matrix_decompose`]: crate::layout_snapshot::LayoutSnapshot::svg_matrix_decompose

/// Threshold below which a 2D affine is treated as singular: its determinant
/// cannot be reliably divided out, so [`inverse`] returns `None`. Chrome's
/// `DOMMatrix.inverse()` produces non-finite components past this scale.
pub const SINGULAR_DETERMINANT_FLOOR: f64 = 1e-12;

/// 2D affine decomposition returned by [`decompose`]. Angles are in degrees
/// to match Chrome's `DOMMatrix`/CSS Transforms conventions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatrixDecomposition {
    /// X translation (the matrix's `e` component).
    pub tx: f64,
    /// Y translation (the matrix's `f` component).
    pub ty: f64,
    /// Rotation around the origin, degrees in `(-180, 180]`.
    pub rotate_deg: f64,
    /// Signed X scale. Negative when a reflection was absorbed into X
    /// (per Blink's `Decompose2D` flip convention).
    pub scale_x: f64,
    /// Signed Y scale. Negative when a reflection was absorbed into Y.
    pub scale_y: f64,
    /// X shear angle, degrees in `(-90, 90)` (`atan` of the Y/X skew factor).
    pub skew_x_deg: f64,
}

/// Direct 2D affine inverse of `[a, b, c, d, e, f]`. Returns `None` when
/// `|ad - bc| < 1e-12`, mirroring Chrome's `DOMMatrix.inverse()` which
/// produces non-finite components once the 4x4 determinant drops below that
/// magnitude. Within that floor the result matches Chrome's native
/// `DOMMatrix.inverse()` to well under the captured 1e-9 parity tolerance.
#[must_use]
pub fn inverse(m: &[f64; 6]) -> Option<[f64; 6]> {
    let [a, b, c, d, e, f] = *m;
    let det = a * d - b * c;
    if det.abs() < SINGULAR_DETERMINANT_FLOOR {
        return None;
    }
    let inv_det = 1.0 / det;
    Some([
        d * inv_det,
        -b * inv_det,
        -c * inv_det,
        a * inv_det,
        (c * f - d * e) * inv_det,
        (b * e - a * f) * inv_det,
    ])
}

/// CSS Transforms 1 §B.2 2D unmatrix of `[a, b, c, d, e, f]`, mirroring
/// Blink's `TransformationMatrix::Decompose2D`. The algorithm is total: a
/// singular input decomposes with a zero or near-zero scale rather than
/// failing, so the caller can still read `tx`/`ty`/`rotate_deg`/`scale_x`
/// without a prior inverse check.
// The row0x/row0y and row1x/row1y pairs are the spec's own variable names
// (CSS Transforms 1 §B.2); renaming them would make the algorithm harder to
// audit against Blink's `TransformationMatrix::Decompose2D`.
#[allow(clippy::similar_names)]
#[must_use]
pub fn decompose(m: &[f64; 6]) -> MatrixDecomposition {
    let [a, b, c, d, e, f] = *m;
    let tx = e;
    let ty = f;

    let (mut row0x, mut row0y, scale_x_init) = normalize_first_row(a, b);
    let (mut row1x, mut row1y, shear_init) = orthogonalize_second_row(row0x, row0y, c, d);
    let (row1x_norm, row1y_norm, scale_y_init, shear_norm) =
        normalize_second_row(row1x, row1y, shear_init);
    row1x = row1x_norm;
    row1y = row1y_norm;

    let mut scale_x = scale_x_init;
    let mut scale_y = scale_y_init;
    if row0x * row1y - row0y * row1x < 0.0 {
        if row0x < row1y {
            scale_x = -scale_x;
            row0x = -row0x;
            row0y = -row0y;
        } else {
            scale_y = -scale_y;
        }
    }

    MatrixDecomposition {
        tx,
        ty,
        rotate_deg: row0y.atan2(row0x).to_degrees(),
        scale_x,
        scale_y,
        skew_x_deg: shear_norm.atan().to_degrees(),
    }
}

fn normalize_first_row(a: f64, b: f64) -> (f64, f64, f64) {
    let scale_x = (a * a + b * b).sqrt();
    if scale_x == 0.0 {
        return (a, b, scale_x);
    }
    (a / scale_x, b / scale_x, scale_x)
}

#[allow(clippy::similar_names)]
fn orthogonalize_second_row(row0x: f64, row0y: f64, c: f64, d: f64) -> (f64, f64, f64) {
    let shear = row0x * c + row0y * d;
    (c - shear * row0x, d - shear * row0y, shear)
}

#[allow(clippy::similar_names)]
fn normalize_second_row(row1x: f64, row1y: f64, shear: f64) -> (f64, f64, f64, f64) {
    let scale_y = (row1x * row1x + row1y * row1y).sqrt();
    if scale_y == 0.0 {
        return (row1x, row1y, scale_y, shear);
    }
    (row1x / scale_y, row1y / scale_y, scale_y, shear / scale_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-12;

    fn close(got: f64, want: f64) -> bool {
        (got - want).abs() <= EPS || (got - want).abs() <= want.abs() * EPS
    }

    #[test]
    fn identity_inverse_round_trip() {
        let inv = inverse(&[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]).expect("non-singular");
        assert_eq!(inv, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn translate_inverse_negates_offsets() {
        let inv = inverse(&[1.0, 0.0, 0.0, 1.0, 50.0, 100.0]).expect("non-singular");
        assert_eq!(inv, [1.0, 0.0, 0.0, 1.0, -50.0, -100.0]);
    }

    #[test]
    fn singular_rejects_below_floor() {
        assert!(inverse(&[1.0, 1.0, 1.0, 1.0, 0.0, 0.0]).is_none());
        assert!(inverse(&[2.0, 4.0, 1.0, 2.0, 0.0, 0.0]).is_none());
    }

    #[test]
    fn near_singular_admits_above_floor() {
        let inv = inverse(&[1.0, 0.0, 0.0, 1e-10, 0.0, 0.0]).expect("above floor");
        assert!(close(inv[3], 1e10));
    }

    #[test]
    fn identity_decompose_is_zero_rotate_unit_scale() {
        let d = decompose(&[1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        assert_eq!(d.tx, 0.0);
        assert_eq!(d.ty, 0.0);
        assert_eq!(d.rotate_deg, 0.0);
        assert_eq!(d.scale_x, 1.0);
        assert_eq!(d.scale_y, 1.0);
        assert_eq!(d.skew_x_deg, 0.0);
    }

    #[test]
    fn reflection_absorbs_into_scale_x() {
        let d = decompose(&[-1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        assert_eq!(d.scale_x, -1.0);
        assert_eq!(d.scale_y, 1.0);
        assert!(close(d.rotate_deg, 0.0));
        assert!(close(d.skew_x_deg, 0.0));
    }

    #[test]
    fn pure_rotate_90_recovers_angle() {
        let d = decompose(&[0.0, 1.0, -1.0, 0.0, 0.0, 0.0]);
        assert!(close(d.rotate_deg, 90.0));
        assert!(close(d.scale_x, 1.0));
        assert!(close(d.scale_y, 1.0));
    }

    #[test]
    fn skew_x_recovers_angle() {
        let d = decompose(&[1.0, 0.0, (30.0_f64).to_radians().tan(), 1.0, 0.0, 0.0]);
        assert!(close(d.skew_x_deg, 30.0));
        assert!(close(d.rotate_deg, 0.0));
    }
}
