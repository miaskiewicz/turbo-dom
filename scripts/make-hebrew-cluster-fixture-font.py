#!/usr/bin/env python3
"""Make an authored box font with one Hebrew multiple-substitution cluster.

Uses the repo-owned ic fixture's SFNT writer. The ccmp lookup maps aleph to
 two box glyphs, so canvas shaping must keep both glyphs in the same cluster.
"""
import importlib.util
from pathlib import Path
import struct

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("ic_fixture", HERE / "make-ic-fixture-font.py")
ic = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ic)
ic.GLYPHS.extend([
    (0x05D0, 500, (50, 0, 450, 700)),
    (0x05D1, 500, (50, 0, 450, 700)),
])
original_tables = ic.tables

def words(*values):
    return struct.pack(">" + "H" * len(values), *values)

def tables():
    result = original_tables()
    # DFLT default language uses feature 0 (ccmp), which runs lookup 0.
    script = words(1) + b"DFLT" + words(8) + words(4, 0) + words(0, 0xFFFF, 1, 0)
    feature = words(1) + b"ccmp" + words(8) + words(0, 1, 0)
    # MultipleSubst: glyph 5 -> glyphs [5, 5]. Coverage is format 1.
    substitution = words(1, 14, 1, 8, 2, 5, 5, 1, 1, 5)
    lookup = words(1, 4) + words(2, 0, 1, 8) + substitution
    result[b"GSUB"] = words(1, 0, 10, 10 + len(script), 10 + len(script) + len(feature)) + script + feature + lookup
    return result

ic.tables = tables
if __name__ == "__main__":
    target = HERE.parent / "crates/turbo-dom-layout/assets/fonts/ic-fixture/HebrewCluster.ttf"
    target.write_bytes(ic.font())
