export function probeTimeoutResult(run, file, resources) {
  if (run.error?.code !== 'ETIMEDOUT') return null;
  return {file, resources, outcome:'timeout', reason:'native probe timed out', results:[], complete:null};
}
