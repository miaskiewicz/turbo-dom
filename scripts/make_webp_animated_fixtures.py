#!/usr/bin/env python3
"""Generate the animated WebP byte fixtures used by the Chrome 158 probe.

Each WebP is a tiny multi-frame animation whose VP8X / ANIM / ANMF chunks
exercise one container knob at a time: canvas size, loop count, duration,
blending ("Use alpha blending" vs "Do not blend") and disposal ("None" vs
"Dispose to background"). Pillow (`save_all=False, lossless=True`) encodes
each frame as a standalone lossless WebP; this script lifts the resulting
`VP8L` sub-chunk and glues it under a hand-written RIFF / VP8X / ANIM /
ANMF chain so disposal, blend, duration and loop count land exactly as
specified — Pillow 13's animated encoder does not carry those per-frame
fields through to the wire.

Writes the raw bytes under
`crates/turbo-dom-browser-env/tests/fixtures/images/webp_animated/`.
"""

from __future__ import annotations

import io
import struct
import sys
from pathlib import Path

from PIL import Image

REPO = Path(__file__).resolve().parent.parent
OUT_DIR = REPO / "crates/turbo-dom-browser-env/tests/fixtures/images/webp_animated"


def chunk(fourcc: bytes, body: bytes) -> bytes:
    """Build a RIFF chunk: 4-byte FourCC + 4-byte LE size + body + pad byte."""
    assert len(fourcc) == 4
    pad = b"\x00" if len(body) & 1 else b""
    return fourcc + struct.pack("<I", len(body)) + body + pad


def encode_frame_vp8l(frame: Image.Image) -> bytes:
    """Encode a single frame as a still lossless WebP and return its VP8L chunk bytes.

    Pillow's single-frame encoder emits RIFF/WEBP/VP8L (+ optional ALPH / ICCP /
    EXIF) depending on the input mode. For an RGBA input with `lossless=True`
    the output is RIFF + WEBP + (VP8L alone) or RIFF + WEBP + VP8X + ALPH + VP8L
    — the latter appears when Pillow decides the file wants the extended header.
    Here the sub-image goes into an ANMF, which can only hold a VP8L chunk
    (plus an optional ALPH + VP8 pair). Since every frame is RGBA at
    `lossless=True`, Pillow always writes a VP8L chunk somewhere in the still;
    we pluck it out and let the ANMF own it.
    """
    buf = io.BytesIO()
    frame.save(buf, format="WEBP", lossless=True, quality=100, method=0)
    data = buf.getvalue()
    assert data[:4] == b"RIFF" and data[8:12] == b"WEBP", "unexpected still header"
    at = 12
    while at + 8 <= len(data):
        tag = data[at : at + 4]
        size = struct.unpack("<I", data[at + 4 : at + 8])[0]
        if tag == b"VP8L":
            return data[at : at + 8 + size + (size & 1)]
        at += 8 + size + (size & 1)
    raise AssertionError("still frame has no VP8L chunk")


