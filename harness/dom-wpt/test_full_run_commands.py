"""Real subprocess controls; no WPT run or build is started."""
import contextlib
import io
import json
import os
import pathlib
import signal
import sys
import tempfile
import unittest
from full_run_commands import CommandRecorder, analysis_failures, sha


class CommandTests(unittest.TestCase):
 def setUp(self):
  self.temp=tempfile.TemporaryDirectory()
  self.addCleanup(self.temp.cleanup)
  self.root=pathlib.Path(self.temp.name)
  self.logs=self.root/'logs';self.logs.mkdir()
  self.recorder=CommandRecorder(self.root,self.root,self.logs,dict(os.environ))
  self.stdout=contextlib.redirect_stdout(io.StringIO());self.stdout.__enter__()
  self.addCleanup(self.stdout.__exit__,None,None,None)

 def command(self,source):
  return [sys.executable,'-c',source]

 def test_score_failure_keeps_raw_error_and_next_battery_runs(self):
  raw=self.root/'npm-spec-report.json'
  raw.write_text('{"outcome":"harness-error","results":[]}\n')
  before=raw.read_bytes()
  score=self.root/'npm-spec-strict-score.json'
  result=self.recorder.analyze('npm-spec-strict-score',self.command(
   "import sys;sys.stdout.write('partial score\\n');sys.stderr.write('missing or changed strict expected subtests\\n');sys.exit(1)"),score)
  summary={'runs':{'npm-spec':{'reportSha256':sha(raw),'analysis':result}}}
  self.assertEqual(raw.read_bytes(),before)
  self.assertEqual(result['status'],'failed')
  self.assertEqual(result['returnCode'],1)
  self.assertEqual(score.read_text(),'partial score\n')
  error=self.logs/'npm-spec-strict-score.stderr'
  self.assertEqual(error.read_text(),'missing or changed strict expected subtests\n')
  self.assertEqual(result['stdoutSha256'],sha(score))
  self.assertEqual(result['stderrSha256'],sha(error))
  self.recorder.run('browserEnv-spec',self.command("print('final requested battery recorded')"))
  self.assertEqual((self.logs/'browserEnv-spec.stdout').read_text(),'final requested battery recorded\n')
  self.assertEqual(analysis_failures(summary),['npm-spec'])
  commands=json.loads((self.root/'commands.json').read_text())
  self.assertEqual(commands['npm-spec-strict-score']['returnCode'],1)
  self.assertEqual(commands['browserEnv-spec']['returnCode'],0)

 def test_successful_analysis_is_complete(self):
  result=self.recorder.analyze('score',self.command("print('{}')"),self.root/'score.json')
  self.assertEqual(result['status'],'complete')
  self.assertEqual(analysis_failures({'runs':{'spec':{'analysis':result}}}),[])

 @unittest.skipUnless(os.name=='posix','signal return codes use POSIX')
 def test_signal_is_an_analysis_failure(self):
  result=self.recorder.analyze('score',self.command('import os,signal;os.kill(os.getpid(),signal.SIGTERM)'),self.root/'score.json')
  self.assertEqual(result['returnCode'],-signal.SIGTERM)
  self.assertEqual(result['status'],'failed')

 def test_required_command_remains_fatal_and_recorded(self):
  with self.assertRaises(AssertionError):
   self.recorder.run('build',self.command("import sys;sys.stderr.write('build failed');sys.exit(3)"))
  record=json.loads((self.root/'commands.json').read_text())['build']
  self.assertEqual(record['returnCode'],3)
  self.assertEqual(record['stderrSha256'],sha(self.logs/'build.stderr'))

 def test_existing_output_is_not_overwritten(self):
  output=self.root/'score.json';output.write_text('historical bytes')
  with self.assertRaises(AssertionError):
   self.recorder.analyze('score',self.command("print('new')"),output)
  self.assertEqual(output.read_text(),'historical bytes')


if __name__=='__main__':
 unittest.main()
