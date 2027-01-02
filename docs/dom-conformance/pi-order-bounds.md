# Exact PI order and work bounds

The old one-million bucket-probe quota returned source order after exhaustion.
That changed visible behavior on an ordinary 262,144-attribute input accepted
by pinned Chrome158. The fresh control retains every returned name; the earlier
65,536 and 131,072 cases matched. This is a real reachable parity failure,
not just a synthetic duplicate-name fixture.

The candidate uses the same power-of-two table, insertion order, growth points,
and triangular probing as the existing Chrome model. It removes the silent
source-order fallback. It replaces the constant quota with an explicit
input-dependent bound; it does **not** promise the old fixed maximum work or
linear worst-case time.

For capacity C = 2^k, the first C triangular offsets are distinct modulo C.
For 0 <= i < j < C, equality would require (j-i)(i+j+1) to be divisible by
2C. The two factors have opposite parity, and the even factor is positive
and smaller than 2C. Its power of two cannot reach 2C, a contradiction.
Thus probing visits every bucket before repeating. Every privately constructed
table has at least half its slots empty before insertion. A free bucket is
therefore found within C probes, without an unbounded search or a fallback.

For n >= 2 attributes, maximum table capacity is at most 4n. Normal insertions
plus all growth reinsertions total fewer than 3n. Total bucket probes are
therefore at most 12n². Live old/new tables during growth and the output
permutation use O(n) storage. Native hashing takes O(L) work for L UTF-16 input
units because growth retains digests. JS may rehash uncached long names on
growth, so its separate hashing bound is O(L log n). No linear or fixed-time
claim is made for adversarial collisions.

The tables are private, have power-of-two capacity from an initial eight slots,
grow immediately on reaching half load, and invoke no author callback during
insertion. Native slices cannot alias mutation; JS uses captured methods and
null-prototype buckets. JS probe addition uses exact positive modulo rather
than signed 32-bit arithmetic. The existing public parsing rule rejects
duplicate names; a private duplicate-name test still stresses more than a
million repeated-bucket probes and checks that no entry disappears.

Unit controls check the permutation through capacity4096 and measure actual
colliding insertions against the capacity bound. Independent full-order Chrome
controls, large source reassignment/clone checks and all previous mixed-width,
collision and growth controls are required before this candidate is accepted.
The source-order strict profile still bypasses Chrome ordering.
