#!/usr/bin/env python3
"""Generate the APNG byte fixtures used by the Chrome 158 APNG probe.

Each APNG is a tiny multi-frame indexed/RGBA PNG whose `fcTL` chunks set per-
frame width/height/offset/delay/dispose/blend ops. Chrome 158 natively supports
APNG as a `CanvasImageSource`: the first frame is painted by default (via
`drawImage` immediately after `img.decode()`), which is what the chrome control
records. This runtime also walks every subframe internally; the frame-index-
at-time, dispose/blend and offset semantics are tested on the Rust side under
the APNG spec, backed by Chrome for the default-frame RGBA.

Writes the APNG bytes under
`crates/turbo-dom-layout/tests/fixtures/images/png_apng/`. The expected default-
frame RGBA is captured straight from Chrome 158 by
`scripts/png-apng-chrome-control.mjs` and lives at
`crates/turbo-dom-raster/tests/fixtures/png_apng_chrome158.json`.
"""

from __future__ import annotations

import struct
import sys
import zlib
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
OUT_DIR = REPO / "crates/turbo-dom-layout/tests/fixtures/images/png_apng"

SIG = b"\x89PNG\r\n\x1a\n"


def _chunk(tag: bytes, data: bytes) -> bytes:
    length = struct.pack(">I", len(data))
    crc = struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    return length + tag + data + crc


def _idat_rgba(width: int, height: int, pixels: list[tuple[int, int, int, int]]) -> bytes:
    """Row-major RGBA pixels -> compressed PNG IDAT body."""
    assert len(pixels) == width * height
    rows = []
    for y in range(height):
        rows.append(b"\x00")  # filter type 0
        for x in range(width):
            r, g, b, a = pixels[y * width + x]
            rows.append(bytes([r, g, b, a]))
    return zlib.compress(b"".join(rows))


def _fdat(seq: int, width: int, height: int, pixels: list[tuple[int, int, int, int]]) -> bytes:
    """Row-major RGBA -> compressed fdAT body (sequence number + IDAT-like)."""
    assert len(pixels) == width * height
    rows = []
    for y in range(height):
        rows.append(b"\x00")
        for x in range(width):
            r, g, b, a = pixels[y * width + x]
            rows.append(bytes([r, g, b, a]))
    body = struct.pack(">I", seq) + zlib.compress(b"".join(rows))
    return body


def _fctl(
    seq: int,
    width: int,
    height: int,
    x_offset: int,
    y_offset: int,
    delay_num: int,
    delay_den: int,
    dispose_op: int,
    blend_op: int,
) -> bytes:
    return struct.pack(
        ">IIIIIHHBB",
        seq,
        width,
        height,
        x_offset,
        y_offset,
        delay_num,
        delay_den,
        dispose_op,
        blend_op,
    )


def _ihdr_rgba(width: int, height: int) -> bytes:
    # color type 6 (truecolor + alpha), bit depth 8
    return struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)


def build_apng(
    *,
    width: int,
    height: int,
    num_plays: int,
    frames: list[dict],
) -> bytes:
    """Build an APNG whose first fcTL precedes IDAT, so IDAT is frame 0."""
    assert len(frames) >= 1
    out = bytearray(SIG)
    out += _chunk(b"IHDR", _ihdr_rgba(width, height))
    out += _chunk(b"acTL", struct.pack(">II", len(frames), num_plays))

    seq = 0
    f0 = frames[0]
    out += _chunk(
        b"fcTL",
        _fctl(
            seq,
            f0["width"],
            f0["height"],
            f0["x"],
            f0["y"],
            f0["delay_num"],
            f0["delay_den"],
            f0["dispose"],
            f0["blend"],
        ),
    )
    seq += 1
    out += _chunk(b"IDAT", _idat_rgba(f0["width"], f0["height"], f0["pixels"]))

    for fr in frames[1:]:
        out += _chunk(
            b"fcTL",
            _fctl(
                seq,
                fr["width"],
                fr["height"],
                fr["x"],
                fr["y"],
                fr["delay_num"],
                fr["delay_den"],
                fr["dispose"],
                fr["blend"],
            ),
        )
        seq += 1
        out += _chunk(b"fdAT", _fdat(seq, fr["width"], fr["height"], fr["pixels"]))
        seq += 1

    out += _chunk(b"IEND", b"")
    return bytes(out)


