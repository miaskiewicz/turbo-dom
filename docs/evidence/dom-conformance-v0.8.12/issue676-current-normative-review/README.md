# #676 current normative review: no PI validation change justified

This read-only review binds the original188 PI validation failure rows and the four other strict residual rows to current official sources. It makes no runtime edit, test execution, expectation change or issue-state change. All192 raw strict failures remain failures. Root `de9e7830641a2faf7f1dce65193ca7c9a47b927a` and this checkout have byte-identical PI and click-activation source blocks; their exact hashes are in the manifest.

## PI setter rules

Current DOM snapshot `b86566b9cb3a6bd21feaf0ebc9e8c61a78f68111` checks a valid attribute local name for PI setAttribute/toggleAttribute. The setter then stores the string value; it has no XML Char rejection step. Its local-name rule is the existing delimiter blacklist, not XML Name. Both current source and the prior `dcd2afda27250eb3e76b1c1b0a80d4ab4625bf56` snapshot agree. [Current DOM §4.13](https://dom.spec.whatwg.org/commit-snapshots/b86566b9cb3a6bd21feaf0ebc9e8c61a78f68111/#dom-processinginstruction-setattribute), [name validation](https://dom.spec.whatwg.org/commit-snapshots/b86566b9cb3a6bd21feaf0ebc9e8c61a78f68111/#valid-attribute-local-name).

The original WPT cites proposal1524 for stricter XML rules. The primary GitHub API now confirms that proposal is OPEN, unmerged, at head `9779dcffe8d64243729bba9e7d7486c3716c7990`. Its exact diff introduces XML Name/Char checks missing from the published algorithm. Those draft checks must not silently replace current strict policy. [DOM PR1524](https://github.com/whatwg/dom/pull/1524).

The56 value failures are14 strings in each html-dom/html-parser/xml-dom/xml-parser family. The132 name failures are33 names in each family. Pinned Chrome158 produces the same failing assertions. The original source SHA548db2d2e27ec4258022dab01e475879290399b5f1281d5b5c9c189c8c6e166c, full rows, resources and actual reports remain in the packet. These are a frozen-WPT proposal/current-standard mismatch; no raw row is relabeled PASS or XFAIL.

This conclusion also matches the already checked-in v0.8.11 `pi-current-standard` review and its unit fixture, which deliberately accepts `$draft-name`, `0draft-name` and NUL values. Existing `pi-attribute-values` selects whitespace parsing/serialization policy; it is not permission to impose draft validation.

## Existing predicates and API boundaries

`pseudoAttributeName` already applies current local-name rejection through captured RegExp execution. `pseudoXmlCharacter` and `pseudoValue` correctly validate XML pseudo-attribute parsing, where XML grammar applies. `processingInstructionName` supplies XML Name grammar, with separate surrogate guards in its current callers. `validProcessingInstructionTarget` has target-specific Chrome decisions and must not be reused as an attribute-name validator.

setAttribute first checks the private PI brand and argument count, then coerces name and value in order, validates the name, and only then reads/mutates the private attribute cache. toggleAttribute similarly checks brand/arity/name before mutation. getAttribute/hasAttribute/removeAttribute have no new-name validation step. Private owner state governs parsing/serialization and follows adoption; public ownerDocument shadows do not select policy. No changes are proposed to these boundaries.

If proposal1524 later becomes accepted scope, the smallest prospective patch would validate the coerced name and value before reading/mutating the cache, sharing the XML character predicate and a surrogate-safe captured XML Name check. It would also validate toggleAttribute names while leaving lookup/removal untouched. That is a conditional future plan, not an authorized current fix.

Any future unit plan must cover current/draft policy separately, valid colons/non-ASCII/non-BMP names, invalid controls/lone surrogates, string/missing/Symbol arguments, name-before-value coercion, reentrant data/adoption changes, poisoned prototype hooks, forged/Proxy receivers, unchanged data/observer/Range state on rejection, genuine foreign owners and borrowed methods. Every changed handwritten line and mapped branch would need genuine unit coverage. The original full755-ID PI source would remain unchanged in native/WASM ×Chrome/spec, with exact resources and all failures retained. No such code or execution starts here.

## Four remaining strict residual rows

The one PI html-parser `a=">"` verbatim-data assertion conflicts with HTML's PI data state: `>` emits the token without a quote-sensitive state. The original raw failure and matching Chrome result stay visible. [Pinned HTML tokenizer](https://html.spec.whatwg.org/commit-snapshots/dfb63a41172a0a91253f9165cf6db69cd6a396ca/#processing-instruction-data-state).

Both tentative click-morph tests change a checkbox/radio to date during the listener, then cancel. HTML's canceled-activation branches inspect the current type. Neither branch applies after that change, and the type-change algorithm does not restore checkedness. Current product source and Chrome keep the pre-activation state. The old assertions are not sufficient grounds to change that behavior. [Pinned HTML input rules](https://html.spec.whatwg.org/commit-snapshots/dfb63a41172a0a91253f9165cf6db69cd6a396ca/#the-input-element).

The MathML a.relList row is not supported by the reviewed current IDL. MathMLAnchorElement declares href/target and includes HyperlinkElementUtils; that mixin supplies URL fields/hreflang/type, not relList. HTMLAnchorElement declares relList separately. MathML content-attribute rel semantics do not create an undeclared relList property. The pinned source5acfeced and exact two IDL Git blobs are archived. This is a bounded IDL finding, not general MathML conformance. [MathML Core source](https://github.com/w3c/mathml-core/blob/5acfeced07cbf28aab6d81588c5ca832ccd8bd1f/webidl/MathMLAnchorElement.idl), [HTML hyperlink mixin](https://html.spec.whatwg.org/commit-snapshots/dfb63a41172a0a91253f9165cf6db69cd6a396ca/#hyperlinkelementutils).

## Acceptance and disposition

The live #676 body asks for current guarded reruns, exact inventories and genuine-gap separation; it does not require every raw WPT assertion to pass. It is OPEN with zero comments at the archived API observation. Complete rolling classification does not alone satisfy the current-source join. Parent review of early-source replay remains required before any closure recommendation. [Issue676](https://github.com/miaskiewicz/turbo-dom/issues/676).

Keep current runtime behavior. Preserve all raw failures, portable collection limits, optional-provider outcomes and provisional host qualifications. No native-spec own-key redesign, new V8 fork, #683 Node-support change, new expansion credit or automatic closure follows from this packet. The initial mistaken MathML index.html fetch404 is retained; the exact spec.html and IDL files were then fetched from the verified official tree.
