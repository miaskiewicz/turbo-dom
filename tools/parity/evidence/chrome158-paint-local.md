# Chrome 158 local paint and geometry control

At 2026-11-29 00:56 UTC the official [Chrome for Testing channel metadata](https://googlechromelabs.github.io/chrome-for-testing/)
listed Stable 158.0.8127.88 (r1727472) for mac-arm64. Google's earlier
[desktop Stable announcement](https://chromereleases.googleblog.com/2026/11/stable-channel-update-for-desktop_01734282054.html)
lists .88/.89 for the staged Mac rollout; the tested CfT executable is .88, not
an inferred .89 build. At capture time the announcement's direct page redirected
to a Google challenge; the channel metadata remained accessible.

The 2026-11-29 00:57:05 UTC capture used Chrome executable SHA256
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`;
CDP reported Chrome 158.0.8127.88 and V8 15.8.62.31. Viewport was 1280×800,
DPR 1, headless; Playwright Core was 1.65.1. The collector SHA256 is
`a9df5b9897beb33037e33d518f31b70f5e0caf51e7dbeb50f5591cd371d19fb8`.
The source corpus is the preserved `paint_chrome156.json`, SHA256
`d48653f7e5d2e47b9bb71408c84c7c38da453fa16e5b8e03edc6c50593be14de`, and the
loaded Liberation Serif fixture font SHA256 is
`9caef765d2e891c10dd73658894f01e660fe0c1c83e0bda7d6edf561d8f623d4`.
Only old input HTML and probe positions were reused; Chrome 158 produced new
pixel and geometry observations. The historical fixture remains unchanged.

Artifacts are retained relative to the V8 worktree:

| File | SHA256 |
| --- | --- |
| `.evidence/chrome158/render-paint-attempt1/control.json` | `f1a4a156ff146da79a19a11519f5a71657829b65fe3bebec4cce4c806375b228` |
| `caption-top.png` | `1b8ba6b8ec8b951653242cfc4bf18f8bbab8365f324ffba6e07ca2465315ffe2` |
| `clip-descendants.png` | `c5e97437878b5e969283a6e13cdb4748236ce6cb24f590593f4d5282dd1d5e38` |
| `clip-partial.png` | `e12ee51c41a9b646dbb4013dac5a700c87f48a8e7ae2c32c6c86917882942295` |
| `icb-fixed-bottom-right.png` | `d75491354b09db2ce64bda12d524d345cab901cd9205a6c5a00d1fb096f8363f` |
| `paint-round-border.png` | `71bc71daebcb28e280f4ea3180e6342fbd8215f2cdb716610e73af74d2f681d5` |

The PNG files are siblings of `control.json`. All five cases' 35 captured RGB
samples and eight box records also match the preserved Chrome 156 control, a
browser-to-browser comparison that does not itself prove producer behavior.

The producer comparator built and ran against the then-current local working
tree. It reported **five cases and 67 pixel/geometry observations matching**
Chrome 158, with exact sampled RGB and the existing 0.01 CSS-pixel geometry
budget. The executable SHA256 was
`278c88b8c34db35f1a6fbd8522a5200d4c8e696538319ad9a36aeaba47b1fbca`;
the raw `.evidence/chrome158/render-paint-native-attempt1.log` SHA256 was
`e9fac6646aefff43399aa0aad92b15857e43e8f58b3a381852c97b99547a4096`.
The comparator source SHA256 was
`13330e0a894488f8b28ba2ad5c0a7246a545829ecfa72f0ce939b7c7b91069b2`.
After the run it was formatted with rustfmt; the committed formatted source
SHA256 is `a937c196613610c9785986daed78a3c85442968fee2bebe4d5ce879c4cfb7fef`.
Because the working tree also contained other in-progress changes, repeat this
check on the final committed source graph before final integration acceptance.

The collector's two offline negative controls passed; final log
`.evidence/chrome158/render-collector-offline-commit.log` SHA256 is
`72a1fec8bfb54482b3206fec7234f730e4306fdf820d4c69b3980e0477aac0a6`.
The browser ran under the process-local network-deny/localhost-and-Unix-socket
sandbox recorded in [the local network evidence](chrome158-network-local.md);
Chromium descendant egress denial was not independently proven. The collector
also disabled background networking and aborted page requests. This is a sample
of static, text-free raster and layout behavior, independent of V8; it does not
establish full-image, text/glyph, V8 live-page, consumer or network parity.