# Dispose / blend op constants (APNG spec).
D_NONE = 0
D_BACKGROUND = 1
D_PREVIOUS = 2
B_SOURCE = 0
B_OVER = 1


def _solid(n: int, rgba: tuple[int, int, int, int]) -> list[tuple[int, int, int, int]]:
    return [rgba] * n


CASES: list[tuple[str, bytes]] = []


# Case 1: 2-frame full-frame APNG, 1 second delay each. Frame 0 solid red, frame 1 solid blue.
# `num_plays=1` so the animation stops on frame 1 after one play — Chrome then
# keeps frame 1 painted indefinitely, which the control captures at t = 1500 ms.
CASES.append(
    (
        "apng_2frame_simple",
        build_apng(
            width=2,
            height=2,
            num_plays=1,
            frames=[
                {
                    "width": 2,
                    "height": 2,
                    "x": 0,
                    "y": 0,
                    "delay_num": 1,
                    "delay_den": 1,
                    "dispose": D_NONE,
                    "blend": B_SOURCE,
                    "pixels": _solid(4, (255, 0, 0, 255)),
                },
                {
                    "width": 2,
                    "height": 2,
                    "x": 0,
                    "y": 0,
                    "delay_num": 1,
                    "delay_den": 1,
                    "dispose": D_NONE,
                    "blend": B_SOURCE,
                    "pixels": _solid(4, (0, 0, 255, 255)),
                },
            ],
        ),
    )
)


# Case 2: 3-frame varied delays — 1 s, 2 s, 5 s. 2x2 full-frame solid colours.
# Uses delay_den=1 so delays are whole-second multiples in Chrome's animation
# clock; frame boundaries are 1 s / 3 s / 8 s / cycle. `frame_index_at(1500ms)`
# must return 1.
CASES.append(
    (
        "apng_3frame_varied",
        build_apng(
            width=2,
            height=2,
            num_plays=1,
            frames=[
                {
                    "width": 2,
                    "height": 2,
                    "x": 0,
                    "y": 0,
                    "delay_num": 1,
                    "delay_den": 1,
                    "dispose": D_NONE,
                    "blend": B_SOURCE,
                    "pixels": _solid(4, (255, 0, 0, 255)),
                },
                {
                    "width": 2,
                    "height": 2,
                    "x": 0,
                    "y": 0,
                    "delay_num": 2,
                    "delay_den": 1,
                    "dispose": D_NONE,
                    "blend": B_SOURCE,
                    "pixels": _solid(4, (0, 255, 0, 255)),
                },
                {
                    "width": 2,
                    "height": 2,
                    "x": 0,
                    "y": 0,
                    "delay_num": 5,
                    "delay_den": 1,
                    "dispose": D_NONE,
                    "blend": B_SOURCE,
                    "pixels": _solid(4, (0, 0, 255, 255)),
                },
            ],
        ),
    )
)


# Case 3: offset subframe + dispose_op = BACKGROUND. 3x3 canvas, frame 0 full red,
# frame 1 is a 1x1 green pixel at (1,1) with dispose=BACKGROUND.
_frame3_0 = [
    (255, 0, 0, 255), (255, 0, 0, 255), (255, 0, 0, 255),
    (255, 0, 0, 255), (255, 0, 0, 255), (255, 0, 0, 255),
    (255, 0, 0, 255), (255, 0, 0, 255), (255, 0, 0, 255),
]
CASES.append(
    (
        "apng_offset_background",
        build_apng(
            width=3,
            height=3,
            num_plays=1,
            frames=[
                {
                    "width": 3,
                    "height": 3,
                    "x": 0,
                    "y": 0,
                    "delay_num": 1,
                    "delay_den": 10,
                    "dispose": D_NONE,
                    "blend": B_SOURCE,
                    "pixels": _frame3_0,
                },
                {
                    "width": 1,
                    "height": 1,
                    "x": 1,
                    "y": 1,
                    "delay_num": 1,
                    "delay_den": 10,
                    "dispose": D_BACKGROUND,
                    "blend": B_SOURCE,
                    "pixels": [(0, 255, 0, 255)],
                },
            ],
        ),
    )
)


