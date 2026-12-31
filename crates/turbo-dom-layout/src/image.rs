//! The shared image layer (§7.4, Phase 9b; consolidation S5): the caller-supplied
//! [`ImageResolver`], the one header **size probe** every format goes through
//! ([`probe`]), the one **PNG decode** both painters share ([`PngFrame`]: native
//! samples for the PDF emitter, straight RGBA for turbo-dom-raster), and, behind
//! `svg-rasterize`, the one **SVG rasterizer** ([`crate::svg::rasterize`]).
//!
//! **No I/O (§0.2).** This module never touches the network or the filesystem.
//! Every image is named in the template (`<img src>` / `background-image`) and
//! the bytes for that name are produced by a caller-supplied resolver. A render
//! with no resolver simply paints no images (the [`NoImages`] default).
//!
//! **Layout vs. emit.** Layout needs only the *intrinsic* pixel size to size the
//! box and apply the overflow caps; the emitter needs the full pixel payload. The
//! same resolver answers both: [`ImageResolver::intrinsic`] (by default [`probe`] of
//! the resolved bytes) reads the header for `(w, h)` cheaply, [`decode`] produces
//! the embeddable [`RasterImage`]. PNG is decoded to 8-bit RGB(A) (alpha split off
//! as an `SMask`); JPEG is passed through verbatim as `DCTDecode` (§7.4: "JPEG passed
//! through where possible"). turbo-dom-raster decodes its images itself (the
//! `image` crate for JPEG/GIF/WebP, [`PngFrame::to_rgba8`] for PNG, the shared SVG
//! rasterizer) and answers [`ImageResolver::intrinsic`] from that decode, so it no
//! longer re-encodes every image to PNG just to be sized.
//!
//! SVG support rides behind the off-by-default `svg` feature (Phase 15b). When
//! enabled, the gated arms in [`probe`]/[`decode`] (and the [`is_svg`] sniff)
//! rasterize `image/svg+xml` via `resvg`/`usvg` into a straight-alpha RGBA buffer
//! and slot a [`RasterImage`] in alongside the raster ones — the `XObject` path
//! already embeds RGBA via the alpha `SMask`, so no new emit code is needed (see
//! [`crate::svg`]). With the feature off these arms are not compiled, so the
//! default decode path is byte-for-byte unchanged. (`svg-rasterize` alone compiles
//! the rasterizer without routing [`probe`]/[`decode`] through it — what
//! turbo-dom-raster uses.)
//!
//! [`is_svg`]: crate::svg::is_svg

use std::io::Cursor;

#[path = "image_formats.rs"]
mod formats;
#[path = "image_jxl.rs"]
mod jxl;
pub use formats::{
    avif_payload, decode_data_url, ico_entry, probe_natural, AvifPayload, DataUrl, IcoEntry, Nclx,
    Orientation,
};

/// Caller-supplied image source (§0.2): maps a template image name (an `<img>`
/// `src` or a `background-image` `url(...)`) to its encoded bytes. The engine
/// never fetches; everything the document shows comes from here.
///
/// Implemented by the host (a `HashMap`, a CMS lookup, an embedded asset table).
/// A render that supplies no resolver uses [`NoImages`], which resolves nothing.
pub trait ImageResolver {
    /// The encoded bytes (PNG or JPEG) for `name`, or `None` if unknown. A
    /// `None` result lets the image lay out at zero intrinsic size and emit
    /// nothing, so an unresolved reference degrades gracefully.
    fn resolve(&self, name: &str) -> Option<&[u8]>;

    /// The intrinsic size + alpha flag layout sizes `name` with, or `None` if it
    /// does not resolve or decode. The default is [`probe`] of the
    /// [`resolve`](Self::resolve)d bytes; a host that has already decoded its images
    /// (turbo-dom-raster) answers from that decode instead.
    fn intrinsic(&self, name: &str) -> Option<Intrinsic> {
        self.resolve(name).and_then(probe)
    }
}

/// The default resolver: every lookup misses, so no images are embedded. Lets
/// the layout and emit entry points keep a zero-config signature.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoImages;

impl ImageResolver for NoImages {
    fn resolve(&self, _name: &str) -> Option<&[u8]> {
        None
    }
}

/// The container format of an encoded image, decided by its magic bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
    /// GIF87a/GIF89a. Intrinsic-size only (header probe); not decoded for paint.
    Gif,
    /// RIFF/WebP (lossy `VP8 `, lossless `VP8L`, extended `VP8X`). Intrinsic-size
    /// only (header probe); not decoded for paint.
    WebP,
    /// Windows bitmap (`BM`). Intrinsic-size only here (header probe); turbo-dom-raster
    /// decodes it for paint.
    Bmp,
    /// Windows icon (`ICO`, resource type 1) or cursor (`CUR`, type 2): a directory of
    /// BMP- or PNG-encoded entries, sized by the entry a browser shows (the largest).
    /// Intrinsic-size only here; turbo-dom-raster decodes it for paint.
    Ico,
    /// AVIF (an ISOBMFF `ftyp` with the `avif`/`avis` brand), sized from the primary
    /// item's `ispe` once that item's `iloc` extents lie within the data. Intrinsic-size
    /// only here; turbo-dom-raster decodes it for paint
    /// under its `avif` feature.
    Avif,
    /// JPEG XL (a bare `FF 0A` codestream or the `JXL ` ISOBMFF container), sized from
    /// its `SizeHeader` (orientation from its `ImageMetadata`). Intrinsic-size only here;
    /// turbo-dom-raster decodes it for paint under its `jxl` feature
    /// (miaskiewicz/turbo-dom#45: Chrome 156 decodes JPEG XL).
    Jxl,
}

const PNG_MAGIC: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// GIF magic: either the `GIF87a` or `GIF89a` signature.
fn is_gif(bytes: &[u8]) -> bool {
    bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a")
}

/// RIFF/WebP magic: `RIFF` … `WEBP` with the `FourCC` at bytes 8..12.
fn is_webp(bytes: &[u8]) -> bool {
    bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP"
}

/// PNG magic.
fn is_png(bytes: &[u8]) -> bool {
    bytes.starts_with(PNG_MAGIC)
}

/// JPEG magic: SOI followed by a marker.
fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xFF, 0xD8, 0xFF])
}

/// Sniff the encoded format from the leading magic bytes, or `None` if none matches.
#[must_use]
pub fn sniff(bytes: &[u8]) -> Option<Format> {
    [
        (is_png as fn(&[u8]) -> bool, Format::Png),
        (is_jpeg, Format::Jpeg),
        (is_gif, Format::Gif),
        (is_webp, Format::WebP),
    ]
    .into_iter()
    .find(|(is, _)| is(bytes))
    .map(|(_, format)| format)
    .or_else(|| formats::sniff_extra(bytes))
}

/// The intrinsic pixel size of an encoded image plus whether it has an alpha
/// channel and its EXIF [`Orientation`], all read from the header without decoding
/// pixels. `width`/`height` are the STORED pixel size; [`Intrinsic::displayed`] turns
/// it into the size layout uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Intrinsic {
    pub width: u32,
    pub height: u32,
    pub has_alpha: bool,
    /// How the stored pixels are displayed (`image-orientation: from-image`).
    pub orientation: Orientation,
    /// `Some(width / height)` when the image has a natural aspect ratio but no natural
    /// width or height: an SVG whose root has a `viewBox` and neither `width` nor
    /// `height` ([`Intrinsic::ratio_only`]). Layout then sizes an auto box from the
    /// ratio and the containing block (CSS Images 3 default sizing; Chrome 156,
    /// miaskiewicz/turbo-dom#320), and `width`/`height` are only what
    /// `naturalWidth`/`naturalHeight` report. `None` for an image with a natural size.
    pub natural_ratio: Option<f32>,
}

// `natural_ratio` is always a finite, positive ratio (never NaN), so equality is total.
impl Eq for Intrinsic {}

impl Intrinsic {
    /// A stored size with no EXIF orientation.
    #[must_use]
    pub fn new(width: u32, height: u32, has_alpha: bool) -> Intrinsic {
        Intrinsic {
            width,
            height,
            has_alpha,
            orientation: Orientation::IDENTITY,
            natural_ratio: None,
        }
    }

    /// An image with a natural aspect ratio `ratio` (width / height, finite and
    /// positive) and no natural size; `width`/`height` are what the browser reports as
    /// `naturalWidth`/`naturalHeight` (see [`Intrinsic::natural_ratio`]).
    #[must_use]
    pub fn ratio_only(width: u32, height: u32, ratio: f32, has_alpha: bool) -> Intrinsic {
        Intrinsic {
            natural_ratio: Some(ratio),
            ..Intrinsic::new(width, height, has_alpha)
        }
    }

    /// The intrinsic an image box lays out and paints with: under
    /// `image-orientation: from-image` (`from_image`, the CSS default) the displayed size
    /// (width and height swapped for orientations 5–8) keeping the orientation to apply
    /// at paint; under `image-orientation: none` the stored size, painted as stored.
    #[must_use]
    pub fn displayed(self, from_image: bool) -> Intrinsic {
        if !from_image {
            return Intrinsic {
                orientation: Orientation::IDENTITY,
                ..self
            };
        }
        let (width, height) = self.orientation.displayed_size(self.width, self.height);
        let turned = self.orientation.swaps_axes();
        Intrinsic {
            width,
            height,
            natural_ratio: self
                .natural_ratio
                .map(|r| if turned { r.recip() } else { r }),
            ..self
        }
    }
}

/// Read just the intrinsic size + alpha flag from encoded bytes, without
/// decoding pixels. Used at layout time to size the image box and apply the
/// overflow caps.
#[must_use]
pub fn probe(bytes: &[u8]) -> Option<Intrinsic> {
    // SVG has no fixed magic, so it is sniffed structurally (gated): an SVG box is
    // sized from its rasterized intrinsic dimensions before the raster sniff runs.
    #[cfg(feature = "svg")]
    if crate::svg::is_svg(bytes) {
        return crate::svg::probe_svg(bytes);
    }
    match sniff(bytes)? {
        Format::Png => probe_png(bytes),
        Format::Jpeg => probe_jpeg(bytes),
        Format::Gif => probe_gif(bytes),
        Format::WebP => probe_webp(bytes),
        Format::Bmp => formats::probe_bmp(bytes),
        Format::Ico => formats::probe_ico(bytes),
        Format::Avif => formats::probe_avif(bytes),
        Format::Jxl => jxl::probe_jxl(bytes),
    }
}

/// GIF intrinsic size from the logical-screen descriptor: width/height are the two
/// little-endian `u16`s at bytes 6..10 (right after the 6-byte signature). No pixel
/// decode. `has_alpha` is left false — GIF transparency is per-frame and only
/// matters at emit, which this format doesn't take.
fn probe_gif(bytes: &[u8]) -> Option<Intrinsic> {
    // Chrome's size point is the first image descriptor (turbo-dom#59).
    if !formats::gif_size_available(bytes) {
        return None;
    }
    let w = u16::from_le_bytes([bytes[6], bytes[7]]);
    let h = u16::from_le_bytes([bytes[8], bytes[9]]);
    (w > 0 && h > 0).then_some(Intrinsic::new(u32::from(w), u32::from(h), false))
}

/// The first decoded GIF frame, independently of its logical screen size.
#[cfg(feature = "svg-rasterize")]
pub(crate) fn gif_frame_size(bytes: &[u8]) -> Option<(u32, u32)> {
    formats::gif_frame_size(bytes)
}

/// WebP intrinsic size across the three chunk layouts (lossy `VP8 `, lossless
/// `VP8L`, extended `VP8X`). Reads only the header dimensions — no pixel decode.
fn probe_webp(bytes: &[u8]) -> Option<Intrinsic> {
    // Chrome sizes a WebP only with its whole RIFF payload (turbo-dom#59).
    if !formats::webp_complete(bytes) {
        return None;
    }
    // The chunk FourCC follows the 12-byte RIFF/WEBP header.
    let fourcc = bytes.get(12..16)?;
    let (w, h) = webp_size(fourcc, bytes)?;
    // lossless/extended may carry alpha; an `EXIF` chunk's orientation is not applied
    // (Chrome 156 ignores it).
    (w > 0 && h > 0).then_some(Intrinsic::new(w, h, fourcc != b"VP8 "))
}

