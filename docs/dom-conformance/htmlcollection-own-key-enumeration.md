# HTMLCollection own-key enumeration

Decision `htmlcollection-own-key-enumeration` uses the independently pinned
27-row original control and explicit direct ID of the same name. Web IDL3.9.6
requires indexed keys, visible supported names, ordinary own string keys and
ordinary own symbols, in that order. See
https://webidl.spec.whatwg.org/#legacy-platform-object-ownpropertykeys.

Actual Chrome158 instead enumerates indexed keys, ordinary own strings,
ordinary own symbols and supported names. It includes names hidden by a
prototype property, even though named lookup/descriptors remain hidden.
The oracle retains every raw key array, symbol identity label and error row.
No unknown symbol label is admitted as identity proof.

Chrome npm preserves that measured sequence in both the JS fallback and the
qualified native enumerator. Real ordinary descriptors remain on their real
objects; ordinary duplicates suppress virtual names, so no Proxy invariant is
faked. Named lookup/query/descriptor visibility is unchanged. Private owner
policy follows adoption. JS spec preserves its previous Web IDL order and
prototype visibility. NodeList remains unchanged.

Two limits remain explicit. Native spec still puts real ordinary expandos
before virtual names because of its existing host enumeration path; this
repair does not claim that gap fixed. Portable Chrome strict-versus-quiet
mutation behavior also remains limited: the five original WASM WPT failures
from batch6 stay raw failures under the existing native-mutation decision.
No new fork requirement, universal pure-JS exactness or full collection parity
is claimed. #682's inherited receiver hook is a separate deferred issue.

Registered standard alias:
https://www.w3.org/TR/WebIDL/#legacy-platform-object-ownpropertykeys
redirects to the maintained Web IDL text above. The exact oracle is
`harness/dom-wpt/oracles/htmlcollection-own-keys-0812-chrome158.json`.
