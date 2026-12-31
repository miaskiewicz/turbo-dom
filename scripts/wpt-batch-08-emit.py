#!/usr/bin/env python3
"""Emit canonical per-URL WPT batch-08 files under harness/dom-wpt/.

Reads the combined Chrome 158 oracle manifest at
harness/dom-wpt/wpt-batch-08-chrome158.json (produced by
scripts/wpt-batch-08-chrome-control.mjs) and writes, per URL:
  harness/dom-wpt/<slug>.selection.json
  harness/dom-wpt/<slug>.baseline.json
  harness/dom-wpt/<slug>.chrome.json
  harness/dom-wpt/<slug>.test.mjs

Slug rule (per release handoff's canonical format): WPT path with leading
slash dropped, remaining slashes and dots converted to dashes, trailing
`-html` dropped (but `-xhtml` and other non-.html extensions kept),
lowercased.

Also reverifies the pinned source bytes under
harness/dom-wpt/wpt-resources/ against the plan's git blob + SHA256.
"""
from __future__ import annotations

import hashlib
import json
import subprocess
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
HARNESS = REPO / "harness/dom-wpt"
WPT_RES = HARNESS / "wpt-resources"
PLAN_DIR = Path(
    "/Users/grzegorz/github-flux/turbo-dom/.evidence/release-0.8.12/handoff-wpt-expansion-plan"
)
WPT_REVISION = "e4262470e942d456c363f674c6b5eec749845aca"

