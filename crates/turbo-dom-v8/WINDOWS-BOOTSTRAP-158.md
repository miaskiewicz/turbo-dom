# Windows tools source identity

`build_158_sdk.sh` initializes `tools/win` with native Git because the upstream
`.gitmodules` sets `update = none`. `native_windows_158.py` overrides that setting
with `--checkout` and uses the official Chromium mirror. It derives the exact
commit from the gitlink in the pinned rusty_v8 parent, rejects an index that
differs from that parent, then checks the initialized repository's exact HEAD and
clean source tree. Windows `prepare_158_native.py` verification repeats these
checks before and after the SDK build. Missing exact objects fail the build;
there is no branch fallback or forced checkout.

On 2026-11-30, the independently fetched official sources agreed:

- Parent: `548adfd54db42c670e0f3fd42211c3af109c0a73`
- `tools/win` gitlink: `d72db9e3040567a7589e00c0ad7ddf25c3b070bc`
- Tools Git tree: `d8511d2b0e0752c0beeecd4a276a3bcaa9708584`

The official [parent tree](https://api.github.com/repos/denoland/rusty_v8/git/trees/2b1d9bea5d66be90bb8b5cb5cf24d89800edb012)
and [tools commit](https://chromium.googlesource.com/chromium/src/tools/win/+/d72db9e3040567a7589e00c0ad7ddf25c3b070bc)
were checked separately, and a real exact Git fetch succeeded. The current Gitiles
archive had SHA-256 `1d0451a4c458e30682956b9fe2d1a808982d3a2936ce79fdfd6168a4f7afd6d4`,
which differs from the previous compressed-container pin. All 98 archive files
matched the exact Git commit byte for byte, with no extra or missing files.
The previous gzip bytes were unavailable, so this does not establish which
container metadata changed or why the original compressed pin differed. The
replacement authenticates the Git source identity rather than repinning that
container.

Validation: the bootstrap and verify-only commands succeeded in a disposable
checkout of the real pinned parent using the official mirror. Offline real-Git
tests cover `update=none`, exact checkout, wrong parent/index/HEAD, uninitialized
checkout, staged/unstaged/untracked/ignored files, and unavailable exact objects.
The complete V8 Python tooling suite passed 75 tests. No Windows SDK compile was
run locally; fresh real Windows CI remains required. V8/ICU source pins, patches,
cleanliness requirements, SDK hashes, and non-Windows bootstrap paths are unchanged.