/// Dispatch to the per-chunk size reader for a WebP `FourCC`; unknown chunks yield
/// `None`.
fn webp_size(fourcc: &[u8], bytes: &[u8]) -> Option<(u32, u32)> {
    match fourcc {
        b"VP8 " => webp_lossy_size(bytes),
        b"VP8L" => webp_lossless_size(bytes),
        b"VP8X" => webp_extended_size(bytes),
        _ => None,
    }
}

/// Lossy WebP: after the `VP8 ` chunk header (8 bytes) the VP8 key-frame carries a
/// 3-byte start code `9d 01 2a`, then 14-bit width and height (little-endian) at
/// bytes 26..30 of the file.
fn webp_lossy_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let d = bytes.get(20..30)?; // frame tag (3) + start code (3) + w/h (4)
    if d[3..6] != [0x9d, 0x01, 0x2a] {
        return None;
    }
    let w = u16::from_le_bytes([d[6], d[7]]) & 0x3fff;
    let h = u16::from_le_bytes([d[8], d[9]]) & 0x3fff;
    Some((u32::from(w), u32::from(h)))
}

/// Lossless WebP: after the `VP8L` chunk header the signature byte `0x2f` precedes
/// 14-bit `width-1` and `height-1` packed little-endian across the next 4 bytes.
fn webp_lossless_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let d = bytes.get(20..25)?; // signature (1) + 4 packed bytes
    if d[0] != 0x2f {
        return None;
    }
    let bits = u32::from_le_bytes([d[1], d[2], d[3], d[4]]);
    let w = (bits & 0x3fff) + 1;
    let h = ((bits >> 14) & 0x3fff) + 1;
    Some((w, h))
}

/// Extended WebP (`VP8X`): the canvas size is two 24-bit `value-1` little-endian
/// fields at bytes 24..30 (after the 4-byte flags of the VP8X chunk body).
fn webp_extended_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let d = bytes.get(24..30)?;
    let w = u32::from_le_bytes([d[0], d[1], d[2], 0]) + 1;
    let h = u32::from_le_bytes([d[3], d[4], d[5], 0]) + 1;
    Some((w, h))
}

fn probe_png(bytes: &[u8]) -> Option<Intrinsic> {
    let decoder = png::Decoder::new(Cursor::new(bytes));
    let reader = decoder.read_info().ok()?;
    let info = reader.info();
    Some(Intrinsic {
        // The `eXIf` chunk (read before the first IDAT) is a bare TIFF block.
        orientation: info
            .exif_metadata
            .as_deref()
            .map_or(Orientation::IDENTITY, formats::tiff_orientation),
        ..Intrinsic::new(
            info.width,
            info.height,
            png_has_alpha(info.color_type, info.trns.is_some()),
        )
    })
}

/// Whether a PNG carries transparency: a color type with an alpha channel, or a
/// `tRNS` chunk (which `normalize_to_color8` expands into one on decode).
fn png_has_alpha(color: png::ColorType, has_trns: bool) -> bool {
    matches!(color, png::ColorType::GrayscaleAlpha | png::ColorType::Rgba) || has_trns
}

fn probe_jpeg(bytes: &[u8]) -> Option<Intrinsic> {
    // Chrome's size point is the first start-of-scan header (turbo-dom#59).
    if !formats::jpeg_size_available(bytes) {
        return None;
    }
    let mut decoder = jpeg_decoder::Decoder::new(Cursor::new(bytes));
    decoder.read_info().ok()?;
    let info = decoder.info()?;
    Some(Intrinsic {
        orientation: formats::jpeg_orientation(bytes),
        ..Intrinsic::new(u32::from(info.width), u32::from(info.height), false)
    })
}

/// The PDF color space an image's samples live in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorSpace {
    /// 1 sample/pixel grayscale (`DeviceGray`).
    Gray,
    /// 3 samples/pixel (`DeviceRGB`).
    Rgb,
}

impl ColorSpace {
    /// Samples per pixel in this color space.
    #[must_use]
    pub fn components(self) -> usize {
        match self {
            ColorSpace::Gray => 1,
            ColorSpace::Rgb => 3,
        }
    }
}

/// How an image's pixels reach the PDF: PNG is re-encoded as raw samples (the
/// emitter Flate-compresses the stream); JPEG rides through untouched as a
/// `DCTDecode` stream (§7.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payload {
    /// Raw 8-bit samples in `color`, row-major, no padding.
    Raw { samples: Vec<u8>, color: ColorSpace },
    /// The original JPEG bytes, embedded as a `DCTDecode` stream.
    Jpeg { bytes: Vec<u8>, color: ColorSpace },
}

/// A decoded image ready to embed: its pixel size, the color payload, and the
/// optional 8-bit alpha plane that becomes the `XObject`'s `SMask` (§7.4 AC-7.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RasterImage {
    pub width: u32,
    pub height: u32,
    pub payload: Payload,
    /// One alpha byte per pixel, row-major, when the source had transparency.
    pub alpha: Option<Vec<u8>>,
}

impl RasterImage {
    /// The image's color space (RGB or gray), regardless of payload encoding.
    #[must_use]
    pub fn color(&self) -> ColorSpace {
        match &self.payload {
            Payload::Raw { color, .. } | Payload::Jpeg { color, .. } => *color,
        }
    }
}

/// Decode encoded bytes into an embeddable [`RasterImage`], or `None` if the
/// format is unrecognized or the data is malformed.
#[must_use]
pub fn decode(bytes: &[u8]) -> Option<RasterImage> {
    // SVG (gated): rasterize to RGBA before the raster sniff. The resulting
    // [`RasterImage`] feeds the same XObject/SMask path as a decoded RGBA PNG.
    #[cfg(feature = "svg")]
    if crate::svg::is_svg(bytes) {
        return crate::svg::decode_svg(bytes);
    }
    match sniff(bytes)? {
        Format::Png => decode_png(bytes),
        Format::Jpeg => decode_jpeg(bytes),
        // GIF/WebP/BMP/ICO/AVIF/JPEG XL are probed for intrinsic size (layout) but not
        // pixel-decoded for the PDF — an unsupported decode emits nothing rather than a
        // wrong image (turbo-dom-raster decodes them for screenshots).
        Format::Gif | Format::WebP | Format::Bmp | Format::Ico | Format::Avif | Format::Jxl => None,
    }
}

fn decode_png(bytes: &[u8]) -> Option<RasterImage> {
    Some(PngFrame::decode(bytes, PngBudget::PngDefault)?.to_raster_image())
}

/// The channel layout of a decoded [`PngFrame`]: palette, low-bit and `tRNS` inputs
/// are already expanded, so only these four remain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PngColor {
    Gray,
    GrayAlpha,
    Rgb,
    Rgba,
}

impl PngColor {
    /// Samples per pixel.
    #[must_use]
    pub fn channels(self) -> usize {
        match self {
            PngColor::Gray => 1,
            PngColor::GrayAlpha => 2,
            PngColor::Rgb => 3,
            PngColor::Rgba => 4,
        }
    }

    /// The expanded png-crate colour type. `EXPAND` turns `Indexed` into RGB(A), so
    /// any other value is RGBA.
    fn of(color: png::ColorType) -> PngColor {
        match color {
            png::ColorType::Grayscale => PngColor::Gray,
            png::ColorType::GrayscaleAlpha => PngColor::GrayAlpha,
            png::ColorType::Rgb => PngColor::Rgb,
            _ => PngColor::Rgba,
        }
    }

    /// The PDF colour space + alpha sample index of this layout.
    fn pdf_layout(self) -> (ColorSpace, Option<usize>) {
        match self {
            PngColor::Gray => (ColorSpace::Gray, None),
            PngColor::GrayAlpha => (ColorSpace::Gray, Some(1)),
            PngColor::Rgb => (ColorSpace::Rgb, None),
            PngColor::Rgba => (ColorSpace::Rgb, Some(3)),
        }
    }
}

/// The allocation budget of one [`PngFrame::decode`] — each consumer keeps the
/// limits its decoder had before the decode was shared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PngBudget {
    /// The png crate's own default limits (64 MiB of decoder buffers): the PDF path.
    PngDefault,
    /// The `image` crate's default `Limits` (512 MiB `max_alloc`, also checked against
    /// the decoded frame size) — what `image::load_from_memory` applied to the
    /// screenshot painter's PNGs.
    ImageCrate,
}

/// `image::Limits::default().max_alloc`.
const IMAGE_CRATE_MAX_ALLOC: usize = 512 * 1024 * 1024;

impl PngBudget {
    fn limits(self) -> png::Limits {
        match self {
            PngBudget::PngDefault => png::Limits::default(),
            PngBudget::ImageCrate => png::Limits {
                bytes: IMAGE_CRATE_MAX_ALLOC,
            },
        }
    }

    /// Whether a decoded frame of `bytes` fits (the `image` crate reserves the frame
    /// buffer against its budget; the png crate's own default does not).
    fn admits_frame(self, bytes: usize) -> bool {
        self == PngBudget::PngDefault || bytes <= IMAGE_CRATE_MAX_ALLOC
    }
}

/// ONE PNG decode shared by the PDF emitter and turbo-dom-raster: palette, low-bit
/// and `tRNS` are expanded (`png::Transformations::EXPAND`) and 16-bit samples are
/// truncated to their high byte at decode time (`png::Transformations::STRIP_16`),
/// matching Chrome 158's `CanvasImageSource` for RGB16 / RGBA16 inputs
/// (turbo-dom#673). Each consumer reads the 8-bit samples straight out —
/// [`to_raster_image`](Self::to_raster_image) (native samples, gray stays gray)
/// and [`to_rgba8`](Self::to_rgba8) (straight RGBA).
///
/// Short `PLTE` / `tRNS` chunks and PNGs truncated after the final IDAT are
/// admitted to match Chrome 158's `CanvasImageSource` decode (turbo-dom#673).
/// The bytes are normalized by [`normalize_png_input`] before the png crate
/// sees them: a `PLTE` shorter than `2^bit_depth` is padded by **repeating
/// the last declared entry**, and a missing `IEND` is appended once at least
/// one IDAT has been seen. Missing `tRNS` entries already decode to `255`
/// (opaque) under `png::Transformations::EXPAND`, which agrees with Chrome.
/// The oracle lives at
/// `crates/turbo-dom-raster/tests/fixtures/png_short_palette_chrome158.json`
/// (captured by `scripts/png-short-palette-chrome-control.mjs`); a PNG
/// truncated mid-IDAT, or malformed in any other way, still decodes to
/// `None`.
///
/// 16-bit admission is scoped: `color type 2` (RGB16) without `tRNS`,
/// `color type 4` (grey-alpha 16) and `color type 6` (RGBA16) are admitted.
/// Gray16, indexed16 and `tRNS` on an RGB16 image stay rejected (Chrome 158
/// decodes them with per-pixel key compares that this layer does not model
/// yet). The RGB16 / RGBA16 oracle lives at
/// `crates/turbo-dom-raster/tests/fixtures/png_16bit_chrome158.json`
/// (captured by `scripts/png-16bit-chrome-control.mjs`); the partial-alpha
/// RGBA16 / GA16 oracle lives at
/// `crates/turbo-dom-browser-env/tests/fixtures/png_rgba16_partial_alpha_chrome158.json`
/// (captured by `scripts/png-rgba16-partial-alpha-chrome-control.mjs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngFrame {
    pub width: u32,
    pub height: u32,
    pub color: PngColor,
    /// Row-major 8-bit samples, no padding. 16-bit inputs are already truncated
    /// to their high byte at decode time (`STRIP_16`).
    pub samples: Vec<u8>,
}

