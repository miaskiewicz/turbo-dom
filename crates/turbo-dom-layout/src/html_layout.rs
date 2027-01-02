//! Drive a raw HTML string straight into a positioned [`Fragment`] galley,
//! **without** any templating pass.
//!
//! Template engines (html2pdf's `compile` → render) interpret `{{ … }}` /
//! `{% … %}` first. That is wrong for callers that already hold *final* HTML —
//! e.g. a hydrated DOM snapshot from a crawler — where such sequences are page
//! content (inline scripts, JSON, CSS) and must not be evaluated. These helpers go
//! parse → cascade → layout directly.
//!
//! The document is parsed into a turbo-dom [`Tree`] (scripting on, as a browser
//! with JavaScript enabled: `<noscript>` content is raw text) and styled as a whole
//! document ([`Roots::Document`]), as Chrome does: every `<style>` element — in
//! `<head>` or `<body>`, in document order — is author CSS, `<html>` and `<body>` are
//! real boxes with Chrome's UA rules (`body { margin: 8px }`, `<head>` not rendered,
//! root margins never collapse), `rem` resolves against the root element's font size,
//! and the root's (else `<body>`'s) background colour is propagated to the canvas —
//! the galley root's background. Non-visual subtrees (`<style>`, `<script>`, …) are
//! stripped, and the document is laid out at the caller's viewport width. The
//! `*_tree` entries take an already-parsed [`Tree`] plus [`HtmlOptions`] (marker
//! classifier, internal links, print colour, linked sheets) — html2pdf's HTML path;
//! the string entries use the defaults: no markers, so e.g. `t:*` elements are
//! ordinary unknown (inline) elements, as in a browser.

use std::collections::HashMap;

use turbo_dom::rtdom::tree::NodeType;
use turbo_dom::{Handle, ParseOptions, Tree};

use crate::image::ImageResolver;
use crate::layout::boxgen::{BoxKind, InlineItem, LayoutBox};
use crate::layout::fragment::{Fragment, FragmentContent, Transform2D};
use crate::layout::value::{has_background, take_background_color, Rgba};
use crate::layout::{ImageCtx, LayoutOptions};
use crate::style::{
    build_cascade_with_width, document_root_font_px, root_font_scope, set_media_viewport_height,
    style_input, Roots, StyleInput, StyleOptions, StyledNode, TokenSet, TreeView,
};
use crate::tag::{MarkerClassifier, Tag};
use crate::text::FontRegistry;
use crate::{Diagnostics, RenderError};

/// Parse `html` into a turbo-dom [`Tree`] the way the HTML drive does (html5ever
/// defaults: scripting on).
#[must_use]
pub fn parse_html_tree(html: &str) -> Tree {
    Tree::parse_with(html, ParseOptions { scripting: true })
}

/// Options for the `*_tree` HTML drive entries.
#[derive(Clone, Copy, Default)]
pub struct HtmlOptions<'a> {
    /// Classify elements into markers (html2pdf's `t:` directives); `None` = none.
    pub markers: Option<MarkerClassifier<'a>>,
    /// See [`LayoutOptions::atomic_internal_links`].
    pub atomic_internal_links: bool,
    /// See [`LayoutOptions::flatten_inline_elements`].
    pub flatten_inline_elements: bool,
    /// Accept `cmyk(...)` colours (style and layout).
    pub accept_cmyk: bool,
    /// Author CSS that precedes the document's own `<style>` sheets — e.g. the bodies
    /// of its `<link rel="stylesheet">` sheets, fetched by the caller (the engine does
    /// no I/O). The `extra_css` argument of the drive entries comes after them.
    pub linked_css: &'a str,
    /// See [`LayoutOptions::uncapped_images`].
    pub uncapped_images: bool,
}

impl HtmlOptions<'_> {
    fn view<'t>(&self, tree: &'t Tree) -> TreeView<'t>
    where
        Self: 't,
    {
        let view = TreeView::new(tree);
        match self.markers {
            Some(classify) => view.markers(classify),
            None => view,
        }
    }

    fn layout(&self) -> LayoutOptions {
        LayoutOptions {
            atomic_internal_links: self.atomic_internal_links,
            flatten_inline_elements: self.flatten_inline_elements,
            accept_cmyk: self.accept_cmyk,
            first_node_id: 0,
            uncapped_images: self.uncapped_images,
        }
    }
}

/// Concatenate the text of every `<style>` element in the kept content under `roots`
/// (nothing stripped), in document order — the page's author stylesheet. Inline
/// `style=` attributes are applied separately by the cascade, so they are not
/// collected here.
#[must_use]
pub fn collect_style_css_tree(view: &TreeView, roots: &[Handle]) -> String {
    let mut css = String::new();
    collect_style_tree_into(view, roots, &mut css);
    css
}

fn collect_style_tree_into(view: &TreeView, nodes: &[Handle], css: &mut String) {
    for &h in nodes.iter().filter(|&&h| is_element(view, h)) {
        let children = view.tree().children(h);
        if is_plain(view, h, "style")
            && matches!(
                view.tree().namespace_uri(h),
                Some("http://www.w3.org/1999/xhtml" | "http://www.w3.org/2000/svg")
            )
        {
            push_text_children(view, &children, css);
        }
        collect_style_tree_into(view, &children, css);
    }
}

/// Append stylesheet character nodes, then one sheet separator.
fn push_text_children(view: &TreeView, children: &[Handle], css: &mut String) {
    for &child in children {
        if matches!(
            view.tree().node_type(child),
            NodeType::Text | NodeType::CDataSection
        ) {
            css.push_str(&view.text(child));
        }
    }
    // Separate sheets, never character nodes inside one stylesheet token.
    css.push('\n');
}

/// A kept element node.
fn is_element(view: &TreeView, h: Handle) -> bool {
    view.tree().node_type(h) == NodeType::Element && view.is_kept(h)
}

/// A plain (non-marker) element with local name `name`.
fn is_plain(view: &TreeView, h: Handle, name: &str) -> bool {
    view.marker(h).is_none() && view.tree().local_name(h) == Some(name)
}

/// The document's top-level kept nodes (its root element; the doctype and comments
/// are not content).
fn document_roots(view: &TreeView) -> Vec<Handle> {
    view.children(view.tree().root())
}

thread_local! {
    static DOCUMENT_AUTHOR_CSS: std::cell::RefCell<Option<(usize, String)>> = const { std::cell::RefCell::new(None) };
}

