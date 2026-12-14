# npm listener receiver assertion guard

`results.json` SHA-256: `fd6387b41532dfdb746ecac538cd4a394d204c86acd0493fa2745997b8fab6bd`.
The pinned WPT source produces six matching passing IDs in npm, browser-env
and Chrome 158.0.8127.88. Local results remain provisional.

Before each npm run, a separate environment proves that a failing listener
assertion reaches WPT for function and object listeners on each of the five
node types used by the fixture. The probe requires twenty exact failure messages, including object listeners
whose `handleEvent` is replaced or added after registration.
Negative controls swallow function or object errors, omit a text-node
listener, freeze the initial object method, and give the original fixture a wrong function or object receiver. The source,
harness, reporter and resource closure are pinned. Older unguarded npm reports
remain invalid. Native retains its independent existing listener proof; its
probe identity with the final release build is not proven.
