// A successful WPT harness can still report timed-out or unrun subtests.
export function resultOutcome(result) {
  return result.complete?.status === 0 && Array.isArray(result.results) && result.results.length > 0 &&
    result.results.every(row => row.status === 0 || row.status === 1) ? 'complete' : 'harness-error';
}