/// Use a complete, document-ordered author sheet for this tree's synchronous layout.
///
/// Include all active linked and inline sheets in document order. Inline attributes and
/// `extra_css` still apply separately. Other trees keep their own CSS, even in nested
/// resolver callbacks. The prior scope is restored on return or panic.
pub fn with_document_author_css<T>(tree: &Tree, css: &str, f: impl FnOnce(&Tree) -> T) -> T {
    struct Restore(Option<(usize, String)>);
    impl Drop for Restore {
        fn drop(&mut self) {
            DOCUMENT_AUTHOR_CSS.with(|current| *current.borrow_mut() = self.0.take());
        }
    }
    let previous = DOCUMENT_AUTHOR_CSS.with(|current| {
        current
            .borrow_mut()
            .replace((std::ptr::from_ref(tree) as usize, css.to_owned()))
    });
    let _restore = Restore(previous);
    f(tree)
}

/// Collect the document's author CSS (linked sheets, its `<style>` sheets, then
/// `extra_css`), build the cascade at `cb_width` and style the whole document.
fn style_document(
    tree: &Tree,
    extra_css: &str,
    cb_width: f32,
    options: &HtmlOptions,
) -> Vec<StyledNode> {
    let view = options.view(tree);
    let document_css = DOCUMENT_AUTHOR_CSS
        .with(|current| {
            current.borrow().as_ref().and_then(|(owner, css)| {
                (*owner == std::ptr::from_ref(tree) as usize).then(|| css.clone())
            })
        })
        .unwrap_or_else(|| {
            let mut css = String::from(options.linked_css);
            css.push('\n');
            css.push_str(&collect_style_css_tree(&view, &document_roots(&view)));
            css
        });
    let cascade = build_cascade_with_width(extra_css, "", TokenSet::default(), cb_width)
        .for_document(&document_css);
    // The fullscreen element's UA box, only while there is one (miaskiewicz/turbo-dom#82).
    let cascade = if tree.fullscreen_stack().is_empty() {
        cascade
    } else {
        cascade.with_fullscreen()
    };
    // Chrome's quirks.css form margin, only in a BackCompat document
    // (miaskiewicz/turbo-dom#282).
    let quirks = tree.compat_mode() == "BackCompat";
    let cascade = if quirks {
        cascade.with_quirks()
    } else {
        cascade
    };
    let input = StyleInput {
        view: view.strip_non_visual(true),
        roots: Roots::Document,
    };
    let mut styled = style_input(
        &input,
        &cascade,
        &StyleOptions {
            accept_cmyk: options.accept_cmyk,
        },
    );
    // A BackCompat document takes the quirks-mode line height quirk, as the live style
    // pass marks it (miaskiewicz/turbo-dom#238 item 2, #190).
    if quirks {
        mark_document_body(&mut styled);
        mark_quirks(&mut styled);
    }
    styled
}

fn html_element_named<'a>(
    node: &'a mut StyledNode,
    name: &str,
) -> Option<&'a mut crate::StyledElement> {
    match node {
        StyledNode::Element(element) if matches!(&element.tag, Tag::Html(local) if local == name) => {
            Some(element)
        }
        _ => None,
    }
}

/// A nested or detached body-shaped element is not the document's body.
fn mark_document_body(nodes: &mut [StyledNode]) {
    let Some(root) = nodes
        .iter_mut()
        .find_map(|node| html_element_named(node, "html"))
    else {
        return;
    };
    if let Some(body) = root
        .children
        .iter_mut()
        .find_map(|node| html_element_named(node, "body"))
    {
        body.style
            .set(crate::style::QUIRKS_DOCUMENT_BODY, "1".to_string());
    }
}

/// Mark every element of `nodes` (deep) with [`crate::style::QUIRKS_LINE_HEIGHT`].
fn mark_quirks(nodes: &mut [StyledNode]) {
    for node in nodes {
        if let StyledNode::Element(element) = node {
            element
                .style
                .set(crate::style::QUIRKS_LINE_HEIGHT, "1".to_string());
            if matches!(&element.tag, Tag::Html(name) if matches!(name.as_str(), "body" | "td" | "th"))
            {
                element
                    .style
                    .set(crate::style::QUIRKY_CONTAINER, "1".to_string());
            }
            mark_quirks(&mut element.children);
        }
    }
}

/// Propagate the canvas background (CSS Backgrounds 3 §2.11.2): the root element's
/// background, or — when the root paints none — the `<body>`'s. Its colour moves off
/// that element (which then paints no colour of its own) and is returned for the
/// canvas; background images stay on the element's box (only the colour propagates
/// here). `None` = the default white canvas.
#[must_use]
pub fn propagate_canvas_background(styled: &mut [StyledNode]) -> Option<Rgba> {
    let html = styled.iter_mut().find_map(|n| match n {
        StyledNode::Element(e) if e.tag == Tag::Html("html".into()) => Some(e),
        _ => None,
    })?;
    if has_background(&html.style) {
        return take_background_color(&mut html.style);
    }
    let body = html.children.iter_mut().find_map(|n| match n {
        StyledNode::Element(e) if e.tag == Tag::Html("body".into()) => Some(e),
        _ => None,
    })?;
    take_background_color(&mut body.style)
}

/// Lay a styled document out in a `(width, height)` viewport (`rem` against its root
/// font size; height 0 = unknown, see [`crate::layout_in_viewport`]) and paint its
/// propagated canvas colour as the galley root's background.
#[allow(clippy::too_many_arguments)] // Keeps the existing document layout inputs explicit.
fn lay_out_document(
    mut styled: Vec<StyledNode>,
    viewport: (f32, f32),
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: LayoutOptions,
    keep_clipped_boxes: bool,
    viewport_flow: bool,
    diags: &mut Diagnostics,
) -> Fragment {
    let canvas = propagate_canvas_background(&mut styled);
    let _root_font = root_font_scope(document_root_font_px(&styled));
    let mut galley = if viewport_flow {
        crate::layout::layout_capture(
            &styled,
            viewport,
            fonts,
            images,
            &options,
            keep_clipped_boxes,
            diags,
        )
    } else if keep_clipped_boxes {
        crate::layout::layout_geometry(&styled, viewport, fonts, images, &options, diags)
    } else {
        crate::layout::layout_in_viewport(&styled, viewport, fonts, images, &options, diags)
    };
    if let FragmentContent::Box { background, .. } = &mut galley.content {
        *background = canvas;
    }
    galley
}

/// Style a parsed HTML document exactly as [`layout_html_tree`] does before laying it
/// out: the linked sheets, the document's `<style>` text, then `extra_css` as author
/// CSS (cascade built at `cb_width`), styled from the root element down. Returns the
/// styled document (its root element; the canvas background not yet propagated).
#[must_use]
pub fn style_html_tree(
    tree: &Tree,
    extra_css: &str,
    cb_width: f32,
    options: &HtmlOptions,
) -> Vec<StyledNode> {
    style_document(tree, extra_css, cb_width, options)
}

