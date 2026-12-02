# Native frozen document base URL (#593)

The native binding retains the document-owned resolved base across same-document
URL changes. It selects the first light-document HTML base. Connected HTML base
insertion/removal/movement refreshes that value, including structural events in
shadow trees; href/target attribute changes refresh it only in the light document,
including inactive bases and same-value assignments. Unrelated attributes preserve
it. Empty/HTML-ASCII-whitespace-only hrefs use the current fallback URL. Other C0
characters are parsed and frozen, as the independent Chrome control demonstrates.
HTMLBaseElement.href itself resolves against the current fallback.

Parsed/inert documents initialize their own state. The first trusted host URL seeds
a newly attached document independently of its predecessor's URL. Actual document
URL and inherited fallback base remain separate for about:blank auxiliary windows;
empty form actions use the actual document URL. Rejected auxiliary surface setup
does not seed a new native base. Existing URL reflection, form actions, window.open
and hyperlink admission consume the same frozen value. No new popup/navigation
capability or policy bypass is introduced.

Native mutation bookkeeping reads the native tree without author getters. It
excludes template-content fragment ancestry from document membership and keeps
light membership separate from shadow-including structural event provenance.
State-preserving moveBefore explicitly notifies the base lifecycle before custom
element moved callbacks, including identity/order no-ops; unrelated ancestor class
changes do not force a refresh.

## Independent causal evidence

Original production source was executed first. With `<base href=assets/><a href=edit>`
at `https://example.com/shop/list`, a trusted same-document URL update to `/new/list`
changed the anchor to `/new/assets/edit`, rather than the frozen `/shop/assets/edit`.
The causal assertion failed in `/private/tmp/td-593-red.log` and passes on the fix.

The existing auxiliary window.open path independently failed after a same-owner
URL update: `/new/assets/report` instead of `/root/assets/report`
(`/private/tmp/td-593-aux-red.log`). The fixed open and hyperlink consumers pass.
A separate about:blank consumer control caught actual document.URL and empty form
.action incorrectly becoming the inherited fallback; it now retains about:blank
while baseURI/base.href/relative anchors use the inherited base.

Exact actual Chrome Stable 158.0.8127.88 / V8 15.8.62.31 controls are committed in
`crates/turbo-dom-browser-env/tests/oracles/frozen-base-593/`. The public native
comparison executes the unchanged 31-row lifecycle, 22-row mutation/conversion,
19-row Attr/whitespace, 4-row trusted-intrinsic, 6-row C0, 12-row nested/order,
14-row state-preserving move, 9-row invalid-form, 5-row template and 12-row shadow
probes: **134 observations**, comparing every field. Recorded probe hashes and
Chrome/V8 identity are checked. Portable collectors retain fresh official channel
metadata and executable/probe/collector hashes and refuse overwrites.

Five moveBefore no-op variants were causally red and now green. All nine malformed
form action cases were independently red and now canonicalize their suffix through
the URL parser, preserving the existing invalid-authority serialization. The C0
predicate was tested red with the overly broad predicate, then corrected to HTML
ASCII whitespace. Template provenance controls pass without accessing content,
after history changes, and after moving content into head. Stage-separated Chrome
shadow controls distinguish structural resets from attribute inverses; earlier
unrecorded assumptions about a mixed insertion/attribute sequence were discarded.

Additional native checks cover document.open/write/close, reused-context attachment
and trusted URL order, forced V8 GC followed by positive disconnected reclamation,
and a zero-reclamation repeat. Both collections retain connected frozen provenance.

## Bounded mutation work

A public exclusive Tree allocation watermark enumerates only new identities after
one initial live-handle scan. Collection preserves the watermark and never reuses
IDs; it is not a validity or live-node-count API. The native cache prunes reclaimed
candidates, compares attributes by borrow, and uses an index map for member lookup.
An exact public connected-document checkpoint skips detached-only changes; None is
never a hit. Conservative StyleScope generations avoid ordering walks for unchanged
placements. Dirty proofs recheck order rather than pretending to prove a base event.
A short-circuit Tree::any_child prevents walking unrelated trailing siblings when an
ordering check is necessary. Neither Tree.version nor checkpoint contracts change.

Deterministic operation controls, not timing claims:

| Fixture | Before | Final |
| --- | --- | --- |
| Two bases, 100 unrelated prefix and 100 tail siblings, 25 ordinary writes | 5,075 child visits | 0 child visits; 50 member lookups |
| 100 bases, 25 ordinary writes | exceeded 2,500 member-lookup budget | 2,500 lookups; 0 child visits |
| 25 retained detached base creations | 325 prior-candidate visits | 0 prior-candidate visits |
| 50 ordinary writes with no bases, then one new div | allocation cursor control | 0 old allocations examined, then 1 new allocation |

## Validation and limits

The preceding frozen candidate passed full native package normal and snapshot gates,
**1,296 passed / 6 ignored each**, before the final review batch above. Final-source
focused normal/snapshot controls, the 27-test auxiliary suite, both new core API
controls, existing URL/Typed OM controls, strict all-target Clippy and scoped rustfmt
checks passed; raw log hashes and scope are recorded in the JSON receipt. The root
release integration owns final **combined-graph** full normal/snapshot and core 100%
/browser-env 97.6% coverage gates. Floors and limits remain unchanged.

The matching existing macOS V8 SDK was reused. No new SDK, downstream Surf acceptance,
full browser navigation parity, or measured runtime speedup is claimed.
