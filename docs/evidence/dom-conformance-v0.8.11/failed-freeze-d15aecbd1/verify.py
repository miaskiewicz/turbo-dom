#!/usr/bin/env python3
import argparse,gzip,json,hashlib,collections
from pathlib import Path,PurePosixPath
p=argparse.ArgumentParser();p.add_argument('archive',type=Path);a=p.parse_args();blob=a.archive.read_bytes();x=json.loads(gzip.decompress(blob));assert x['schema']==1;files={}
for row in x['files']:
 name=row['path'];assert not name.startswith('/') and '..'not in PurePosixPath(name).parts and name not in files
 body=row['text'].encode();assert len(body)==row['bytes'] and hashlib.sha256(body).hexdigest()==row['sha256'];files[name]=body
assert 'diagnostics/host-power-window.txt'not in files
power=files['diagnostics/host-power-transitions.txt'].decode().splitlines();assert len(power)==5 and all(word not in '\n'.join(power)for word in ['Wake Requests','PID','process=','SMC','Charge:','TCPKeepAlive'])
load=lambda name:json.loads(files[name]);summary=load('all-five-raw-summary.json');assert summary==x['summary'];source=summary['sourceCommit'];assert source=='d15aecbd1f3fda89920c53a7a4047b7d2c4cc018'
for label,expected in summary['runs'].items():
 report=load(label+'-report.json');journal=[json.loads(line)for line in files[label+'-journal.jsonl'].decode().splitlines()if line.strip()];assert journal[-1]['kind']=='complete';assert [r['report']for r in journal if r['kind']=='variant']==report['reports'];assert len(report['reports'])==401 and report['implementation']==source and not report['sourceState']['dirty'];assert dict(collections.Counter(r['outcome']for r in report['reports']))==expected['outcomes'];assert hashlib.sha256(files[label+'-report.json']).hexdigest()==expected['reportSha256']
assert load('commands.json')['npm-spec-strict-score']['returnCode']==1 and files['npm-spec-strict-score.json']==b''
assert 'missing or changed strict expected subtests'in files['logs/npm-spec-strict-score.stderr'].decode();assert load('resume-rust-spec-command.json')['returnCode']==2
strict=load('browserEnv-spec-strict-score.json');assert strict['expectations']['counts']['expectedFailures']==192 and strict['expectations']['accepted']is False
replay=load('diagnostics/chrome-timeout-replays/summary.json');assert len(replay['results'])==2 and all(r['outcome']=='complete' and r['failures']==0 for r in replay['results']);assert sorted(r['namedSubtests']for r in replay['results'])==[3,75]
for row in replay['results']:
 name='diagnostics/chrome-timeout-replays/'+Path(row['path']).name;assert hashlib.sha256(files[name]).hexdigest()==row['sha256'];raw=load(name);assert raw['sourceCommit']==source and raw['originalTimeout']['outcome']=='timeout' and raw['command']['timeout']==15000 and raw['prepared']['outcome']=='complete'
build=load('build-provenance.json');after=load('continuation-after-identity.json');assert len(build['artifacts'])==8 and after['artifacts']==build['artifacts'] and after['installedAddons']==build['installedAddons'];assert len(build['frozenPreflightResourceHashes'])==455
print(json.dumps({'archiveSha256':hashlib.sha256(blob).hexdigest(),'files':len(files),'source':source,'rawRuns':5,'variantsEach':401,'chromeOriginalTimeouts':2,'separateReplayPasses':78,'npmHostErrorsEachMode':194,'rustHostErrorsEachMode':13,'scope':'failed historical freeze, not clean conformance or repaired results'},indent=2))