/// Lay a raw HTML string out into a [`Fragment`] galley at viewport width
/// `cb_width` px, template-free. The page's own `<style>` blocks (head and body) are
/// collected as author CSS and `extra_css` (UA overrides, a caller reset, etc.) is
/// appended after them so it wins ties. Inline `style=` and the built-in UA defaults
/// apply as in the normal pipeline. `fonts` supplies the faces (use
/// [`FontRegistry::new`] for the bundled set). Never fails (the `Result` is kept
/// for API stability).
pub fn layout_html(
    html: &str,
    extra_css: &str,
    cb_width: f32,
    fonts: &FontRegistry,
    diags: &mut Diagnostics,
) -> Result<Fragment, RenderError> {
    Ok(layout_html_tree(
        &parse_html_tree(html),
        extra_css,
        cb_width,
        fonts,
        &ImageCtx::none(),
        &HtmlOptions::default(),
        diags,
    ))
}

/// Like [`layout_html`] but sizes `<img>`/`background-image` boxes against the
/// caller-supplied `images` resolver (see [`crate::layout_with_images`]). For a
/// caller (e.g. turbo-surf's screenshots) that holds final HTML *and* the fetched
/// image bytes: an image is probed for its intrinsic size and laid out as an
/// `Image` fragment the caller then paints. Images the resolver can't supply fall
/// back to the image-free box, exactly as [`layout_html`].
pub fn layout_html_with_images(
    html: &str,
    extra_css: &str,
    cb_width: f32,
    fonts: &FontRegistry,
    images: &ImageCtx,
    diags: &mut Diagnostics,
) -> Result<Fragment, RenderError> {
    Ok(layout_html_tree(
        &parse_html_tree(html),
        extra_css,
        cb_width,
        fonts,
        images,
        &HtmlOptions::default(),
        diags,
    ))
}

/// The HTML drive over an already-parsed [`Tree`] with explicit [`HtmlOptions`]
/// (see the module docs); [`layout_html_with_images`] is this with the defaults. The
/// initial containing block's height is unknown (see [`layout_html_tree_in_viewport`]).
pub fn layout_html_tree(
    tree: &Tree,
    extra_css: &str,
    cb_width: f32,
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: &HtmlOptions,
    diags: &mut Diagnostics,
) -> Fragment {
    layout_html_tree_in_viewport(
        tree,
        extra_css,
        (cb_width, 0.0),
        fonts,
        images,
        options,
        diags,
    )
}

/// [`layout_html_tree`] in a `(width, height)` px viewport: the initial containing
/// block has the viewport's height, which `bottom` / `%` insets and `%` heights of
/// `position: fixed` boxes and of absolutely positioned boxes it contains resolve
/// against (miaskiewicz/turbo-dom#81; see [`crate::layout_in_viewport`]). A screenshot
/// lays out in its canvas size.
pub fn layout_html_tree_in_viewport(
    tree: &Tree,
    extra_css: &str,
    viewport: (f32, f32),
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: &HtmlOptions,
    diags: &mut Diagnostics,
) -> Fragment {
    layout_html_tree_in_viewport_with(
        tree,
        extra_css,
        viewport,
        fonts,
        images,
        options,
        |_| {},
        diags,
    )
}

/// [`layout_html_tree_in_viewport`] with a `post_cascade` hook: the closure is
/// handed the styled document between the cascade and layout, so a caller can
/// inject the IDL-state attributes a screenshot has no script to set — the
/// `indeterminate` flag of a checkbox, say ([`crate::INDETERMINATE_ATTR`];
/// miaskiewicz/turbo-dom#293, #371). With a no-op closure this is byte-for-byte
/// identical to [`layout_html_tree_in_viewport`].
#[allow(clippy::too_many_arguments)]
pub fn layout_html_tree_in_viewport_with(
    tree: &Tree,
    extra_css: &str,
    (cb_width, viewport_height): (f32, f32),
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: &HtmlOptions,
    post_cascade: impl FnOnce(&mut [StyledNode]),
    diags: &mut Diagnostics,
) -> Fragment {
    let mut styled = style_document(tree, extra_css, cb_width, options);
    post_cascade(&mut styled);
    let viewport = (cb_width, viewport_height);
    lay_out_document(
        styled,
        viewport,
        fonts,
        images,
        options.layout(),
        false,
        false,
        diags,
    )
}

/// HTML viewport layout retaining zero-area CSS-clipped boxes for capture scroll bounds.
/// The clip remains on the galley and still suppresses ink. Root percentage heights
/// resolve against the viewport, while the galley can grow beyond it.
#[allow(clippy::too_many_arguments)]
pub fn layout_html_tree_capture_in_viewport_with(
    tree: &Tree,
    extra_css: &str,
    viewport: (f32, f32),
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: &HtmlOptions,
    post_cascade: impl FnOnce(&mut [StyledNode]),
    diags: &mut Diagnostics,
) -> Fragment {
    let mut styled = style_document(tree, extra_css, viewport.0, options);
    post_cascade(&mut styled);
    lay_out_document(
        styled,
        viewport,
        fonts,
        images,
        options.layout(),
        true,
        true,
        diags,
    )
}

/// [`layout_html_tree_in_viewport_with`] with the source identity of every generated box.
/// Recording changes neither the cascade nor the painted galley; source handles refer to
/// `tree`, letting snapshot consumers map fragments back to that exact document.
#[allow(clippy::too_many_arguments)]
pub fn layout_html_tree_recorded_in_viewport_with(
    tree: &Tree,
    extra_css: &str,
    (cb_width, viewport_height): (f32, f32),
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: &HtmlOptions,
    post_cascade: impl FnOnce(&mut [StyledNode]),
    diags: &mut Diagnostics,
) -> crate::LaidOut {
    let mut styled = style_document(tree, extra_css, cb_width, options);
    post_cascade(&mut styled);
    let canvas = propagate_canvas_background(&mut styled);
    let _root_font = root_font_scope(document_root_font_px(&styled));
    let mut output = crate::layout::layout_recorded_in_viewport(
        &styled,
        (cb_width, viewport_height),
        fonts,
        images,
        &options.layout(),
        diags,
    );
    if let FragmentContent::Box { background, .. } = &mut output.galley.content {
        *background = canvas;
    }
    output
}

/// Viewport layout with source recording requested by the post-cascade hook.
///
/// The hook returns `true` only when its paint metadata needs exact box identities.
/// Ordinary documents retain the unrecorded path. `keep_zero_area_clips` preserves
/// nonpainting boxes needed for full-page capture bounds. Returned sources belong
/// exclusively to this galley and the supplied document.
#[allow(clippy::too_many_arguments)]
pub fn layout_html_tree_in_viewport_with_optional_sources(
    tree: &Tree,
    extra_css: &str,
    viewport: (f32, f32),
    fonts: &FontRegistry,
    images: &ImageCtx,
    options: &HtmlOptions,
    keep_zero_area_clips: bool,
    post_cascade: impl FnOnce(&mut [StyledNode]) -> bool,
    diags: &mut Diagnostics,
) -> (Fragment, Option<crate::NodeSources>) {
    let mut styled = style_document(tree, extra_css, viewport.0, options);
    let _root_font = root_font_scope(document_root_font_px(&styled));
    if !post_cascade(&mut styled) {
        return (
            lay_out_document(
                styled,
                viewport,
                fonts,
                images,
                options.layout(),
                keep_zero_area_clips,
                true,
                diags,
            ),
            None,
        );
    }
    let canvas = propagate_canvas_background(&mut styled);
    let mut output = crate::layout::layout_recorded_with_clips(
        &styled,
        viewport,
        fonts,
        images,
        options.layout(),
        keep_zero_area_clips,
        true,
        diags,
    );
    if let FragmentContent::Box { background, .. } = &mut output.galley.content {
        *background = canvas;
    }
    (output.galley, Some(output.sources))
}

