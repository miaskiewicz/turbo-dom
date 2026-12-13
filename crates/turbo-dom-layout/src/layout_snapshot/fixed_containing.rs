use super::SnapshotError;
use crate::layout::value::{display_of, parse_length_pct, Display, DEFAULT_FONT_SIZE};
use crate::{ComputedStyle, StyledNode};

#[derive(Clone, Copy, Default)]
struct Scope {
    transformed: bool,
    unsupported: bool,
    complex_context: bool,
    auto_direct_only: bool,
    flex_or_grid_ancestor: bool,
}

pub(super) fn validate(nodes: &[StyledNode], transformed: bool) -> Result<(), SnapshotError> {
    validate_nodes(
        nodes,
        Scope {
            transformed,
            unsupported: transformed,
            complex_context: false,
            auto_direct_only: false,
            flex_or_grid_ancestor: false,
        },
    )
}

fn validate_nodes(nodes: &[StyledNode], scope: Scope) -> Result<(), SnapshotError> {
    for node in nodes {
        let StyledNode::Element(element) = node else {
            continue;
        };
        let display = display_of(&element.style);
        if display == Display::None {
            continue;
        }
        let complex_context =
            scope.complex_context || complex_layout(&element.style, display, scope.transformed);
        if is_transformed_fixed(&element.style, scope.transformed)
            && (scope.unsupported || complex_context)
        {
            return Err(SnapshotError::UnsupportedFixedContainingBlock);
        }
        let transform = establishes_transform(&element.style);
        let auto_direct =
            transform && !scope.flex_or_grid_ancestor && supported_auto_direct(element);
        let supported_transform = supported_containing_block(&element.style)
            && (!scope.flex_or_grid_ancestor || simple_flex_item(&element.style));
        validate_nodes(
            &element.children,
            Scope {
                transformed: scope.transformed || transform,
                unsupported: scope.unsupported
                    || scope.auto_direct_only
                    || (transform && !supported_transform && !auto_direct),
                complex_context,
                auto_direct_only: auto_direct,
                flex_or_grid_ancestor: scope.flex_or_grid_ancestor
                    || matches!(
                        display,
                        Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
                    ),
            },
        )?;
    }
    Ok(())
}

// The current positioning pass cannot yet map fixed scopes through orthogonal
// layout or through container types which can alter a box's used height.
fn complex_layout(style: &ComputedStyle, display: Display, transformed_ancestor: bool) -> bool {
    let vertical = style.get("writing-mode").is_some_and(|mode| {
        !matches!(
            mode.trim().to_ascii_lowercase().as_str(),
            "horizontal-tb" | "initial" | "unset"
        )
    });
    let complex_display = matches!(
        display,
        Display::Table
            | Display::InlineTable
            | Display::TableRow
            | Display::TableCell
            | Display::TableRowGroup
            | Display::TableHeaderGroup
            | Display::TableFooterGroup
            | Display::TableColumnGroup
            | Display::TableColumn
    );
    let flex_grid = matches!(
        display,
        Display::Flex | Display::InlineFlex | Display::Grid | Display::InlineGrid
    );
    let column_flex = matches!(display, Display::Flex | Display::InlineFlex)
        && style
            .get("flex-direction")
            .is_some_and(|value| value.trim().to_ascii_lowercase().starts_with("column"));
    let extra_containment = [
        ("contain", "none"),
        ("container-type", "normal"),
        ("filter", "none"),
        ("backdrop-filter", "none"),
        ("perspective", "none"),
        ("will-change", "auto"),
        ("content-visibility", "visible"),
    ]
    .into_iter()
    .any(|(property, initial)| {
        style
            .get(property)
            .is_some_and(|value| !value.trim().eq_ignore_ascii_case(initial))
    });
    vertical
        || complex_display
        || extra_containment
        || column_flex
        || (flex_grid && transformed_ancestor)
}

// Taffy may rewrite a flex/grid item's used size. Admit only explicit unframed
// boxes until the positioning pass consumes those metrics directly.
fn simple_flex_item(style: &ComputedStyle) -> bool {
    style
        .iter()
        .all(|(property, _)| !property.starts_with("padding") && !property.starts_with("border"))
}

