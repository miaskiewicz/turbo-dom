# createHTMLDocument title WIP

Chrome for Testing 158.0.8127.88 binary SHA-256 `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97` supplied the controls. `createhtml-fast-chrome.cjs` / JSON SHA-256: `7359142c50118a1d16ea5036fc5a917365c2254d74b559e8c1ef4c9484095a3e` / `23b13f59a8e95dcc2f7f1a5b8d147bbc1369ab5dff6ff0e96b72f94edfe6078a`. These cover empty, special and malformed UTF-16 title text plus selector state.

The local WIP on base `883cb60eaef8f271cc81d3da2c63539c134629c6` completes the exact WPT with 13/13 provisional npm passes, all 13 Chrome IDs matching. Focused native and WASM parser tests pass 6/6 using source-identified `6b9d26f7e` artifacts; tracked parser/core/layout inputs match that base. Injected parser providers remain trusted for semantics and can invoke their own traps.

Six paired 1,000-operation samples show simple title medians 5.402 ms baseline and 5.791 ms WIP (about 7.2% slower); omitted title 5.245 ms and 5.291 ms (about 0.9% slower). These are small samples, not general performance claims. The existing document.title getter and broader parser behavior remain separate gaps. Full coverage gate and final review have not passed.

After rebase to `e2f07dd8e0113ff82d0f523b8c79b4e90be8f1b2`, source-identified `9a5b1cb47` native and WASM artifacts (tracked Rust inputs unchanged) pass 7/7 focused checks each. The provisional WPT report records parser SHA-256 `39c7601eef943852e64f85a372e61289f6debc5e0514a728030c860e838a6e3f` and CSS addon SHA-256 `a41a76a746dae4c45a1dba08ef422a9c9c0948fbe23ea014dc337c3d37ef73be`; all 13 Chrome IDs match and 13 pass. Full build provenance is `/private/tmp/dom-final-9a5-build-provenance.json` and is a local artifact, not proof for future builds.

Eight paired processes using that parser measured simple title 28.306 ms baseline and 28.822 ms changed per 1,000 calls (~1.82% slower, ratios 1.012–1.023); omitted title 27.439 ms and 22.767 ms. The latter path now correctly omits the title element. These small samples do not establish general performance.

The unchanged pre-commit hook passed with 1,873 pass, zero fail, one skip and two TODO; displayed branches were 97.32%. Separate raw Node counts were 15,404/15,825 branches, 22,580/22,580 lines, 3,770/3,770 functions. The runtime path `css-construction-fields.mjs` appeared twice, so the separate exact duplicate-path guard remains unpassed. No coverage rule was bypassed or changed.
