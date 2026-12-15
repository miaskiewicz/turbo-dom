# Live table collections

Four previously failing original pinned WPT sources (`getElementsByClassName-20.htm`, `-21.htm`, `-22.htm`, `-25.htm`) now pass their eight original assertion rows across Chrome158 and spec modes. `wpt-replay.json` retains complete raw workers and source/resource hashes for revision `e4262470e942d456c363f674c6b5eec749845aca`. No WPT source, assertions, resources, or host guards changed.

The missing APIs were table `tBodies`/`rows`, section `rows`, row `cells`, and table `deleteRow`. Genuine HTMLTableElement, HTMLTableSectionElement, HTMLTableRowElement, and HTMLTableCellElement prototypes now cover parsing, element creation, XML materialization, cloning, and namespaced HTML construction. Collections retain SameObject identity and use real private children. Table rows order heads first, direct/body rows next, feet last; nested tables and foreign namespaces do not leak into them. Deletion follows Web IDL long coercion and native mutation/reaction paths.

The retained browser control `test/fixtures/table-collection-chrome158.json` records exact Chrome158 version, executable SHA-256, source SHA-256, and observed data. The same probe passes in both product modes. Further tests cover lazy parser/fragment/XML paths, clone isolation, readonly descriptors, poisoned public names/parents/Array.includes, bad receivers, and synchronous custom-element disconnection reactions.

Current [HTML table algorithms](https://html.spec.whatwg.org/multipage/tables.html#dom-table-rows) and [deleteRow](https://html.spec.whatwg.org/multipage/tables.html#dom-table-deleterow) were checked on 15 December 2026. Other table methods such as insertRow/insertCell remain outside this change. This is bounded evidence, not all401 certification.