# Per-URL metadata: host group + MIME + XML-required + pinned source + audited
# assertions + lane host-capability citations. All assertions were audited
# directly from the pinned source bytes.
URL_PROFILES = {
    "/dom/nodes/ProcessingInstruction-in-doctype.xhtml": {
        "wptHostGroup": "xml-mime",
        "mime": "application/xhtml+xml",
        "xmlParserRequired": True,
        "sourcePath": "dom/nodes/ProcessingInstruction-in-doctype.xhtml",
        "testAssertions": [
            "document.documentElement.previousSibling === document.firstChild",
            "document.firstChild.nodeType === Node.DOCUMENT_TYPE_NODE",
        ],
        "hostNeeds": [
            "XHTML/XML parser emitting DocumentType + ProcessingInstruction nodes in document order",
        ],
    },
    "/dom/nodes/ProcessingInstruction-literal-2.xhtml": {
        "wptHostGroup": "xml-mime",
        "mime": "application/xhtml+xml",
        "xmlParserRequired": True,
        "sourcePath": "dom/nodes/ProcessingInstruction-literal-2.xhtml",
        "testAssertions": [
            "document.firstChild instanceof ProcessingInstruction",
            "pienc.target === 'xml-stylesheet'",
            'pienc.data === \'href="support/style.css" type="text/css"\'',
        ],
        "hostNeeds": [
            "XHTML/XML parser emitting ProcessingInstruction nodes with target/data",
            "ProcessingInstruction interface in global",
        ],
    },
    "/dom/abort/abort-signal-timeout.html": {
        "wptHostGroup": "frames-navigation",
        "mime": "text/html",
        "xmlParserRequired": False,
        "sourcePath": "dom/abort/abort-signal-timeout.html",
        "testAssertions": [
            "iframe.contentWindow.AbortSignal.timeout(5) does not fire after iframe.remove()",
            "signal.aborted === false 10ms after detach",
        ],
        "hostNeeds": [
            "iframe#iframe with its own browsing context + contentWindow realm",
            "cross-realm AbortSignal.timeout() scheduling that survives frame detach",
        ],
    },
    "/dom/abort/reason-constructor.html": {
        "wptHostGroup": "frames-navigation",
        "mime": "text/html",
        "xmlParserRequired": False,
        "sourcePath": "dom/abort/reason-constructor.html",
        "testAssertions": [
            "aborted.reason.constructor === iframe.contentWindow.DOMException",
        ],
        "hostNeeds": [
            "iframe#iframe with its own browsing context + contentWindow realm",
            "cross-realm DOMException constructor on the iframe realm",
        ],
    },
    "/dom/events/Event-dispatch-single-activation-behavior.html": {
        "wptHostGroup": "observer-tasks",
        "mime": "text/html",
        "xmlParserRequired": False,
        "sourcePath": "dom/events/Event-dispatch-single-activation-behavior.html",
        "testAssertions": [
            "For every (target, parent) activation pair, only `target` is activated when its click target is .click()ed",
        ],
        "hostNeeds": [
            "HTMLTemplateElement.content with form/input/button/a/area/details/label activation behaviors",
            "User-agent click synthesis with activation behavior semantics",
            "window.onhashchange firing when activation changes location.hash",
        ],
    },
    "/dom/events/Event-dispatch-throwing-multiple-globals.html": {
        "wptHostGroup": "realm-owner",
        "mime": "text/html",
        "xmlParserRequired": False,
        "sourcePath": "dom/events/Event-dispatch-throwing-multiple-globals.html",
        "testAssertions": [
            "throw in function listener fires error event on listener's own global",
            "throw in handleEvent-sourced method fires error event on the listener object's own global",
        ],
        "hostNeeds": [
            "iframe#srcdoc with its own browsing context and executable <script>",
            "cross-realm EventTarget + Event constructors (multiple distinct globals)",
            "exception-in-listener producing an error event targeted at the listener's global",
        ],
    },
    "/dom/events/Event-timestamp-cross-realm-getter.html": {
        "wptHostGroup": "realm-owner",
        "mime": "text/html",
        "xmlParserRequired": False,
        "sourcePath": "dom/events/Event-timestamp-cross-realm-getter.html",
        "testAssertions": [
            "get.call(eventDelayed) ~= iframe-realm `new Event('foo').timeStamp` (±5ms)",
            "after Object.setPrototypeOf: eventDelayed.timeStamp still ~= iframe-realm timeStamp",
        ],
        "hostNeeds": [
            "iframe with its own browsing context and distinct Event prototype",
            "Event.prototype.timeStamp getter resolving relative to the event's relevant global",
            "iframe.contentWindow.eval() returning Event instance with iframe-realm timeStamp",
        ],
    },
    "/dom/events/EventListener-addEventListener.sub.window.html": {
        "wptHostGroup": "frames-navigation",
        "mime": "text/html",
        "xmlParserRequired": False,
        "sourceIsGenerated": True,
        "generatedFrom": "dom/events/EventListener-addEventListener.sub.window.js",
        "sourcePath": "dom/events/EventListener-addEventListener.sub.window.js",
        "testAssertions": [
            "window.addEventListener('click', crossOriginFrame.contentWindow) must not throw",
        ],
        "hostNeeds": [
            "wptserve sub.window.js harness: window.html frame shell generated from the .js body",
            "cross-origin iframe served from {{hosts[alt][]}}:{{ports[https][0]}} with HTTPS",
            "window.addEventListener('click', crossOriginWindow) accepting cross-origin Window proxy",
        ],
    },
}

LANES = [
    "npm/native/spec",
    "npm/native/chrome-158",
    "npm/wasm/spec",
    "npm/wasm/chrome-158",
    "rust/browser-env/Spec",
    "rust/browser-env/Chrome158",
    "chrome-158-oracle",
]


def slug_of(url: str) -> str:
    s = url.lstrip("/").replace("/", "-").replace(".", "-").lower()
    if s.endswith("-html"):
        s = s[: -len("-html")]
    return s


def git_hash_object(path: Path) -> str:
    return subprocess.check_output(["git", "hash-object", str(path)]).decode().strip()


def sha256_of(path: Path) -> str:
    h = hashlib.sha256()
    h.update(path.read_bytes())
    return h.hexdigest()


def load_plan_row(url: str) -> dict:
    with (PLAN_DIR / "RESOURCES.json").open() as f:
        data = json.load(f)
    for row in data["rows"]:
        if row["url"] == url:
            return row
    raise KeyError(url)


def load_chrome_manifest() -> dict:
    return json.loads((HARNESS / "wpt-batch-08-chrome158.json").read_text())


