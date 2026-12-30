//! CSS Transforms 2 §4.1.1 `transform-style: preserve-3d` nested transform
//! composition for a fixed-containing-block owner chain.
//!
//! The planar-3D admission already in `fixed_flat3d.rs` handles a single
//! owner whose `transform:` chain projects to a 2D affine at a flat
//! boundary. This slice adds the nested case: a chain of ancestor
//! transforms where `transform-style: preserve-3d` keeps a child's
//! transform IN the parent's 3D space (so the child composes in 4D with
//! the parent), and `transform-style: flat` projects the parent's
//! accumulator to the Z=0 plane BEFORE the child composes. The composer
//! is pure — it reads homogeneous 4×4 matrices and transform-style flags
//! only, never touches box metrics, DOM state, or the style cascade.
//!
//! Narrow admission:
//!
//! - Every step must have an affine W-row `[0, 0, 0, 1]`. A perspective
//!   step puts non-zero values into the W-row and is rejected.
//! - The final 4D composition must be a pure 2D (Z=0 plane) affine: any
//!   residual X- or Y-axis rotation component — detected as a non-zero
//!   entry in the Z row or Z column of the top-left 3×3 block — is
//!   rejected. This matches the planar predicate the other admission
//!   slices use for single-step transforms.
//!
//! The composer returns `Some(Mat3x3)` only when the composed chain
//! projects to a 2D affine admitted by both rules; otherwise it returns
//! `None`. For diagnostics, [`classify_preserve_3d`] returns the exact
//! rejection reason without recomposing — useful for tests and future
//! error reporting.

/// Row-major homogeneous 4×4 matrix.
pub type Mat4x4 = [[f64; 4]; 4];

/// Row-major 2D affine 3×3 matrix (bottom row `[0.0, 0.0, 1.0]`).
pub type Mat3x3 = [[f64; 3]; 3];

/// 4×4 identity.
pub const IDENTITY_4X4: Mat4x4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// CSS `transform-style` value for a step in the ancestor chain.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TransformStyle {
    /// `transform-style: flat` — the default. The parent projects its
    /// accumulator to the Z=0 plane before the child's transform.
    Flat,
    /// `transform-style: preserve-3d` — the child composes in 4D with
    /// the parent's accumulator.
    Preserve3d,
}

/// Exact reason the composer rejected the chain. Admitted compositions
/// return [`PreserveClassification::Admitted`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PreserveClassification {
    /// The composed chain projects to a 2D affine within the planar
    /// predicate; the composer returns the projected `Mat3x3`.
    Admitted,
    /// Some step has a non-affine W-row (perspective). CSS
    /// `perspective()` and `matrix3d` with non-`[0, 0, 0, 1]` W-row
    /// land here.
    PerspectiveWRow,
    /// The final 4D composition carries X- or Y-axis rotation content,
    /// so projecting to 2D at Z=0 would collapse or shear the leaf.
    NonPlanarRotation,
}

/// Compose a `transform-style: preserve-3d` ancestor chain with a leaf
/// transform and project the composition to a 2D affine. Returns `None`
/// when any step fails the narrow admission rules documented on the
/// module.
///
/// `ancestor_chain` is listed OUTERMOST → INNERMOST: entry `i` is the
/// ancestor whose children see transform-style `i`. The leaf's own
/// transform-style is irrelevant (it governs the leaf's descendants, not
/// its composition with its parent) and is therefore absent from the
/// signature.
#[must_use]
pub fn compose_preserve_3d(
    ancestor_chain: &[(Mat4x4, TransformStyle)],
    leaf: Mat4x4,
) -> Option<Mat3x3> {
    let composed = compose_4d(ancestor_chain, leaf)?;
    is_planar_affine(&composed).then(|| project_to_2d(&composed))
}

/// Explain why [`compose_preserve_3d`] admitted or rejected a chain,
/// without recomposing. The caller supplies the same arguments it would
/// pass to [`compose_preserve_3d`].
#[must_use]
pub fn classify_preserve_3d(
    ancestor_chain: &[(Mat4x4, TransformStyle)],
    leaf: Mat4x4,
) -> PreserveClassification {
    let Some(composed) = compose_4d(ancestor_chain, leaf) else {
        return PreserveClassification::PerspectiveWRow;
    };
    if is_planar_affine(&composed) {
        PreserveClassification::Admitted
    } else {
        PreserveClassification::NonPlanarRotation
    }
}

