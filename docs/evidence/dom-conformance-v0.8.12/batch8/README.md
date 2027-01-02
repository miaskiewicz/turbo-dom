# Batch 8: bounded counter math and fast token reads

#669 is committed as `1f256d80`. #614 also has a tested implementation; see
[TOKEN-CONTAINS.md](TOKEN-CONTAINS.md).
Both changes are merged at `4953a1ab137ee19b7992902e5a512017e90d4364`. Release push was independently verified at `82f152f29`; both issues are closed.

The counter parser uses CSS-typed number/angle/length/time/frequency/resolution
values for the remaining math functions. The native setter preserves symbolic
CSSOM expressions where required. It handles nested non-finite values, signed
zero, trig boundaries and precision-sensitive angles without raising the old
64-level, 1,024-token or 8,192-unit descriptor budgets. The exponential dependency
parser remains restricted to its prior shallow bound. Inputs outside the retained
resource limits are declined, even when Chrome accepts them.

Pinned Chrome 158.0.8127.88 initially exposed342 mismatches among465 admitted-depth
controls. The final real native setters match789 rows in each of the Chrome and
strict modes, executing the unchanged original probes. These comprise465 bounded
math rows,183 typed-context rows,116 guard rows and25 descriptor rows. The pure
unit suite also checks48 Chrome rows at initial font preferences16/12/24 and243
old deep-math rows. The historical font8 control observed Chrome's9px minimum
logical-font clamp; it remains evidence, while the unclamped12/24 control is used
for comparison. Resource-boundary64/65 observations are not counted as matches.

Descriptor ordering reads the trusted native initial-font preference. It does
not call page-replaced getComputedStyle. A borrowed setter uses the rule creator's
private setter closure, so parent12px and child24px preferences stay distinct.
The actual two-window test also rejects guest descriptor/parser shadows.

Real instrumented native unit runs pass26 CSS-counter tests and28 pure-parser
tests. Source-coordinate LLVM coverage measures695/695 changed production lines
and250/250 mapped branch outcomes. Test-only helpers/modules are identified and
removed from the production denominator; no production exclusions or threshold
changes are used. Original embedded JS measured2/2 changed lines and2/2 mapped
branch outcomes through the real native unit tests. LLVM IR regions are retained
but are not relabeled as branches; MC/DC is not measured. Strict browser-library
Clippy and Rust format pass. Raw profiles, original failures, source hashes,
commands and binary identity are retained in `.evidence/release-0.8.12/`.

The related original WPT CSSCounterStyleRule system setter/getter file has9
subtests and pinned resource hashes. Chrome and both Rust modes pass; the final native adapter refresh
also passes all nine original assertions in each mode. The npm native Chrome baseline reports9 unexpected failures
because the CSSCounterStyleRule is absent; those failures are retained, not
reclassified as passes. The broader npm CSS/WPT issue676 stays open. These CSS
cases do not count toward the later200+ additional DOM-only WPT variants.

No PR, tag, publication or V8 fork change.

Both normal feature hooks pass 2,816 tests, zero failures, seven unchanged optional skips
and two existing TODOs. Runtime lines/functions are100%; branches97.52%/97.53%.
The combined final binary also passes all26 related counter-math tests.