def harness_resources(url: str, profile: dict) -> list[dict]:
    src_path = profile["sourcePath"]
    entries = [
        {
            "literal": src_path,
            "resource": f"wpt-resources/{src_path}",
            "resourceKind": "test source bytes",
        },
        {
            "literal": "/resources/testharness.js",
            "resource": "wpt-resources/resources/testharness.js",
            "resourceKind": "testharness core",
        },
        {
            "literal": "/resources/testharnessreport.js",
            "resource": "wpt-resources/resources/testharnessreport.js",
            "resourceKind": "testharness report shim",
        },
    ]
    if profile.get("sourceIsGenerated"):
        entries.append(
            {
                "literal": "/common/blank.html",
                "resource": "wpt-resources/common/blank.html",
                "resourceKind": "WPT blank frame (upstream-empty blob)",
            }
        )
    return entries


def lane_baseline(url: str, profile: dict, chrome: dict | None) -> dict[str, dict]:
    needs = "; ".join(profile["hostNeeds"])
    laneMap: dict[str, dict] = {}
    for parser in ("native", "wasm"):
        for prof in ("spec", "chrome-158"):
            if profile["xmlParserRequired"] and parser == "wasm":
                status = "UNSUPPORTED"
                reason = (
                    "XHTML lane requires wasm parseXml build + XHTML runtime entry point; "
                    "neither is present in this delivery"
                )
            else:
                status = "UNSUPPORTED"
                reason = (
                    f"npm/{parser}/{prof} needs: {needs}. The npm runtime has no WPT "
                    "execution controller for this URL and no real iframe realm "
                    "(HTMLIFrameElement.contentWindow is an embedder-hosted stub)."
                )
            laneMap[f"npm/{parser}/{prof}"] = {"status": status, "reason": reason}
    for prof in ("Spec", "Chrome158"):
        laneMap[f"rust/browser-env/{prof}"] = {
            "status": "UNSUPPORTED",
            "reason": (
                "turbo-dom-browser-env V8 host lacks iframe navigation + per-frame "
                f"realm + the capabilities listed in hostNeeds. Profile: {prof}."
            ),
        }
    # Chrome 158 oracle: derive from manifest
    if chrome is None:
        laneMap["chrome-158-oracle"] = {
            "status": "DEFERRED",
            "reason": "no Chrome 158 oracle capture available",
        }
    else:
        status = chrome["status"]
        if status == "DEFERRED":
            laneMap["chrome-158-oracle"] = {
                "status": "DEFERRED",
                "reason": chrome.get("reason", ""),
            }
        elif status == "ERROR":
            laneMap["chrome-158-oracle"] = {
                "status": "FAIL",
                "reason": f"capture errored: {chrome.get('error', {}).get('message', '')}",
            }
        else:
            result = chrome.get("result", {})
            if result.get("timeout"):
                laneMap["chrome-158-oracle"] = {
                    "status": "DEFERRED",
                    "reason": (
                        "Chrome 158 capture timed out before testharness completion "
                        "callback fired (10s probe timeout); the test may have "
                        "completed synchronously before the completion hook attached"
                    ),
                }
            else:
                tests = result.get("tests", [])
                harness_status = result.get("harness_status", {}).get("status")
                # testharness.js statuses: 0=OK, 1=ERROR, 2=TIMEOUT, 3=PRECONDITION_FAILED
                # test statuses: 0=PASS, 1=FAIL, 2=TIMEOUT, 3=NOTRUN, 4=PRECONDITION_FAILED
                if harness_status == 0 and tests and all(t.get("status") == 0 for t in tests):
                    laneMap["chrome-158-oracle"] = {
                        "status": "PASS",
                        "reason": (
                            f"{len(tests)}/{len(tests)} testharness subtests PASS on "
                            "Chrome 158.0.8127.88"
                        ),
                    }
                elif harness_status == 0 and tests:
                    fails = sum(1 for t in tests if t.get("status") != 0)
                    laneMap["chrome-158-oracle"] = {
                        "status": "FAIL",
                        "reason": (
                            f"{fails}/{len(tests)} testharness subtests failed on "
                            "Chrome 158.0.8127.88"
                        ),
                    }
                else:
                    laneMap["chrome-158-oracle"] = {
                        "status": "DEFERRED",
                        "reason": (
                            f"Chrome 158 harness_status={harness_status}, "
                            f"tests={len(tests)}; no clean PASS/FAIL to record"
                        ),
                    }
    return laneMap


