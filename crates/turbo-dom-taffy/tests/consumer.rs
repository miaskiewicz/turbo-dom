//! Version-only package controls. Feature on does not opt TaffyTree into CSS64.
macro_rules! layout_rows {
    ($name:ident, $engine:ident) => {
        fn $name(width: f32, round: bool) -> Vec<[u32; 4]> {
            use $engine::prelude::*;
            let mut tree: TaffyTree<()> = TaffyTree::new();
            if !round {
                tree.disable_rounding();
            }
            let children: Vec<_> = (0..3)
                .map(|index| {
                    tree.new_leaf(Style {
                        size: Size {
                            width: length(13.25 + index as f32),
                            height: length(9.5),
                        },
                        flex_grow: 1.0 + index as f32,
                        min_size: Size {
                            width: length(0.0),
                            height: length(0.0),
                        },
                        ..Default::default()
                    })
                    .unwrap()
                })
                .collect();
            let root = tree
                .new_with_children(
                    Style {
                        size: Size {
                            width: length(width),
                            height: length(20.0),
                        },
                        gap: Size {
                            width: length(1.25),
                            height: length(0.0),
                        },
                        ..Default::default()
                    },
                    &children,
                )
                .unwrap();
            tree.compute_layout(root, Size::MAX_CONTENT).unwrap();
            children
                .iter()
                .chain(std::iter::once(&root))
                .map(|&node| {
                    let layout = tree.layout(node).unwrap();
                    [
                        layout.location.x.to_bits(),
                        layout.location.y.to_bits(),
                        layout.size.width.to_bits(),
                        layout.size.height.to_bits(),
                    ]
                })
                .collect()
        }
    };
}
layout_rows!(owned_rows, owned);
layout_rows!(stock_rows, stock);

#[test]
fn default_floating_layout_matches_stock_bits() {
    for round in [false, true] {
        for width in [30.0, 40.125, 101.375, 300.0] {
            assert_eq!(owned_rows(width, round), stock_rows(width, round));
        }
    }
}

#[cfg(feature = "owned-css64")]
#[test]
fn enabled_build_capability_keeps_default_policy_floating() {
    assert_eq!(
        owned::style::FlexAllocationPolicy::default(),
        owned::style::FlexAllocationPolicy::Floating
    );
    // Differential test above also runs with this feature enabled.
}
