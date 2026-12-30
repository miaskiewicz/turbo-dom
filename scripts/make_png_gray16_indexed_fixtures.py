#!/usr/bin/env python3
"""Generate byte fixtures for the gray16 + indexed-tRNS Chrome 158 probe.

Each case is either a small gray16 (`color type 0, bit depth 16`) PNG with
distinctive 16-bit sample values, or a small indexed (`color type 3, bit
depth 8`) PNG carrying a `tRNS` chunk that supplies per-palette-index alpha.
Chrome 158 decodes both through `CanvasImageSource` -> Skia with libpng's
`png_set_strip_16` for 16-bit samples (ISO 15948 \u00a712.5 permits bit-depth
reduction), and expands palette+tRNS to RGBA.

The fixtures live under
`crates/turbo-dom-browser-env/tests/fixtures/images/png_gray16_indexed/`
and the expected per-pixel RGBA table is captured by
`scripts/png-gray16-indexed-trns-chrome-control.mjs` into
`crates/turbo-dom-browser-env/tests/fixtures/png_gray16_indexed_chrome158.json`.
"""
from __future__ import annotations

import struct
import sys
import zlib
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
OUT_DIR = REPO / "crates/turbo-dom-browser-env/tests/fixtures/images/png_gray16_indexed"


def _chunk(tag: bytes, data: bytes) -> bytes:
    length = struct.pack(">I", len(data))
    crc = struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    return length + tag + data + crc


def _row_gray16(row: list[int]) -> bytes:
    out = bytearray(b"\x00")  # filter 0
    for g in row:
        out.extend(struct.pack(">H", g))
    return bytes(out)


def _row_indexed(row: list[int]) -> bytes:
    out = bytearray(b"\x00")
    out.extend(bytes(row))
    return bytes(out)


def build_gray16(width: int, height: int, pixels: list[list[int]]) -> bytes:
    sig = b"\x89PNG\r\n\x1a\n"
    ihdr = struct.pack(">IIBBBBB", width, height, 16, 0, 0, 0, 0)
    out = sig + _chunk(b"IHDR", ihdr)
    raw = b"".join(_row_gray16(r) for r in pixels)
    out += _chunk(b"IDAT", zlib.compress(raw))
    out += _chunk(b"IEND", b"")
    return out


def build_indexed(
    width: int,
    height: int,
    pixels: list[list[int]],
    palette: list[tuple[int, int, int]],
    trns: list[int] | None,
) -> bytes:
    sig = b"\x89PNG\r\n\x1a\n"
    ihdr = struct.pack(">IIBBBBB", width, height, 8, 3, 0, 0, 0)
    out = sig + _chunk(b"IHDR", ihdr)
    plte = bytearray()
    for r, g, b in palette:
        plte.extend(bytes((r, g, b)))
    out += _chunk(b"PLTE", bytes(plte))
    if trns is not None:
        out += _chunk(b"tRNS", bytes(trns))
    raw = b"".join(_row_indexed(r) for r in pixels)
    out += _chunk(b"IDAT", zlib.compress(raw))
    out += _chunk(b"IEND", b"")
    return out


# ---- Gray16 opaque cases (4x4) --------------------------------------------
# Every sample is a 16-bit big-endian integer; Chrome truncates to the high
# byte via STRIP_16, then replicates luma into R, G, B, leaves alpha at 255.
GRAY16_BLACK_4x4 = [[0x0000] * 4 for _ in range(4)]
GRAY16_WHITE_4x4 = [[0xFFFF] * 4 for _ in range(4)]
GRAY16_MID_4x4 = [[0x8080] * 4 for _ in range(4)]
GRAY16_GRADIENT_4x4 = [
    [((y * 4 + x) * 0x1111) & 0xFFFF for x in range(4)] for y in range(4)
]
# Truncation corners: high bytes 0x01, 0x7F, 0x80, 0xFF cover the four
# quadrants of Chrome's 16 -> 8 bit high-byte strip.
GRAY16_TRUNCATION_4x4 = [
    [0x01FF, 0x01FF, 0x7FFF, 0x7FFF],
    [0x01FF, 0x01FF, 0x7FFF, 0x7FFF],
    [0x8000, 0x8000, 0xFFFE, 0xFFFE],
    [0x8000, 0x8000, 0xFFFE, 0xFFFE],
]

# ---- Indexed cases (2x2 unless stated) ------------------------------------
# A 4-entry palette: black, red, green, blue.
PALETTE_RGBK = [(0, 0, 0), (255, 0, 0), (0, 255, 0), (0, 0, 255)]
INDEXED_PIXELS_RGBK = [[0, 1], [2, 3]]
# A 4-entry palette: dark-grey, yellow, cyan, magenta with mid tints so the
# fixture exercises non-corner palette values too.
PALETTE_MIXED = [(32, 32, 32), (255, 192, 0), (0, 192, 192), (192, 0, 192)]
INDEXED_PIXELS_MIXED = [[0, 1], [2, 3]]


def write_all() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    cases: list[tuple[str, bytes]] = [
        ("gray16_black_4x4", build_gray16(4, 4, GRAY16_BLACK_4x4)),
        ("gray16_white_4x4", build_gray16(4, 4, GRAY16_WHITE_4x4)),
        ("gray16_mid_4x4", build_gray16(4, 4, GRAY16_MID_4x4)),
        ("gray16_gradient_4x4", build_gray16(4, 4, GRAY16_GRADIENT_4x4)),
        ("gray16_truncation_4x4", build_gray16(4, 4, GRAY16_TRUNCATION_4x4)),
        # Indexed with full tRNS (every palette entry gets an alpha byte).
        (
            "indexed_opaque_trns_2x2",
            build_indexed(
                2, 2, INDEXED_PIXELS_RGBK, PALETTE_RGBK, [255, 255, 255, 255]
            ),
        ),
        (
            "indexed_binary_trns_2x2",
            build_indexed(
                2, 2, INDEXED_PIXELS_RGBK, PALETTE_RGBK, [0, 255, 0, 255]
            ),
        ),
        (
            "indexed_gradient_trns_2x2",
            build_indexed(
                2, 2, INDEXED_PIXELS_MIXED, PALETTE_MIXED, [0, 85, 170, 255]
            ),
        ),
        (
            "indexed_zero_trns_2x2",
            build_indexed(
                2, 2, INDEXED_PIXELS_RGBK, PALETTE_RGBK, [0, 0, 0, 0]
            ),
        ),
        # Short tRNS: fewer entries than the palette. The PNG spec treats the
        # unspecified tail as fully opaque (ISO 15948 \u00a711.3.2.1), so
        # palette indices 2 and 3 render at alpha 255 while indices 0 and 1
        # get the explicit 0/128 alpha.
        (
            "indexed_short_trns_2x2",
            build_indexed(
                2, 2, INDEXED_PIXELS_RGBK, PALETTE_RGBK, [0, 128]
            ),
        ),
    ]
    for name, data in cases:
        (OUT_DIR / f"{name}.png").write_bytes(data)
    print(f"wrote {len(cases)} PNG fixtures to {OUT_DIR.relative_to(REPO)}")


if __name__ == "__main__":
    write_all()
    sys.exit(0)
