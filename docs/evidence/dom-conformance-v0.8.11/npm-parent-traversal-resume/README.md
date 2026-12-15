# npm Document and CharacterData traversal

The frozen release `6a146a004` lacks the Document ParentNode element
getters and CharacterData element-sibling getters. The two original WPT
variants (`ParentNode-properties.html` and
`NonDocumentTypeChildNode-sibling-element.html`) at pinned WPT
`e4262470e942d456c363f674c6b5eec749845aca` show 10 passes / 8 failures
before this fix and 18 passes / 0 failures after it. Retained reports include
fixture/helper hashes, source state, and loaded addon hashes. No routing or
aliases changed. The copied native addon is byte-identical to the frozen
release checkout; this change adds no Rust code.

The new Document getters return a SameObject live HTMLCollection and first,
last, or count of direct element children. A private cache uses the existing
private global mutation clock, so root removal, replacement, adoption, and
ordinary mutations invalidate it. CharacterData getters cover Text, Comment,
CDATASection and ProcessingInstruction and scan siblings in the requested
direction using captured traversal/index methods and private element brands.
Getter descriptors are enumerable/configurable as in Chrome.

The independently reviewed shared probe matches exact pinned Chrome 158.
It checks cache/liveness, root replacement, mixed CharacterData, fragment and
shadow boundaries, descriptors, brands, and public method overrides. Direct
tests also cover document-level PI/comments, root adoption, public cache
slots, and detached forged-parent values. The existing public parentNode
and __kids storage model remains outside broad hardening claims.

The getter probe uses valid root replacement through clear-then-append.
During control preparation, Chrome rejected replaceChildren(comment,newRoot)
while an old root remained; this runtime currently permits that call. That
pre-existing mutation-method gap is outside this read-only getter fix.

The fresh original WPT runs in pinned Chrome also pass all 18 cases.

`bench.mjs` records paired scalar reads after the frozen battery released
the measurement slot. At size 512, the unchanged Document.documentElement
and Element.nextElementSibling paths measure 1.01x and 0.92x baseline time.
The new warm Document getters stay about 0.007–0.023 microseconds as leading
comment count grows; CharacterData next-element lookup grows linearly to
about 1.99 microseconds across 512 text/comment pairs. The new getters had
no old implementation; the existing Element sibling lookup is a local
reference, not the same operation. Seven-round medians are diagnostic,
without an asserted timing threshold. The baseline DOM source hash is
checked against `6a146a004`.

The normal source commit hook will run the full configured JavaScript
coverage gate; its result is not yet claimed in this file.