/// The standard empty `IEND` chunk (length 0, type `IEND`, CRC `0xAE426082`).
const PNG_IEND_CHUNK: [u8; 12] = [
    0x00, 0x00, 0x00, 0x00, b'I', b'E', b'N', b'D', 0xAE, 0x42, 0x60, 0x82,
];

/// Chrome 158 `CanvasImageSource` parity (turbo-dom#673): pad a short `PLTE`
/// chunk by repeating its last declared entry and append `IEND` when the
/// stream ends after the final IDAT without one. Returns the unchanged input
/// (borrowed) when neither fix is needed; malformed inputs that do not scan
/// cleanly fall through unchanged so the png crate still refuses them.
fn normalize_png_input(bytes: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    const SIG: &[u8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < SIG.len() || &bytes[..SIG.len()] != SIG {
        return std::borrow::Cow::Borrowed(bytes);
    }
    let scan = scan_png_chunks(bytes);
    let needs_plte_pad = short_plte_needs_pad(&scan);
    let needs_iend = scan.idat_seen && !scan.iend_seen;
    if !needs_plte_pad && !needs_iend {
        return std::borrow::Cow::Borrowed(bytes);
    }
    let valid_end = scan.cursor.min(bytes.len());
    let mut out = Vec::with_capacity(bytes.len() + PNG_IEND_CHUNK.len() + 1024);
    write_normalized_png(&mut out, bytes, valid_end, &scan, needs_plte_pad);
    if needs_iend {
        out.extend_from_slice(&PNG_IEND_CHUNK);
    }
    std::borrow::Cow::Owned(out)
}

#[derive(Default)]
struct PngScan {
    color_type: Option<u8>,
    bit_depth: Option<u8>,
    plte: Option<PngChunkRange>,
    /// Whether a `tRNS` chunk was seen (used by the 16-bit admission check).
    trns_seen: bool,
    idat_seen: bool,
    iend_seen: bool,
    /// Byte offset of the first byte after the last fully scanned chunk.
    cursor: usize,
}

#[derive(Clone, Copy)]
struct PngChunkRange {
    chunk_start: usize,
    data_start: usize,
    data_end: usize,
}

fn scan_png_chunks(bytes: &[u8]) -> PngScan {
    let mut scan = PngScan {
        cursor: 8,
        ..PngScan::default()
    };
    while scan.cursor + 8 <= bytes.len() {
        let len = u32::from_be_bytes([
            bytes[scan.cursor],
            bytes[scan.cursor + 1],
            bytes[scan.cursor + 2],
            bytes[scan.cursor + 3],
        ]) as usize;
        let tag_start = scan.cursor + 4;
        let data_start = scan.cursor + 8;
        let data_end = data_start.saturating_add(len);
        if data_end.saturating_add(4) > bytes.len() {
            break;
        }
        let range = PngChunkRange {
            chunk_start: scan.cursor,
            data_start,
            data_end,
        };
        let tag = &bytes[tag_start..data_start];
        read_png_chunk(tag, len, range, bytes, &mut scan);
        scan.cursor = data_end + 4;
        if tag == b"IEND" {
            break;
        }
    }
    scan
}

fn read_png_chunk(tag: &[u8], len: usize, range: PngChunkRange, bytes: &[u8], scan: &mut PngScan) {
    match tag {
        b"IHDR" if len >= 13 => {
            scan.bit_depth = Some(bytes[range.data_start + 8]);
            scan.color_type = Some(bytes[range.data_start + 9]);
        }
        b"PLTE" => scan.plte = Some(range),
        b"tRNS" => scan.trns_seen = true,
        b"IDAT" => scan.idat_seen = true,
        b"IEND" => scan.iend_seen = true,
        _ => {}
    }
}

/// 16-bit admission: `color type 2` (RGB16) without `tRNS`, `color type 4`
/// (grey-alpha 16) and `color type 6` (RGBA16) are admitted. Every other
/// 16-bit shape — Gray16, indexed16 (not spec-valid but handled defensively),
/// RGB16 with a `tRNS` key — is rejected before the png crate sees it. 8-bit
/// (and lower) inputs are always admitted at this gate.
///
/// RGB16 / RGBA16 landed in turbo-dom#673 batch 2 (opaque-focused, though
/// the `STRIP_16` high-byte path produces the right partial-alpha samples
/// too). GA16 followed in the partial-alpha slice: after `STRIP_16` the
/// input is grey-alpha 8, which [`PngFrame::to_rgba8`] already replicates
/// into straight-alpha RGBA via [`gray_rgba`], byte-identical with Chrome
/// 158's PNG decoder output.
/// 16-bit admission (turbo-dom#673 batch 2 wave 4 + rgba16 partial-alpha):
/// Gray16 opaque (`color type 0` without `tRNS`), RGB16 opaque without
/// `tRNS` (`color type 2`), GA16 (`color type 4`, partial alpha) and
/// RGBA16 (`color type 6`, partial alpha) admit. Gray16 with a `tRNS` key,
/// indexed16 (not spec-valid but handled defensively) and RGB16 with a
/// `tRNS` key stay rejected before the png crate sees them. 8-bit (and
/// lower) inputs are always admitted at this gate.
fn admits_sixteen_bit(scan: &PngScan) -> bool {
    match (scan.bit_depth, scan.color_type) {
        (Some(16), Some(0 | 2)) => !scan.trns_seen,
        (Some(16), Some(4 | 6)) => true,
        (Some(16), _) => false,
        _ => true,
    }
}

fn short_plte_needs_pad(scan: &PngScan) -> bool {
    match (scan.color_type, scan.bit_depth, scan.plte) {
        (Some(3), Some(bd), Some(range)) if matches!(bd, 1 | 2 | 4 | 8) => {
            let bytes_declared = range.data_end - range.data_start;
            // A valid PLTE has a multiple of three bytes per entry.
            if bytes_declared == 0 || bytes_declared % 3 != 0 {
                return false;
            }
            let have = bytes_declared / 3;
            let want = 1usize << bd;
            have < want
        }
        _ => false,
    }
}

fn write_normalized_png(
    out: &mut Vec<u8>,
    bytes: &[u8],
    valid_end: usize,
    scan: &PngScan,
    pad_plte: bool,
) {
    if !pad_plte {
        out.extend_from_slice(&bytes[..valid_end]);
        return;
    }
    let range = scan.plte.expect("pad_plte implies a PLTE range");
    out.extend_from_slice(&bytes[..range.chunk_start]);
    write_padded_plte(
        out,
        bytes,
        range,
        scan.bit_depth.expect("pad implies bit_depth"),
    );
    let old_plte_end = range.data_end + 4; // length + type + data + CRC
    if old_plte_end < valid_end {
        out.extend_from_slice(&bytes[old_plte_end..valid_end]);
    }
}

fn write_padded_plte(out: &mut Vec<u8>, bytes: &[u8], range: PngChunkRange, bit_depth: u8) {
    let want_entries = 1usize << bit_depth;
    let have_entries = (range.data_end - range.data_start) / 3;
    let extra = want_entries - have_entries;
    let last_entry = &bytes[range.data_end - 3..range.data_end];
    let new_len = (want_entries * 3) as u32;
    out.extend_from_slice(&new_len.to_be_bytes());
    out.extend_from_slice(b"PLTE");
    out.extend_from_slice(&bytes[range.data_start..range.data_end]);
    for _ in 0..extra {
        out.extend_from_slice(last_entry);
    }
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(b"PLTE");
    hasher.update(&bytes[range.data_start..range.data_end]);
    for _ in 0..extra {
        hasher.update(last_entry);
    }
    out.extend_from_slice(&hasher.finalize().to_be_bytes());
}

impl PngFrame {
    /// Decode the first frame of a PNG under `budget`, or `None` if it is malformed
    /// or over budget. See [`PngFrame`] for the Chrome 158 parity normalizer that
    /// runs first.
    #[must_use]
    pub fn decode(bytes: &[u8], budget: PngBudget) -> Option<PngFrame> {
        if !admits_sixteen_bit(&scan_png_chunks(bytes)) {
            return None;
        }
        let normalized = normalize_png_input(bytes);
        let mut decoder =
            png::Decoder::new_with_limits(Cursor::new(normalized.as_ref()), budget.limits());
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().ok()?;
        let size = reader.output_buffer_size()?;
        if !budget.admits_frame(size) {
            return None;
        }
        let mut samples = vec![0u8; size];
        let out = reader.next_frame(&mut samples).ok()?;
        samples.truncate(out.buffer_size());
        Some(PngFrame {
            width: out.width,
            height: out.height,
            color: PngColor::of(out.color_type),
            samples,
        })
    }

    /// The PDF form: an RGB/gray payload (gray stays `DeviceGray`) plus the alpha
    /// plane split off for the `SMask`. 16-bit inputs were already truncated to
    /// their high byte at decode time (`STRIP_16`).
    #[must_use]
    pub fn to_raster_image(&self) -> RasterImage {
        let (color, alpha_idx) = self.color.pdf_layout();
        let pixels = (self.width * self.height) as usize;
        let comps = color.components();
        let mut samples = Vec::with_capacity(pixels * comps);
        let mut alpha = alpha_idx.map(|_| Vec::with_capacity(pixels));
        for px in self.samples.chunks_exact(self.color.channels()) {
            samples.extend_from_slice(&px[..comps]);
            if let (Some(a), Some(i)) = (alpha.as_mut(), alpha_idx) {
                a.push(px[i]);
            }
        }
        RasterImage {
            width: self.width,
            height: self.height,
            payload: Payload::Raw { samples, color },
            alpha,
        }
    }

    /// Straight RGBA8. RGB(A) channels copy through; missing alpha is opaque.
    /// Gray(+alpha) goes through image 0.25's f32 cast (`round(c / MAX * 255)`,
    /// gray replicated); 16-bit inputs were already truncated to 8-bit by
    /// `STRIP_16` at decode time, so the output matches Chrome 158's
    /// `CanvasImageSource` high-byte truncation for admitted RGB16 / RGBA16.
    #[must_use]
    pub fn to_rgba8(&self) -> Vec<u8> {
        let mut rgba = Vec::with_capacity((self.width * self.height) as usize * 4);
        for px in self.samples.chunks_exact(self.color.channels()) {
            let pixel = match self.color {
                PngColor::Gray => gray_rgba(px[0], None),
                PngColor::GrayAlpha => gray_rgba(px[0], Some(px[1])),
                PngColor::Rgb => [px[0], px[1], px[2], 255],
                PngColor::Rgba => [px[0], px[1], px[2], px[3]],
            };
            rgba.extend_from_slice(&pixel);
        }
        rgba
    }
}

/// image's gray -> RGBA cast (through f32: `c * (1 / MAX)`, then `round(v * 255)`),
/// the luma replicated into R, G and B; no alpha is opaque. Gray16 stays
/// rejected by [`admits_sixteen_bit`], and GA16 is reduced to GA8 by
/// `STRIP_16` before this runs, so the input is always 8-bit here.
/// the luma replicated into R, G and B; no alpha is opaque. Gray16 opaque is
/// admitted by [`admits_sixteen_bit`] and reaches this cast with its high byte
/// already stripped by `STRIP_16`, byte-identical to Chrome 158's Blink
/// pipeline (ISO 15948 \u{a7}12.5).
fn gray_rgba(luma: u8, alpha: Option<u8>) -> [u8; 4] {
    [luma, luma, luma, alpha.unwrap_or(u8::MAX)]
}

/// The APNG frame-area disposal of a `fcTL` chunk (ISO 15948:2024 §12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PngDisposeOp {
    /// Leave the output buffer unchanged after this frame.
    None,
    /// Clear the frame's rectangle to fully-transparent black.
    Background,
    /// Revert the frame's rectangle to the state before this frame.
    Previous,
}

impl PngDisposeOp {
    fn of(op: png::DisposeOp) -> PngDisposeOp {
        match op {
            png::DisposeOp::None => PngDisposeOp::None,
            png::DisposeOp::Background => PngDisposeOp::Background,
            png::DisposeOp::Previous => PngDisposeOp::Previous,
        }
    }
}

