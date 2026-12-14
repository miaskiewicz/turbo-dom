# Observable passive callback hold

The frozen `dom/observable/tentative/observable-event-target.window.js` passive subtest makes all assertions inside its subscriber and never checks whether that subscriber ran. In each diagnostic run, a prefix replaces `EventTarget.prototype.when` for the passive option with a stub whose `subscribe` never invokes the callback. The exact WPT source runs after that prefix. The passive subtest reports pass on both hosts despite the missing callback. The other subtest fails because these local runtimes do not provide the original `when` method; it does not prove passive callback delivery.

WPT revision `e4262470e942d456c363f674c6b5eec749845aca` source SHA-256 is `db71a89e90d40a3fe2f2b3910c453c3fc31e74cef098fe80bc5e0ccff358adaf`; testharness SHA-256 is `7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa`. The prefix was:

```js
const realWhen=EventTarget.prototype.when;
EventTarget.prototype.when=function(type,opts){
  if(opts&&opts.passive)return {subscribe(){}};
  return realWhen.call(this,type,opts);
};
```

This broken-host prefix is a negative control, not a product fix or conformance result. Both local routes and saved local reports are held until delivery and assertion propagation are proven. Chrome stays reviewed. The native diagnostic used `/private/tmp/turbo-dom-wpt-target/debug/examples/wpt_document_probe` SHA-256 `d8d94ec00e8e89827178356f5cf19ca8c2f92f23e7621b46f74e81dda3b41f47`; its build source is unverified. A final run needs a fresh source-identified build.

Saved negative result SHA-256:

- `observable-passive-broken-native.json`: `5827931142d8716d482308e9fac5ffdf67269cc9cdf8412e891fa6cc813cd832`
- `observable-passive-broken-npm.json`: `b62dac7693721523d1c2c3d81f138fa9401ad254a14510cfef0480c63d4540c5`
