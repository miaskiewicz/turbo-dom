#!/usr/bin/env python3
"""Read-only bounded PI proof checks."""
import argparse
import base64
import gzip
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent

def require(value, message):
    if not value:
        raise ValueError(message)

def sha(data):
    return hashlib.sha256(data).hexdigest()

def safe(root, name):
    path = (root / name).resolve()
    require(path.is_relative_to(root.resolve()), "path escapes root")
    return path

def unpack(name, expected):
    data = (HERE / name).read_bytes()
    require(sha(data) == expected, "archive " + name)
    return {key: base64.b64decode(value["base64"], validate=True)
            for key, value in json.loads(gzip.decompress(data)).items()}

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", type=Path)
    args = parser.parse_args()
    manifest = json.loads((HERE / "manifest.json").read_bytes())
    raw = unpack("packet.json.gz", manifest["archiveSha256"])
    require(set(raw) == set(manifest["packed"]), "closed packed inventory")
    for name, record in manifest["packed"].items():
        safe(HERE, name)
        require(len(raw[name]) == record["bytes"] and sha(raw[name]) == record["sha256"], name)
    sources = unpack("source-files.json.gz", manifest["sourceArchiveSha256"])
    require(set(sources) == set(manifest["sourceHashes"]), "closed source inventory")
    for name, expected in manifest["sourceHashes"].items():
        require(sha(sources[name]) == expected, "packed source " + name)
        if args.source:
            require(sha(safe(args.source, name).read_bytes()) == expected, "live source " + name)
    def load(name):
        return json.loads(raw[name])
    contract = load("canonical-contract.json")
    def proof(row):
        p = row.get("assertionHost", {})
        if any(p.get(key) != contract[key] for key in ("model", "captureSha256")):
            return False
        observations = p.get("observations", [])
        return all(p.get(key) is True for key in ("engineRoots", "assertionRoot", "registrationRoot")) and len(observations) == 13 and all(
            got.get("name") == want["name"] and got.get("message") == want["message"] and all(
                got.get(key) is True for key in ("callable", "identityMatches", "threw", "assertionPrototypeMatches"))
            for got, want in zip(observations, contract["failures"]))
    refs = load("c566-reference-rows.json")
    modes = ("chrome-158", "spec")
    names = [row["name"] for row in refs["chrome-report.json"]["row"]["results"]]
    require(len(names) == 755, "755 original names")
    inventory = sources["harness/dom-wpt/npm-pi-assertion-inventory.mjs"].decode()
    require(json.loads(inventory.split("Object.freeze(", 1)[1].rsplit(");", 1)[0]) == names, "original UTF16 name inventory")
    records = load("final-controls.json")
    require(len(records) == 11 and {(r["mode"], r["operation"]) for r in records if r["operation"] is not None}
            == {(mode, operation) for mode in modes for operation in ("roots", "equals", "all-assertions", "registration", "drop-output")}, "exact actual matrix")
    for r in records:
        row, hit, op = r["observed"], r["witness"], r["operation"]
        require(r["run"]["status"] == 0 and json.loads(r["run"]["stdout"]) == row, "real process/stdout")
        traces = [t for t in r["run"]["execution"]["trace"] if t.get("stage") == "dom-conformance"]
        if op is None:
            require(row["outcome"] == "unsupported" and row["results"] == [] and traces == [], "changed helper before mode")
            continue
        require(row["resources"] == manifest["resources"], "resources")
        require(len(traces) == 1 and traces[0]["mode"] == r["mode"] and traces[0]["accepted"] is (r["mode"] == "spec"), "actual mode")
        require(hit["applied"] == 1 and hit["vm"] is True and hit["helperVm"] is True
                and hit["targetCalls"] == 1 and hit["mainCalls"] == 0 and all(hit["roots"].values()), "actual VM roots")
        reference = refs["npm-" + r["mode"] + "-report.json"]["row"]
        if op == "roots":
            require(row["results"] == reference["results"] and row["resources"] == reference["resources"]
                    and row["complete"]["status"] == 0 and proof(row), "exact healthy original array")
        elif op == "drop-output":
            expected = json.dumps(reference["results"], ensure_ascii=False, separators=(",", ":"))
            # JS JSON.stringify escapes lone surrogates but emits other Unicode.
            expected = expected.encode("utf-8", "surrogatepass").decode("utf-8", "surrogatepass")
            expected = "".join("\\u%04x" % ord(c) if 0xD800 <= ord(c) <= 0xDFFF else c for c in expected)
            require(hit["outputCalls"] == 1 and hit["originalResultCount"] == 755
                    and hit["originalResultsSha256"] == sha(expected.encode()) and row["results"] == [] and proof(row), "output drop original hash")
        else:
            require([v["name"] for v in row["results"]] == names and row["outcome"] == "harness-error"
                    and row["complete"] is None and row["originalComplete"]["status"] == 0 and not proof(row), "raw retention/failure closed")
            if op == "registration":
                require(hit["registrationCalls"] == 755 and all(v["status"] == 0 for v in row["results"]), "real755 registrations")
            else:
                require(hit["calls"] > 0, "real assertion calls")
                if op == "all-assertions":
                    require(hit["calls"] == 3447 and all(v["status"] == 0 for v in row["results"]), "real3447 calls")
    before = load("before-all.json")
    correction = load("caller-label-correction.json")
    require(before["sourceCommit"] == correction["incorrectCallerLabel"] == "7e825a572"
            and correction["actualWorktreeBase"] == "9f2377629" and correction["workerMatchesBase"] is True, "explicit caller-label limit")
    for r in before["records"]:
        row = r["observed"]
        require(r["status"] == 0 and len(row["results"]) == 755 and row["complete"]["status"] == 0
                and r["prepared"]["outcome"] == "complete", "before accepted")
        if r["mutant"]:
            hit = json.loads(r["stderr"].split("PI_ACTUAL_CONTROL ")[1])
            require(hit == {"applied": 1, "calls": 3447, "vm": True, "targetCalls": 1, "mainCalls": 0}
                    and all(v["status"] == 0 for v in row["results"]), "before actual escape")
        else:
            require(row["results"] == refs["npm-" + r["mode"] + "-report.json"]["row"]["results"], "before original array")
    for name, counts in (("full-v3.log", (1067, 1055, 0)), ("normal-v2.log", (2533, 2530, 0))):
        text = raw[name].decode()
        require(all("ℹ " + key + " " + str(count) + "\n" in text for key, count in zip(("tests", "pass", "fail"), counts)), name)
    metadata = load("full-v3-metadata.json")
    require(metadata["returnCode"] == 0 and metadata["caffeinate"] == ["caffeinate", "-i"]
            and str(metadata["caffeinatePid"]) + "(caffeinate)" in metadata["assertionsAtStart"], "own power assertion")
    print(json.dumps({"packed": len(raw), "sourceHashes": len(sources), "workers": len(records), "originalRowsPerMode": 755,
                      "scope": "one exact source, not401host certification"}))

if __name__ == "__main__":
    main()
