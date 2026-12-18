// Both pinned upstream fixtures declare <meta name=timeout content=long>.
// The worker still enforces source/helper hashes before any fixture execution.
export const RANGE_LONG_FIXTURES=Object.freeze({
  'dom/ranges/Range-mutations-dataChange.html':Object.freeze({
    gitBlob:'3683e8bb9bb6d6d22fbc0c8cec613025bf705fbf',
    sha256:'4b9aeaa61a4c3b3e3886db1d1895465352f3772c462b7c8af7dd0b6209c5c253',
  }),
  'dom/ranges/Range-mutations-replaceData.html':Object.freeze({
    gitBlob:'55ddb146ea29c68c8c08c61ac8d8e49a64bca9e7',
    sha256:'13f6157787bf3001eb56889a893ca1d736c58c1109516fb74585884086fe1b79',
  }),
});

export function reviewedRangeOuterBudget(worker,row){
  if(!Object.hasOwn(RANGE_LONG_FIXTURES,row?.source)||row.url!=='/'+row.source)return null;
  if(!Array.isArray(row.metadata)||!row.metadata.some(meta=>meta?.timeout==='long'))return null;
  if(worker?.script==='npm-classic-worker.mjs')return 35000;
  if(worker?.script==='ranges-classic-worker.mjs')return 65000;
  return null;
}
