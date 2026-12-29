# #668: bounded native clipping query repair

This repairs overflow hit-query edges under #668. It does **not** close #668, qualify a complete browser geometry host, or claim a package/release validation.

The exact validated checkout was `508175ae4e1fbc64e05fb657a15e2479e84c3f90`. Its 24 owned source/control inputs match the feature source frozen at `3a50decd4`. Full layout-source hashes, commands, actual binary identities, original failures, unit logs and profiles are preserved in [exact-proof.tar.gz](exact-proof.tar.gz); [FILES.json](FILES.json) checks every archived payload byte. [SUMMARY.json](SUMMARY.json) gives the bounded result.

Archive SHA-256: `7a56d8810f015b27bd26e8af7a83413de119465d5c9b73877be4cc143d7782a3`.

FILES.json SHA-256: `62cd67929c9d79c1d016ac56899a22ad0571a938ab570c76b494a3228bd2db53`.

## Behavior and scope

Independent Chrome 158.0.8127.88 controls show that an overflow clip intersects a one-CSS-pixel hit-query square. The input passes through a float point conversion before flooring to a 1/64 CSS-pixel layout unit. Its geometry is independent of the recorded DPR 1/2. A global epsilon, inflated clipping rectangle, or inverse bounding-box approximation cannot preserve the measured skew/rotation corner negatives.

The implementation keeps the common convex query/rectangle intersection across owning ancestors. Two separated clips, or clips sharing only an edge, remain empty even when both individually intersect the original query. The existing native hit transform supplies the previously established paint-origin snapping; layout bounding rectangles are not moved to manufacture a hit.

Legacy `clip:rect()` rectangles join this common region using their existing native parser, border provenance and transform. Existing point-based clip-path checks stay in place. If a new rectangle/query extension also encounters an unproved shape, the operation returns `native mixed clip query intersection unavailable`. This conservative boundary includes clip-path values that happen to look rectangular; this slice does not certify their complete joint-region semantics. Mathematical `contains()` remains a point predicate.

The production changes are confined to `cssom_view/hit.rs` and its `hit/query_area.rs` helper. No parser admission, public method signature, V8 fork, SDK or paint algorithm changes are included. Public overflow `clipped()` retains its result/error interface. The old cubic work cap of 65,536 remains intact.

## Actual functional results

| Actual run | Result |
| --- | --- |
| Initial stock-source diagnostic | Fixture stylesheet was omitted from the native test join; original failed log/source receipt retained, not counted as a valid edge red. |
| Corrected stock-source RED | Two independent edge units fail; real public generic `scale(0)`/`scale(1e200)` guard unit passes. Source `17caa5d28`, saved binary SHA `7a5b60998edcf0ff5546a9dd82022579cab93e204897e121a323f9c3857b5d2a`. |
| Exact GREEN | Seven new units pass, including the actual admitted-node/work limits. |
| Retained native regressions | 110 pass: five basic hit, 44 clip, 56 ownership and five stacking tests. Their original Chrome 159/158 controls are not relabelled. |
| Strict normal lint | Layout `--all-targets` Clippy with `-D warnings` passes, zero warnings. |
| Static checks | Owned Rustfmt, Rust complexity ≤9, five collector Biome checks, collector allowlist SHA and original WPT resource SHA checks pass. |

The original 3,840 edge/scroll/degenerate/containment comparisons and 216 additional opposing-clip comparisons all match Chrome exactly. The mixed corpus retains all 432 rows: legacy rectangles give 108 PASS; the other shapes give 192 PASS and 132 explicit UNSUPPORTED. There are zero FAIL, XFAIL or XPASS rows in that mixed run. The seven green Rust tests do not turn those 132 unsupported comparisons into Chrome passes. Raw rows are archived separately from the unit-test success status.

The plain/identity/translate/fractional-translate/rotate/skew/scale/reflection, nested clip and corner controls retain both Chrome DPR records. The native tests compare CSS-unit geometry against those records; they do not claim a new DPR-specific raster backend. Ordinary binary SHA: `20b8560cc2da36d5a533805066bfe35939b44a524d35f95623d9cc4e4f935e73`.

## Exact unit coverage and its limits

The existing selective wrapper instruments only the actual layout **unit-test** crate, using Rust 1.98.0 and LLVM 22 source-branch instrumentation. No global `RUSTFLAGS`, integration/application profiles, IR proxy or floor change was used. The instrumented binary SHA is `b25558f79448cd6cc246c8a6cc632890263027740115ac0705c9c65560a47ac7`.

An initial profile-driver attempt failed before executing a unit because `copyfile` omitted the executable mode. That failure receipt remains in the packet. Its unchanged compiled binary was then made read-only/executable and used for the real continuation: all 117 selected units pass, five fresh raw unit profiles merge, and LLVM exports both complete selected-file source maps and the changed-production projection.

