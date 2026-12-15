// Trusted harness transport. Runtime policy remains per environment.

export const CONFORMANCE_ENV = 'TURBO_DOM_WPT_CONFORMANCE';
export function conformanceMode(value = 'chrome-158') {
  if (!['chrome-158', 'spec'].includes(value)) throw Error('dom conformance must be chrome-158 or spec');
  return value;
}
export function validModeEvidence(execution, engine, mode) {
  const entries = execution?.trace?.filter(row => row.stage === 'dom-conformance' && row.engine === engine) ?? [];
  return entries.length > 0 && entries.every(row => row.mode === mode && row.control === 'pi-replacement-character' && row.accepted === (mode === 'spec'));
}
