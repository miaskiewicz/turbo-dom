# Remaining npm collection gaps

These are candidates for a later parity issue. On release code, four exact DOM
WPT fixtures produced 28 matching subtest names in npm and Chrome for Testing
158.0.8127.88. Chrome passed all 28. npm passed 20 and failed eight:

- `HTMLCollection-supported-property-names.html`: two failures for expando
  enumeration and defining a property over a supported named property.
- `HTMLCollection-own-props.html` and
  `HTMLCollection-supported-property-indices.html`: four failures for strict
  indexed assignment, defining an indexed property and deleting one. A prior
  definition leaves an incompatible proxy target, so the delete subtest reports
  a proxy invariant error; it is not independently validated past that point.
- `HTMLCollection-empty-name.html`: two failures because Document and Element
  lack `getElementsByTagNameNS`. These are API gaps, not empty-name evidence.

The npm runtime also exposes internal fields such as `__attrs`, `__attrIdx`,
and `__buf`; malicious overrides remain a wider runtime limitation. Chrome can
return duplicate numeric names in the raw HTMLCollection own-key list, while a
JavaScript Proxy rejects duplicate own keys. These need separate investigation.

The WPT checkout was `e4262470e942d456c363f674c6b5eec749845aca`.
`smoke.json` SHA-256 is
`0e1f09a28bcafe47e51ae2027d0daba922da0894463f0b4c020233c99d966c7b`.
It contains raw paired results, source and harness hashes, Chrome executable
hash and local source state. The parser addon hash identifies the binary used,
not its build source. These are targeted runs, not a full battery.