fn compose_4d(
    ancestor_chain: &[(Mat4x4, TransformStyle)],
    leaf: Mat4x4,
) -> Option<Mat4x4> {
    for (step, _) in ancestor_chain {
        if !has_affine_w_row(step) {
            return None;
        }
    }
    if !has_affine_w_row(&leaf) {
        return None;
    }
    let mut accumulator = IDENTITY_4X4;
    let mut parent_preserves_3d = true;
    for (step, style) in ancestor_chain {
        if !parent_preserves_3d {
            accumulator = flatten_to_plane(&accumulator);
        }
        accumulator = multiply(&accumulator, step);
        parent_preserves_3d = *style == TransformStyle::Preserve3d;
    }
    if !parent_preserves_3d {
        accumulator = flatten_to_plane(&accumulator);
    }
    Some(multiply(&accumulator, &leaf))
}

fn has_affine_w_row(m: &Mat4x4) -> bool {
    m[3][0] == 0.0 && m[3][1] == 0.0 && m[3][2] == 0.0 && m[3][3] == 1.0
}

// A flat boundary maps every (x, y, z, 1) to (x_flat, y_flat, 0, 1): the
// Z=0 projection of the accumulator. Zero out the Z row and the Z column
// above the W row; the Z=0 output stays at 1 in the W slot.
fn flatten_to_plane(m: &Mat4x4) -> Mat4x4 {
    let mut out = *m;
    out[0][2] = 0.0;
    out[1][2] = 0.0;
    out[2] = [0.0, 0.0, 0.0, 0.0];
    out
}

fn multiply(a: &Mat4x4, b: &Mat4x4) -> Mat4x4 {
    let mut out = [[0.0_f64; 4]; 4];
    for row in 0..4 {
        for col in 0..4 {
            let mut sum = 0.0;
            for k in 0..4 {
                sum += a[row][k] * b[k][col];
            }
            out[row][col] = sum;
        }
    }
    out
}

fn is_planar_affine(m: &Mat4x4) -> bool {
    has_affine_w_row(m)
        && is_near_zero(m[0][2])
        && is_near_zero(m[1][2])
        && is_near_zero(m[2][0])
        && is_near_zero(m[2][1])
}

fn is_near_zero(value: f64) -> bool {
    value.abs() <= 1e-9
}