/// One laid-out box paired with the `data-cid` its source element carried
/// ([`layout_boxes`]). Coordinates are absolute px in the galley's top-down
/// space (a fragment's `x`/`y` are already accumulated to page origin), and the
/// size is the border box — the same rectangle a browser's
/// `getBoundingClientRect()` reports — so the two can be compared directly.
#[derive(Debug, Clone, PartialEq)]
pub struct CidBox {
    /// The `data-cid` attribute value of the source element.
    pub cid: String,
    /// Left edge, px from the page origin.
    pub x: f32,
    /// Top edge, px from the page origin.
    pub y: f32,
    /// Border-box width, px.
    pub width: f32,
    /// Border-box height, px.
    pub height: f32,
}

/// Lay `html` out (Jinja-free, exactly as [`layout_html`]) and return the placed
/// geometry of every box whose SOURCE element carries a `data-cid="..."`
/// attribute — a debug/conformance seam, **not** part of the render path.
///
/// The box tree stamps each box a pre-order [`NodeId`](crate::NodeId) alongside
/// the source element's `attrs`, so we build the box tree once to map
/// `node_id → data-cid`, then walk the laid-out [`Fragment`] galley and emit the
/// first (outermost, border-box) fragment for each mapped id. The map is exact —
/// no document-order fallback is needed. A `display:inline` element is an inline box
/// (miaskiewicz/turbo-dom#245) and reports the union of its line fragments, like
/// `getBoundingClientRect()`. With [`HtmlOptions::flatten_inline_elements`] only one
/// with a background, box shadow, padding, border or horizontal margin keeps its box
/// (miaskiewicz/turbo-dom#244); any other is flattened into anonymous inline runs and
/// its `data-cid` resolves to nothing.
///
/// Like `getBoundingClientRect()`, it also reports the boxes the render leaves out
/// because they paint nothing at any size: an absolutely positioned box whose
/// `clip: rect()` keeps nothing (the sr-only pattern) is laid out here with its empty
/// clip region, and it and its descendants report their border boxes
/// (miaskiewicz/turbo-dom#75).
///
/// `cb_height` is the viewport height: the initial containing block's height (which
/// `position: fixed` boxes and absolutely positioned boxes it contains resolve their
/// `bottom` / `%` insets and `%` heights against; miaskiewicz/turbo-dom#81), the
/// `@media` / `vh` height and the image height cap basis. The galley height is
/// otherwise unbounded, so an in-flow percentage height against the root resolves to
/// 0 as in the normal no-geometry layout entry.
pub fn layout_boxes(
    html: &str,
    extra_css: &str,
    cb_width: f32,
    cb_height: f32,
    fonts: &FontRegistry,
    diags: &mut Diagnostics,
) -> Result<Vec<CidBox>, RenderError> {
    Ok(layout_boxes_tree(
        &parse_html_tree(html),
        extra_css,
        cb_width,
        cb_height,
        fonts,
        &HtmlOptions::default(),
        diags,
    ))
}

/// [`layout_boxes`] over an already-parsed [`Tree`] with explicit [`HtmlOptions`].
pub fn layout_boxes_tree(
    tree: &Tree,
    extra_css: &str,
    cb_width: f32,
    cb_height: f32,
    fonts: &FontRegistry,
    options: &HtmlOptions,
    diags: &mut Diagnostics,
) -> Vec<CidBox> {
    // Decode any `data:` image URIs the fixtures embed so replaced `<img>` boxes
    // reach their intrinsic size (the default render path takes a host resolver; the
    // conformance seam is self-contained, so it decodes the inline data itself).
    let view = options.view(tree);
    let mut data_images: HashMap<String, Vec<u8>> = HashMap::new();
    collect_data_uri_images(&view, &document_roots(&view), &mut data_images);
    // Thread the layout viewport HEIGHT so `@media (min/max-height)` conditions and
    // `vh`/`vmin`/`vmax` units resolve against it — without this both fell back to the
    // 800px default (a `20vh` box measured against 800, height-gated `@media` rules
    // matched everywhere). `build_cascade_with_width` sets the matching width.
    set_media_viewport_height(cb_height);
    let mut styled = style_document(tree, extra_css, cb_width, options);
    let layout_options = options.layout();
    // The canvas colour moves off html/body exactly as the render does (no geometry
    // effect, but the box tree below must match the laid-out one).
    let _ = propagate_canvas_background(&mut styled);
    let _root_font = root_font_scope(document_root_font_px(&styled));

    // Box generation is deterministic (monotonic pre-order ids), so the ids in this
    // tree match the ones the layout below stamps on the fragments.
    let mut cids: HashMap<u32, String> = HashMap::new();
    let (boxes, recorded, _) = crate::layout::boxgen::build_box_tree_with(
        &styled,
        crate::layout::boxgen::BuildOptions {
            record_sources: true,
            ..crate::layout::geometry_build_options(&layout_options)
        },
    );
    collect_cids(&boxes, &mut cids);
    // The elements with no box of their own are the inline boxes kept through line
    // layout (miaskiewicz/turbo-dom#244): their box is the union of their fragments.
    let inline: HashMap<u32, String> = recorded
        .elements
        .iter()
        .filter(|(id, _)| !cids.contains_key(&id.0))
        .filter_map(|(id, &h)| Some((id.0, view.attr(h, "data-cid")?.to_string())))
        .collect();

    let resolver = DataUriImages(data_images);
    let ctx = ImageCtx {
        resolver: &resolver,
        body_height: Some(cb_height),
    };
    let root = crate::layout::layout_geometry(
        &styled,
        (cb_width, cb_height),
        fonts,
        &ctx,
        &layout_options,
        diags,
    );

    let mut out = Vec::new();
    let mut seen: std::collections::HashSet<u32> = std::collections::HashSet::new();
    collect_boxes(&root, &cids, &mut seen, &mut out);
    let mut unions: Vec<(u32, CidBox)> = Vec::new();
    collect_inline_boxes(&root, &inline, &mut unions);
    out.extend(unions.into_iter().map(|(_, b)| b));
    out
}

