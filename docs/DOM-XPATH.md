# Bounded npm XPath

The npm runtime provides real XPath evaluation on Node hosts, using the same
MIT-licensed XPath 1.0 provider as browser-env. `Document.evaluate()`,
`createExpression()` and `createNSResolver()` return genuine runtime nodes and
privately branded XPath results. The window exposes `XPathResult`,
`XPathExpression` and `XPathEvaluator`. The result's `singleNodeValue` is `null`
when a node query finds no match.

```js
import {createEnvironment, getXPathSupport} from '@miaskiewicz/turbo-dom/runtime';
const env = createEnvironment('<body><span id="x">text</span>');
const result = env.document.evaluate('//span', env.document, null,
  env.window.XPathResult.FIRST_ORDERED_NODE_TYPE);
console.log(result.singleNodeValue.id); // x
console.log(getXPathSupport());
```

This is a bounded implementation, not full XPath/Chrome parity. Both conformance
modes retain the existing native provider's admission policy: variables and
extension functions are rejected; only result types 0 through 9 are admitted.
Fresh Chrome 158 accepts compiling `$x` and accepts result type 42; npm and native
currently reject those cases with `SyntaxError` and `TypeError`. The retained
control and tests show both gaps explicitly. No conformance-mode override or
hypothetical Chrome behavior is added for these unsupported cases.

The snapshot admits at most 4,096 nodes including attributes, depth 128 and 1 MiB
of metadata plus demanded values. Expressions admit 4,096 UTF-16 units, 256 tokens
and nesting 32. Each evaluation permits 200,000 snapshot reads. The Node private
context also has a 1,000 ms synchronous deadline, including namespace callbacks.
Exceeding a bound fails with `NotSupportedError`; evaluation does not mutate the
DOM. Namespace callbacks themselves can mutate it before the snapshot is made.
Values are read only when the query consumes them, so an unrelated large text
payload does not block a count query. Iterators invalidate after owner-document
mutation or adoption; snapshot results keep their node identities.

Provider code, parsed expressions and snapshot proxies stay in a private VM
context. Public callable wrappers belong to the runtime's outer realm, and
private error constructors do not escape. Node objects, attributes and versions
are read through private state, with no public node getter calls. Contexts and
result records use weak maps. The provider initializes lazily on the first XPath
use for a window; ordinary environment creation does not parse the provider or
create its VM context.

`getXPathSupport()` reports the host capability and limits without forcing
provider initialization. The supported npm Node loader supplies `node:vm` and
`node:fs`; no new V8 fork or engine artifact is needed. A bare V8/browser host
without that Node capability keeps its existing parser path: XPath constructors
stay undefined, the support report says unavailable, and a call to
`Document.evaluate()` fails explicitly with `NotSupportedError`. The module graph
still loads with an injected parser. This does not add a browser/WASM XPath
backend. The local validation uses Node 26.11.0; it is not a full Node-version
matrix or a WPT host-fidelity certification.
