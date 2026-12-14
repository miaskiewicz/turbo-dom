# Attribute read microbenchmark

This local debug-build measurement is not a release throughput claim. The
probe performs 200,000 calls per method and spelling after warmup, with three
alternating processes per build. Times below are medians in milliseconds.
The parent is the pre-fix source `b68db548`; the baseline has the XML lookup
fix before this optimization; the optimized build has the same browser source
as `73703b7d` (SHA-256 `3b90f2f3af13658f7693a053ce6ffb45a8a9b6a3f2b15119896d10e27045fa45`).

| Build | get lowercase | get uppercase | has lowercase | has uppercase |
| --- | ---: | ---: | ---: | ---: |
| Pre-fix parent | 978 | 977 | 841 | 854 |
| Merged fix, before optimization | 1325 | 1479 | 853 | 1012 |
| Optimized, paired with merged fix | 988 | 1147 | 840 | 1016 |
| Optimized, paired with pre-fix parent | 998 | 1161 | 842 | 1007 |

Baseline and optimized builds were alternated separately from the parent and
optimized pair. Uppercase names still need an owner-document mode check, so the
optimized build remains slower than the pre-fix parent for that spelling.
Primitive strings skip the extra owner recapture; coercible objects still
recapture after guest code runs.

The Rust debug `parity_probe` binaries had SHA-256 values:

- Parent: `446779175d844aa88fa594aa9fc0267643e186974af7e79eddec39676263e685`
- Baseline: `874eb0089f3e9e20d88354d2acd46e9ec2d7eb5f32c2be38e7f18926db0f33b0`
- Optimized: `9471fd7bf6d000aa7476dd1916757a20284969a6dc502b830680d8636d98685e`

The probe SHA-256 is `f190471a48b236fed88994df4b653178fbca3bf1706a4f0b67ebfe1cacd3d4ac`.