Measured changed production coverage is **165/165 executable lines and 34/34 mapped source branch arms**. No changed production line or mapped arm is excluded. Test modules and unchanged production lines are outside that delta; the raw selected-file exports remain available for independent projection. `--skip-functions` omits function-detail tables, not source line/branch maps.

This is **100% mapped source-branch coverage**, not a claim that LLVM measures every language/control category. In particular:

| Not separately mapped by LLVM 22 here | Actual supplemental public evidence |
| --- | --- |
| `match` outcomes `Some(false)` / `Some(true)` / `None` in the legacy join | Disjoint legacy controls reject; positive shared-strip legacy controls join; the no-clip, `clip:auto` and non-box real-DOM cases take the fallback. |
| Terminal positive/zero comparison in `has_area()` | Positive region controls hit; the plain and rotated opposing shared-edge controls reject. Collapsed transforms and zero dimensions are also exercised through real public snapshot paths. |
| Implicit `Option`/`Result` and `?` paths | The admitted depth-32/2,000-leaf public query returns the real work-budget error through the query stack; ordinary and legacy controls succeed. These are behavioral controls, not separately measured arms for every syntactic propagation site. |
| Defensive absent native-hit matrix | Preserved rather than fabricated or removed for coverage. `LayoutSnapshot`'s geometry vectors are private. All generic/live construction converges on the single snapshot construction and `geometry::collect`; `geometry::append` pushes a hit matrix and fragment at the same index, and source indices refer to those fragments. The selected border therefore has its matrix. Exact construction source is archived. |
| MC/DC, compiler-generated IR branches, library-internal allocation/error branches | Not measured or claimed as 100%. No private invalid polygon or snapshot internals were injected to imitate these categories. |

The removed polygon-length guard has a local structural proof: the square starts with four vertices. Clipping a nonempty closed polygon emits zero, all `n`, or retained vertices plus two crossings per retained component; with boundary duplicates preserved, every nonempty result has at least three entries. The caller returns immediately on zero. This proof replaces an impossible private-state test, not a coverage exclusion.

## Work and lifetime bounds

Query polygon buffers allocate only on an applicable rectangle and are reused across candidates of the same public hit query. Reset clears region state but not the query-wide work counter. Each edge charges its actual input vertex count **before** processing; total work is capped at `live::MAX_NODES * 16 = 800,000`, with an explicit error on exhaustion. The subtraction/addition are safe because the private counter starts at zero and is updated only after the remaining-budget check.

An edge emits at most two vertices per visited input vertex. Thus buffer lengths, as well as work, are bounded by that same finite budget; retained storage is reused rather than allocated per ancestor or candidate. This is a geometry/allocation-request bound, not an independently measured process-RSS ceiling or an allocator-success guarantee.

The actual boundary unit admits 49,984 ordinary leaves under one clip, checks the captured source count is near the existing 50,000-node cap, and successfully hits those leaves. A single rectangle consumes four vertices over four edges: 16 visits per candidate, so the existing 50,000 ordinary-candidate bound fits 800,000 visits. The separate admitted depth-32/100-leaf case succeeds; depth-32/2,000-leaf case fails closed on real work. No counter was edited or private state manufactured.

## Original WPT and host qualification

Four original WPT files at revision `e4262470e942d456c363f674c6b5eec749845aca`, with their original helper, harness, license and resource hashes, run unchanged in pinned Chrome: 24/24 assertions pass across DPR 1/2. A completion observer is appended to the harness before assertions, with its own recorded hash. No test assertion is rewritten. The first observer attempt registered too late and stalled; that attempt is not counted as a pass.

The standalone browser-env document probe has no genuine layout/geometry host. The npm native/WASM parser paths in spec/Chrome modes likewise have no qualified live geometry backend for these originals. Their geometry WPT status remains **UNSUPPORTED**, not a synthetic pass and not a Rust-layout-unit pass. No `getBoundingClientRect` or `elementFromPoint` stand-in was installed. Native layout/API comparisons above are genuine but are not execution of the original WPT scripts.

## Inspect the portable packet

From the repository root, verify without extracting or executing archived inputs:

```python
import hashlib, json, pathlib, tarfile
root = pathlib.Path("docs/evidence/dom-conformance-v0.8.12/issue668-hit-query")
manifest = json.loads((root / "FILES.json").read_text())
with tarfile.open(root / "exact-proof.tar.gz", "r:gz") as archive:
    for name, record in manifest["files"].items():
        data = archive.extractfile(name).read()
        assert len(data) == record["bytes"]
        assert hashlib.sha256(data).hexdigest() == record["sha256"]
print("Exact archived bytes verified")
```

The large ordinary/instrumented binaries remain in the protected validation evidence directory under `.evidence/issue668-hit-query/`, with hashes in the packet; they are not embedded in this Git archive. The packet preserves raw profiles and exact exported maps/receipts. Rebuilding at a later source or toolchain does not relabel this source-specific proof. Parent release ownership includes any later combined validation, merge, push and issue decisions. This agent performed no remote feature push, PR, tag, publication or manual CI dispatch.
