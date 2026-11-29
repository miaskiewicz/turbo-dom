# Selector receiver follow-up (#553)

On 2026-11-29 at 01:32 UTC,
[Chrome for Testing Stable metadata](https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json)
listed mac-arm64 Chrome 158.0.8127.88 / r1727472; the
[desktop announcement](https://chromereleases.googleblog.com/2026/11/stable-channel-update-for-desktop_01734282054.html)
listed .88/.89 for Mac. The exact pinned .88 executable reported V8
15.8.62.31. The independently recorded receipt is
`crates/turbo-dom-browser-env/src/selector_receivers_chrome158.json`, SHA256
`c720d51c9742315f89fbd74f827eaa2cf033f26b973716fe4ed69fa903dec8e0`.
The probe and collector SHA256s are
`258bb20ca416b723a762cd08cccb58124bfeb4954882cc489466bde85f33066f` and
`d18464c7d5dfb8b578256665adfbfc1ddc60271343b2d0dfd23ab6946e472729`.

The first engine comparison found pre-existing differences in Symbol error
messages for fragment and shadow selector calls, and in an Element query method
borrowed on a shadow root. Its log SHA256 is
`56a6350a18425063b39693d7b03a98f6458809940e92f10bcf3c958d3a2c6e87`.
No expected values were changed; fixes and final comparison are pending.
