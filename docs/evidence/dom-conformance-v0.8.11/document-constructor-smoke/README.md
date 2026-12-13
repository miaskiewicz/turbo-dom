# Document constructor smoke control

This single-fixture harness smoke used WPT revision
`e4262470e942d456c363f674c6b5eec749845aca`, source checkout
`a9447c4a1271668f7f2b8465596de34b9e91f5fc`, and pinned Chrome for Testing
158.0.8127.88. The browser-env probe executable hash is in its report; its build
source has not been independently proven. Rebuild on the final release branch
before attributing or fixing this result.

Chrome passed all five subtests. Browser-env passed four; `new Document():
metadata` expected null and observed undefined. The WPT failure does not identify
which property produced that result. The failure oracle binds both report hashes,
test identity, resource hashes, and Chrome executable hash. A direct pinned
Chrome and browser-env property probe is needed before choosing the fix.

This is one smoke fixture, not the full DOM battery.