fn project_to_2d(m: &Mat4x4) -> Mat3x3 {
    [
        [m[0][0], m[0][1], m[0][3]],
        [m[1][0], m[1][1], m[1][3]],
        [0.0, 0.0, 1.0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::{FRAC_PI_4, FRAC_PI_6};

    const ID: Mat4x4 = IDENTITY_4X4;

    fn close3(a: Mat3x3, b: Mat3x3) {
        for row in 0..3 {
            for col in 0..3 {
                assert!(
                    (a[row][col] - b[row][col]).abs() < 1e-9,
                    "[{row}][{col}] {} vs {}",
                    a[row][col],
                    b[row][col]
                );
            }
        }
    }

    fn translate3d(tx: f64, ty: f64, tz: f64) -> Mat4x4 {
        let mut m = ID;
        m[0][3] = tx;
        m[1][3] = ty;
        m[2][3] = tz;
        m
    }

    fn scale3d(sx: f64, sy: f64, sz: f64) -> Mat4x4 {
        let mut m = ID;
        m[0][0] = sx;
        m[1][1] = sy;
        m[2][2] = sz;
        m
    }

    fn rotate_z(angle: f64) -> Mat4x4 {
        let (s, c) = angle.sin_cos();
        [
            [c, -s, 0.0, 0.0],
            [s, c, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

    fn rotate_y(angle: f64) -> Mat4x4 {
        let (s, c) = angle.sin_cos();
        [
            [c, 0.0, s, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [-s, 0.0, c, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ]
    }

    #[test]
    fn empty_chain_is_leaf_only_planar() {
        let leaf = translate3d(5.0, 7.0, 0.0);
        let out = compose_preserve_3d(&[], leaf).unwrap();
        assert_eq!(out, [[1.0, 0.0, 5.0], [0.0, 1.0, 7.0], [0.0, 0.0, 1.0]]);
    }

    #[test]
    fn preserve_3d_parent_composes_planar_child_in_4d() {
        let out = compose_preserve_3d(
            &[(rotate_z(0.5), TransformStyle::Preserve3d)],
            translate3d(10.0, 20.0, 0.0),
        )
        .unwrap();
        let (sn, cn) = 0.5_f64.sin_cos();
        close3(
            out,
            [
                [cn, -sn, cn * 10.0 - sn * 20.0],
                [sn, cn, sn * 10.0 + cn * 20.0],
                [0.0, 0.0, 1.0],
            ],
        );
    }

    #[test]
    fn preserve_3d_chain_3_all_planar_admits() {
        let out = compose_preserve_3d(
            &[
                (rotate_z(0.3), TransformStyle::Preserve3d),
                (scale3d(2.0, 2.0, 1.0), TransformStyle::Preserve3d),
                (translate3d(5.0, 10.0, 0.0), TransformStyle::Preserve3d),
            ],
            ID,
        )
        .unwrap();
        assert!(out[0][2].is_finite());
        assert_eq!(out[2], [0.0, 0.0, 1.0]);
    }

    #[test]
    fn flat_mid_chain_projects_accumulator_before_child() {
        // Outer rotate(45) then a flat parent, then a translate under
        // a preserve-3d child. The flat boundary zeroes Z so the inner
        // preserve-3d is harmless.
        let out = compose_preserve_3d(
            &[
                (rotate_z(FRAC_PI_4), TransformStyle::Preserve3d),
                (translate3d(10.0, 20.0, 0.0), TransformStyle::Flat),
                (rotate_z(FRAC_PI_6), TransformStyle::Preserve3d),
            ],
            ID,
        );
        assert!(out.is_some(), "flat-mid-chain must admit planar inner");
    }

    #[test]
    fn rotate_y_in_preserve_3d_chain_rejects() {
        let step = [(rotate_y(FRAC_PI_4), TransformStyle::Preserve3d)];
        assert!(compose_preserve_3d(&step, ID).is_none());
        assert_eq!(
            classify_preserve_3d(&step, ID),
            PreserveClassification::NonPlanarRotation,
        );
    }

    #[test]
    fn perspective_w_row_rejects() {
        let mut persp = ID;
        persp[3][2] = -1.0 / 500.0;
        let out = compose_preserve_3d(&[(persp, TransformStyle::Preserve3d)], ID);
        assert!(out.is_none());
        assert_eq!(
            classify_preserve_3d(&[(persp, TransformStyle::Preserve3d)], ID),
            PreserveClassification::PerspectiveWRow,
        );
    }

    #[test]
    fn perspective_on_leaf_rejects() {
        let mut leaf = ID;
        leaf[3][0] = 0.5;
        assert!(compose_preserve_3d(&[], leaf).is_none());
        assert_eq!(
            classify_preserve_3d(&[], leaf),
            PreserveClassification::PerspectiveWRow,
        );
    }

    #[test]
    fn nonzero_z_translate_under_preserve_3d_admits_identity_projection() {
        // A pure Z translate under a preserve-3d parent carries no X or Y
        // output component, so the 2D projection is the identity affine.
        // Chrome agrees: a z-translated z=0 leaf keeps its CSSOM rect.
        let out = compose_preserve_3d(
            &[(translate3d(0.0, 0.0, 100.0), TransformStyle::Preserve3d)],
            ID,
        )
        .unwrap();
        close3(out, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    }

    #[test]
    fn nonzero_z_translate_under_flat_boundary_admits() {
        // A flat parent flattens the Z translate before the leaf, so the
        // 2D projection sees only (x, y) translation.
        let out = compose_preserve_3d(
            &[(translate3d(5.0, 7.0, 100.0), TransformStyle::Flat)],
            ID,
        )
        .unwrap();
        close3(
            out,
            [[1.0, 0.0, 5.0], [0.0, 1.0, 7.0], [0.0, 0.0, 1.0]],
        );
    }

    #[test]
    fn nonunit_z_scale_under_preserve_3d_admits_identity_projection() {
        // `scaleZ` leaves the X and Y components of the top-left 2x2
        // unchanged and never mixes Z into X or Y output; a z=0 leaf
        // projects at the identity affine.
        let out = compose_preserve_3d(
            &[(scale3d(1.0, 1.0, 2.0), TransformStyle::Preserve3d)],
            ID,
        )
        .unwrap();
        close3(out, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    }

    #[test]
    fn preserve_3d_classification_is_admitted_for_planar_chain() {
        assert_eq!(
            classify_preserve_3d(
                &[(rotate_z(0.4), TransformStyle::Preserve3d)],
                translate3d(1.0, 2.0, 0.0),
            ),
            PreserveClassification::Admitted,
        );
    }

    #[test]
    fn flatten_zeroes_z_row_and_z_column_above_w() {
        let m = [
            [1.0, 2.0, 3.0, 4.0],
            [5.0, 6.0, 7.0, 8.0],
            [9.0, 10.0, 11.0, 12.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let f = flatten_to_plane(&m);
        assert_eq!(f[0], [1.0, 2.0, 0.0, 4.0]);
        assert_eq!(f[1], [5.0, 6.0, 0.0, 8.0]);
        assert_eq!(f[2], [0.0, 0.0, 0.0, 0.0]);
        assert_eq!(f[3], [0.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn transform_style_variants_are_distinct() {
        assert_ne!(TransformStyle::Flat, TransformStyle::Preserve3d);
    }
}
