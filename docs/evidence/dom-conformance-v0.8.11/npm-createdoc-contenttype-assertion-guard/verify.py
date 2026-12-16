#!/usr/bin/env python3
"""Read-only checks for this bounded saved proof."""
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

def safe_path(root, name):
    path = (root / name).resolve()
    require(path.is_relative_to(root.resolve()), "path escapes root: " + name)
    return path

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--source", type=Path)
    args = parser.parse_args()
    manifest = json.loads((HERE / "manifest.json").read_bytes())
    review = manifest["independentReview"]
    require(sha(safe_path(HERE, review["path"]).read_bytes()) == review["sha256"], "review hash")
    zipped = (HERE / "raw-proof.json.gz").read_bytes()
    require(sha(zipped) == manifest["archiveSha256"], "archive hash")
    packed = json.loads(gzip.decompress(zipped))
    require(set(packed) == set(manifest["packed"]), "closed archive")
    raw = {}
    for name, record in manifest["packed"].items():
        safe_path(HERE, name)
        data = base64.b64decode(packed[name]["base64"], validate=True)
        require(len(data) == record["bytes"] and sha(data) == record["sha256"], name)
        raw[name] = data
    def load(name):
        return json.loads(raw[name])
    contract = load("contract.json")
    def valid_proof(row):
        proof = row.get("assertionHost", {})
        if any(proof.get(key) != contract[key] for key in ("model", "captureSha256")):
            return False
        if not all(proof.get(key) is True for key in ("engineRoots", "assertionRoot", "registrationRoot")):
            return False
        observations = proof.get("observations", [])
        if len(observations) != len(contract["failures"]):
            return False
        return all(got.get("name") == want["name"] and got.get("message") == want["message"]
                   and all(got.get(key) is True for key in ("callable", "identityMatches", "threw", "assertionPrototypeMatches"))
                   for got, want in zip(observations, contract["failures"]))
    require(len(contract["failures"]) == 13, "13 controls")
    oracle = load("chrome-reference.json")["row"]
    require(oracle["resources"] == manifest["resources"], "Chrome resource tie")
    def one(row, status):
        results = row.get("results", [])
        require(len(results) == 1 and results[0]["name"] == oracle["results"][0]["name"]
                and results[0]["status"] == status, "original row")
    def rejected(row):
        require(row.get("outcome") == "harness-error" and row.get("complete") is None, "failure closed")
    records = load("final-controls.json")
    require(len(records) == 17, "17 workers")
    operations = {"root-witness", "late-assert", "hidden-content-type", "registration", "prototype-poison", "early-assert", "content-type", "output-drop"}
    require({(r["mode"], r["operation"]) for r in records if r["operation"] is not None}
            == {(mode, operation) for mode in ("spec", "chrome-158") for operation in operations}, "exact mode/control matrix")
    before = load("before-current.json")
    require(before["resources"] == manifest["resources"] and len(before["records"]) == 4, "fresh before pins")
    for record in before["records"]:
        one(record["observed"], 0)
        require(record["observed"]["complete"]["status"] == 0 and record["prepared"]["outcome"] == "complete", "fresh before escape")
        if record["mutant"]:
            prefix = "CREATEDOC_ASSERTION_FAULT "
            lines = [line[len(prefix):] for line in record["stderr"].splitlines() if line.startswith(prefix)]
            require(len(lines) == 1 and json.loads(lines[0]) == {"applied": 1, "calls": 1, "actualContext": True}, "fresh before live call")
    for record in records:
        row, witness, operation = record["observed"], record["witness"], record["operation"]
        require(record["run"]["status"] == 0, "worker process")
        require(json.loads(record["run"]["stdout"]) == row, "raw stdout")
        if operation is None:
            require(row["outcome"] == "unsupported" and row["results"] == [], "resource fault")
            require(not any(t.get("stage") == "dom-conformance" for t in record["run"]["execution"]["trace"]), "before mode")
            continue
        require(row["resources"] == manifest["resources"] and row["variant"] == manifest["variant"], "resource/variant")
        traces = [t for t in record["run"]["execution"]["trace"] if t.get("stage") == "dom-conformance"]
        require(len(traces) == 1 and traces[0]["mode"] == record["mode"] and traces[0]["engine"] == "npm"
                and traces[0]["accepted"] is (record["mode"] == "spec"), "real mode")
        require(witness["applied"] == 1 and witness["actualContext"] is True, "fault/root applied")
        if operation == "root-witness":
            one(row, 0)
            require(row["results"] == oracle["results"] and row["complete"]["status"] == 0 and valid_proof(row), "healthy original")
            require(witness["targetVmCalls"] == 1 and witness["targetMainCalls"] == 0 and witness["harnessParsingContextIsVm"] is True,
                    "actual VM route")
            require(witness["contextIsDocumentWindow"] is False and witness["objectIsNodeMain"] is False
                    and all(witness["rootFlags"].values()), "actual VM roots")
        elif operation == "content-type":
            one(row, 1)
            require(valid_proof(row) and row["complete"]["status"] == 0, "visible product failure")
        elif operation == "output-drop":
            require(valid_proof(row) and row["results"] == [] and witness["outputCalls"] == 1
                    and len(witness["originalRows"]) == 1 and witness["originalRows"][0]["status"] == 0, "output inventory fault")
        elif operation == "early-assert":
            rejected(row)
            require(row["results"] == [] and witness["assertCalls"] == 0 and "before fixture" in row["reason"], "early zero calls")
        else:
            one(row, 0)
            rejected(row)
            require(not valid_proof(row) and row["originalComplete"]["status"] == 0, "failed proof/raw retention")
            if operation == "registration":
                require(witness["registrationCalls"] == 1, "registration called")
            else:
                require(witness["assertCalls"] == 1, "original assertion called")
            if operation == "prototype-poison":
                require(witness["privateTopHookCalls"] == 0, "private output hook")
        if operation in ("content-type", "hidden-content-type"):
            require(witness["factoryCalls"] == 1 and witness["genuineDocument"] is True
                    and witness["contentType"] == "image/svg+xml", "genuine factory fault")
    preload_hash = sha(raw["historical-preload.mjs"])
    require(preload_hash == manifest["historicalSweep"]["preloadSha256"], "exact historical preload")
    for name in ("historical-before.json", "historical-after.json"):
        history = load(name)
        require(history["preloadSha256"] == preload_hash and history["resources"] == manifest["resources"], "historical pins")
        require(len(history["records"]) == 4, "four historical records")
        for record in history["records"]:
            row = record["observed"]
            one(row, 0)
            require(record["status"] == 0, "historical worker")
            if record["operation"] == "neutralize-assertions":
                events = [json.loads(line) for line in record["witness"].splitlines()]
                require(any(e["kind"] == "fault-applied" for e in events)
                        and any(e["kind"] == "fault-call" and e["calls"] == 1 for e in events), "historical live call")
                if name == "historical-after.json":
                    rejected(row)
                    require(record["prepared"]["outcome"] == "harness-error" and row["originalComplete"]["status"] == 0, "historical rejected")
                else:
                    require(row["complete"]["status"] == 0 and record["prepared"]["outcome"] == "complete", "historical escape")
            else:
                require(row["complete"]["status"] == 0, "historical healthy")
        if name == "historical-after.json":
            require(history["sourceCommit"] == manifest["sourceCommit"], "final source commit")
            require(history["guardSha256"] == manifest["sourceHashes"]["harness/dom-wpt/npm-exact-vm-assertion-guard.mjs"], "final guard source")
    metadata = load("full-v3-metadata.json")
    require(metadata["returnCode"] == 0 and metadata["caffeinate"] == ["caffeinate", "-i"]
            and str(metadata["caffeinatePid"]) + "(caffeinate)" in metadata["assertionsAtStart"], "full gate power assertion")
    for name, counts in (("full-v3.log", (1062, 1050, 0)), ("normal-gate.log", (2529, 2526, 0))):
        text = raw[name].decode()
        for key, count in zip(("tests", "pass", "fail"), counts):
            require("ℹ " + key + " " + str(count) + "\n" in text, name + " " + key)
    if args.source:
        for name, expected in manifest["sourceHashes"].items():
            require(sha(safe_path(args.source, name).read_bytes()) == expected, "source " + name)
        historic = manifest["historicalSweep"]
        require(sha(safe_path(args.source, historic["path"]).read_bytes()) == historic["archiveSha256"], "unchanged historical archive")
    print(json.dumps({"packed": len(raw), "sourceHashes": len(manifest["sourceHashes"]), "workers": len(records),
                      "historicalRecords": 8, "scope": "one exact authored VM fixture, two modes"}))

if __name__ == "__main__":
    main()
