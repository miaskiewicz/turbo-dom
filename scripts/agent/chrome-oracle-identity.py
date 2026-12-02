#!/usr/bin/env python3
"""Record and verify the identity of an explicitly selected Chrome oracle.

This intentionally does not fetch a mutable channel endpoint or overwrite a control.
Select the stable binary from the official release metadata first, then pass its
exact version and executable here. The receipt can accompany any parity capture.
"""

import argparse
import hashlib
import json
import pathlib
import subprocess
import sys
import tempfile
import time
import urllib.request
from datetime import datetime, timezone


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def runtime_identity(chrome):
    flags = ["--headless=new", "--no-first-run", "--no-default-browser-check",
             "--use-mock-keychain", "--password-store=basic",
             "--remote-debugging-port=0"]
    with tempfile.TemporaryDirectory(prefix="chrome-oracle-") as profile:
        process = subprocess.Popen([str(chrome), *flags, f"--user-data-dir={profile}",
                                    "about:blank"], stdout=subprocess.DEVNULL,
                                   stderr=subprocess.DEVNULL)
        try:
            active_port = pathlib.Path(profile) / "DevToolsActivePort"
            deadline = time.monotonic() + 20
            while not active_port.exists():
                if process.poll() is not None:
                    raise RuntimeError(f"Chrome exited before DevTools startup: {process.returncode}")
                if time.monotonic() >= deadline:
                    raise TimeoutError("Chrome DevTools startup exceeded 20 seconds")
                time.sleep(0.1)
            port = int(active_port.read_text().splitlines()[0])
            with urllib.request.urlopen(f"http://127.0.0.1:{port}/json/version", timeout=5) as response:
                return flags, json.load(response)
        finally:
            process.terminate()
            try:
                process.wait(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--chrome", required=True, type=pathlib.Path)
    parser.add_argument("--version", required=True, help="Exact approved Stable version")
    parser.add_argument("--platform", required=True, help="For example mac-arm64")
    parser.add_argument("--source-url", required=True, help="Official immutable binary URL")
    parser.add_argument("--archive", type=pathlib.Path)
    parser.add_argument("--pin", type=pathlib.Path, help="Approved channel/source/binary/V8 pin to enforce")
    parser.add_argument("--out", required=True, type=pathlib.Path)
    args = parser.parse_args()

    chrome = args.chrome.resolve(strict=True)
    version_output = subprocess.check_output([str(chrome), "--version"], text=True).strip()
    if version_output != f"Google Chrome for Testing {args.version}":
        parser.error(f"unexpected browser identity: {version_output!r}")
    flags, runtime = runtime_identity(chrome)
    if runtime.get("Browser") != f"Chrome/{args.version}":
        parser.error(f"unexpected DevTools browser identity: {runtime.get('Browser')!r}")
    receipt = {
        "recorded_at_utc": datetime.now(timezone.utc).isoformat(),
        "channel": "Stable",
        "platform": args.platform,
        "version": args.version,
        "version_output": version_output,
        "source_url": args.source_url,
        "executable": str(chrome),
        "executable_sha256": sha256(chrome),
        "launch_flags": flags,
        "runtime": {key: runtime[key] for key in ("Browser", "Protocol-Version", "User-Agent",
                                                   "V8-Version", "WebKit-Version") if key in runtime},
    }
    if args.archive:
        archive = args.archive.resolve(strict=True)
        receipt["archive"] = str(archive)
        receipt["archive_sha256"] = sha256(archive)
    if args.pin:
        pin = json.loads(args.pin.read_text())
        for key in ("channel", "platform", "version", "source_url", "archive_sha256", "executable_sha256"):
            if receipt.get(key) != pin.get(key):
                parser.error(f"approved pin mismatch for {key}: {receipt.get(key)!r}")
        if runtime.get("V8-Version") != pin.get("v8_version"):
            parser.error(f"approved V8 version mismatch: {runtime.get('V8-Version')!r}")
        receipt["pin"] = str(args.pin.resolve(strict=True))
        receipt["pin_sha256"] = sha256(args.pin)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    print(args.out)


if __name__ == "__main__":
    sys.exit(main())
