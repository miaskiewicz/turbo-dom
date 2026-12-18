#!/usr/bin/env python3
"""Make authored SFNT inputs that SVG simple text geometry must decline.

Reuse the IcFixture writer, with real table checksums and usable box outlines.
One face has a negative hhea ascender. Another ligates then expands ASCII ab,
retaining two glyphs but assigning both to one two-character source cluster.
"""
import importlib.util
from pathlib import Path
import struct

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("ic_fixture", HERE / "make-ic-fixture-font.py")
ic = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ic)
original_tables = ic.tables


def metric_tables():
    result = original_tables()
    hhea = bytearray(result[b"hhea"])
    struct.pack_into(">h", hhea, 4, -200)
    result[b"hhea"] = bytes(hhea)
    return result


def words(*values):
    return struct.pack(">" + "H" * len(values), *values)


def cluster_tables():
    result = original_tables()
    script = words(1) + b"DFLT" + words(8) + words(4, 0) + words(0, 0xFFFF, 1, 0)
    feature = words(1) + b"ccmp" + words(8) + words(0, 2, 0, 1)
    # First ligate a+b to a; then expand a to distinct a+b glyphs.
    ligature = words(1, 18, 1, 8, 1, 4, 2, 2, 3, 1, 1, 2)
    multiple = words(1, 14, 1, 8, 2, 2, 3, 1, 1, 2)
    first = words(4, 0, 1, 8) + ligature
    second = words(2, 0, 1, 8) + multiple
    lookups = words(2, 6, 6 + len(first)) + first + second
    result[b"GSUB"] = words(1, 0, 10, 10 + len(script), 10 + len(script) + len(feature)) + script + feature + lookups
    return result


ic.tables = metric_tables
if __name__ == "__main__":
    target = HERE.parent / "crates/turbo-dom-layout/assets/fonts/ic-fixture/UnusableMetrics.ttf"
    target.write_bytes(ic.font())
    ic.tables = cluster_tables
    target = target.with_name("AsciiCluster.ttf")
    target.write_bytes(ic.font())
