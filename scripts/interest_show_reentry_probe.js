(async () => {
  const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
  const capture = fn => { try { return { kind: 'return', value: fn() }; } catch (error) { return { kind: 'throw', name: error.name, message: error.message }; } };
  const make = () => {
    const host = document.createElement('div');
    host.innerHTML = '<button id=inv interestfor=old>inv</button><div id=old popover=manual>old</div><div id=new popover=manual>new</div>';
    document.body.append(host);
    return { host, inv: host.querySelector('#inv'), old: host.querySelector('#old'), next: host.querySelector('#new') };
  };
  const state = ({ inv, old, next }) => ({
    source: inv.matches(':interest-source'), oldTarget: old.matches(':interest-target'), newTarget: next.matches(':interest-target'),
    querySource: document.querySelector(':interest-source') === inv,
    queryOld: document.querySelector(':interest-target') === old,
    queryNew: document.querySelector(':interest-target') === next,
    oldPopover: old.matches(':popover-open'), newPopover: next.matches(':popover-open'),
    invConnected: inv.isConnected, oldConnected: old.isConnected,
    interestFor: inv.getAttribute('interestfor'),
  });
  const baselineNodes = make();
  let baseline;
  try {
    baselineNodes.inv.focus();
    for (let attempt = 0; attempt < 20; attempt++) {
      baseline = capture(() => state(baselineNodes));
      if (baseline.kind === 'return' && baseline.value.source && baseline.value.oldTarget) break;
      await sleep(50);
    }
  } finally { baselineNodes.inv.blur(); baselineNodes.host.remove(); }
  if (baseline.kind !== 'return' || !baseline.value.source || !baseline.value.oldTarget) {
    return { featureObserved: false, baseline };
  }
  const variants = {
    retargetConnected(nodes) { nodes.inv.setAttribute('interestfor', 'new'); },
    disconnectOnly(nodes) { nodes.inv.remove(); },
    retargetDisconnect(nodes) { nodes.inv.setAttribute('interestfor', 'new'); nodes.inv.remove(); },
    removeTarget(nodes) { nodes.old.remove(); },
    preventDefault(_nodes, event) { event.preventDefault(); },
  };
  const cases = {};
  for (const [name, mutate] of Object.entries(variants)) {
    const nodes = make();
    let events = 0, during = null, cancelable = null, defaultPrevented = null;
    nodes.old.addEventListener('interest', event => {
      events++;
      cancelable = event.cancelable;
      mutate(nodes, event);
      defaultPrevented = event.defaultPrevented;
      during = capture(() => state(nodes));
    });
    try {
      nodes.inv.focus();
      await sleep(750);
      const afterShow = capture(() => state(nodes));
      nodes.inv.blur();
      await sleep(600);
      const afterBlur = capture(() => state(nodes));
      cases[name] = { events, cancelable, defaultPrevented, during, afterShow, afterBlur };
    } finally { nodes.host.remove(); }
  }
  return { featureObserved: true, baseline, cases };
})()
