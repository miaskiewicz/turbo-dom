# Event timestamp scope

The npm `Event` timestamp is fixed when construction completes. The pinned
Chrome 158 control covers its descriptor, timing relative to the same window's
performance clock, receiver brand and resistance to a replaced page method.
The injected render clock also drives Event timestamps; invalid or throwing
clock values fall back to the captured host clock.

This runtime currently shares one injected clock across windows. It does not
model Chrome's separate per-frame time origins. If the host has no
`performance.now`, the fallback is captured `Date.now` and returns epoch time,
not a time-origin-relative value. Those cases are not claimed as browser parity.