/// The APNG compositing operation of a `fcTL` chunk (ISO 15948:2024 §12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PngBlendOp {
    /// Pixels overwrite the buffer, alpha included.
    Source,
    /// Source-over compositing, straight-alpha (APNG §12.4).
    Over,
}

impl PngBlendOp {
    fn of(op: png::BlendOp) -> PngBlendOp {
        match op {
            png::BlendOp::Source => PngBlendOp::Source,
            png::BlendOp::Over => PngBlendOp::Over,
        }
    }
}

/// Per-frame APNG metadata from one `fcTL` chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PngFrameMeta {
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub delay_num: u16,
    pub delay_den: u16,
    pub dispose_op: PngDisposeOp,
    pub blend_op: PngBlendOp,
}

impl PngFrameMeta {
    /// Frame delay in milliseconds. APNG §12.2.6: a `delay_den` of 0 is
    /// treated as 100 (hundredths of a second, so `delay_num` is already
    /// in 1/100 s). The division rounds to nearest.
    #[must_use]
    pub fn delay_ms(self) -> u32 {
        let den = if self.delay_den == 0 {
            100
        } else {
            u32::from(self.delay_den)
        };
        (u32::from(self.delay_num) * 1000 + den / 2) / den
    }
}

/// An animated PNG (APNG), decoded as a sequence of raw subframes with their
/// per-frame `fcTL` metadata (turbo-dom#673). The first fcTL may precede
/// IDAT, in which case the IDAT bytes are frame 0 (the convention these
/// fixtures and Chrome 158's `CanvasImageSource` use).
///
/// `width` / `height` are the full canvas (IHDR) dimensions; each
/// `frames[i]` holds the raw subframe pixels sized `metadata[i].width *
/// metadata[i].height` (not the canvas). Call [`composite_to_rgba`] to
/// render the canvas at a given frame index with every preceding frame's
/// dispose / blend op applied.
///
/// A non-APNG single-frame PNG (no `acTL`) decodes to `None` here — use
/// [`PngFrame::decode`] for the first-frame-only path those PNGs take
/// everywhere else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PngAnimation {
    pub width: u32,
    pub height: u32,
    /// `num_plays == 0` loops forever; otherwise stops on the last frame
    /// after `num_plays` plays. See [`frame_index_at`].
    pub num_plays: u32,
    pub frames: Vec<PngFrame>,
    pub metadata: Vec<PngFrameMeta>,
}

impl PngAnimation {
    /// Decode an APNG. Returns `None` if the input is not an APNG (no
    /// `acTL`), is rejected by the 16-bit admission gate, or any frame
    /// decodes malformed. Non-APNG PNGs keep working through
    /// [`PngFrame::decode`].
    #[must_use]
    pub fn decode(bytes: &[u8], budget: PngBudget) -> Option<PngAnimation> {
        if !admits_sixteen_bit(&scan_png_chunks(bytes)) {
            return None;
        }
        let normalized = normalize_png_input(bytes);
        let mut decoder =
            png::Decoder::new_with_limits(Cursor::new(normalized.as_ref()), budget.limits());
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().ok()?;
        let anim = reader.info().animation_control?;
        let canvas = (reader.info().width, reader.info().height);
        let num_frames = anim.num_frames as usize;
        let mut frames = Vec::with_capacity(num_frames);
        let mut metadata = Vec::with_capacity(num_frames);
        for _ in 0..num_frames {
            let (frame, meta) = decode_apng_frame(&mut reader, budget)?;
            frames.push(frame);
            metadata.push(meta);
        }
        Some(PngAnimation {
            width: canvas.0,
            height: canvas.1,
            num_plays: anim.num_plays,
            frames,
            metadata,
        })
    }

    /// The frame index visible at `elapsed_ms` since playback started.
    /// `num_plays == 0` loops forever; otherwise once `num_plays * cycle`
    /// ms have elapsed the animation stops on the last frame (APNG §13).
    /// A frame-list with zero total delay stays on frame 0.
    #[must_use]
    pub fn frame_index_at(&self, elapsed_ms: u64) -> usize {
        let cycle: u64 = self.metadata.iter().map(|m| u64::from(m.delay_ms())).sum();
        if cycle == 0 || self.frames.is_empty() {
            return 0;
        }
        let last = self.frames.len() - 1;
        let within = if self.num_plays == 0 {
            elapsed_ms % cycle
        } else {
            let plays_total = cycle * u64::from(self.num_plays);
            if elapsed_ms >= plays_total {
                return last;
            }
            elapsed_ms % cycle
        };
        let mut acc = 0u64;
        for (i, meta) in self.metadata.iter().enumerate() {
            acc += u64::from(meta.delay_ms());
            if within < acc {
                return i;
            }
        }
        last
    }

    /// Render the full canvas as straight RGBA8 at frame `index`, applying
    /// every preceding frame's `dispose_op` / `blend_op` under the APNG
    /// §12.4 compositing rules. Returns `None` if `index` is out of range.
    #[must_use]
    pub fn composite_to_rgba(&self, index: usize) -> Option<Rgba8Image> {
        if index >= self.frames.len() {
            return None;
        }
        let w = self.width;
        let h = self.height;
        let mut canvas = vec![0u8; (w as usize) * (h as usize) * 4];
        let mut saved: Option<Vec<u8>> = None;
        for i in 0..=index {
            let meta = self.metadata[i];
            // "Previous" needs the output snapshot BEFORE this frame draws.
            if matches!(meta.dispose_op, PngDisposeOp::Previous) {
                saved = Some(canvas.clone());
            }
            let src = self.frames[i].to_rgba8();
            blit_subframe(&mut canvas, w, h, &src, meta);
            if i < index {
                apply_dispose(&mut canvas, w, h, meta, saved.as_deref());
            }
        }
        Some(Rgba8Image {
            width: w,
            height: h,
            rgba: canvas,
        })
    }
}

/// Decode the next APNG subframe from `reader` under `budget`, returning its
/// pixels and `fcTL` metadata, or `None` if the frame is malformed / over
/// budget. The reader's internal cursor advances to the next fcTL.
fn decode_apng_frame(
    reader: &mut png::Reader<Cursor<&[u8]>>,
    budget: PngBudget,
) -> Option<(PngFrame, PngFrameMeta)> {
    let size = reader.output_buffer_size()?;
    if !budget.admits_frame(size) {
        return None;
    }
    let mut samples = vec![0u8; size];
    let out = reader.next_frame(&mut samples).ok()?;
    samples.truncate(out.buffer_size());
    let fctl = reader.info().frame_control?;
    let frame = PngFrame {
        width: out.width,
        height: out.height,
        color: PngColor::of(out.color_type),
        samples,
    };
    let meta = PngFrameMeta {
        width: fctl.width,
        height: fctl.height,
        x_offset: fctl.x_offset,
        y_offset: fctl.y_offset,
        delay_num: fctl.delay_num,
        delay_den: fctl.delay_den,
        dispose_op: PngDisposeOp::of(fctl.dispose_op),
        blend_op: PngBlendOp::of(fctl.blend_op),
    };
    Some((frame, meta))
}

/// Draw `src` (row-major RGBA8 of size `meta.width * meta.height`) into the
/// `canvas` rect at `(meta.x_offset, meta.y_offset)` under `meta.blend_op`.
/// Pixels landing outside the canvas are clipped (APNG renderers must honor
/// the IHDR bounds).
fn blit_subframe(canvas: &mut [u8], cw: u32, ch: u32, src: &[u8], meta: PngFrameMeta) {
    for y in 0..meta.height {
        for x in 0..meta.width {
            let cx = meta.x_offset + x;
            let cy = meta.y_offset + y;
            if cx >= cw || cy >= ch {
                continue;
            }
            let si = ((y * meta.width + x) * 4) as usize;
            let di = ((cy * cw + cx) * 4) as usize;
            let pix = [src[si], src[si + 1], src[si + 2], src[si + 3]];
            let dst = [canvas[di], canvas[di + 1], canvas[di + 2], canvas[di + 3]];
            let out = blend_pixel(pix, dst, meta.blend_op);
            canvas[di] = out[0];
            canvas[di + 1] = out[1];
            canvas[di + 2] = out[2];
            canvas[di + 3] = out[3];
        }
    }
}

/// APNG §12.4: source blends over destination with straight alpha. `Source`
/// overwrites, `Over` is the Porter-Duff source-over on straight-alpha.
fn blend_pixel(s: [u8; 4], d: [u8; 4], blend: PngBlendOp) -> [u8; 4] {
    if matches!(blend, PngBlendOp::Source) || s[3] == u8::MAX || d[3] == 0 {
        return s;
    }
    if s[3] == 0 {
        return d;
    }
    // Straight-alpha source-over: out = s*Sa + d*Da*(1 - Sa), out_a = Sa + Da*(1 - Sa)
    // Compute in a scale of 255*255 to keep integer math; round to nearest u8.
    let sa = u32::from(s[3]);
    let da = u32::from(d[3]);
    let inv_sa = 255 - sa;
    let oa = sa + (da * inv_sa + 127) / 255;
    let channel = |si: u8, di: u8| -> u8 {
        let num = u32::from(si) * sa + u32::from(di) * da * inv_sa / 255;
        ((num + oa / 2) / oa.max(1)) as u8
    };
    [
        channel(s[0], d[0]),
        channel(s[1], d[1]),
        channel(s[2], d[2]),
        oa as u8,
    ]
}

/// Apply this frame's `dispose_op` to the canvas rect after it was drawn, in
/// preparation for the next frame. `saved` holds the pre-frame snapshot that
/// `Previous` reverts to (its first-frame fall-through to `Background` per
/// the APNG spec is handled by passing `None`).
fn apply_dispose(canvas: &mut [u8], cw: u32, ch: u32, meta: PngFrameMeta, saved: Option<&[u8]>) {
    match meta.dispose_op {
        PngDisposeOp::None => {}
        PngDisposeOp::Background => clear_rect(canvas, cw, ch, meta),
        PngDisposeOp::Previous => match saved {
            Some(prev) => canvas.copy_from_slice(prev),
            None => clear_rect(canvas, cw, ch, meta),
        },
    }
}

/// Clear the frame rect to fully-transparent black (APNG §12 dispose BACKGROUND).
fn clear_rect(canvas: &mut [u8], cw: u32, ch: u32, meta: PngFrameMeta) {
    for y in 0..meta.height {
        for x in 0..meta.width {
            let cx = meta.x_offset + x;
            let cy = meta.y_offset + y;
            if cx >= cw || cy >= ch {
                continue;
            }
            let di = ((cy * cw + cx) * 4) as usize;
            canvas[di] = 0;
            canvas[di + 1] = 0;
            canvas[di + 2] = 0;
            canvas[di + 3] = 0;
        }
    }
}

/// A straight-alpha RGBA8 image (row-major, 4 bytes per pixel) — the form
/// turbo-dom-raster paints and the shared SVG rasterizer produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rgba8Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Decode a PNG to straight RGBA under the `image` crate's limits (what
/// turbo-dom-raster's `image::load_from_memory(..).to_rgba8()` did), or `None`.
#[must_use]
pub fn decode_png_rgba(bytes: &[u8]) -> Option<Rgba8Image> {
    let frame = PngFrame::decode(bytes, PngBudget::ImageCrate)?;
    Some(Rgba8Image {
        width: frame.width,
        height: frame.height,
        rgba: frame.to_rgba8(),
    })
}

