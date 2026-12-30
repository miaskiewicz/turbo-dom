#!/usr/bin/env python3
"""Generate 8 high-bit AVIF fixtures for turbo-dom#673 AVIF high-bit path.

The 10/12-bit depth path of turbo-dom-raster's AVIF decoder (`avif` feature)
is exercised across chroma subsampling and the alpha channel: 10-bit 4:4:4,
10-bit 4:2:0, 12-bit 4:4:4, 12-bit 4:2:0, each with and without alpha.

The source image is an 8x4 grid of eight 2-pixel-wide colour cells that cover
the YUV paths (primaries, mid, secondaries, grey). The alpha pattern cycles
0, 64, 128, 192 across the image so partial-alpha pixels appear in every cell.

4:4:4 cases use identity matrix (matrix 0, GBR mapping), 4:2:0 use BT.601
matrix (6), both at full range. The CICP triple keeps sRGB primaries and
transfer so Chrome 158 shows the image without colour management.

Outputs under crates/turbo-dom-raster/tests/fixtures/images/avif/high-bit/
and a SHA-256 manifest. Used by scripts/avif-high-bit-chrome-control.mjs and
crates/turbo-dom-raster/tests/avif_high_bit_chrome.rs.

Needs libavif's `avifenc` on PATH. Usage: python3 scripts/make_avif_high_bit_fixtures.py
"""
import hashlib
import struct
import subprocess
import tempfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "crates/turbo-dom-raster/tests/fixtures/images/avif/high-bit"
W, H = 8, 4
PIX = [
    (255, 0, 0), (255, 0, 0), (0, 255, 0), (0, 255, 0),
    (0, 0, 255), (0, 0, 255), (255, 255, 255), (255, 255, 255),
    (255, 0, 0), (255, 0, 0), (0, 255, 0), (0, 255, 0),
    (0, 0, 255), (0, 0, 255), (255, 255, 255), (255, 255, 255),
    (255, 128, 0), (255, 128, 0), (0, 128, 128), (0, 128, 128),
    (255, 0, 255), (255, 0, 255), (128, 128, 128), (128, 128, 128),
    (255, 128, 0), (255, 128, 0), (0, 128, 128), (0, 128, 128),
    (255, 0, 255), (255, 0, 255), (128, 128, 128), (128, 128, 128),
]


def alpha_at(x: int, y: int) -> int:
    return (x * 32 + y * 64) % 256


def png(rgba: bool) -> bytes:
    channels = 4 if rgba else 3
    colour = 6 if rgba else 2
    rows = []
    for y in range(H):
        row = bytearray([0])
        for x in range(W):
            r, g, b = PIX[y * W + x]
            row.extend([r, g, b])
            if rgba:
                row.append(alpha_at(x, y))
        rows.append(bytes(row))
    raw = b"".join(rows)
    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))
    ihdr = struct.pack(">IIBBBBB", W, H, 8, colour, 0, 0, 0)
    idat = zlib.compress(raw, 9)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", idat) + chunk(b"IEND", b"")


CASES = [
    ("hb-10-444",       10, "444", False, "1/13/0"),
    ("hb-10-420",       10, "420", False, "1/13/6"),
    ("hb-12-444",       12, "444", False, "1/13/0"),
    ("hb-12-420",       12, "420", False, "1/13/6"),
    ("hb-10-444-alpha", 10, "444", True,  "1/13/0"),
    ("hb-10-420-alpha", 10, "420", True,  "1/13/6"),
    ("hb-12-444-alpha", 12, "444", True,  "1/13/0"),
    ("hb-12-420-alpha", 12, "420", True,  "1/13/6"),
]


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        (tmp / "src-rgba.png").write_bytes(png(True))
        (tmp / "src-rgb.png").write_bytes(png(False))
        for name, depth, yuv, alpha, cicp in CASES:
            src = tmp / ("src-rgba.png" if alpha else "src-rgb.png")
            dest = OUT / f"{name}.avif"
            args = [
                "avifenc",
                "-q", "100",
                "--qalpha", "100",
                "-d", str(depth),
                "-y", yuv,
                "--cicp", cicp,
                "-r", "full",
                str(src), str(dest),
            ]
            subprocess.run(args, check=True, capture_output=True)
    names = sorted(p.name for p in OUT.iterdir() if p.name != "IMAGES.sha256")
    lines = [f"{hashlib.sha256((OUT / n).read_bytes()).hexdigest()}  {n}" for n in names]
    (OUT / "IMAGES.sha256").write_text("\n".join(lines) + "\n")
    print(f"{len(names)} AVIFs -> {OUT}")


if __name__ == "__main__":
    main()