/// A fixed box under a transformed ancestor (whose containing block that ancestor would
/// be), unless it is in the top layer — the fullscreen element is laid out against the
/// viewport whatever its ancestors (miaskiewicz/turbo-dom#82).
fn is_transformed_fixed(style: &ComputedStyle, transformed: bool) -> bool {
    transformed
        && style
            .get("position")
            .is_some_and(|p| p.eq_ignore_ascii_case("fixed"))
        && style.get("-internal-top-layer").is_none()
}

// Admit 2D transforms with a definite pixel height. Auto-height containing
// blocks need a second layout pass before descendant percentages can resolve.
fn supported_containing_block(style: &ComputedStyle) -> bool {
    use crate::layout::value::LengthPct;
    let height = style
        .get("height")
        .and_then(|v| parse_length_pct(v, DEFAULT_FONT_SIZE));
    matches!(height, Some(LengthPct::Px(_))) && supported_2d(style)
}

fn supported_2d(style: &ComputedStyle) -> bool {
    let Some(value) = style.get("transform") else {
        return false;
    };
    if display_of(style) != Display::Block {
        return false;
    }
    let mut remaining = value.trim();
    while !remaining.is_empty() {
        let Some((name, _, tail)) = function(remaining) else {
            return false;
        };
        if ![
            "translate",
            "translatex",
            "translatey",
            "scale",
            "scalex",
            "scaley",
            "rotate",
            "skew",
            "skewx",
            "skewy",
            "matrix",
        ]
        .iter()
        .any(|allowed| name.eq_ignore_ascii_case(allowed))
        {
            return false;
        }
        remaining = tail.trim();
    }
    true
}

// The block flow pass can defer direct fixed children until auto height is known.
// Restrict admission to block-only content: inline runs use a different placement path.
fn supported_auto_direct(element: &crate::style::StyledElement) -> bool {
    let auto = element
        .style
        .get("height")
        .is_none_or(|value| value.trim().eq_ignore_ascii_case("auto"));
    let fixed_limits = ["min-height", "max-height"].into_iter().all(|property| {
        element.style.get(property).is_none_or(|value| {
            matches!(value.trim(), "auto" | "none")
                || matches!(
                    parse_length_pct(value, DEFAULT_FONT_SIZE),
                    Some(crate::layout::value::LengthPct::Px(_))
                )
        })
    });
    if !auto || !fixed_limits || !supported_2d(&element.style) {
        return false;
    }
    let mut in_flow_block = false;
    let mut saw_fixed = false;
    for child in &element.children {
        let StyledNode::Element(child) = child else {
            return false;
        };
        let display = display_of(&child.style);
        if display == Display::None {
            continue;
        }
        if display != Display::Block {
            return false;
        }
        if child
            .style
            .get("float")
            .is_some_and(|value| !value.trim().eq_ignore_ascii_case("none"))
        {
            return false;
        }
        let position = child.style.get("position").unwrap_or("static").trim();
        if position.eq_ignore_ascii_case("fixed") {
            saw_fixed = true;
            continue;
        }
        if saw_fixed || position.eq_ignore_ascii_case("absolute") {
            return false;
        }
        let height = child
            .style
            .get("height")
            .and_then(|value| parse_length_pct(value, DEFAULT_FONT_SIZE));
        if !child.children.is_empty()
            || !matches!(height, Some(crate::layout::value::LengthPct::Px(_)))
        {
            return false;
        }
        in_flow_block = true;
    }
    in_flow_block
}

pub(crate) fn establishes_transform(style: &ComputedStyle) -> bool {
    style.get("transform").is_some_and(valid_transform)
}

// Validate the supported transform grammar rather than treating malformed CSS as
// an identity transform. A valid identity function still establishes a CB.
fn valid_transform(value: &str) -> bool {
    let mut remaining = value.trim();
    let mut found = false;
    while !remaining.is_empty() {
        let Some((name, args, tail)) = function(remaining) else {
            return false;
        };
        if !valid_function(name, args) {
            return false;
        }
        found = true;
        remaining = tail.trim();
    }
    found
}

fn function(value: &str) -> Option<(&str, &str, &str)> {
    let open = value.find('(')?;
    let close = closing_parenthesis(&value[open..])? + open;
    Some((&value[..open], &value[open + 1..close], &value[close + 1..]))
}

