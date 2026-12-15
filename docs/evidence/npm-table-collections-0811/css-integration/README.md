# Four-table CSS capture integration

The new genuine table prototypes were missing from CSS capture's exact trusted constructor and construction-field sets. A real table failed with `unknown native prototype` in both modes. The frozen before control is retained here; it does not certify the old path.

This change names only HTMLTableElement, HTMLTableSectionElement, HTMLTableRowElement, and HTMLTableCellElement in the existing three lists. Their canonical prototype chains enter the unchanged originalPrototypes WeakSet. No general subclass or tag-based allowance was added.

The regression runs all seven concrete HTML tags in both modes, then clone and delete mutations. Unknown intermediate prototypes for each of the four interfaces still reject. Poisoned constructor storage getters reject before any guest getter executes. The focused run has sixteen passes and zero skips, including existing native provenance and table API tests. This is bounded integration coverage; no full WPT battery was run here.
