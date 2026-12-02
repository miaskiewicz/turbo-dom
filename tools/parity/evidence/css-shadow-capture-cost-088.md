# Shadow capture root lookup work

Review target: `6490642f0882fbe0fce113e9c36b1f398d5edea3`; release diff base:
`aade346fc2ee146bbbf5f8ff15c46d03d4d13521`.

The native npm CSS capture projected each shadow record's host with a fresh
linear search of the full root list. For sibling hosts the capture/path data is
linear, but root predicate visits were quadratic. Each record already carries
`hostOf` from its validated root, so projection now consumes that existing
primitive field. No cache, extra index, additional retained data, admission
shortcut or guest getter is introduced.

The isolated child fixture instruments `Array.prototype.find` before importing
capture (so intrinsic integrity checks remain active), counts predicates only
on the root-record list, and calls the real public capture and facts APIs.

| Sibling shadow roots | Original root predicate visits | Fixed visits |
| --- | ---: | ---: |
| 16 | 153 | 1 |
| 32 | 561 | 1 |
| 64 | 2145 | 1 |

`node --test test/css-capture-shadow-scaling.test.mjs` fails on the original
source and passes after the change. Every shadow-to-host identity and light-child
assigned slot is checked. Reordering the last host before the first invalidates
the admitted selector view and preserves all shadow owner identities. The
existing navigator reuse tests cover changed attributes/state/focus, shadow
slots, adoption, quota tightening and hostile storage refusal.

This is operation-count evidence for one projection step, not a claim that the
whole capture/navigator pipeline is linear or a measured wall-time improvement.