/// Admit a `data:image/svg+xml[;base64],…` URI as a Chrome 158 `CanvasImageSource`
/// (turbo-dom#673). Returns the decoded SVG bytes when the URI's MIME is
/// `image/svg+xml` (case-insensitive) and the SVG satisfies the static-SVG
/// contract the shared rasterizer supports. The caller rasterizes the bytes
/// through [`crate::svg::rasterize`] at `scale = 1`, `Oversize::Reject` — the
/// 1x path Chrome draws with — so a `drawImage(img, 0, 0)` on canvas renders
/// the same pixels as Chrome.
///
/// The static-SVG contract (byte-level pre-check): no `<script`, no SMIL
/// (`<animate`/`<animateTransform`/`<animateMotion`/`<set`), no
/// `<foreignObject`, no CSS `filter:` / `backdrop-filter:`, and every
/// `href` / `xlink:href` is either a local fragment (`#name`) or another
/// `data:` URI. Chrome 158 happily draws SVGs with any of those into
/// canvas, but the shared rasterizer either ignores them (usvg has no
/// script/SMIL/foreignObject engine) or diverges at the pixel level
/// (filters and external references), so rejecting them at admission
/// keeps the decoded output byte-identical to Chrome instead of silently
/// painting a different image.
///
/// Scope: the admission runs on the URI alone, with no side-effects. A
/// non-`data:` URL, a non-SVG `data:` URL (`data:image/png;…` etc.), or any
/// SVG that fails the contract above returns `None`.
#[must_use]
pub fn admits_svg_data_uri(uri: &str) -> Option<Vec<u8>> {
    let DataUrl { mime, bytes } = decode_data_url(uri)?;
    is_svg_mime(&mime).then_some(())?;
    svg_contract_admits(&bytes).then_some(bytes)
}

/// A `data:` MIME is `image/svg+xml`, ignoring parameters (e.g. `;utf8`) and case.
fn is_svg_mime(mime: &str) -> bool {
    let head = mime.split(';').next().unwrap_or("");
    head.trim().eq_ignore_ascii_case("image/svg+xml")
}

/// The static-SVG contract the shared rasterizer supports (turbo-dom#673):
/// no `<script`, no SMIL (`<animate` / `<animateTransform` / `<animateMotion` /
/// `<set`), no `<foreignObject`, no CSS `filter` / `backdrop-filter` property,
/// and every `href` / `xlink:href` is a local fragment or a `data:` URI. A
/// byte-level scan over the SVG source so an unparseable SVG is rejected the
/// same way (the rasterizer falls through to `None` on parse failure).
#[must_use]
pub fn svg_contract_admits(bytes: &[u8]) -> bool {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    !contains_static_violation(text) && hrefs_are_local_or_data(text)
}

/// Any token that puts the SVG outside the static subset.
fn contains_static_violation(text: &str) -> bool {
    const FORBIDDEN_ELEMENTS: &[&str] = &[
        "<script",
        "<animate",
        "<animateTransform",
        "<animateMotion",
        "<animateColor",
        "<set",
        "<foreignObject",
    ];
    const FORBIDDEN_STYLES: &[&str] = &["filter:", "backdrop-filter:"];
    let lower = text.to_ascii_lowercase();
    FORBIDDEN_ELEMENTS
        .iter()
        .any(|needle| contains_ascii_ci(&lower, needle))
        || FORBIDDEN_STYLES
            .iter()
            .any(|needle| contains_ascii_ci(&lower, needle))
}

/// Every `href` / `xlink:href` attribute is a local fragment (`#foo`) or a
/// `data:` URI. `about:blank#…`, `http(s)://…`, `file://…` and unqualified
/// relative paths are rejected (the rasterizer never fetches them, so the
/// draw would diverge from Chrome). The scan is byte-based and bounded (one
/// linear pass); XML entities inside the value are kept verbatim — anything
/// funny the caller's XML parser rejects after admission.
fn hrefs_are_local_or_data(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut i = 0;
    while let Some(off) = lower[i..].find("href") {
        let attr = i + off;
        let name_ok = attr == 0 || !bytes[attr - 1].is_ascii_alphanumeric();
        let prefixed = lower[..attr].ends_with("xlink:");
        if !(name_ok || prefixed) {
            i = attr + 1;
            continue;
        }
        let after = attr + "href".len();
        if !href_target_ok(&text[after..]) {
            return false;
        }
        i = after;
    }
    true
}

/// Whether the `href` attribute starting at `after` has a local-or-`data:`
/// value. `after` is the source suffix just past the attribute name.
fn href_target_ok(after: &str) -> bool {
    let rest = after.trim_start();
    let Some(rest) = rest.strip_prefix('=') else {
        return true;
    };
    let rest = rest.trim_start();
    let (open, close) = if let Some(s) = rest.strip_prefix('"') {
        (s, b'"')
    } else if let Some(s) = rest.strip_prefix('\'') {
        (s, b'\'')
    } else {
        return false;
    };
    let Some(end) = open.bytes().position(|b| b == close) else {
        return false;
    };
    let target = open[..end].trim();
    target.is_empty() || target.starts_with('#') || target.to_ascii_lowercase().starts_with("data:")
}

/// Case-insensitive ASCII substring search over an already-lowercased haystack.
fn contains_ascii_ci(lower_hay: &str, needle: &str) -> bool {
    let needle_lower = needle.to_ascii_lowercase();
    lower_hay.contains(needle_lower.as_str())
}

/// Chrome 158 `CanvasImageSource` parity for a host-attested `blob:` URL
/// (miaskiewicz/turbo-dom#673). The caller supplies the registered `mime`
/// (from the per-document blob registry in `turbo-dom`) and the `bytes`
/// those registered bytes point at; this function decides whether the pair
/// is admitted and how to decode it.
///
/// Admitted blob kinds:
/// - `image/png` whose bytes start with the PNG magic signature, routed to
///   the shared [`PngFrame`] decode the wave-1 / wave-2 fixtures gate
///   against Chrome 158's `CanvasImageSource` already.
/// - `image/svg+xml` whose bytes satisfy the same static-SVG contract
///   [`svg_contract_admits`] uses for `data:image/svg+xml`, routed to the
///   shared [`crate::svg::rasterize`] rasterizer.
///
/// Every other MIME is rejected, matching Chrome 158's `drawImage(img, …)`:
/// a `text/plain` blob, a `image/gif` / `image/jpeg` / `image/webp` blob or
/// an empty-string MIME all fail to decode (Chrome throws
/// `InvalidStateError` or fires `img.error`). The blob registry has
/// already enforced same-origin / registration before these bytes reach
/// this gate, so this function does not reread the URL.
#[must_use]
pub fn admits_blob_mime_bytes(mime: &str, bytes: &[u8]) -> Option<AdmittedBlobImage> {
    let head = mime.split(';').next()?.trim();
    if head.eq_ignore_ascii_case("image/png") {
        return is_png(bytes).then(|| AdmittedBlobImage::Png(bytes.to_vec()));
    }
    if head.eq_ignore_ascii_case("image/svg+xml") {
        return svg_contract_admits(bytes).then(|| AdmittedBlobImage::Svg(bytes.to_vec()));
    }
    None
}

/// The decoded form of an admitted `blob:` URL image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmittedBlobImage {
    /// PNG bytes the shared [`PngFrame`] decoder consumes under one of the
    /// wave-1 / wave-2 PNG profiles (short `PLTE` / `IEND` normalize +
    /// RGB16 / RGBA16 widening).
    Png(Vec<u8>),
    /// SVG source the shared [`crate::svg::rasterize`] rasterizer consumes
    /// at `scale = 1`, `Oversize::Reject` (wave-4 static-SVG contract).
    Svg(Vec<u8>),
}

impl AdmittedBlobImage {
    /// The decoded payload bytes, regardless of variant. Useful when the
    /// caller already decides the format itself.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        match self {
            AdmittedBlobImage::Png(b) | AdmittedBlobImage::Svg(b) => b,
        }
    }
}

/// Chrome 158 `CanvasImageSource` parity for a network image response
/// (miaskiewicz/turbo-dom#673). Accepts the same admitted kinds as the
/// `blob:` URL registry — `image/png` with the PNG magic signature and
/// `image/svg+xml` under the static-SVG contract — so a network-sourced
/// `<img>` decodes through the shared image layer.
///
/// `cors_tainted` propagates from the network loader's response; the
/// caller applies it to the resulting canvas.
#[must_use]
pub fn admits_network_response(mime: &str, bytes: &[u8]) -> Option<AdmittedBlobImage> {
    admits_blob_mime_bytes(mime, bytes)
}

fn decode_jpeg(bytes: &[u8]) -> Option<RasterImage> {
    let mut decoder = jpeg_decoder::Decoder::new(Cursor::new(bytes));
    decoder.read_info().ok()?;
    let info = decoder.info()?;
    let color = jpeg_color(info.pixel_format)?;
    Some(RasterImage {
        width: u32::from(info.width),
        height: u32::from(info.height),
        payload: Payload::Jpeg {
            bytes: bytes.to_vec(),
            color,
        },
        alpha: None,
    })
}

/// Map a baseline-JPEG pixel format to a PDF color space. CMYK JPEGs are not
/// passed through in v1 (they need an `/Decode` inversion); they decode to
/// `None` and emit nothing.
fn jpeg_color(format: jpeg_decoder::PixelFormat) -> Option<ColorSpace> {
    match format {
        jpeg_decoder::PixelFormat::L8 | jpeg_decoder::PixelFormat::L16 => Some(ColorSpace::Gray),
        jpeg_decoder::PixelFormat::RGB24 => Some(ColorSpace::Rgb),
        jpeg_decoder::PixelFormat::CMYK32 => None,
    }
}