/// Each `inline` box's union of its fragments (`getBoundingClientRect()` of an inline
/// box), in galley order.
fn collect_inline_boxes(
    frag: &Fragment,
    inline: &HashMap<u32, String>,
    out: &mut Vec<(u32, CidBox)>,
) {
    let id = frag.node_id.0;
    if let Some(cid) = inline.get(&id) {
        let (x, y, width, height) = transformed_rect(frag);
        match out.iter_mut().find(|(seen, _)| *seen == id) {
            Some((_, b)) => {
                let (right, bottom) = (
                    (b.x + b.width).max(x + width),
                    (b.y + b.height).max(y + height),
                );
                b.x = b.x.min(x);
                b.y = b.y.min(y);
                b.width = right - b.x;
                b.height = bottom - b.y;
            }
            None => out.push((
                id,
                CidBox {
                    cid: cid.clone(),
                    x,
                    y,
                    width,
                    height,
                },
            )),
        }
        // Its children are its background layers, which extend over its whole strip.
        return;
    }
    for c in &frag.children {
        collect_inline_boxes(c, inline, out);
    }
}

/// Walk the box tree, recording `node_id → data-cid` for every box that carries
/// one. Anonymous boxes and flattened inline runs have empty `attrs`, so they
/// contribute nothing (see [`layout_boxes`]).
fn collect_cids(bx: &LayoutBox, out: &mut HashMap<u32, String>) {
    if let Some(cid) = bx.attrs.iter().find(|a| a.name == "data-cid") {
        out.insert(bx.node_id.0, cid.value.clone());
    }
    match &bx.kind {
        BoxKind::Lines(items) => collect_line_atoms(items, out),
        other => {
            for c in block_children(other) {
                collect_cids(c, out);
            }
        }
    }
}

/// The block-level children of a box (`Block`/`Flex`/`Grid`/`Table`); empty for a
/// `Lines`/`Marker` box.
fn block_children(kind: &BoxKind) -> &[LayoutBox] {
    match kind {
        BoxKind::Block(k) | BoxKind::Flex(k) | BoxKind::Grid(k) | BoxKind::Table(k) => k,
        _ => &[],
    }
}

/// Recurse into the atomic (`inline-block`) boxes of an inline `Lines` run.
fn collect_line_atoms(items: &[InlineItem], out: &mut HashMap<u32, String>) {
    for it in items {
        if let InlineItem::Atomic(b) = it {
            collect_cids(b, out);
        }
    }
}

/// Pre-order walk the fragment galley, emitting the FIRST fragment seen for each
/// mapped `node_id` — the outermost (border-box) fragment, since a parent is
/// visited before its background-fill/content children that reuse the same id.
fn collect_boxes(
    frag: &Fragment,
    cids: &HashMap<u32, String>,
    seen: &mut std::collections::HashSet<u32>,
    out: &mut Vec<CidBox>,
) {
    let id = frag.node_id.0;
    if let Some(cid) = cids.get(&id) {
        if seen.insert(id) {
            let (x, y, width, height) = transformed_rect(frag);
            out.push(CidBox {
                cid: cid.clone(),
                x,
                y,
                width,
                height,
            });
        }
    }
    for c in &frag.children {
        collect_boxes(c, cids, seen, out);
    }
}

/// A self-contained image resolver for the conformance seam: it holds the bytes of
/// every `data:` URI decoded from the document, keyed by the exact `src` string the
/// layout looks up. Nothing else (no host, no I/O) — the default render path still
/// takes a caller-supplied [`ImageResolver`].
struct DataUriImages(HashMap<String, Vec<u8>>);

impl ImageResolver for DataUriImages {
    fn resolve(&self, name: &str) -> Option<&[u8]> {
        self.0.get(name).map(Vec::as_slice)
    }
}

/// Walk the kept content and decode every `<img src="data:...">` (base64 or
/// percent-encoded; `image::decode_data_url`) into
/// `out`, keyed by the full `src` (the name the layout resolves against).
fn collect_data_uri_images(view: &TreeView, nodes: &[Handle], out: &mut HashMap<String, Vec<u8>>) {
    for &h in nodes.iter().filter(|&&h| is_element(view, h)) {
        record_img_data_uri(view, h, out);
        collect_data_uri_images(view, &view.children(h), out);
    }
}

/// Decode this element's `<img src="data:...">` into `out` (keyed by `src`), if it is
/// an `img` with an as-yet-unseen, decodable data URI.
fn record_img_data_uri(view: &TreeView, h: Handle, out: &mut HashMap<String, Vec<u8>>) {
    // An `<img src>` or a `<video poster>` (miaskiewicz/turbo-dom#252).
    // An `<input type=image src>` too (miaskiewicz/turbo-dom#258).
    let image_input = || {
        is_plain(view, h, "input")
            && view
                .attr(h, "type")
                .is_some_and(|t| t.eq_ignore_ascii_case("image"))
    };
    let attr = if is_plain(view, h, "img") || image_input() {
        "src"
    } else if is_plain(view, h, "video") {
        "poster"
    } else {
        return;
    };
    let Some(src) = view.attr(h, attr).filter(|s| s.starts_with("data:")) else {
        return;
    };
    if !out.contains_key(src) {
        if let Some(bytes) = crate::image::decode_data_url(src).map(|d| d.bytes) {
            out.insert(src.to_string(), bytes);
        }
    }
}

/// A fragment's border-box rect after its CSS 2D `transform`, as the axis-aligned
/// bounding box of the four transformed corners — exactly what a browser's
/// `getBoundingClientRect()` reports for a transformed element. Untransformed
/// fragments return their plain rect. The transform lives on the paint (never on
/// `x`/`y`), so this is applied only on this debug/conformance read-back.
fn transformed_rect(frag: &Fragment) -> (f32, f32, f32, f32) {
    let t = match &frag.content {
        FragmentContent::Box {
            transform: Some(t), ..
        } => *t,
        _ => return (frag.x, frag.y, frag.width, frag.height),
    };
    let Transform2D {
        matrix: [a, b, c, d, e, f],
        origin_x,
        origin_y,
    } = t;
    // Map a corner (relative to the box's top-left) about `transform-origin`:
    // p' = origin + M·(p − origin), with M mapping (x,y) → (a·x+c·y+e, b·x+d·y+f).
    let map = |px: f32, py: f32| {
        let (u, v) = (px - origin_x, py - origin_y);
        (a * u + c * v + e + origin_x, b * u + d * v + f + origin_y)
    };
    let corners = [
        map(0.0, 0.0),
        map(frag.width, 0.0),
        map(0.0, frag.height),
        map(frag.width, frag.height),
    ];
    let min_x = corners.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
    let max_x = corners
        .iter()
        .map(|p| p.0)
        .fold(f32::NEG_INFINITY, f32::max);
    let min_y = corners.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
    let max_y = corners
        .iter()
        .map(|p| p.1)
        .fold(f32::NEG_INFINITY, f32::max);
    (frag.x + min_x, frag.y + min_y, max_x - min_x, max_y - min_y)
}

