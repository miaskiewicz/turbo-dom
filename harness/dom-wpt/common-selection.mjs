import { createHash } from 'node:crypto';
// Validate one preflight plan before running the same DOM list on each host.
export function selectCommonPlan(selection, rows, routeFor, identity) {
  if (!selection || selection.kind !== 'WPT execution plan; no tests executed' || selection.preflight !== true ||
      selection.revision !== identity.revision || selection.implementation !== identity.implementation ||
      selection.trackedDiffSha256 !== identity.trackedDiffSha256 || !Array.isArray(selection.commonVariants))
    throw new Error('incompatible common WPT preflight plan');
  const current = new Map(rows.filter(row => row.type === 'testharness' && row.source.startsWith('dom/')).map(row => [`${row.source}\0${row.url}`, row]));
  const engines = ['npm','browserEnv','chrome'];
  const allowed = new Set([...current].filter(([,row]) => engines.every(engine => row.support[engine] === 'reviewed' && routeFor(row, engine))).map(([key]) => key));
  const seen = new Set(), selected = [];
  for (const item of selection.commonVariants) {
    if (!item || typeof item.source !== 'string' || typeof item.url !== 'string' || !item.preflight) throw new Error('invalid common WPT entry');
    const key = `${item.source}\0${item.url}`, row = current.get(key);
    if (seen.has(key) || !row) throw new Error('duplicate or unknown common WPT variant');
    seen.add(key);
    if (engines.some(engine => !['ready','unsupported','error','not-checked'].includes(item.preflight[engine]))) throw new Error('invalid common WPT preflight state');
    if (engines.some(engine => row.support[engine] !== 'reviewed' || !routeFor(row, engine))) throw new Error('common WPT route changed');
    if (engines.every(engine => item.preflight[engine] === 'ready')) selected.push(row);
  }
  if (seen.size !== allowed.size || [...allowed].some(key => !seen.has(key))) throw new Error('common WPT plan omits reviewed variants');
  if (!selected.length) throw new Error('common WPT selection has no ready variants');
  return selected;
}

export function selectedListDigest(rows, report = false) {
  const pairs = rows.map(row => report ? [row.file, row.variant] : [row.source, row.url]);
  pairs.sort((a,b) => { const x = JSON.stringify(a), y = JSON.stringify(b); return x < y ? -1 : x > y ? 1 : 0; });
  return createHash('sha256').update(JSON.stringify(pairs)).digest('hex');
}

// A refreshed preflight must retain the user's frozen source/URL set.
export function validateFrozenSelection(frozen, selected, revision) {
  if (!frozen || frozen.wptRevision !== revision || !Array.isArray(frozen.variants) ||
      !Number.isInteger(frozen.count) || frozen.count !== frozen.variants.length || !frozen.count ||
      !/^[a-f0-9]{64}$/.test(frozen.selectionSha256 ?? '')) throw new Error('invalid frozen WPT selection');
  const keys = frozen.variants.map(row => typeof row.source === 'string' && typeof row.url === 'string' ? `${row.source}\0${row.url}` : null);
  if (keys.includes(null) || new Set(keys).size !== keys.length || selectedListDigest(frozen.variants) !== frozen.selectionSha256)
    throw new Error('invalid frozen WPT selection entries');
  if (selected.length !== frozen.count || selectedListDigest(selected) !== frozen.selectionSha256)
    throw new Error('selected WPT variants differ from frozen selection');
  return frozen.selectionSha256;
}

// Old standalone reports have no selection; once one is selected all must match.
export function sameCommonSelection(a, b) {
  if (!a && !b) return true;
  return !!a && !!b && /^[a-f0-9]{64}$/.test(a.sha256 ?? '') && a.sha256 === b.sha256 && /^[a-f0-9]{64}$/.test(a.planSha256 ?? '') && a.planSha256 === b.planSha256 && Number.isInteger(a.variants) && a.variants > 0 && a.variants === b.variants;
}

export function sameSelectedReports(a, b) {
  if (!sameCommonSelection(a?.selection, b?.selection)) return false;
  if (!a?.selection) return true;
  const keys = report => {
    if (!Array.isArray(report.reports) || report.reports.length !== report.selection.variants) return null;
    const values = report.reports.map(row => typeof row.file === 'string' && typeof row.variant === 'string' ? `${row.file}\0${row.variant}` : null);
    if (values.includes(null) || new Set(values).size !== values.length) return null;
    return values.sort();
  };
  const left = keys(a), right = keys(b);
  return !!left && !!right && JSON.stringify(left) === JSON.stringify(right) && selectedListDigest(a.reports, true) === a.selection.sha256 && selectedListDigest(b.reports, true) === b.selection.sha256;
}

// A frozen suite may stay smaller than the global reviewed adapter inventory.
// The full common plan is validated first; every requested pair must be ready.
export function selectFrozenSubset(frozen,ready,revision){
  validateFrozenSelection(frozen,frozen?.variants,revision);
  const wanted=new Set(frozen.variants.map(row=>`${row.source}\0${row.url}`));
  const selected=ready.filter(row=>wanted.has(`${row.source}\0${row.url}`));
  validateFrozenSelection(frozen,selected,revision);
  return selected;
}
