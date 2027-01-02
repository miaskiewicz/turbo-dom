#!/usr/bin/env python3
"""Generate 16-bit PNG byte fixtures for the Chrome 158 CanvasImageSource probe.

Each case is a tiny RGB16 (`color type 2, bit depth 16`) or RGBA16 (`color
type 6, bit depth 16`) PNG with distinctive sample values. The png crate's
default `EXPAND` keeps 16-bit samples; the raster path reads them straight
to RGBA. Chrome 158 decodes 16-bit PNGs by truncating each sample to its
high byte (ISO 15948 §12.5 permits bit-depth reduction; Blink's PNG
pipeline uses libpng's `png_set_strip_16` for 8-bit Skia).

The fixtures live under
`crates/turbo-dom-layout/tests/fixtures/images/png_16bit/` and the expected
RGBA table is captured by `scripts/png-16bit-chrome-control.mjs` into
`crates/turbo-dom-raster/tests/fixtures/png_16bit_chrome158.json`.

Positive admit cases (RGB16, RGBA16) + negative rejects (Gray16, 16-bit
indexed, 16-bit tRNS on RGB) demonstrate the scoped widening: only RGB16
and RGBA16 admit; every other 16-bit shape stays rejected.
"""
from __future__ import annotations

import struct
import sys
import zlib
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
OUT_DIR = REPO / "crates/turbo-dom-layout/tests/fixtures/images/png_16bit"


def _chunk(tag: bytes, data: bytes) -> bytes:
    length = struct.pack(">I", len(data))
    crc = struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    return length + tag + data + crc


def _row_rgb16(row: list[tuple[int, int, int]]) -> bytes:
    out = bytearray(b"\x00")  # filter 0
    for r, g, b in row:
        out.extend(struct.pack(">HHH", r, g, b))
    return bytes(out)


def _row_rgba16(row: list[tuple[int, int, int, int]]) -> bytes:
    out = bytearray(b"\x00")
    for r, g, b, a in row:
        out.extend(struct.pack(">HHHH", r, g, b, a))
    return bytes(out)


def _row_gray16(row: list[int]) -> bytes:
    out = bytearray(b"\x00")
    for g in row:
        out.extend(struct.pack(">H", g))
    return bytes(out)


def build_rgb16(width: int, height: int, pixels: list[list[tuple[int, int, int]]]) -> bytes:
    sig = b"\x89PNG\r\n\x1a\n"
    ihdr = struct.pack(">IIBBBBB", width, height, 16, 2, 0, 0, 0)
    out = sig + _chunk(b"IHDR", ihdr)
    raw = b"".join(_row_rgb16(r) for r in pixels)
    out += _chunk(b"IDAT", zlib.compress(raw))
    out += _chunk(b"IEND", b"")
    return out


def build_rgba16(
    width: int,
    height: int,
    pixels: list[list[tuple[int, int, int, int]]],
) -> bytes:
    sig = b"\x89PNG\r\n\x1a\n"
    ihdr = struct.pack(">IIBBBBB", width, height, 16, 6, 0, 0, 0)
    out = sig + _chunk(b"IHDR", ihdr)
    raw = b"".join(_row_rgba16(r) for r in pixels)
    out += _chunk(b"IDAT", zlib.compress(raw))
    out += _chunk(b"IEND", b"")
    return out


def build_gray16(width: int, height: int, pixels: list[list[int]]) -> bytes:
    sig = b"\x89PNG\r\n\x1a\n"
    ihdr = struct.pack(">IIBBBBB", width, height, 16, 0, 0, 0, 0)
    out = sig + _chunk(b"IHDR", ihdr)
    raw = b"".join(_row_gray16(r) for r in pixels)
    out += _chunk(b"IDAT", zlib.compress(raw))
    out += _chunk(b"IEND", b"")
    return out


def build_rgb16_trns(
    width: int,
    height: int,
    pixels: list[list[tuple[int, int, int]]],
    trns: tuple[int, int, int],
) -> bytes:
    sig = b"\x89PNG\r\n\x1a\n"
    ihdr = struct.pack(">IIBBBBB", width, height, 16, 2, 0, 0, 0)
    out = sig + _chunk(b"IHDR", ihdr)
    out += _chunk(b"tRNS", struct.pack(">HHH", *trns))
    raw = b"".join(_row_rgb16(r) for r in pixels)
    out += _chunk(b"IDAT", zlib.compress(raw))
    out += _chunk(b"IEND", b"")
    return out


# Four positive cases: RGB16 small + wide, RGBA16 small + gradient.
# Three negative cases: Gray16 (unadmitted), 16-bit tRNS on RGB16, indexed
# with a 16-bit tRNS is impossible (tRNS entries are 8-bit for indexed), so
# we build gray16 + rgb16+tRNS instead.
RGB16_SMALL = [
    [(0x1234, 0x5678, 0x9ABC), (0xFFFE, 0xFEFD, 0xFDFC)],
    [(0x0100, 0x01FF, 0x0200), (0x8000, 0x8080, 0x80FF)],
]

RGB16_WIDE = [
    [((x * 0x1111) & 0xFFFF, (y * 0x2222) & 0xFFFF, (x * y * 0x101) & 0xFFFF) for x in range(8)]
    for y in range(8)
]

# RGBA16 fixtures stay fully opaque: the admission path we gate on is bit
# depth + channel layout, and partial alpha pulls in Chrome's canvas
# premultiply/unpremultiply round-trip (storage is premultiplied 8-bit) that
# is unrelated to PNG decoding. A fully-opaque RGBA16 exercises the admission
# and the per-sample STRIP_16 truncation without that artifact.
RGBA16_SMALL = [
    [(0x1234, 0x5678, 0x9ABC, 0xFFFF), (0xFFFE, 0xFEFD, 0xFDFC, 0xFFFF)],
    [(0x0100, 0x01FF, 0x0200, 0xFFFF), (0x8000, 0x8080, 0x80FF, 0xFFFF)],
]

RGBA16_GRADIENT = [
    [
        (
            (x * 0x1111) & 0xFFFF,
            (y * 0x2222) & 0xFFFF,
            ((x + y) * 0x333) & 0xFFFF,
            0xFFFF,
        )
        for x in range(8)
    ]
    for y in range(8)
]

GRAY16 = [
    [0x1234, 0x5678],
    [0x9ABC, 0xFEFD],
]


def write_all() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    (OUT_DIR / "rgb16_small.png").write_bytes(build_rgb16(2, 2, RGB16_SMALL))
    (OUT_DIR / "rgb16_wide.png").write_bytes(build_rgb16(8, 8, RGB16_WIDE))
    (OUT_DIR / "rgba16_small.png").write_bytes(build_rgba16(2, 2, RGBA16_SMALL))
    (OUT_DIR / "rgba16_gradient.png").write_bytes(build_rgba16(8, 8, RGBA16_GRADIENT))
    # Negative controls: these stay rejected by the admission widening.
    (OUT_DIR / "gray16_small.png").write_bytes(build_gray16(2, 2, GRAY16))
    (OUT_DIR / "rgb16_trns_small.png").write_bytes(
        build_rgb16_trns(2, 2, RGB16_SMALL, (0x1234, 0x5678, 0x9ABC))
    )
    print(f"wrote 6 PNG fixtures to {OUT_DIR.relative_to(REPO)}")


if __name__ == "__main__":
    write_all()
    sys.exit(0)