# Case 4: blend_op = OVER on a half-transparent subframe over an opaque frame.
# 2x2 canvas, frame 0 opaque red, frame 1 full-frame (128, 0, 0, 128) with OVER.
# Expected OVER composite at frame 1:
#   alphaS = 128/255, alphaD = 255/255, inv = 127/255, out_a = 128/255 + 255/255 * 127/255
#         = 128/255 + 127/255 = 255/255 -> 255
#   out_r = ((128/255 * 128/255) + (255/255 * 255/255 * 127/255)) / 1
#         = (16384/65025) + (255 * 127 / 65025)
#         = (16384 + 32385) / 65025 = 48769/65025
#         * 255 ≈ 191.25 -> Chrome rounds to 191
# The Chrome control captures the exact value.
CASES.append(
    (
        "apng_blend_over",
        build_apng(
            width=2,
            height=2,
            num_plays=1,
            frames=[
                {
                    "width": 2,
                    "height": 2,
                    "x": 0,
                    "y": 0,
                    "delay_num": 1,
                    "delay_den": 10,
                    "dispose": D_NONE,
                    "blend": B_SOURCE,
                    "pixels": _solid(4, (255, 0, 0, 255)),
                },
                {
                    "width": 2,
                    "height": 2,
                    "x": 0,
                    "y": 0,
                    "delay_num": 1,
                    "delay_den": 10,
                    "dispose": D_NONE,
                    "blend": B_OVER,
                    "pixels": _solid(4, (0, 0, 0, 128)),
                },
            ],
        ),
    )
)


# Case 5: a plain non-APNG PNG — no acTL, no fcTL. Chrome accepts it; our
# `PngAnimation::decode` must return None (and `PngFrame::decode` must still
# succeed).
def _plain_png() -> bytes:
    pixels = _solid(4, (64, 128, 192, 255))
    out = bytearray(SIG)
    out += _chunk(b"IHDR", _ihdr_rgba(2, 2))
    out += _chunk(b"IDAT", _idat_rgba(2, 2, pixels))
    out += _chunk(b"IEND", b"")
    return bytes(out)


CASES.append(("apng_single_non_animated", _plain_png()))


def write_all() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    for name, bytes_ in CASES:
        (OUT_DIR / f"{name}.png").write_bytes(bytes_)

    # Negative control: two frames declared in acTL but only one fcTL + IDAT
    # present. The png crate's `next_frame` for the second frame returns a
    # DecodingError; `PngAnimation::decode` must bail with `None`.
    bytes_ok = CASES[0][1]
    # Patch acTL: find the `acTL` chunk and keep it at 2 frames, but STRIP
    # everything from the second fcTL onward and append an IEND. The remaining
    # stream has 2 declared frames but only 1 subframe in the bytes.
    def _find_chunk(data: bytes, tag: bytes, start: int = 8) -> int:
        i = start
        while i + 8 <= len(data):
            length = struct.unpack(">I", data[i : i + 4])[0]
            if data[i + 4 : i + 8] == tag:
                return i
            i += 8 + length + 4
        return -1

    first_idat = _find_chunk(bytes_ok, b"IDAT")
    assert first_idat > 0, "IDAT not found in case 1 bytes"
    # Keep up to and including the first IDAT, then append IEND straight away.
    first_idat_end = first_idat + 8 + struct.unpack(
        ">I", bytes_ok[first_idat : first_idat + 4]
    )[0] + 4
    truncated = bytes_ok[:first_idat_end] + _chunk(b"IEND", b"")
    (OUT_DIR / "apng_malformed_fctl.png").write_bytes(truncated)

    print(
        f"wrote {len(CASES) + 1} APNG fixtures to {OUT_DIR.relative_to(REPO)}"
    )


if __name__ == "__main__":
    write_all()
    sys.exit(0)