#[cfg(test)]
mod tests {
    use super::{collect_style_css_tree, layout_boxes, parse_html_tree};
    use crate::style::TreeView;
    use crate::text::FontRegistry;
    use crate::Diagnostics;
    use std::fmt::Write;

    #[test]
    fn variable_budget_is_reported_without_unbounded_fallback() {
        let mut css = String::from("--x0:1px;");
        for n in 1..24 {
            write!(css, "--x{n}:var(--x{}) var(--x{});", n - 1, n - 1).unwrap();
        }
        css.push_str("inline-size:var(--x23)");
        let html = format!("<div style=\"{css}\"></div>");
        let tree = parse_html_tree(&html);
        let styled = super::style_html_tree(&tree, "", 300.0, &super::HtmlOptions::default());
        assert!(crate::style::has_variable_failure(&styled));
        let fonts = FontRegistry::new();
        let images = crate::layout::ImageCtx::none();
        let inputs = crate::layout_snapshot::SnapshotInputs {
            width: 300.0,
            height: 200.0,
            fonts: &fonts,
            images: &images,
        };
        let mut diags = Diagnostics::default();
        assert!(matches!(
            crate::layout_snapshot::snapshot_styled_tree(&styled, &[], &inputs, &mut diags),
            Err(crate::layout_snapshot::SnapshotError::VariableComputation)
        ));
        let _ = super::layout_html(&html, "", 300.0, &fonts, &mut diags).unwrap();
        assert!(diags
            .lints
            .iter()
            .any(|lint| lint.message.contains("variable computation")));
    }

    /// The `<style>` text of `html`'s `<body>` content.
    fn body_css(html: &str) -> String {
        let tree = parse_html_tree(html);
        let view = TreeView::new(&tree);
        let body = view.find_element("body").expect("body");
        collect_style_css_tree(&view, &view.children(body))
    }

