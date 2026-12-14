# npm Range interface

The npm window exposes a Range constructor bound to its document. Chrome for
Testing 158.0.8127.88 confirms that a new Range starts at that document and
that the four boundary constants are enumerable, non-writable and
non-configurable on both the constructor and prototype.

The npm DOM currently shares interface prototypes across windows. Therefore a
Range from one npm window also passes `instanceof` for another window's Range,
and `Range.prototype.constructor` is the shared internal constructor rather
than the window proxy. Chrome uses realm-specific interfaces. Tests requiring
these identities must remain unsupported until npm provides per-window DOM
prototypes.
