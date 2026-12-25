# Token lists and XML limits — work in progress

#290 has a complete tested policy decision; close it after pushing this merge.
#671 is partial and stays open. No PR is authorized. #290 retains the bounded policy
described in `docs/XML-RESOURCE-LIMITS.md`; it is not an unbounded-parity change.

`tokenlist-native-mutation-quirks` is a separate npm profile decision. Its
independent `readonly-tokenlist-mutations` Chrome158 control is
`harness/dom-wpt/oracles/tokenlist-index-0812-chrome158-v3.json`. Chrome returns
true for quiet Reflect writes/definitions without changing tokens, including
explicit nonconfigurable definitions. Object.defineProperty and strict indexed
assignment throw. Web IDL's readonly legacy-platform algorithm rejects Reflect
writes instead. The distinction is not implemented by patching Reflect/Object.

The candidate reuses the existing public-V8 interceptor addon, without changing
its C++ code or V8 fork. It selects that path only for documents already using
the qualified native collection backend. All211 fresh Chrome descriptor/index
controls match on the local qualified host. This is not a cross-platform or
portable JS/WASM parity claim: the existing addon remains narrowly qualified,
and the Proxy fallback cannot truthfully claim a nonconfigurable definition
succeeded while hiding its actual descriptor. That fallback gap stays visible.

The new per-window token-list constructors/prototypes are distinct, retain
Object.prototype as parent, and preserve borrowed Array iterator methods.
The WPT title about Array inheritance tests method identity; pinned Chrome
does not put Array.prototype in the token-list prototype chain. The original
six assertions now pass in both real Rust modes and both npm parser/mode pairs.
The new npm route uses one actual engine-owned Node global. Window/global and
Array intrinsic identities are checked; original inline source is not rewritten.
Old split-VM provisional evidence stays unchanged. These already selected DOM
cases are not counted as new variants in the later200-case expansion.

Lifetime tests found an actual reset alias: a retained token list read the next
document's reused buffer. Creating a list now materializes its owner's attribute
rows once, so reset and later adoption retain the right data. This is a targeted
token-list fix, not a claim that all arbitrary old node wrappers survive reset.
Brand/missing-argument errors use captured TypeError; lazy prototype creation
does not read guest-replaced Object/Function globals. Nine focused token-list tests pass; the complete scoped Node cohort passes36.
The new dispatcher module has measured33/33lines,32/32mapped branches and5/5
functions in unit coverage. All changed JS production maps measure69/69lines and66/66branches in unit
tests. No exclusions or CI floor changes were used. The normal commit gate passes2816tests,0failures,7unchanged optional skips
and2existingTODOs;100%lines/functions,97.54%branches.

A redundant default parameter in private parseMarkup was removed to meet
CC<=9. All four callers pass the captured realm explicitly, and the private
node accessor returns a realm or null. No caller uses the discarded default.

Two Rust XML units pass, covering the exact byte budget and public specified/
default attribute parses at20versus21entity references. npm native/WASM probes
retain the two deliberate large-attribute deviations in both modes. The related
original internal-subset WPT passes in pinned Chrome and all six Rust/npm runs.
No production XML limit is raised; Rust production code is unchanged.

The direct control ID is `native-tokenlist-index-mutations`. The interface is
https://dom.spec.whatwg.org/#interface-domtokenlist and its readonly exotic
property algorithm is defined by
https://webidl.spec.whatwg.org/#legacy-platform-object-defineownproperty.

The first full normal hook caught two existing module-constructor instanceof
failures. Module DOMTokenList now recognizes actual private-branded lists even
with a window-owned prototype; each window still uses its own prototype chain.
Forged prototypes and subclass membership have negative controls. Existing
token-attribute assertions were retained unchanged. Failed gate log is preserved.

Feature `8d84cf51e91c838d13b3f0a868c962bed8154b5d` merged at `f3c292d699cfabdbb504823e8e0f01ee2baad036`. No PR, tag or publish.