def build_anmf(
    *,
    x_offset: int,
    y_offset: int,
    width: int,
    height: int,
    duration_ms: int,
    blend_bit: int,
    disposal_bit: int,
    vp8l_chunk: bytes,
) -> bytes:
    """Assemble an ANMF chunk: 16-byte header + VP8L sub-chunk."""
    assert x_offset % 2 == 0 and y_offset % 2 == 0, "ANMF offsets must be even"
    header = (
        (x_offset // 2).to_bytes(3, "little")
        + (y_offset // 2).to_bytes(3, "little")
        + (width - 1).to_bytes(3, "little")
        + (height - 1).to_bytes(3, "little")
        + duration_ms.to_bytes(3, "little")
        + bytes([(blend_bit & 1) << 1 | (disposal_bit & 1)])
    )
    assert len(header) == 16
    return chunk(b"ANMF", header + vp8l_chunk)


def build_vp8x(width: int, height: int, *, has_alpha: bool) -> bytes:
    """VP8X: 10-byte body (flags + reserved + 3-byte width-1 + 3-byte height-1)."""
    flags = 0
    flags |= 0b0000_0010  # Animation
    if has_alpha:
        flags |= 0b0001_0000  # Alpha
    body = (
        bytes([flags, 0, 0, 0])
        + (width - 1).to_bytes(3, "little")
        + (height - 1).to_bytes(3, "little")
    )
    assert len(body) == 10
    return chunk(b"VP8X", body)


def build_anim(bgcolor_bgra: bytes, loop_count: int) -> bytes:
    """ANIM: 4-byte BGRA background + 2-byte LE loop count."""
    assert len(bgcolor_bgra) == 4
    return chunk(b"ANIM", bgcolor_bgra + struct.pack("<H", loop_count))


def build_webp(
    *,
    canvas: tuple[int, int],
    loop_count: int,
    bgcolor_bgra: bytes,
    has_alpha: bool,
    anmfs: list[bytes],
) -> bytes:
    """Wrap VP8X + ANIM + ANMF chunks in a RIFF/WEBP container."""
    body = (
        b"WEBP"
        + build_vp8x(canvas[0], canvas[1], has_alpha=has_alpha)
        + build_anim(bgcolor_bgra, loop_count)
        + b"".join(anmfs)
    )
    return b"RIFF" + struct.pack("<I", len(body)) + body


def solid(color, size=(4, 4)) -> Image.Image:
    return Image.new("RGBA", size, color)


def stripe(colors, size=(8, 8)) -> Image.Image:
    im = Image.new("RGBA", size, (0, 0, 0, 0))
    cols = max(1, size[0] // len(colors))
    for i, color in enumerate(colors):
        for x in range(i * cols, min((i + 1) * cols, size[0])):
            for y in range(size[1]):
                im.putpixel((x, y), color)
    return im


def write_anim(
    name: str,
    canvas: tuple[int, int],
    frames: list[Image.Image],
    *,
    loop_count: int,
    bgcolor_bgra: bytes,
    per_frame_duration_ms: list[int],
    per_frame_blend_bit: list[int],
    per_frame_disposal_bit: list[int],
    has_alpha: bool,
) -> None:
    """Build and write one animated WebP fixture."""
    assert len(frames) == len(per_frame_duration_ms) == len(per_frame_blend_bit) == len(
        per_frame_disposal_bit
    ), "per-frame lists must agree in length"
    anmfs = []
    for frame, dur, blend_bit, disposal_bit in zip(
        frames,
        per_frame_duration_ms,
        per_frame_blend_bit,
        per_frame_disposal_bit,
        strict=True,
    ):
        assert frame.size == canvas, "every subframe must cover the canvas here"
        vp8l = encode_frame_vp8l(frame)
        anmfs.append(
            build_anmf(
                x_offset=0,
                y_offset=0,
                width=canvas[0],
                height=canvas[1],
                duration_ms=dur,
                blend_bit=blend_bit,
                disposal_bit=disposal_bit,
                vp8l_chunk=vp8l,
            )
        )
    data = build_webp(
        canvas=canvas,
        loop_count=loop_count,
        bgcolor_bgra=bgcolor_bgra,
        has_alpha=has_alpha,
        anmfs=anmfs,
    )
    (OUT_DIR / f"{name}.webp").write_bytes(data)


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)

    # Case 1: 3-frame 4x4, loop forever, solid opaque colours, 100 ms, alpha-blend/none.
    write_anim(
        "anim_3frame_opaque_loop_forever",
        canvas=(4, 4),
        frames=[
            solid((255, 0, 0, 255)),
            solid((0, 255, 0, 255)),
            solid((0, 0, 255, 255)),
        ],
        loop_count=0,
        bgcolor_bgra=bytes([0, 0, 0, 0]),
        per_frame_duration_ms=[100, 100, 100],
        per_frame_blend_bit=[0, 0, 0],
        per_frame_disposal_bit=[0, 0, 0],
        has_alpha=False,
    )

    # Case 2: 3-frame 4x4, loop once (loop_count=1: play once total, no repeat).
    write_anim(
        "anim_3frame_loop_once",
        canvas=(4, 4),
        frames=[
            solid((255, 128, 0, 255)),
            solid((128, 255, 0, 255)),
            solid((0, 128, 255, 255)),
        ],
        loop_count=1,
        bgcolor_bgra=bytes([0, 0, 0, 0]),
        per_frame_duration_ms=[50, 50, 50],
        per_frame_blend_bit=[0, 0, 0],
        per_frame_disposal_bit=[0, 0, 0],
        has_alpha=False,
    )

    # Case 3: 3-frame 4x4, loop_count=3 (three plays total).
    write_anim(
        "anim_3frame_loop_three",
        canvas=(4, 4),
        frames=[
            solid((16, 32, 64, 255)),
            solid((64, 32, 16, 255)),
            solid((255, 255, 255, 255)),
        ],
        loop_count=3,
        bgcolor_bgra=bytes([0, 0, 0, 0]),
        per_frame_duration_ms=[40, 40, 40],
        per_frame_blend_bit=[0, 0, 0],
        per_frame_disposal_bit=[0, 0, 0],
        has_alpha=False,
    )

    # Case 4: 10-frame 8x8, loop forever, 10 solid colour steps.
    palette = [
        (255, 0, 0, 255),
        (255, 128, 0, 255),
        (255, 255, 0, 255),
        (128, 255, 0, 255),
        (0, 255, 0, 255),
        (0, 255, 128, 255),
        (0, 255, 255, 255),
        (0, 128, 255, 255),
        (0, 0, 255, 255),
        (128, 0, 255, 255),
    ]
    write_anim(
        "anim_10frame_8x8",
        canvas=(8, 8),
        frames=[stripe([c], size=(8, 8)) for c in palette],
        loop_count=0,
        bgcolor_bgra=bytes([0, 0, 0, 0]),
        per_frame_duration_ms=[60] * 10,
        per_frame_blend_bit=[0] * 10,
        per_frame_disposal_bit=[0] * 10,
        has_alpha=False,
    )

    # Case 5: Blend variant, "Use alpha blending" (blend bit = 0).
    write_anim(
        "anim_blend_over",
        canvas=(4, 4),
        frames=[solid((255, 0, 0, 255)), solid((255, 0, 255, 128))],
        loop_count=0,
        bgcolor_bgra=bytes([0, 0, 0, 0]),
        per_frame_duration_ms=[100, 100],
        per_frame_blend_bit=[0, 0],
        per_frame_disposal_bit=[0, 0],
        has_alpha=True,
    )

    # Case 6: No-blend variant, "Do not blend" (blend bit = 1).
    write_anim(
        "anim_blend_do_not",
        canvas=(4, 4),
        frames=[solid((255, 0, 0, 255)), solid((255, 0, 255, 128))],
        loop_count=0,
        bgcolor_bgra=bytes([0, 0, 0, 0]),
        per_frame_duration_ms=[100, 100],
        per_frame_blend_bit=[0, 1],
        per_frame_disposal_bit=[0, 0],
        has_alpha=True,
    )

    # Case 7: Dispose-to-background variant. Frame 2's `disposal bit = 1` tells
    # the renderer to clear the canvas to the ANIM background (transparent
    # here) before painting frame 3.
    write_anim(
        "anim_dispose_to_background",
        canvas=(4, 4),
        frames=[
            solid((255, 0, 0, 255)),
            solid((0, 255, 0, 255)),
            solid((0, 0, 255, 128)),
        ],
        loop_count=0,
        bgcolor_bgra=bytes([0, 0, 0, 0]),
        per_frame_duration_ms=[80, 80, 80],
        per_frame_blend_bit=[0, 0, 0],
        per_frame_disposal_bit=[0, 1, 0],
        has_alpha=True,
    )

    # Case 8: Mixed per-frame variant. Each frame has a different duration /
    # blend / disposal combination so a parser that reads only the first frame
    # would miss at least one knob.
    write_anim(
        "anim_per_frame_mixed",
        canvas=(4, 4),
        frames=[
            solid((200, 50, 50, 255)),
            solid((50, 200, 50, 180)),
            solid((50, 50, 200, 255)),
            solid((200, 200, 50, 160)),
        ],
        loop_count=0,
        bgcolor_bgra=bytes([32, 64, 96, 255]),
        per_frame_duration_ms=[30, 60, 90, 120],
        per_frame_blend_bit=[0, 1, 0, 1],
        per_frame_disposal_bit=[0, 1, 0, 1],
        has_alpha=True,
    )

    print(
        f"Wrote {len(list(OUT_DIR.glob('*.webp')))} fixtures to {OUT_DIR}",
        file=sys.stderr,
    )


if __name__ == "__main__":
    main()
