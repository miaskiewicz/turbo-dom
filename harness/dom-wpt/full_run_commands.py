"""Recorded commands for the frozen full-run controller."""
import collections, datetime, hashlib, json, pathlib, subprocess, time

def sha(path):
 return hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()

def now():
 return datetime.datetime.now(datetime.timezone.utc).isoformat()

def journal_progress(path):
 if not path or not path.exists():return None
 try:
  rows=[json.loads(line) for line in path.read_text().splitlines() if line.strip()];variants=[x['report'] for x in rows if x.get('kind')=='variant'];return {'recorded':len(variants),'outcomes':dict(collections.Counter(x['outcome'] for x in variants)),'last':variants[-1]['variant'] if variants else None}
 except Exception:return {'status':'journal append in progress'}
class CommandRecorder:
 def __init__(self,repo,out,logs,env):
  self.repo,self.out,self.logs,self.env=repo,out,logs,env
  self.commands={}

 def run(self,label,args,output=None,allowed=(0,),journal=None):
  output=pathlib.Path(output) if output else self.logs/(label+'.stdout');stderr=self.logs/(label+'.stderr');assert not output.exists() and not stderr.exists(),label+' output already exists'
  self.commands[label]={'args':[str(x) for x in args],'cwd':str(self.repo),'stdout':str(output),'stderr':str(stderr),'startedAt':now()};(self.out/'commands.json').write_text(json.dumps(self.commands,indent=2)+'\n');print(json.dumps({'stage':'START','label':label,'at':now()}),flush=True);start=time.monotonic()
  with output.open('wb') as stdout,stderr.open('wb') as err:
   process=subprocess.Popen([str(x) for x in args],cwd=self.repo,env=self.env,stdout=stdout,stderr=err)
   while True:
    try:code=process.wait(timeout=30);break
    except subprocess.TimeoutExpired:print(json.dumps({'stage':'PROGRESS','label':label,'elapsedSeconds':round(time.monotonic()-start),'journal':journal_progress(journal)}),flush=True)
  self.commands[label].update(returnCode=code,finishedAt=now(),elapsedSeconds=time.monotonic()-start,stdoutSha256=sha(output),stderrSha256=sha(stderr));(self.out/'commands.json').write_text(json.dumps(self.commands,indent=2)+'\n');print(json.dumps({'stage':'END','label':label,'code':code,'elapsedSeconds':round(time.monotonic()-start),'journal':journal_progress(journal)}),flush=True);assert allowed is None or code in allowed,(label,code,str(stderr));return code

 def analyze(self,label,args,output):
  code=self.run(label,args,output,allowed=None)
  return {**self.commands[label], 'status':'complete' if code==0 else 'failed'}

def analysis_failures(summary):
 return [label for label,row in summary['runs'].items() if row.get('analysis',{}).get('status')=='failed']
