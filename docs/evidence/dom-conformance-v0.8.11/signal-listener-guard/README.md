# AbortSignal listener guard

`results.json` SHA-256: `784b9fa7f61edf23ef14fcb439af025bacc5b86d8506fce01e26a01735abf3be`.
The pinned WPT source produces eleven matching IDs in npm, browser-env and
Chrome 158.0.8127.88. Chrome and browser-env pass all eleven; npm fails eight.
Local results remain provisional.

The exact-source guard proves listeners can run on their actual targets before
removal or abort and checks that callback-driven aborts occur. The nested
listener must fire six times and abort, matching pinned Chrome. Suppressing
dispatch makes every listener-driven case fail in both local hosts. The source,
harness, reporter and resource closure are pinned. Older unguarded reports are
invalid. Native probe identity with the final release build is not proven.