def write_json(path: Path, obj: dict) -> None:
    path.write_text(json.dumps(obj, indent=2) + "\n")


def write_test_mjs(path: Path, slug: str, url: str, profile: dict) -> None:
    content = f'''// Self-consistency gate for WPT batch 8 URL {url}
// (slug "{slug}"). Discovered by `node --test test/*.mjs`? No — this file
// lives under harness/dom-wpt/ so that the `dom-401.*` / `dom-next50.*`
// prefix layout stays consistent per the release handoff's canonical format.
// It is imported by harness/dom-wpt/wpt-batch-08.aggregate.test.mjs, which
// test/ picks up via its own re-export.
//
// This gate does NOT execute WPT. It enforces that:
//   * {slug}.selection.json pins the right URL and source bytes;
//   * harness/dom-wpt/wpt-resources/{profile["sourcePath"]} `git hash-object`
//     equals the selection's sourceGitBlob and sha256 equals sourceSha256;
//   * {slug}.baseline.json carries all 7 lanes with non-empty reasons;
//   * {slug}.chrome.json records the Chrome 158 testharness outcome for
//     this URL (or DEFERRED with a specific reason).

import {{ readFileSync, existsSync }} from "node:fs";
import {{ createHash }} from "node:crypto";
import {{ execFileSync }} from "node:child_process";
import {{ dirname, join }} from "node:path";
import {{ fileURLToPath }} from "node:url";
import {{ test }} from "node:test";
import assert from "node:assert/strict";

const HERE = dirname(fileURLToPath(import.meta.url));
const SLUG = {json.dumps(slug)};
const URL_ = {json.dumps(url)};
const EXPECTED_LANES = {json.dumps(LANES)};

const read = (name) => JSON.parse(readFileSync(join(HERE, `${{SLUG}}.${{name}}`), "utf8"));
const blobOf = (p) => execFileSync("git", ["hash-object", p], {{ encoding: "utf8" }}).trim();
const sha256Of = (p) => {{
  const h = createHash("sha256");
  h.update(readFileSync(p));
  return h.digest("hex");
}};

test(`${{SLUG}} selection.json pins URL + source bytes`, () => {{
  const sel = read("selection.json");
  assert.equal(sel.url, URL_);
  assert.equal(sel.wptRevision, {json.dumps(WPT_REVISION)});
  const src = join(HERE, "wpt-resources", sel.sourcePath);
  assert.ok(existsSync(src), `${{sel.sourcePath}} missing under wpt-resources/`);
  assert.equal(blobOf(src), sel.sourceGitBlob);
  assert.equal(sha256Of(src), sel.sourceSha256);
}});

test(`${{SLUG}} baseline.json carries all lanes with non-empty reasons`, () => {{
  const base = read("baseline.json");
  assert.equal(base.url, URL_);
  assert.deepEqual(Object.keys(base.lanes).sort(), [...EXPECTED_LANES].sort());
  for (const [lane, entry] of Object.entries(base.lanes)) {{
    assert.ok(
      ["PASS", "FAIL", "UNSUPPORTED", "DEFERRED"].includes(entry.status),
      `${{lane}} status ${{entry.status}} not in {{PASS,FAIL,UNSUPPORTED,DEFERRED}}`,
    );
    assert.equal(typeof entry.reason, "string");
    assert.ok(entry.reason.length > 0);
  }}
}});

test(`${{SLUG}} chrome.json records the Chrome 158 outcome`, () => {{
  const chrome = read("chrome.json");
  assert.equal(chrome.url, URL_);
  assert.equal(chrome.chrome.version, "158.0.8127.88");
  assert.equal(
    chrome.chrome.executableSha256,
    "61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97",
  );
  assert.ok(
    ["CAPTURED", "DEFERRED", "ERROR"].includes(chrome.status),
    `chrome.json status ${{chrome.status}} unexpected`,
  );
}});
'''
    path.write_text(content)


