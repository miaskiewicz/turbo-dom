# Range value spelling

The [HTML range sanitization algorithm](https://html.spec.whatwg.org/multipage/input.html#range-state-(type=range))
preserves a valid in-range value without a step mismatch. Strict npm retains
that original spelling. The separate `range-value-serialization` decision
records the measured Chrome behavior for the same public setter.
Exact direct control: `range-value-serialization`; pinned oracle:
[`harness/dom-wpt/oracles/range-value-serialization-chrome158.json`](../../harness/dom-wpt/oracles/range-value-serialization-chrome158.json).

Pinned Chrome158 changes `0.30000000000000004` to `0.3`. Its range path uses
bounded decimal input and fractional output, while preserving more integer
digits. A global binary64 precision round would give incorrect integer,
leading fractional-zero and exact step-grid results. The private formatter
runs after the existing exact grid decision. The integer grid fast path
stays in place. Ordinary number inputs and general JS numbers are unchanged.

The original and fresh controls retain fixed/scientific boundaries, carry,
signed zero, subnormal and maximum finite numbers, and the prior follow-up
cases. Source audit: Chromium's `Decimal::FromString` and `Decimal::ToString`,
and `RangeInputType::Serialize`; the executable control, not a source guess,
defines the pinned Chrome result. The current main source audit is supporting
research, not a claim that its commit equals the pinned browser build.

This direct HTML behavior is outside the DOM-only WPT denominator. The native
profile table recognizes the independent decision; this batch changes npm
range serialization and does not claim a new native range serializer.
