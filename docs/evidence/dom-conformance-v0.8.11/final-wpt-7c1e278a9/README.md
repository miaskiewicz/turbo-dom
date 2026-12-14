# Frozen DOM WPT Chrome control

`chrome.json.gz` is the complete, unchanged Chrome battery report, compressed
with `gzip -n -9`. It ran the 401 frozen DOM source/URL pairs on implementation
commit `7c1e278a98990b9d1525025483b57477ecb3cbc0` and WPT revision
`e4262470e942d456c363f674c6b5eec749845aca`. The frozen selection SHA-256 is
`2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3`.

The pinned Chrome 158 executable SHA-256 was
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.
All 401 variants completed: 46,729 subtests passed and 319 failed. Chrome
failures remain control results and are not evidence of local-host failures.

The compressed report SHA-256 is
`9f087eda5b3da7855f5280cf6b7d3dddba61209dcda575f71897c122698bdb7a`;
the uncompressed report SHA-256 is
`72616a3fcb1c7c614028503d1ed21e39361ff869ef90908e3e7ee50de4bdac57`.
This report identifies the measured build; it does not certify later commits.