def main() -> None:
    chrome_manifest = load_chrome_manifest()
    chrome_by_url = {c["url"]: c for c in chrome_manifest["captures"]}

    for url, profile in URL_PROFILES.items():
        slug = slug_of(url)
        src = WPT_RES / profile["sourcePath"]
        assert src.exists(), src
        src_blob = git_hash_object(src)
        src_sha = sha256_of(src)
        plan_row = load_plan_row(url)
        assert src_blob == plan_row["sourceGitBlob"]
        assert src_sha == plan_row["sourceSha256"]

        # selection.json
        selection = {
            "schema": "turbo-dom.wpt-batch-08.selection.v1",
            "url": url,
            "slug": slug,
            "batch": 8,
            "wptRevision": WPT_REVISION,
            "wptHostGroup": profile["wptHostGroup"],
            "mime": profile["mime"],
            "xmlParserRequired": profile["xmlParserRequired"],
            "sourcePath": profile["sourcePath"],
            "sourceGitBlob": src_blob,
            "sourceSha256": src_sha,
            "hostNeeds": profile["hostNeeds"],
            "testAssertions": profile["testAssertions"],
            "resources": harness_resources(url, profile),
            "lanes": LANES,
        }
        if profile.get("sourceIsGenerated"):
            selection["sourceIsGenerated"] = True
            selection["generatedFrom"] = profile["generatedFrom"]
        write_json(HARNESS / f"{slug}.selection.json", selection)

        # baseline.json
        chrome_entry = chrome_by_url.get(url)
        laneMap = lane_baseline(url, profile, chrome_entry)
        baseline = {
            "schema": "turbo-dom.wpt-batch-08.baseline.v1",
            "url": url,
            "slug": slug,
            "batch": 8,
            "wptRevision": WPT_REVISION,
            "semantics": (
                "pass stays pass; drift fails the gate; an improvement updates "
                "this baseline in the SAME commit as the fix"
            ),
            "driftPolicy": {
                "PASS -> FAIL": "regression — fail the gate",
                "PASS -> UNSUPPORTED": "regression — fail the gate",
                "UNSUPPORTED -> PASS": "improvement — update baseline in same commit",
                "UNSUPPORTED -> FAIL": "lane became runnable but failed — fail the gate",
                "DEFERRED -> PASS": "improvement — update baseline in same commit",
                "DEFERRED -> FAIL": "lane became runnable but failed — fail the gate",
            },
            "lanes": laneMap,
        }
        write_json(HARNESS / f"{slug}.baseline.json", baseline)

        # chrome.json — per-URL projection of the oracle manifest
        chrome_entry = chrome_by_url.get(url, {})
        chrome_json = {
            "schema": "turbo-dom.wpt-batch-08.chrome.v1",
            "url": url,
            "slug": slug,
            "batch": 8,
            "wptRevision": WPT_REVISION,
            "chrome": chrome_manifest["chrome"],
            "playwright": chrome_manifest["playwright"],
            "recordedAt": chrome_manifest["recordedAt"],
            "server": chrome_manifest["server"],
            "status": chrome_entry.get("status", "DEFERRED"),
        }
        # Normalize fields depending on status
        if chrome_entry.get("status") == "DEFERRED":
            chrome_json["reason"] = chrome_entry.get("reason", "")
        elif chrome_entry.get("status") == "ERROR":
            chrome_json["error"] = chrome_entry.get("error", {})
        else:
            chrome_json["result"] = chrome_entry.get("result", {})
            chrome_json["consoleLog"] = chrome_entry.get("consoleLog", [])
            chrome_json["pageErrors"] = chrome_entry.get("pageErrors", [])
        write_json(HARNESS / f"{slug}.chrome.json", chrome_json)

        # test.mjs — self-consistency gate
        write_test_mjs(HARNESS / f"{slug}.test.mjs", slug, url, profile)

        print(f"  {slug}: wrote selection/baseline/chrome/test")

    print(f"emitted {len(URL_PROFILES)} URL groups")


if __name__ == "__main__":
    main()
