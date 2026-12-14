# npm moveBefore named-ID controls

`results.json` SHA-256: `6147380f4fa215ef6f17261d1b37fd4096b9f3b0b40da5f6f82c7e3b415c7b8f`.
At WPT revision `e4262470e942d456c363f674c6b5eec749845aca`, each dir and lang
fixture has one matching named result. Chrome 158.0.8127.88 passes both. npm
fails both because `Element.moveBefore` is absent. The npm results remain
provisional: its VM binds the exact pinned `target`, `inner`, and `dest` IDs as
stable references. Those IDs do not change during either fixture; uniqueness
and collisions are checked before execution. The worker records the bindings.

The npm run used a dirty worktree; the report records its diff and parser binary
hashes, but binary-to-source identity is not proven. The nonce fixture stays
unsupported for npm: it requires the WPT CSP response header, which this host
does not model. No output is counted as a normal npm pass or fail.
