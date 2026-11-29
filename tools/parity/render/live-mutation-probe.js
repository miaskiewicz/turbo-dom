// Shared by Chrome and the native V8 binding; one mutation per named phase.
globalThis.__parityMutate = (phase) => {
  const target = document.getElementById('target');
  if (!target) throw new Error('target missing before mutation');
  if (phase === 'baseline') return;
  if (phase === 'cssom-width') target.style.width = '80px';
  else if (phase === 'attribute-move') target.setAttribute('style', 'position:absolute;left:35px;top:45px;width:80px;height:20px;background:#ff0000');
  else if (phase === 'unrelated-sibling') {
    const sibling = document.createElement('div'); sibling.id = 'sibling';
    sibling.setAttribute('style', 'position:absolute;left:200px;top:100px;width:10px;height:10px');
    document.body.appendChild(sibling);
  } else if (phase === 'remove-reinsert') {
    target.remove(); document.body.appendChild(target);
  } else if (phase === 'cssom-shrink') target.style.width = '25px';
  else throw new Error('unknown mutation phase');
};
