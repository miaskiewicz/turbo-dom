# HTML PI fragment contexts

Chrome for Testing 158.0.8127.88, binary SHA-256 `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`, produced `chrome-control.json` using `chrome-control.cjs`. The 32 rows cover detached and form-attached HTML contexts: body, p, section, table, tbody, tr, td, select, option, title, textarea, script, style, plaintext, template and form. Native and WASM focused tests match those rows. Form ancestry and document quirks use the existing PI fragment bridge; tampered namespace records take the old path.

The local parser artifacts were built from commit `13d5556ed52ca0edbf2f65acfe5b594b5af87dc3` plus this branch's uncommitted Rust changes. SHA-256: native addon `2b131c2bdb7d82aafe875f271a05204b54196bb3d8e4f958a0f08d4beacef04b`; combined addon `d4b0149d5a9e4735cdb8d3dbd691d9192df610a89bf44fda0c736269f76931bb`; WASM `1c766ba02be8fd755ef3dcb90bd1352624ed815c2fbec07f7c048f1173e81bba`. Build commands were `cargo build --offline --release -p turbo-dom-parser`, the same command with `--features css-backend`, and `wasm-pack build --target nodejs --no-default-features --features wasm-bind`. Final release needs a fresh source-identified build.

Raw-text and RCDATA contexts without any `</` keep the existing parser path, since no end tag can exit that tokenizer state. For a cached 250 KB textarea value containing an inert marker, 12 alternating local samples measured 0.038 ms old vs 0.073 ms new median after this narrow fast path; before it they measured 0.053 vs 2.67 ms. These measurements are noisy and do not establish broad performance parity.

Foreign-namespace contexts, unpaired UTF-16 inputs and contexts with untrusted ancestry still use the old path and remain open. The parser cannot infer full behavior from these 32 controls alone.
