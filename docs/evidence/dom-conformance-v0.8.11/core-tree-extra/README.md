# Direct core tree observations

These are Rust `Tree` API observations, not WPT runs. The five added cases cover
detached subtree identity, empty fragment insertion, fragment transfer from
two parents, empty `replaceChildren`, and empty `textContent`.

The 28-case Rust probe and pinned Chrome 158.0.8127.88 agree on all observed
values. The Rust probe was built offline from commit `92605626`; the executable
SHA-256 was `7c666a527bafea8362e993970f1593f182845f52c4f1004374a3022ee571a81f`.
The Chrome report records the probe, collector and native source hashes. This
binary is not a verified final release build; repeat the comparison after the
final release source and build are fixed.

- `native.json`: `b61e535b49560b610ee0b1b51f425383b989475f494ac2a0c4c9390272761533`
- `chrome.json`: `bd0399f7dd29bf43cdf35802e3f279dfa0055f7b3924fbb3cdd82cea415671fe`
- `comparison.json`: `c17b8ea4e44252dab17faeffd8b1a989facfa2a79d466e422b8df9c57bc25747`
