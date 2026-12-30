#!/usr/bin/env python3
"""Generate the PNG byte fixtures used by the Chrome 158 short-palette probe.

Each case is a tiny indexed-colour (`color type 3`) PNG whose `PLTE` chunk
declares fewer entries than `2^bit_depth`. The PNG spec (ISO 15948 §11.2.3)
treats out-of-palette sample indices as implementation-defined; Chrome 158
decodes them to opaque black `(0, 0, 0, 255)`, and when a `tRNS` chunk is
also short, missing `tRNS` entries default to `255` (opaque). The fixtures
exercise the four admission corners plus one negative control that trims the
stream before `IEND` so the decoder must still reject it.

Writes the PNG bytes under
`crates/turbo-dom-layout/tests/fixtures/images/png_short_palette/`. The
expected RGBA table is captured straight from Chrome 158 by
`scripts/png-short-palette-chrome-control.mjs` and lives at
`crates/turbo-dom-raster/tests/fixtures/png_short_palette_chrome158.json`.
"""
from __future__ import annotations

import struct
import sys
import zlib
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
OUT_DIR = REPO / "crates/turbo-dom-layout/tests/fixtures/images/png_short_palette"


def _chunk(tag: bytes, data: bytes) -> bytes:
    length = struct.pack(">I", len(data))
    crc = struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    return length + tag + data + crc


def _row_bytes(bit_depth: int, width: int, row: list[int]) -> bytes:
    """Pack `width` samples of `bit_depth` bits into a filter-0 PNG row."""
    if bit_depth == 8:
        return b"\x00" + bytes(b & 0xFF for b in row)
    if bit_depth not in (1, 2, 4):
        raise ValueError(bit_depth)
    buf = bytearray(b"\x00")
    acc = 0
    held = 0
    for sample in row:
        acc = (acc << bit_depth) | (sample & ((1 << bit_depth) - 1))
        held += bit_depth
        if held == 8:
            buf.append(acc)
            acc = 0
            held = 0
    if held:
        buf.append(acc << (8 - held))
    return bytes(buf)


def build_png(
    *,
    width: int,
    height: int,
    bit_depth: int,
    palette: list[tuple[int, int, int]],
    trns: list[int] | None,
    pixels: list[list[int]],
) -> bytes:
    assert len(pixels) == height and all(len(row) == width for row in pixels)
    sig = b"\x89PNG\r\n\x1a\n"
    ihdr = struct.pack(">IIBBBBB", width, height, bit_depth, 3, 0, 0, 0)
    out = sig + _chunk(b"IHDR", ihdr)
    plte = b"".join(struct.pack("BBB", *rgb) for rgb in palette)
    out += _chunk(b"PLTE", plte)
    if trns is not None:
        out += _chunk(b"tRNS", bytes(trns))
    raw = b"".join(_row_bytes(bit_depth, width, r) for r in pixels)
    out += _chunk(b"IDAT", zlib.compress(raw))
    out += _chunk(b"IEND", b"")
    return out


CASES: list[dict] = [
    {
        # bit_depth=8, PLTE declares 1 entry (red); pixels reach index 3.
        "id": "short_plte_8bit",
        "note": "8-bit indexed, PLTE has 1 entry; indices 1..3 decode to opaque black.",
        "width": 2,
        "height": 2,
        "bit_depth": 8,
        "palette": [(255, 0, 0)],
        "trns": None,
        "pixels": [[0, 1], [2, 3]],
    },
    {
        # bit_depth=8, PLTE declares 10 entries; pixels span indices 0..24.
        "id": "short_plte_8bit_wide",
        "note": "8-bit indexed, PLTE has 10 entries; indices 10..24 decode to opaque black.",
        "width": 5,
        "height": 5,
        "bit_depth": 8,
        "palette": [(i * 25, i * 25, i * 25) for i in range(10)],
        "trns": None,
        "pixels": [list(range(r * 5, r * 5 + 5)) for r in range(5)],
    },
    {
        # bit_depth=4, PLTE declares 3 entries; pixels span indices 0..15.
        "id": "short_plte_4bit",
        "note": "4-bit indexed, PLTE has 3 entries; indices 3..15 decode to opaque black.",
        "width": 4,
        "height": 4,
        "bit_depth": 4,
        "palette": [(255, 0, 0), (0, 255, 0), (0, 0, 255)],
        "trns": None,
        "pixels": [list(range(r * 4, r * 4 + 4)) for r in range(4)],
    },
    {
        # bit_depth=2, PLTE declares 2 entries, tRNS declares 1 entry.
        # Entry 0 is 50% alpha, entry 1..3 default to opaque; entries 2..3 are black.
        "id": "short_plte_trns_2bit",
        "note": "2-bit indexed, 2-entry PLTE + 1-entry tRNS; missing indices black, missing tRNS opaque.",
        "width": 4,
        "height": 2,
        "bit_depth": 2,
        "palette": [(255, 128, 0), (0, 128, 255)],
        "trns": [0x80],
        "pixels": [[0, 1, 2, 3], [3, 2, 1, 0]],
    },
]


def write_all() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    for case in CASES:
        png = build_png(
            width=case["width"],
            height=case["height"],
            bit_depth=case["bit_depth"],
            palette=case["palette"],
            trns=case["trns"],
            pixels=case["pixels"],
        )
        (OUT_DIR / f"{case['id']}.png").write_bytes(png)

    # Negative control: the short_plte_8bit case truncated BEFORE IEND so the
    # decoder must still reject it. We keep the admission widening scoped and
    # leave truncated-stream rejection intact.
    full = (OUT_DIR / "short_plte_8bit.png").read_bytes()
    # Drop IEND and any bytes after: the stream ends mid-frame, so the decoder
    # must bail. Keeping length + CRC fields of the dropped chunk would still
    # leave the frame unterminated.
    cut = full.index(b"IEND") - 4  # length field precedes IEND tag by 4 bytes
    (OUT_DIR / "truncated_short_plte.png").write_bytes(full[:cut])
    print(f"wrote {len(CASES) + 1} PNG fixtures to {OUT_DIR.relative_to(REPO)}")


if __name__ == "__main__":
    write_all()
    sys.exit(0)
