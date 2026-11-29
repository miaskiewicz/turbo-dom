# Pseudo-selector projection and guest reentry (#553)

The exact Chrome for Testing Stable 158.0.8127.88 mac-arm64 controls and
collector sources are committed under `crates/turbo-dom-browser-env/src/`.
They establish the named cases, not general purity of pseudo projection.

* `form_pseudo_valid_setter_chrome158.json` (SHA256
  `6c1721d0aa85c3f7d45cd49ecf2705b734aa34ff2cabe4e3795c94f8272c238b`)
  records that `:valid`, `:invalid`, and an ordinary selector never invoke
  a poisoned `Object.prototype.valid` setter. Its positive control does.
  The initial binding test invoked it once and moved the query receiver
  (log SHA256 `fc3e510756fda1750018d305a47ff2bc9d9cc3bf7d4519e63baa32e2e3196f17`).
  Defining `valid` as an own property makes the focused control and full
  four-case receipt comparison pass; receipt-comparison log SHA256
  `6da9ee0887c2c45cfa5c93843e7219c2a228598470389d66225c6ac14c7b4583`.
* `interest_array_poison_chrome158.json` (SHA256
  `83c060eb75ec65357c5fc22b8b2056caa7a58052d05a408146086021fe79d80b`)
  records active source/target selectors before and during poisoned array
  prototypes, plus working setter and own-property controls. The initial
  binding comparison invoked the setter six times and lost both matches
  (log SHA256 `ff872d4b92b74efc279f2d9aad635b961e38cc067d21133a4fe826d82d6ea773`).
  Defining array indices as own data properties makes the full comparison
  pass in normal and snapshot startup (log SHA256
  `ddf334028f9d9603ba02f6f97d0ddbc06dea48e949c1a8d314284d79bdd0354c` and
  `a7d61ba251118ca9d380b71637874dec08c1021c5cf2100b774a3aa3b8b44a7c`).

The frozen Linux suite at `fe5924faf41309d4b15db72c5325348f17974cab`
passed 942 tests with six ignored (log SHA256
`12afb4461ac2526ea1354cd21608a6bdb1ba858c6788d7428a22dd17c8fc4603`).
It predates both fixes above. Run all final-platform and consumer gates on a
fresh snapshot containing the fixes; do not reuse that result as final acceptance.

The two hardenings remove the observed prototype-setter entry points. They do
not prove all form/interest projection helpers non-reentrant. In particular,
selector rewrite stages can call captured JS helpers and nested native callbacks,
and a queued reaction can mutate or adopt nodes before a final owner check.
The bounded owner retry and the passing same-owner checked-state stress test do
not establish safety for all intermediate handles, same-document state changes,
or non-Chrome retry-budget exhaustion. Further work must audit all transitive
helpers and callback checkpoints, preserve reaction ordering, and test each
reachable state/owner mutation against independent Chrome evidence. Do not call
this full pseudo-projection parity or lower existing quality floors.
