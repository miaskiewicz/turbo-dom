# HTML document UTF-16 controls

`chrome-control.cjs` runs five authored document cases in Chrome for Testing
158.0.8127.88 using `document.write`, including input without a PI marker and
unpaired units in text, attributes, PI data, template content and doctype IDs.
The saved `chrome-control.json` records exact UTF-16 units and tree observations.
The collector SHA-256 is `77e3b4af8de00b0daf7da7bcda16fe75f8cbd9665cfd431ad6b2fb885d38f135`;
the JSON SHA-256 is `c8dc2a367028d4e650e06cf5247eba25d9e842b0d0787e46818ea9bfcb5734bd`.
The Chrome executable SHA-256 is
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

The local focused tests compare those cases on native and WASM parsers, and
check reset, custom elements, observers, base URL, native CSS and declarative
shadow roots. A native focused group passed 31 tests; the document group passed
nine tests on both native and WASM. The full npm coverage run reported 1,727
passes, one skip and no failures; branch coverage was 97.08% although the
command returned success with a configured 97.3% threshold. It predates the
last test-only reset assertion. These builds
were made from branch `d0a26f4d2` with the document ABI changes in the working
tree, so a final-source rebuild remains necessary.

For inputs over 1,048,576 UTF-16 units, or a parser provider without the
optional exact-units method, the existing scalar parser remains the fallback;
it may replace unpaired units. The direct exact-units ABI rejects oversized
inputs. Injected parser providers remain trusted for parsing semantics; wire
shape is validated before document mutation.

An alternating warm reset sample used 20 measurements per version on an
82,528-character well-formed document without a PI. Release `582548c7c` had a
0.038 ms median and this working tree had 0.039 ms. This small cached-path
sample does not establish a general performance bound.

A separate cold-process sample used an 82,535-unit malformed PI document and
read its body text. Across three alternating launches, the old scalar path took
5.5–6.7 ms and added 4.0–5.1 MB RSS; the exact path took 38–46 ms and added
16.9–19.6 MB RSS. These are small local samples, not a general benchmark. The
exact path creates both the backing parser buffer and owned UTF-16 nodes; the
cost is limited to malformed documents within the exact-path size cap.

Reset retains the existing runtime behavior for old wrappers and collections.
In particular, an old buffered element's text can be lost after reset; the
focused comparison confirms the exact path does not change that known limit.

The active iframe control `integration-control.cjs` and its saved output check
base, CSS, declarative shadow text and PI data against the same Chrome build.
Their SHA-256 values are `5f5cd636ba5b83dd5d4e7b0bfb61e53e83db38e3dbbb54bd7fdf59911e403865`
and `2e669544a3bc92802765f623c94374b23722f2e3c706e8aac0d132da29964acf`.