    #[test]
    fn ordered_author_css_scopes_and_restores() {
        fn width(tree: &turbo_dom::Tree) -> String {
            let styled = super::style_html_tree(tree, "", 300.0, &super::HtmlOptions::default());
            let target = tree.query_selector("#x").unwrap();
            let mut pending = styled.iter().collect::<Vec<_>>();
            while let Some(node) = pending.pop() {
                if let Some(element) = node.as_element() {
                    if element.source == Some(target) {
                        return element.style.get("width").unwrap().to_string();
                    }
                    pending.extend(element.children.iter());
                }
            }
            panic!("missing target")
        }
        let tree = parse_html_tree("<style>#x{width:10px}</style><div id=x></div>");
        let other = parse_html_tree("<style>#x{width:40px}</style><div id=x></div>");
        assert_eq!(width(&tree), "10px");
        super::with_document_author_css(&tree, "#x{width:20px}", |tree| {
            assert_eq!(width(tree), "20px");
            assert_eq!(width(&other), "40px");
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                super::with_document_author_css(tree, "#x{width:30px}", |tree| {
                    assert_eq!(width(tree), "30px");
                    panic!("restore on panic");
                });
            }));
            assert!(result.is_err());
            assert_eq!(width(tree), "20px");
        });
        assert_eq!(width(&tree), "10px");
    }

    #[test]
    fn parse_html_keeps_body_and_skips_jinja() {
        // Braces are page content, not template syntax — they survive verbatim.
        let tree = parse_html_tree("<body><p>a {{ x }} b</p></body>");
        let view = TreeView::new(&tree);
        let p = view.find_element("p").expect("p");
        assert_eq!(view.text(view.children(p)[0]), "a {{ x }} b");
        // `collect_style_css_tree` finds a body `<style>`.
        assert!(body_css("<body><style>.a{color:red}</style></body>").contains(".a{color:red}"));
    }

    #[test]
    fn xml_stylesheet_text_cdata_order_and_comments_preserve_tokens() {
        fn width(nodes: &[crate::StyledNode], target: turbo_dom::Handle) -> Option<&str> {
            for node in nodes {
                if let Some(element) = node.as_element() {
                    if element.source == Some(target) {
                        return element.style.get("width");
                    }
                    if let Some(found) = width(&element.children, target) {
                        return Some(found);
                    }
                }
            }
            None
        }
        let source = r#"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Strict//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd"><html xmlns="http://www.w3.org/1999/xhtml"><head><style>di<![CDATA[v{width:7px}]]><!--ignored-css-->span{height:9px}</style></head><body><div id="x"/></body></html>"#;
        let parsed = turbo_dom::rtdom::xml_documents::parse(source);
        assert!(parsed.well_formed);
        let tree = parsed.tree;
        assert_eq!(tree.compat_mode(), "CSS1Compat");
        let doctype = tree
            .handles()
            .find(|&node| tree.doctype_name(node) == Some("html"))
            .unwrap();
        assert_eq!(
            tree.doctype_public_id(doctype),
            Some("-//W3C//DTD XHTML 1.0 Strict//EN")
        );
        assert_eq!(
            tree.doctype_system_id(doctype),
            Some("http://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd")
        );
        let style = tree.query_selector("style").unwrap();
        let view = TreeView::new(&tree);
        assert!(tree
            .children(style)
            .iter()
            .any(|&node| tree.node_type_id(node) == 4));
        assert_eq!(
            collect_style_css_tree(&view, &view.children(tree.root())),
            "div{width:7px}span{height:9px}\n"
        );
        let styled = super::style_html_tree(&tree, "", 800.0, &super::HtmlOptions::default());
        let target = tree.get_element_by_id("x").unwrap();
        assert_eq!(width(&styled, target), Some("7px"));
    }

    #[test]
    fn xml_stylesheet_namespaces_accept_xhtml_svg_and_reject_foreign() {
        let source = r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><style><![CDATA[.html{width:7px}]]></style><style xmlns="urn:not-css"><![CDATA[.foreign{width:99px}]]></style><style xmlns=""><![CDATA[.none{width:88px}]]></style><svg xmlns="http://www.w3.org/2000/svg"><style><![CDATA[.svg{width:9px}]]></style></svg></head><body/></html>"#;
        let parsed = turbo_dom::rtdom::xml_documents::parse(source);
        assert!(parsed.well_formed);
        let view = TreeView::new(&parsed.tree);
        assert_eq!(
            collect_style_css_tree(&view, &view.children(parsed.tree.root())),
            ".html{width:7px}\n.svg{width:9px}\n"
        );
    }

    #[test]
    fn html_stylesheet_split_text_keeps_sheet_separators_and_ignores_comments() {
        let mut tree = parse_html_tree("<!doctype html><head><style id=a></style><style id=b>span{height:9px}</style></head><body></body>");
        let style = tree.get_element_by_id("a").unwrap();
        for (comment, text) in [
            (false, "di"),
            (true, "ignored-css"),
            (false, "v{width:7px}"),
        ] {
            let node = if comment {
                tree.create_comment(text)
            } else {
                tree.create_text_node(text)
            };
            tree.append_child(style, node);
        }
        let view = TreeView::new(&tree);
        assert_eq!(
            collect_style_css_tree(&view, &view.children(tree.root())),
            "div{width:7px}\nspan{height:9px}\n"
        );
        assert_eq!(
            collect_style_css_tree(&view.strip_non_visual(true), &view.children(tree.root())),
            ""
        );
    }

    #[test]
    fn collect_style_css_empty_without_styles() {
        assert_eq!(body_css("<body><div>plain</div></body>"), "");
    }

    #[test]
    fn box_sizing_inherit_chains_from_the_html_root() {
        // The classic reset `html{box-sizing:border-box}` + `*{box-sizing:inherit}`.
        // `<html>` and `<body>` are real elements, so their computed style is the
        // inheritance parent of the content — else `box-sizing:inherit` resolves to
        // nothing and each `width:50%` card becomes content-box + padding (320px), so
        // two no longer fit their 600px row and the second wraps (nike's half-width
        // hero stacking). With the border-box chain each card is 300px and both fit.
        use crate::layout::fragment::FragmentContent;
        use crate::text::FontRegistry;
        let html = r#"<html><body><div class="row"><span class="c">a</span><span class="c">b</span></div></body></html>"#;
        // `.c` also declares `margin-top:inherit` — a NON-inherited property whose
        // parent has no value, exercising the `inherit`-keyword drop path.
        let css = "html{box-sizing:border-box} *{box-sizing:inherit} \
                   .row{width:600px} \
                   .c{display:inline-block;width:50%;padding:0 10px;background:#f00;margin-top:inherit}";
        let mut diags = crate::Diagnostics::default();
        let root =
            super::layout_html(html, css, 600.0, &FontRegistry::new(), &mut diags).expect("layout");
        let mut boxes = Vec::new();
        let mut stack = vec![&root];
        while let Some(f) = stack.pop() {
            if matches!(
                f.content,
                FragmentContent::Box {
                    background: Some(_),
                    ..
                }
            ) {
                boxes.push((f.width, f.y));
            }
            stack.extend(f.children.iter());
        }
        assert_eq!(boxes.len(), 2, "two card boxes");
        for (w, _) in &boxes {
            assert!(
                (*w - 300.0).abs() < 1.0,
                "50% card is border-box (300px), got {w}"
            );
        }
        assert!(
            (boxes[0].1 - boxes[1].1).abs() < 1.0,
            "both cards share a row (border-box let them fit)"
        );
    }

    #[test]
    fn layout_boxes_reports_placed_data_cid_geometry() {
        // A padded, offset box tags itself; `layout_boxes` should report its
        // absolute border-box rectangle. box-sizing:border-box keeps width == 200.
        let html = r#"<html><body><style>
            body { margin: 0 }
            #a { box-sizing: border-box; width: 200px; height: 80px;
                 margin: 10px 0 0 30px; padding: 5px; border: 2px solid #000 }
        </style><div id="a" data-cid="a">hi</div></body></html>"#;
        let mut diags = Diagnostics::default();
        let boxes = layout_boxes(html, "", 600.0, 800.0, &FontRegistry::new(), &mut diags)
            .expect("layout_boxes");
        assert_eq!(boxes.len(), 1, "one tagged box");
        let b = &boxes[0];
        assert_eq!(b.cid, "a");
        assert!((b.x - 30.0).abs() < 0.5, "x == margin-left, got {}", b.x);
        assert!((b.y - 10.0).abs() < 0.5, "y == margin-top, got {}", b.y);
        assert!(
            (b.width - 200.0).abs() < 0.5,
            "border-box width == 200, got {}",
            b.width
        );
        assert!(
            (b.height - 80.0).abs() < 0.5,
            "border-box height == 80, got {}",
            b.height
        );
    }

    #[test]
    fn base64_and_data_uri_decode_a_png_header() {
        // Round-trips the base64 decoder and the data-URI split on a real 8x6 PNG.
        let uri = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAgAAAAG\
                   CAIAAABxZ0isAAAAEUlEQVR4nGMI6DmBFTEMpAQA/aBOwe19mXAAAAAASUVORK5CYII=";
        let bytes = crate::image::decode_data_url(uri)
            .expect("data uri decodes")
            .bytes;
        let intrinsic = crate::image::probe(&bytes).expect("png intrinsic");
        assert_eq!((intrinsic.width, intrinsic.height), (8, 6));
        // A percent-encoded (non-base64) data URI decodes too (the shared decoder).
        assert_eq!(
            crate::image::decode_data_url("data:text/plain,hello%20x")
                .unwrap()
                .bytes,
            b"hello x"
        );
    }

    #[test]
    fn layout_boxes_sizes_a_data_uri_image_by_intrinsic_aspect() {
        // An 8x6 (4:3) PNG with `width:100%` of a 200px frame + `height:auto` derives
        // its height from the intrinsic ratio (200 * 6/8 = 150). Guards both the
        // data-URI decode in the conformance seam and % image sizing (0.2.10).
        let html = r#"<html><body><style>
            body { margin: 0 }
            #frame { width: 200px }
            #pic { display: block; width: 100%; height: auto }
        </style><div id="frame"><img id="pic" data-cid="pic"
            src="data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAgAAAAGCAIAAABxZ0isAAAAEUlEQVR4nGMI6DmBFTEMpAQA/aBOwe19mXAAAAAASUVORK5CYII="></div></body></html>"#;
        let mut diags = Diagnostics::default();
        let boxes = layout_boxes(html, "", 600.0, 800.0, &FontRegistry::new(), &mut diags)
            .expect("layout_boxes");
        let pic = boxes.iter().find(|b| b.cid == "pic").expect("pic box");
        assert!(
            (pic.width - 200.0).abs() < 0.5,
            "100% width, got {}",
            pic.width
        );
        assert!(
            (pic.height - 150.0).abs() < 0.5,
            "intrinsic-aspect height 150, got {}",
            pic.height
        );
    }

    #[test]
    fn layout_boxes_loads_an_image_inputs_data_uri() {
        // miaskiewicz/turbo-dom#258: an `<input type=image>` shows its `src` like an
        // `<img>` (Chrome 156 `input-image-src`: the 8x6 PNG, no control frame); a
        // `type=Image` matches ASCII case-insensitively, any other input loads nothing.
        let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAgAAAAGCAIAAABxZ0isAAAAEUlEQVR4nGMI6DmBFTEMpAQA/aBOwe19mXAAAAAASUVORK5CYII=";
        let html = format!(
            r#"<html><body><input data-cid="i" type="Image" src="{png}"><input data-cid="t" type="text" src="{png}" style="width:0;height:0;padding:0;border:0"><div data-cid="d" src="{png}" style="height:10px"></div></body></html>"#
        );
        let mut diags = Diagnostics::default();
        let boxes = layout_boxes(&html, "", 600.0, 800.0, &FontRegistry::new(), &mut diags)
            .expect("layout_boxes");
        let size = |cid: &str| {
            let b = boxes.iter().find(|b| b.cid == cid).expect("box");
            (b.width, b.height)
        };
        assert_eq!(size("i"), (8.0, 6.0));
        assert_eq!(size("t"), (0.0, 0.0));
        // Any other element with a `src` is not a replaced image (live fixture
        // `src-not-image`): a block fills the 584px body.
        assert_eq!(size("d"), (584.0, 10.0));
    }

    #[test]
    fn layout_boxes_reports_transformed_bounding_box() {
        // `getBoundingClientRect` parity: a `scale(2)` about `top left` reports the
        // scaled 200x80 border box at the origin (not the untransformed 100x40).
        let html = r#"<html><body><style>
            body { margin: 0 }
            #s { width: 100px; height: 40px; transform: scale(2);
                 transform-origin: top left; background: #ccc }
        </style><div id="s" data-cid="s">s</div></body></html>"#;
        let mut diags = Diagnostics::default();
        let boxes = layout_boxes(html, "", 600.0, 800.0, &FontRegistry::new(), &mut diags)
            .expect("layout_boxes");
        let s = boxes.iter().find(|b| b.cid == "s").expect("s box");
        assert!((s.x).abs() < 0.5 && (s.y).abs() < 0.5, "origin at (0,0)");
        assert!(
            (s.width - 200.0).abs() < 0.5 && (s.height - 80.0).abs() < 0.5,
            "scaled to 200x80, got {}x{}",
            s.width,
            s.height
        );
    }

    #[test]
    fn layout_boxes_ignores_untagged_and_reports_inline_boxes() {
        // No data-cid anywhere -> empty; an inline element is an inline box
        // (miaskiewicz/turbo-dom#245), reported as its fragments' union.
        let mut diags = Diagnostics::default();
        let plain = layout_boxes(
            "<body><div>x</div></body>",
            "",
            400.0,
            400.0,
            &FontRegistry::new(),
            &mut diags,
        )
        .expect("layout_boxes");
        assert!(plain.is_empty(), "no tagged boxes");
        let inline = layout_boxes(
            r#"<body><span data-cid="s">x</span></body>"#,
            "",
            400.0,
            400.0,
            &FontRegistry::new(),
            &mut diags,
        )
        .expect("layout_boxes");
        // Its edges need a face: with no font at all it has none to measure.
        let faces = FontRegistry::new().select(&["serif"], 400, false).is_some();
        let want: &[&str] = if faces { &["s"] } else { &[] };
        assert_eq!(
            inline.iter().map(|b| b.cid.as_str()).collect::<Vec<_>>(),
            want
        );
    }

    #[test]
    fn inline_block_data_cid_is_reported() {
        // Unlike a plain inline `<span>`, an `inline-block` becomes an atomic box, so
        // `collect_line_atoms` recurses into it and its `data-cid` is reported.
        let html = r#"<html><body><div><span
            style="display:inline-block;width:20px;height:10px" data-cid="ib">x</span></div></body></html>"#;
        let mut diags = Diagnostics::default();
        let boxes = layout_boxes(html, "", 400.0, 400.0, &FontRegistry::new(), &mut diags)
            .expect("layout_boxes");
        assert!(
            boxes.iter().any(|b| b.cid == "ib"),
            "inline-block atom's data-cid is reported"
        );
    }

    #[test]
    fn non_data_img_src_is_not_collected() {
        // `collect_data_uri_images` skips an `<img>` whose `src` is not a `data:` URI
        // (a plain http src) — no panic, nothing decoded, layout still succeeds.
        let html = r#"<html><body><img src="http://example.com/a.png"></body></html>"#;
        let mut diags = Diagnostics::default();
        let boxes = layout_boxes(html, "", 400.0, 400.0, &FontRegistry::new(), &mut diags)
            .expect("layout_boxes");
        assert!(boxes.is_empty(), "no tagged boxes, non-data img ignored");
    }

    #[test]
    fn t_elements_are_unknown_inline_elements_on_the_html_path() {
        // No marker classifier on the plain HTML drive: `t:*` is an ordinary unknown
        // element (inline, its text laid out), never a directive and never an error,
        // and a self-closing `<t:x/>` is not rewritten (the parser ignores `/>`).
        let mut diags = Diagnostics::default();
        let html = "<body><p>a<t:footnote>b</t:footnote>c<t:bogus/>d</p></body>";
        let mut fonts = FontRegistry::new();
        fonts.add(
            crate::FontFace::from_bytes(
                include_bytes!("../assets/fonts/Go-Regular.ttf").to_vec(),
                "Go",
                400,
                false,
            )
            .unwrap(),
        );
        let galley = super::layout_html(html, "body{font-family:Go}", 400.0, &fonts, &mut diags)
            .expect("no unknown-element error");
        let mut lines = 0;
        let mut stack = vec![&galley];
        while let Some(f) = stack.pop() {
            assert!(!matches!(
                f.content,
                crate::layout::fragment::FragmentContent::Marker(_)
            ));
            if matches!(
                f.content,
                crate::layout::fragment::FragmentContent::TextLine { .. }
            ) {
                lines += 1;
            }
            stack.extend(f.children.iter());
        }
        assert!(lines >= 1, "the t: content is laid out as text");
        let tree = super::parse_html_tree(html);
        let view = crate::TreeView::new(&tree);
        let p = view.find_element("p").unwrap();
        assert_eq!(
            view.children(p)
                .into_iter()
                .filter(|&h| view.tree().node_type(h) == turbo_dom::rtdom::tree::NodeType::Element)
                .count(),
            2
        );
    }

    #[test]
    fn block_children_of_a_marker_box_is_empty() {
        // A `Marker` box is not a block/flex/grid/table container, so it exposes
        // no block-level children (the `_ => &[]` arm).
        use crate::layout::boxgen::BoxKind;
        use crate::tag::MarkerKind;
        let kind = MarkerKind {
            id: 0,
            inline: false,
        };
        assert!(super::block_children(&BoxKind::Marker(kind)).is_empty());
    }
}

#[cfg(test)]
mod final_coverage_edge_tests {
    #[test]
    fn final_coverage_edge_geometry_keeps_clipped_document_boxes() {
        let tree = super::parse_html_tree("<div style='height:80px;background:red'></div>");
        let styled = super::style_html_tree(&tree, "", 100.0, &super::HtmlOptions::default());
        let fonts = crate::test_support::fixture_fonts();
        let geometry = super::lay_out_document(
            styled,
            (100.0, 20.0),
            &fonts,
            &crate::ImageCtx::none(),
            crate::LayoutOptions::default(),
            true,
            false,
            &mut crate::Diagnostics::default(),
        );
        assert!(geometry.height >= 80.0);
    }
}