fn closing_parenthesis(value: &str) -> Option<usize> {
    let mut depth = 0;
    for (index, ch) in value.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

type Argument = fn(&str) -> bool;
const FUNCTIONS: &[(&str, usize, usize, &[Argument])] = &[
    ("translate", 1, 2, &[length]),
    ("translatex", 1, 1, &[length]),
    ("translatey", 1, 1, &[length]),
    ("translatez", 1, 1, &[absolute_length]),
    ("translate3d", 3, 3, &[length, length, absolute_length]),
    ("scale", 1, 2, &[number]),
    ("scalex", 1, 1, &[number]),
    ("scaley", 1, 1, &[number]),
    ("scalez", 1, 1, &[number]),
    ("scale3d", 3, 3, &[number]),
    ("rotate", 1, 1, &[angle]),
    ("rotatex", 1, 1, &[angle]),
    ("rotatey", 1, 1, &[angle]),
    ("rotatez", 1, 1, &[angle]),
    ("rotate3d", 4, 4, &[number, number, number, angle]),
    ("skew", 1, 2, &[angle]),
    ("skewx", 1, 1, &[angle]),
    ("skewy", 1, 1, &[angle]),
    ("perspective", 1, 1, &[perspective]),
    ("matrix", 6, 6, &[number]),
    ("matrix3d", 16, 16, &[number]),
];

fn valid_function(name: &str, arguments: &str) -> bool {
    let Some((_, min, max, kinds)) = FUNCTIONS.iter().find(|f| f.0.eq_ignore_ascii_case(name))
    else {
        return false;
    };
    let args: Vec<_> = arguments.split(',').map(str::trim).collect();
    if !(*min..=*max).contains(&args.len()) {
        return false;
    }
    args.iter()
        .enumerate()
        .all(|(index, arg)| kinds[index.min(kinds.len() - 1)](&arg.to_ascii_lowercase()))
}

fn number(value: &str) -> bool {
    value.parse::<f32>().is_ok_and(f32::is_finite)
}

fn length(value: &str) -> bool {
    if let Ok(number) = value.parse::<f32>() {
        return number == 0.0;
    }
    parse_length_pct(value, DEFAULT_FONT_SIZE)
        .and_then(|v| v.resolve(1.0))
        .is_some_and(f32::is_finite)
}

fn absolute_length(value: &str) -> bool {
    !value.contains('%') && length(value)
}

fn perspective(value: &str) -> bool {
    absolute_length(value)
        && parse_length_pct(value, DEFAULT_FONT_SIZE)
            .and_then(|v| v.resolve(1.0))
            .is_some_and(|v| v >= 0.0)
}

fn angle(value: &str) -> bool {
    if value.parse::<f32>().is_ok_and(|v| v == 0.0) {
        return true;
    }
    ["deg", "grad", "rad", "turn"]
        .iter()
        .find_map(|unit| value.strip_suffix(unit))
        .is_some_and(number)
}

#[cfg(test)]
mod tests {
    use super::valid_transform;
    #[test]
    fn transform_admission_recognizes_identity_and_ignores_invalid_css() {
        for value in [
            "translateX(0px)",
            "translateX(2PX)",
            "perspective(1px)",
            "perspective(0)",
            "rotate(0.0)",
            "translateY(0)",
            "translateZ(2px)",
            "translate3d(0,0,2px)",
            "translate(2%,3px)",
            "scale(1)",
            "scaleX(1)",
            "scaleY(1)",
            "scaleZ(1)",
            "scale3d(1,1,1)",
            "rotate(0deg)",
            "rotateX(0)",
            "rotateY(1rad)",
            "rotateZ(1turn)",
            "rotate3d(0,0,1,2grad)",
            "skew(1deg,2deg)",
            "skewX(0)",
            "skewY(0)",
            "matrix(1,0,0,1,0,0)",
            "matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)",
            "translateX(calc(10% + 2px)) scale(1)",
        ] {
            assert!(valid_transform(value), "{value}");
        }
        for value in [
            "",
            "none",
            "bogus(0)",
            "translateX (0px)",
            "translateZ(2%)",
            "perspective(-1px)",
            "perspective(2%)",
            "perspective(foo)",
            "translateX(foo)",
            "translateX(auto)",
            "translateX(2)",
            "translateX(0px) junk",
            "translateX(0px",
            "rotate(foo)",
            "rotate(1)",
            "scale(NaN)",
            "scale(1,2,3)",
            "matrix(1,0,0)",
        ] {
            assert!(!valid_transform(value), "{value}");
        }
    }
}