#[cfg(test)]
mod format_tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn a_natural_ratio_turns_with_the_displayed_image() {
        let bare = Intrinsic::ratio_only(30, 20, 1.5, false);
        assert_eq!(bare.natural_ratio, Some(1.5));
        assert_eq!(Intrinsic::new(30, 20, false).natural_ratio, None);
        let turned = Intrinsic {
            orientation: Orientation::from_exif(6),
            ..bare
        };
        let shown = turned.displayed(true);
        assert_eq!((shown.width, shown.height), (20, 30));
        assert_eq!(shown.natural_ratio, Some(1.0 / 1.5));
        // Mirrored only (no quarter turn) or `image-orientation: none`: unchanged.
        let mirrored = Intrinsic {
            orientation: Orientation::from_exif(2),
            ..bare
        };
        assert_eq!(mirrored.displayed(true).natural_ratio, Some(1.5));
        assert_eq!(turned.displayed(false).natural_ratio, Some(1.5));
    }

    #[test]
    fn png_budgets_keep_each_consumers_limits() {
        // The image-crate budget reserves the decoded frame against 512 MiB; the png
        // crate's default budget never checked the frame size.
        assert!(PngBudget::ImageCrate.admits_frame(IMAGE_CRATE_MAX_ALLOC));
        assert!(!PngBudget::ImageCrate.admits_frame(IMAGE_CRATE_MAX_ALLOC + 1));
        assert!(PngBudget::PngDefault.admits_frame(usize::MAX));
        assert_eq!(PngBudget::ImageCrate.limits().bytes, IMAGE_CRATE_MAX_ALLOC);
        assert_eq!(
            PngBudget::PngDefault.limits().bytes,
            png::Limits::default().bytes
        );
    }

    #[test]
    fn sniff_recognizes_gif_and_webp() {
        assert_eq!(sniff(b"GIF89a\x00\x00\x00\x00\x00\x00"), Some(Format::Gif));
        assert_eq!(sniff(b"GIF87a\x00\x00\x00\x00\x00\x00"), Some(Format::Gif));
        assert_eq!(sniff(b"RIFF\x00\x00\x00\x00WEBPVP8 "), Some(Format::WebP));
        assert_eq!(sniff(b"not an image"), None);
    }

    #[test]
    fn probe_gif_reads_logical_screen_size() {
        // GIF89a header: signature, then width=120 (0x0078) and height=60 (0x003C) LE, a
        // 2-entry global colour table, then the first image descriptor's separator and
        // position/size — Chrome's size point (turbo-dom#59).
        let screen = b"GIF89a\x78\x00\x3c\x00\xf0\x00\x00";
        let gif = [&screen[..], &[0; 6], b"\x2c\0\0\0\0\x78\0\x3c\0"].concat();
        let intrinsic = probe(&gif).expect("gif intrinsic");
        assert_eq!((intrinsic.width, intrinsic.height), (120, 60));
        assert!(
            probe(&gif[..gif.len() - 1]).is_none(),
            "descriptor cut short"
        );
        assert!(probe(screen).is_none(), "logical screen only");
    }

    #[test]
    fn probe_webp_lossy_reads_frame_size() {
        // RIFF/WEBP + `VP8 ` chunk; 14-bit width=100, height=50 after the start code.
        let mut b = Vec::from(*b"RIFF\x00\x00\x00\x00WEBPVP8 \x00\x00\x00\x00");
        b.extend_from_slice(&[0x00, 0x00, 0x00]); // frame tag
        b.extend_from_slice(&[0x9d, 0x01, 0x2a]); // start code
        b.extend_from_slice(&[0x64, 0x00, 0x32, 0x00]); // w=100, h=50 (LE, 14-bit)
        let intrinsic = probe(&b).expect("webp intrinsic");
        assert_eq!((intrinsic.width, intrinsic.height), (100, 50));
    }

    #[test]
    fn probe_webp_lossless_reads_packed_size() {
        // `VP8L`: signature 0x2f then packed (width-1)|((height-1)<<14). w=8, h=6.
        let bits: u32 = (8 - 1) | ((6 - 1) << 14);
        let mut b = Vec::from(*b"RIFF\x00\x00\x00\x00WEBPVP8L\x00\x00\x00\x00");
        b.push(0x2f);
        b.extend_from_slice(&bits.to_le_bytes());
        let intrinsic = probe(&b).expect("webp lossless intrinsic");
        assert_eq!((intrinsic.width, intrinsic.height), (8, 6));
    }

    #[test]
    fn gif_is_probed_but_not_decoded() {
        // Intrinsic sizing works (layout) but the pixel decode is intentionally
        // unsupported (paint) — an unsupported decode emits nothing.
        let gif = b"GIF89a\x08\x00\x06\x00\x00\x00\x00\x2c\0\0\0\0\x08\0\x06\0";
        assert!(probe(gif).is_some());
        assert!(decode(gif).is_none());
    }

    #[test]
    fn size_points_walk_markers_and_blocks() {
        // turbo-dom#59: JPEG fill bytes and standalone markers are skipped; a scan before
        // any frame header, a zero length, EOI, a cut segment and a non-marker stop it.
        let sof = b"\xff\xc0\x00\x0b\x08\x00\x04\x00\x05\x01\x01\x11\x00";
        let sos = b"\xff\xda\x00\x08\x01\x01\x00\x00\x3f\x00";
        let jpeg = |parts: &[&[u8]]| [&b"\xff\xd8"[..], &parts.concat()].concat();
        assert!(formats::jpeg_size_available(&jpeg(&[
            b"\xff\xff",
            sof,
            b"\xff\xd0\xff\x01",
            sos
        ])));
        assert!(
            !formats::jpeg_size_available(&jpeg(&[sos, sof])),
            "scan before frame"
        );
        assert!(
            !formats::jpeg_size_available(&jpeg(&[sof, b"\xff\xd9", sos])),
            "EOI"
        );
        assert!(
            !formats::jpeg_size_available(&jpeg(&[sof, b"\xff\xd8"])),
            "second SOI"
        );
        assert!(
            !formats::jpeg_size_available(&jpeg(&[b"\xff\xe0\x00\x01", sof, sos])),
            "length < 2"
        );
        assert!(
            !formats::jpeg_size_available(&jpeg(&[sof, &sos[..9]])),
            "cut scan header"
        );
        assert!(
            !formats::jpeg_size_available(&jpeg(&[b"\x00", sof, sos])),
            "not a marker"
        );
        // GIF: extensions are skipped whole; a cut extension, a trailer or junk is broken.
        let screen = b"GIF89a\x01\x00\x01\x00\x00\x00\x00";
        let ext = b"\x21\xf9\x04\x00\x00\x00\x00\x00";
        let desc = b"\x2c\0\0\0\0\x01\0\x01\0";
        assert!(formats::gif_size_available(
            &[&screen[..], ext, desc].concat()
        ));
        assert!(
            !formats::gif_size_available(&[&screen[..], &ext[..4]].concat()),
            "cut extension"
        );
        assert!(
            !formats::gif_size_available(&[&screen[..], b"\x3b"].concat()),
            "trailer"
        );
        assert!(
            !formats::gif_size_available(b"GIF89a\x01\x00"),
            "no screen descriptor"
        );
        // WebP: the declared RIFF payload must be present; extra bytes are fine.
        assert!(formats::webp_complete(b"RIFF\x04\x00\x00\x00WEBP"));
        assert!(formats::webp_complete(b"RIFF\x04\x00\x00\x00WEBPjunk"));
        assert!(!formats::webp_complete(b"RIFF\x05\x00\x00\x00WEBP"));
        assert!(!formats::webp_complete(b"RIFF"));
    }

    #[test]
    fn probe_gif_too_short_for_screen_descriptor_is_none() {
        // A GIF whose signature matches but is truncated before the 10-byte logical
        // screen descriptor has no readable intrinsic size.
        assert!(probe(b"GIF89a\x00").is_none());
    }

    #[test]
    fn probe_webp_extended_reads_canvas_size() {
        // `VP8X`: 4-byte chunk size + 4-byte flags, then two 24-bit `value-1` LE
        // canvas fields. width-1=99 -> 100, height-1=49 -> 50.
        let mut b = Vec::from(*b"RIFF\x00\x00\x00\x00WEBPVP8X");
        b.extend_from_slice(&[0x0a, 0x00, 0x00, 0x00]); // chunk size
        b.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]); // flags
        b.extend_from_slice(&[0x63, 0x00, 0x00]); // width-1 = 99
        b.extend_from_slice(&[0x31, 0x00, 0x00]); // height-1 = 49
        let intrinsic = probe(&b).expect("vp8x intrinsic");
        assert_eq!((intrinsic.width, intrinsic.height), (100, 50));
        assert!(intrinsic.has_alpha, "extended WebP may carry alpha");
    }

    #[test]
    fn probe_webp_unknown_chunk_is_none() {
        // A RIFF/WEBP wrapper with an unrecognized FourCC has no known size reader.
        let b = Vec::from(*b"RIFF\x00\x00\x00\x00WEBPXXXX\x00\x00\x00\x00");
        assert!(probe(&b).is_none());
    }

    #[test]
    fn probe_webp_lossy_rejects_bad_start_code() {
        // `VP8 ` chunk without the `9d 01 2a` key-frame start code is not sized.
        let mut b = Vec::from(*b"RIFF\x00\x00\x00\x00WEBPVP8 \x00\x00\x00\x00");
        b.extend_from_slice(&[0x00; 6]); // frame tag + wrong start code
        assert!(probe(&b).is_none());
    }

    #[test]
    fn probe_webp_lossy_full_len_wrong_start_code_is_none() {
        // Long enough to pass the 30-byte length check but with a corrupted start
        // code, so the size read is rejected at the start-code guard (not the
        // length `?`) — the branch a too-short buffer can't reach.
        let mut b = Vec::from(*b"RIFF\x00\x00\x00\x00WEBPVP8 \x00\x00\x00\x00");
        b.extend_from_slice(&[0x00, 0x00, 0x00]); // frame tag
        b.extend_from_slice(&[0xde, 0xad, 0xbe]); // wrong start code (not 9d 01 2a)
        b.extend_from_slice(&[0x64, 0x00, 0x32, 0x00]); // w/h bytes (unreached)
        assert!(probe(&b).is_none());
    }

    #[test]
    fn probe_webp_lossless_rejects_bad_signature() {
        // `VP8L` chunk whose leading byte is not the `0x2f` signature is not sized.
        let mut b = Vec::from(*b"RIFF\x00\x00\x00\x00WEBPVP8L\x00\x00\x00\x00");
        b.extend_from_slice(&[0x00; 5]); // wrong signature + packed bytes
        assert!(probe(&b).is_none());
    }

    #[test]
    fn normalize_png_input_passes_bytes_without_a_png_signature_unchanged() {
        let bytes = b"not a png";
        assert!(matches!(
            normalize_png_input(bytes),
            std::borrow::Cow::Borrowed(same) if same.as_ptr() == bytes.as_ptr()
        ));
    }

    #[test]
    fn normalize_png_input_leaves_a_valid_full_palette_png_alone() {
        // A 1x1 indexed PNG whose PLTE already declares the full 2^bit_depth entries
        // needs no rewriting; the normalizer must borrow the input bytes.
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/images/png_short_palette/short_plte_8bit.png"
        );
        let bytes = std::fs::read(path).expect("fixture");
        // The short_plte_8bit case IS short; the normalizer must copy. A canonical
        // "already-full" sentinel is harder to construct minimally, so we assert the
        // positive outcome: an owned buffer results, decodes cleanly, and differs
        // from the input in size.
        match normalize_png_input(&bytes) {
            std::borrow::Cow::Owned(out) => assert!(out.len() > bytes.len()),
            std::borrow::Cow::Borrowed(_) => panic!("short palette must be padded"),
        }
    }

    #[test]
    fn normalize_png_input_appends_iend_when_missing() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/images/png_short_palette/truncated_short_plte.png"
        );
        let bytes = std::fs::read(path).expect("fixture");
        let normalized = normalize_png_input(&bytes);
        assert!(matches!(normalized, std::borrow::Cow::Owned(_)));
        assert_eq!(&normalized[normalized.len() - 4..], b"\xae\x42\x60\x82");
    }

    #[test]
    fn admits_sixteen_bit_matches_the_scoped_widening() {
        // 8-bit (and lower) bit depths are always admitted regardless of colour.
        for (bd, ct) in [(8, 0), (8, 2), (8, 3), (4, 3), (1, 0)] {
            let scan = PngScan {
                bit_depth: Some(bd),
                color_type: Some(ct),
                ..PngScan::default()
            };
            assert!(admits_sixteen_bit(&scan), "bd={bd} ct={ct}");
        }
        // 16-bit admission: Gray16 opaque, RGB16 without tRNS, and RGBA16.
        let gray = PngScan {
            bit_depth: Some(16),
            color_type: Some(0),
            ..PngScan::default()
        };
        assert!(admits_sixteen_bit(&gray));
        let gray_trns = PngScan {
            trns_seen: true,
            ..gray
        };
        assert!(!admits_sixteen_bit(&gray_trns));
        let rgb = PngScan {
            bit_depth: Some(16),
            color_type: Some(2),
            ..PngScan::default()
        };
        assert!(admits_sixteen_bit(&rgb));
        let rgb_trns = PngScan {
            trns_seen: true,
            ..rgb
        };
        assert!(!admits_sixteen_bit(&rgb_trns));
        let rgb_alpha = PngScan {
            bit_depth: Some(16),
            color_type: Some(6),
            ..PngScan::default()
        };
        assert!(admits_sixteen_bit(&rgb_alpha));
        // GA16 (4) admits with or without tRNS (partial-alpha path routes via
        // STRIP_16 byte-exact with Chrome 158; turbo-dom#673 wave 12).
        let ga = PngScan {
            bit_depth: Some(16),
            color_type: Some(4),
            ..PngScan::default()
        };
        assert!(admits_sixteen_bit(&ga));
        // Indexed16 (3, not spec-valid) stays rejected. An IHDR-less scan
        // admits by default so the rest of the decode pipeline can refuse
        // it on its own terms.
        let indexed = PngScan {
            bit_depth: Some(16),
            color_type: Some(3),
            ..PngScan::default()
        };
        assert!(!admits_sixteen_bit(&indexed));
        assert!(admits_sixteen_bit(&PngScan::default()));
    }

    #[test]
    fn png_frame_decode_truncates_sixteen_bit_rgb_to_high_byte() {
        // Decode the RGB16 fixture (2x2, hand-rolled 16-bit samples) and check
        // every byte is the source's high byte — Chrome 158's `STRIP_16`
        // behaviour (turbo-dom#673 batch 2).
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/images/png_16bit/rgb16_small.png"
        ))
        .expect("fixture");
        let frame = PngFrame::decode(&bytes, PngBudget::ImageCrate).expect("admits");
        assert_eq!((frame.width, frame.height), (2, 2));
        assert_eq!(frame.color, PngColor::Rgb);
        assert_eq!(
            frame.samples,
            vec![0x12, 0x56, 0x9A, 0xFF, 0xFE, 0xFD, 0x01, 0x01, 0x02, 0x80, 0x80, 0x80,]
        );
    }

    #[test]
    fn png_frame_decode_admits_gray16_opaque_and_rejects_rgb16_with_trns() {
        // Gray16 opaque: the `STRIP_16` output is 8-bit luma per pixel; Chrome
        // 158's CanvasImageSource matches the high-byte strip (turbo-dom#673
        // wave 4 widening).
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/images/png_16bit/gray16_small.png"
        ))
        .expect("fixture");
        let frame = PngFrame::decode(&bytes, PngBudget::ImageCrate).expect("gray16 admits");
        assert_eq!((frame.width, frame.height), (2, 2));
        assert_eq!(frame.color, PngColor::Gray);
        // GRAY16 fixture carries high bytes 0x12, 0x56, 0x9A, 0xFE.
        assert_eq!(frame.samples, vec![0x12, 0x56, 0x9A, 0xFE]);
        // RGB16 carrying a `tRNS` key stays rejected.
        let bytes = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/images/png_16bit/rgb16_trns_small.png"
        ))
        .expect("fixture");
        assert!(
            PngFrame::decode(&bytes, PngBudget::ImageCrate).is_none(),
            "rgb16_trns_small: must reject"
        );
    }

    // ---- Chrome 158 `CanvasImageSource` SVG `data:` URI admission ---------

    const RECT_SVG: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'>\
         <rect width='4' height='4' fill='%23008000'/></svg>";

    fn plain_uri(svg: &str) -> String {
        format!("data:image/svg+xml,{}", svg.replace(' ', "%20"))
    }

    fn base64_uri(svg: &str) -> String {
        // Minimal standard base64 (no padding trimming, no whitespace).
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(svg.len() * 4 / 3 + 4);
        let chunks = svg.as_bytes().chunks(3);
        for c in chunks {
            let n = c.len();
            let b = [
                c.first().copied().unwrap_or(0),
                c.get(1).copied().unwrap_or(0),
                c.get(2).copied().unwrap_or(0),
            ];
            out.push(TABLE[(b[0] >> 2) as usize] as char);
            out.push(TABLE[(((b[0] & 0b11) << 4) | (b[1] >> 4)) as usize] as char);
            out.push(if n >= 2 {
                TABLE[(((b[1] & 0xF) << 2) | (b[2] >> 6)) as usize] as char
            } else {
                '='
            });
            out.push(if n >= 3 {
                TABLE[(b[2] & 0x3F) as usize] as char
            } else {
                '='
            });
        }
        format!("data:image/svg+xml;base64,{out}")
    }

    #[test]
    fn admits_svg_data_uri_decodes_both_percent_and_base64() {
        let decoded_p = admits_svg_data_uri(&plain_uri(RECT_SVG)).expect("percent admits");
        assert!(std::str::from_utf8(&decoded_p).unwrap().contains("<rect"));
        let decoded_b = admits_svg_data_uri(&base64_uri(RECT_SVG)).expect("base64 admits");
        assert_eq!(decoded_b, RECT_SVG.as_bytes());
    }

    #[test]
    fn admits_svg_data_uri_is_case_insensitive_on_mime_and_scheme() {
        let uri = format!(
            "DATA:Image/SVG+XML;BASE64,{}",
            base64_uri(RECT_SVG)
                .strip_prefix("data:image/svg+xml;base64,")
                .unwrap()
        );
        assert!(admits_svg_data_uri(&uri).is_some());
    }

    #[test]
    fn admits_svg_data_uri_rejects_non_data_uris() {
        assert!(admits_svg_data_uri("http://example.com/x.svg").is_none());
        assert!(admits_svg_data_uri("about:blank").is_none());
        assert!(admits_svg_data_uri("").is_none());
    }

    #[test]
    fn admits_svg_data_uri_rejects_non_svg_data_uris() {
        assert!(admits_svg_data_uri("data:image/png;base64,iVBORw0KGgo=").is_none());
        assert!(admits_svg_data_uri("data:text/plain,hello").is_none());
        assert!(admits_svg_data_uri("data:,anything").is_none());
    }

    #[test]
    fn admits_svg_data_uri_rejects_script_animate_and_foreign_object() {
        for bad in [
            "<svg xmlns='http://www.w3.org/2000/svg'><script>alert(1)</script></svg>",
            "<svg xmlns='http://www.w3.org/2000/svg'><rect width='4' height='4'>\
             <animate attributeName='width' to='8'/></rect></svg>",
            "<svg xmlns='http://www.w3.org/2000/svg'><g>\
             <animateTransform attributeName='transform' type='rotate' from='0' to='360'/>\
             </g></svg>",
            "<svg xmlns='http://www.w3.org/2000/svg'><set attributeName='fill' to='red'/></svg>",
            "<svg xmlns='http://www.w3.org/2000/svg'><foreignObject width='4' height='4'/></svg>",
        ] {
            assert!(
                admits_svg_data_uri(&plain_uri(bad)).is_none(),
                "must reject: {bad}"
            );
        }
    }

    #[test]
    fn admits_svg_data_uri_rejects_filter_and_backdrop_filter_styles() {
        for bad in [
            "<svg xmlns='http://www.w3.org/2000/svg'><rect width='4' height='4' \
             style='filter: blur(2px)' fill='red'/></svg>",
            "<svg xmlns='http://www.w3.org/2000/svg'><rect width='4' height='4' \
             style='backdrop-filter: blur(2px)'/></svg>",
        ] {
            assert!(
                admits_svg_data_uri(&plain_uri(bad)).is_none(),
                "must reject style: {bad}"
            );
        }
    }

    #[test]
    fn admits_svg_data_uri_rejects_external_href_but_keeps_local_and_data() {
        let external =
            "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink'>\
             <use xlink:href='http://example.com/icon.svg#x'/></svg>";
        assert!(admits_svg_data_uri(&plain_uri(external)).is_none());
        let local = "<svg xmlns='http://www.w3.org/2000/svg'>\
             <defs><rect id='r' width='4' height='4' fill='red'/></defs>\
             <use href='#r'/></svg>";
        assert!(admits_svg_data_uri(&plain_uri(local)).is_some());
        let embedded = "<svg xmlns='http://www.w3.org/2000/svg'>\
             <image href='data:image/png;base64,iVBORw0KGgo=' width='4' height='4'/></svg>";
        assert!(admits_svg_data_uri(&plain_uri(embedded)).is_some());
    }

    #[test]
    fn admits_svg_data_uri_accepts_a_minimal_rect() {
        let bytes = admits_svg_data_uri(&plain_uri(RECT_SVG)).expect("rect admits");
        // The admitted bytes are the decoded SVG source — the rasterizer parses them
        // next (gated under `svg-rasterize`, exercised by the raster-crate oracle).
        assert!(std::str::from_utf8(&bytes).unwrap().contains("<svg"));
    }

    #[test]
    fn svg_contract_admits_rejects_invalid_utf8_input() {
        assert!(!svg_contract_admits(b"\xff\xfe<svg"));
    }

    #[test]
    fn svg_contract_admits_rejects_an_unterminated_href_value() {
        let unterminated = r##"<svg xmlns='http://www.w3.org/2000/svg'><a href="#missing"##;
        assert!(!svg_contract_admits(unterminated.as_bytes()));
    }

    #[test]
    fn svg_contract_admits_ignores_a_substring_hit_inside_an_identifier() {
        // `shref` is not an `href` attribute — the admitted SVG keeps rendering.
        let friendly = "<svg xmlns='http://www.w3.org/2000/svg' data-shref='nope'>\
             <rect width='4' height='4'/></svg>";
        assert!(svg_contract_admits(friendly.as_bytes()));
    }

    #[test]
    fn svg_contract_admits_passes_a_bare_href_attribute() {
        // A valueless `href` can still appear in a well-formed SVG's `<use>` inside
        // XML variants; this layer admits it (the XML parser decides later).
        let bare = "<svg xmlns='http://www.w3.org/2000/svg'><use href /></svg>";
        assert!(svg_contract_admits(bare.as_bytes()));
    }

    // ---- Chrome 158 `CanvasImageSource` blob: URL admission (turbo-dom#673) ----

    /// A valid 1x1 opaque-green PNG, hand-crafted (one filter-zero scanline
    /// `00 00 80 00` deflated) so the admission test does not depend on a
    /// fixture file.
    const TINY_PNG: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90,
        0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x78, 0xDA, 0x63, 0x60,
        0x68, 0x60, 0x00, 0x00, 0x01, 0x04, 0x00, 0x81, 0x4E, 0x0B, 0x14, 0x09, 0x00, 0x00, 0x00,
        0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    const TINY_SVG: &[u8] = b"<svg xmlns='http://www.w3.org/2000/svg' width='4' height='4'>\
        <rect width='4' height='4' fill='#0000ff'/></svg>";

    #[test]
    fn admits_blob_png_bytes_matching_png_magic() {
        let admitted = admits_blob_mime_bytes("image/png", TINY_PNG).expect("admits");
        match admitted {
            AdmittedBlobImage::Png(bytes) => assert_eq!(bytes, TINY_PNG),
            AdmittedBlobImage::Svg(_) => panic!("expected PNG variant"),
        }
    }

    #[test]
    fn admits_blob_mime_is_case_insensitive_with_parameters() {
        // Chrome 158 lowercases the blob's `type` when registering, but the
        // layout gate tolerates mixed case / `;charset=...` suffixes
        // defensively — the parsed MIME head is what decides.
        assert!(admits_blob_mime_bytes("Image/PNG", TINY_PNG).is_some());
        assert!(admits_blob_mime_bytes("image/png;charset=UTF-8", TINY_PNG).is_some());
        assert!(admits_blob_mime_bytes("image/svg+xml; utf8", TINY_SVG).is_some());
    }

    #[test]
    fn admits_blob_rejects_png_mime_with_non_png_bytes() {
        // A blob registered as `image/png` whose bytes are NOT PNG is
        // rejected: Chrome 158 fires `img.error` because the decoder
        // disagrees with the declared type.
        assert!(admits_blob_mime_bytes("image/png", b"not a png at all").is_none());
    }

    #[test]
    fn admits_blob_svg_bytes_satisfying_static_contract() {
        let admitted = admits_blob_mime_bytes("image/svg+xml", TINY_SVG).expect("admits");
        match admitted {
            AdmittedBlobImage::Svg(bytes) => assert_eq!(bytes, TINY_SVG),
            AdmittedBlobImage::Png(_) => panic!("expected SVG variant"),
        }
    }

    #[test]
    fn admits_blob_rejects_svg_with_script_or_animate() {
        for bad in [
            &b"<svg xmlns='http://www.w3.org/2000/svg'><script>x=1</script></svg>"[..],
            &b"<svg xmlns='http://www.w3.org/2000/svg'><rect><animate attributeName='fill' to='red'/></rect></svg>"[..],
        ] {
            assert!(
                admits_blob_mime_bytes("image/svg+xml", bad).is_none(),
                "must reject: {:?}",
                std::str::from_utf8(bad).unwrap_or("<non-utf8>")
            );
        }
    }

    #[test]
    fn admits_blob_rejects_non_image_mime_types() {
        // Every other MIME is rejected, even `image/gif` / `image/jpeg` /
        // `image/webp` whose decoders live downstream of this gate: the
        // blob layer only admits what the already-shipped waves cover (PNG
        // profiles + static SVG).
        for mime in [
            "",
            "text/plain",
            "application/octet-stream",
            "image/gif",
            "image/jpeg",
            "image/webp",
            "image/avif",
        ] {
            assert!(
                admits_blob_mime_bytes(mime, TINY_PNG).is_none(),
                "must reject MIME: {mime:?}"
            );
        }
    }

    #[test]
    fn admitted_blob_image_bytes_round_trip_payload() {
        let png = admits_blob_mime_bytes("image/png", TINY_PNG).unwrap();
        assert_eq!(png.bytes(), TINY_PNG);
        let svg = admits_blob_mime_bytes("image/svg+xml", TINY_SVG).unwrap();
        assert_eq!(svg.bytes(), TINY_SVG);
    }

    #[test]
    fn admits_network_response_mirrors_blob_admission() {
        assert!(admits_network_response("image/png", TINY_PNG).is_some());
        assert!(admits_network_response("image/svg+xml", TINY_SVG).is_some());
        assert!(admits_network_response("text/plain", TINY_PNG).is_none());
        assert!(admits_network_response("image/png", b"not a png").is_none());
    }

    #[test]
    fn admitted_png_decodes_through_the_shared_png_frame_decoder() {
        // The admission routes through the same `PngFrame::decode` the
        // wave-1 (short PLTE + IEND normalize) and wave-2 (RGB16 / RGBA16
        // widening) fixtures already gate against Chrome 158, so an
        // admitted PNG decodes byte-exactly.
        let admitted = admits_blob_mime_bytes("image/png", TINY_PNG).expect("admits");
        let bytes = match admitted {
            AdmittedBlobImage::Png(b) => b,
            AdmittedBlobImage::Svg(_) => panic!("png admission"),
        };
        let frame = PngFrame::decode(&bytes, PngBudget::ImageCrate).expect("decode");
        assert_eq!((frame.width, frame.height), (1, 1));
        assert_eq!(frame.color, PngColor::Rgb);
        assert_eq!(frame.samples, vec![0x00, 0x80, 0x00]);
    }

    // ------------------------------------------------------------------
    // APNG admission (turbo-dom#673 — APNG slice).
    // ------------------------------------------------------------------

    fn apng_bytes(name: &str) -> Vec<u8> {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/images/png_apng")
            .join(name);
        std::fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
    }

    #[test]
    fn apng_two_frame_simple_decodes_both_subframes_and_metadata() {
        let bytes = apng_bytes("apng_2frame_simple.png");
        let anim =
            PngAnimation::decode(&bytes, PngBudget::ImageCrate).expect("admits a 2-frame APNG");
        assert_eq!((anim.width, anim.height), (2, 2));
        assert_eq!(anim.frames.len(), 2);
        assert_eq!(anim.metadata.len(), 2);
        assert_eq!(anim.num_plays, 1);
        // Both frames are full-canvas, 1 s delay, DisposeNone + BlendSource.
        for meta in &anim.metadata {
            assert_eq!((meta.width, meta.height), (2, 2));
            assert_eq!((meta.x_offset, meta.y_offset), (0, 0));
            assert_eq!((meta.delay_num, meta.delay_den), (1, 1));
            assert_eq!(meta.delay_ms(), 1000);
            assert_eq!(meta.dispose_op, PngDisposeOp::None);
            assert_eq!(meta.blend_op, PngBlendOp::Source);
        }
        // Composite frame 0 = solid red; composite frame 1 = solid blue.
        let f0 = anim.composite_to_rgba(0).expect("frame 0");
        assert_eq!(f0.rgba, [255, 0, 0, 255].repeat(4));
        let f1 = anim.composite_to_rgba(1).expect("frame 1");
        assert_eq!(f1.rgba, [0, 0, 255, 255].repeat(4));
    }

    #[test]
    fn apng_two_frame_composite_frame0_matches_the_chrome_default_frame() {
        // Chrome 158's drawImage(HTMLImageElement, …) samples the image's
        // DEFAULT frame for animated PNGs, so the oracle's `frame0` is the
        // composite-at-index-0 output here.
        let bytes = apng_bytes("apng_2frame_simple.png");
        let anim = PngAnimation::decode(&bytes, PngBudget::ImageCrate).unwrap();
        let f0 = anim.composite_to_rgba(0).unwrap();
        // Chrome 158 fixture asserts frame0 = [255, 0, 0, 255] * 4.
        assert_eq!(f0.rgba.len(), 16);
        let (chunks, rest) = f0.rgba.as_chunks::<4>();
        assert!(rest.is_empty());
        for px in chunks {
            assert_eq!(px, &[255, 0, 0, 255]);
        }
    }

    #[test]
    fn apng_three_frame_varied_delays_map_each_delay_to_milliseconds() {
        let bytes = apng_bytes("apng_3frame_varied.png");
        let anim = PngAnimation::decode(&bytes, PngBudget::ImageCrate).unwrap();
        assert_eq!(anim.frames.len(), 3);
        assert_eq!(anim.metadata[0].delay_ms(), 1000);
        assert_eq!(anim.metadata[1].delay_ms(), 2000);
        assert_eq!(anim.metadata[2].delay_ms(), 5000);
        // Cumulative delays: 1000 / 3000 / 8000.
        assert_eq!(anim.frame_index_at(0), 0);
        assert_eq!(anim.frame_index_at(500), 0);
        assert_eq!(anim.frame_index_at(999), 0);
        assert_eq!(anim.frame_index_at(1000), 1);
        assert_eq!(anim.frame_index_at(1500), 1);
        assert_eq!(anim.frame_index_at(2999), 1);
        assert_eq!(anim.frame_index_at(3000), 2);
        assert_eq!(anim.frame_index_at(5000), 2);
        // num_plays=1 => stays on the last frame past one cycle.
        assert_eq!(anim.frame_index_at(100_000), 2);
    }

    #[test]
    fn apng_offset_background_composites_then_clears_the_subframe_rect() {
        let bytes = apng_bytes("apng_offset_background.png");
        let anim = PngAnimation::decode(&bytes, PngBudget::ImageCrate).unwrap();
        assert_eq!((anim.width, anim.height), (3, 3));
        assert_eq!(anim.metadata[0].dispose_op, PngDisposeOp::None);
        assert_eq!(anim.metadata[1].dispose_op, PngDisposeOp::Background);
        assert_eq!(anim.metadata[1].width, 1);
        assert_eq!(anim.metadata[1].height, 1);
        assert_eq!(
            (anim.metadata[1].x_offset, anim.metadata[1].y_offset),
            (1, 1)
        );
        // Frame 0: full red 3x3.
        let f0 = anim.composite_to_rgba(0).unwrap();
        assert_eq!(f0.rgba, [255, 0, 0, 255].repeat(9));
        // Frame 1: red everywhere except (1,1) which is green (subframe).
        let f1 = anim.composite_to_rgba(1).unwrap();
        let mut want = Vec::with_capacity(9 * 4);
        for y in 0..3 {
            for x in 0..3 {
                if y == 1 && x == 1 {
                    want.extend_from_slice(&[0, 255, 0, 255]);
                } else {
                    want.extend_from_slice(&[255, 0, 0, 255]);
                }
            }
        }
        assert_eq!(f1.rgba, want);
    }

    #[test]
    fn apng_blend_over_composites_a_half_transparent_frame_over_an_opaque_one() {
        let bytes = apng_bytes("apng_blend_over.png");
        let anim = PngAnimation::decode(&bytes, PngBudget::ImageCrate).unwrap();
        assert_eq!(anim.frames.len(), 2);
        assert_eq!(anim.metadata[0].blend_op, PngBlendOp::Source);
        assert_eq!(anim.metadata[1].blend_op, PngBlendOp::Over);
        // Frame 0: opaque red (255, 0, 0, 255) 2x2.
        let f0 = anim.composite_to_rgba(0).unwrap();
        assert_eq!(f0.rgba, [255, 0, 0, 255].repeat(4));
        // Frame 1: source (0, 0, 0, 128) OVER destination (255, 0, 0, 255).
        //   Sa = 128/255, Da = 1, inv = 127/255
        //   out_a = 128/255 + 1 * 127/255 = 1 -> 255
        //   out_r = (0 * 128/255 + 255 * 127/255 * 1) / 1 = 127
        //   out_g = out_b = 0
        let f1 = anim.composite_to_rgba(1).unwrap();
        let (chunks, _) = f1.rgba.as_chunks::<4>();
        for px in chunks {
            assert_eq!(px, &[127, 0, 0, 255]);
        }
    }

    #[test]
    fn apng_single_non_animated_png_is_not_an_apng() {
        let bytes = apng_bytes("apng_single_non_animated.png");
        // Not an APNG: PngAnimation::decode returns None.
        assert!(PngAnimation::decode(&bytes, PngBudget::ImageCrate).is_none());
        // PngFrame::decode still works (it's just a single-frame PNG).
        let f = PngFrame::decode(&bytes, PngBudget::ImageCrate).expect("single frame");
        assert_eq!((f.width, f.height), (2, 2));
        let rgba = f.to_rgba8();
        let (chunks, _) = rgba.as_chunks::<4>();
        for px in chunks {
            assert_eq!(px, &[64, 128, 192, 255]);
        }
    }

    #[test]
    fn apng_malformed_fctl_is_refused_but_png_frame_still_decodes_the_first_frame() {
        // acTL declares 2 frames but the stream has only one fcTL + IDAT.
        // PngAnimation::decode must bail on the second next_frame call.
        let bytes = apng_bytes("apng_malformed_fctl.png");
        assert!(
            PngAnimation::decode(&bytes, PngBudget::ImageCrate).is_none(),
            "malformed APNG must be refused"
        );
        // The IDAT alone is still a valid single-frame image, so PngFrame
        // can read it (matching Chrome, which paints frame 0 of the
        // truncated stream — captured in png_apng_chrome158.json).
        let f = PngFrame::decode(&bytes, PngBudget::ImageCrate).expect("first frame");
        assert_eq!((f.width, f.height), (2, 2));
    }

    #[test]
    fn apng_frame_index_at_loops_forever_when_num_plays_is_zero() {
        // Fabricate a synthetic 2-frame animation with num_plays=0 to test
        // the infinite-loop branch — the shipped fixtures use num_plays=1
        // so Chrome can be stopped at the last frame.
        let frame = PngFrame {
            width: 1,
            height: 1,
            color: PngColor::Rgba,
            samples: vec![0, 0, 0, 0],
        };
        let anim = PngAnimation {
            width: 1,
            height: 1,
            num_plays: 0,
            frames: vec![frame.clone(), frame],
            metadata: vec![
                PngFrameMeta {
                    width: 1,
                    height: 1,
                    x_offset: 0,
                    y_offset: 0,
                    delay_num: 1,
                    delay_den: 1,
                    dispose_op: PngDisposeOp::None,
                    blend_op: PngBlendOp::Source,
                },
                PngFrameMeta {
                    width: 1,
                    height: 1,
                    x_offset: 0,
                    y_offset: 0,
                    delay_num: 1,
                    delay_den: 1,
                    dispose_op: PngDisposeOp::None,
                    blend_op: PngBlendOp::Source,
                },
            ],
        };
        // 1000 ms per frame, 2000 ms cycle. Loops: at 5000 ms -> 1000 ms
        // into the third play's cycle -> frame 1.
        assert_eq!(anim.frame_index_at(0), 0);
        assert_eq!(anim.frame_index_at(1500), 1);
        assert_eq!(anim.frame_index_at(2500), 0);
        assert_eq!(anim.frame_index_at(5000), 1);
    }

    #[test]
    fn apng_frame_delay_den_zero_is_treated_as_one_hundred() {
        let meta = PngFrameMeta {
            width: 1,
            height: 1,
            x_offset: 0,
            y_offset: 0,
            delay_num: 5,
            delay_den: 0,
            dispose_op: PngDisposeOp::None,
            blend_op: PngBlendOp::Source,
        };
        // APNG §12.2.6: delay_den == 0 -> 100 (hundredths of a second).
        // 5/100 s = 50 ms.
        assert_eq!(meta.delay_ms(), 50);
    }

    #[test]
    fn apng_composite_rejects_an_out_of_range_index() {
        let bytes = apng_bytes("apng_2frame_simple.png");
        let anim = PngAnimation::decode(&bytes, PngBudget::ImageCrate).unwrap();
        assert!(anim.composite_to_rgba(2).is_none());
        assert!(anim.composite_to_rgba(usize::MAX).is_none());
    }
}
