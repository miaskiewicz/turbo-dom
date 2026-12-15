// Trusted harness transport. Runtime policy remains per environment.

export const CONFORMANCE_ENV = 'TURBO_DOM_WPT_CONFORMANCE';
export function conformanceMode(value = 'chrome-158') {
  if (!['chrome-158', 'spec'].includes(value)) throw Error('dom conformance must be chrome-158 or spec');
  return value;
}
export function validModeEvidence(execution, engine, mode) {
  if (!['npm','browserEnv'].includes(engine) || !['chrome-158','spec'].includes(mode) || execution?.traceTruncated !== false || !Array.isArray(execution.trace)) return false;
  if (execution.trace.some(row => !row || typeof row !== 'object' || Array.isArray(row) || typeof row.stage !== 'string' || ['invalid-trace','truncated-trace'].includes(row.stage))) return false;
  const entries = execution.trace.filter(row => row.stage === 'dom-conformance');
  return entries.length > 0 && entries.every(row => row.engine === engine && row.mode === mode && row.control === 'pi-replacement-character' && row.accepted === (mode === 'spec'));
}
