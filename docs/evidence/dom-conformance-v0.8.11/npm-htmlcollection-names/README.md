# HTMLCollection ID priority

`htmlcollection-id-priority` is an intentional Chrome compatibility difference.
The DOM standard at https://dom.spec.whatwg.org/#dom-htmlcollection-nameditem
selects the first element in tree order matching either ID or HTML name. In the
`htmlcollection-name-before-id` direct control, an earlier `i` has name `bar`
and a later `b` has ID `bar`. Pinned Chrome for Testing 158.0.8127.88 returns
`b` for both `namedItem('bar')` and property lookup. The npm path follows that
observed behavior. This control is direct; it is not claimed to be a WPT case.

The raw pinned control is
`harness/dom-wpt/oracles/htmlcollection-priority-chrome-158.json`. Its collector
and Chrome executable hashes are checked by the deviation registry. Run the
collector in `scripts/htmlcollection-priority-chrome-control.mjs` with the
pinned Chrome executable and playwright-core module path to reproduce it.

This change does not implement all legacy collection proxy behavior. Existing
expando and indexed-property mutation gaps remain. A numeric supported name
can duplicate an index in Chrome's raw own-key list; a JavaScript Proxy cannot
return duplicate keys, so that case remains different. The npm runtime also
exposes internal fields such as `__attrs`, `__attrIdx`, and `__buf`; malicious
overrides of those fields remain a broader runtime limitation.

A local alternating smoke benchmark parsed and queried 300 elements for 500
iterations per sample. Across five samples, median elapsed time was 43.69 ms
before and 46.88 ms with private collection fields, about 7.3% longer. This is
a small local sample, not a production performance result.
A follow-up reused the existing private Element brand for collection ownership
and removed the two additional private fields. Five alternating samples with the
same 300-element, 500-iteration fixture gave median elapsed times of 124.79 ms
before and 121.21 ms after. This noisy, small sample showed no slowdown; it does
not establish production performance. Foreign elements retain a private
namespace certificate, including after adoption.
