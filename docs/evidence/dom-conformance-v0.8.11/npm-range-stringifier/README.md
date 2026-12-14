# npm Range stringifier WPT

The exact `dom/ranges/Range-stringifier.html` fixture completed in npm and
Chrome for Testing 158.0.8127.88. Both produced the same five named passing
subtests, including text across three authored elements. The fixture has no
helper scripts beyond the pinned test harness and needs no parser-time script.

The WPT checkout was `e4262470e942d456c363f674c6b5eec749845aca`.
`smoke.json` SHA-256 is
`8378b92e202727462c8c356917ef4192f84ac6de234e55293c6b86792b12ba90`.
It records both reports, exact source and harness hashes, Chrome executable hash,
and local source state. The npm parser addon hash identifies the binary used;
it does not prove which source built it. This is a targeted run, not a full
battery.

The exact `dom/ranges/Range-intersectsNode-shadow.html` fixture also completed
with one passing subtest on each engine. It builds one open shadow tree after
parsing and checks intersections across tree roots. `shadow-smoke.json` SHA-256
is `86c97a3905adb6100e58eb1db59777c807fcfb2beaa372fc9b7685b3cce0cb4c`.
