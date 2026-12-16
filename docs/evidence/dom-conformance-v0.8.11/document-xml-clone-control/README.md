# Document XML clone metadata control

The fixed local probe and collector were independently read before capture. The normal reviewed wrapper selected the exact Chrome158 executable SHA/version and V8, blocked page requests, used a fresh exclusive output and closed the browser. The raw record and wrapper log are retained. manifest.json binds exact source/raw/log hashes; the prior accessor control remains in its original commit and archive unchanged.

Twelve rows cover parsed ISO-8859-1 with standalone yes, parsed UTF-8 with standalone no, factory XML and HTML. Each source is observed initially, after a standalone flip plus accepted version1.0 write, and after rejected version1.1. Every row includes shallow/deep clone and a new XML document derived through the source implementation, with tree shape and distinct identity checks.

XML shallow and deep clones reset encoding to null, standalone to false and version to1.0. Parsed declaration encoding and mutable standalone state are not copied. HTML shallow/deep clones reset null/false/null even when source standalone is true and version is1.0. Every derived XML document starts null/false/1.0. The source preserves its changed values; version1.1 rejects with NotSupportedError and leaves them unchanged. All distinct/independent identity rows are true.

This is one local pinned behavior control for these fixed cases, not a runtime change, npm parity, full XML clone certification or fresh WPT battery. It does not cover importNode, adoption, custom subclasses, network decoding or arbitrary declaration versions. No release checkout was changed.
