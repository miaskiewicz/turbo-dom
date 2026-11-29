(async () => {
  const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
  const capture = fn => { try { return { kind: 'return', value: fn() }; } catch (error) { return { kind: 'throw', name: error.name, message: error.message }; } };
  const make = () => {
    const host = document.createElement('div');
    host.innerHTML = '<button id=inv interestfor=old>inv</button><div id=old popover=manual>old</div><div id=new popover=manual>new</div><button id=transfer>transfer</button>';
    document.body.append(host);
    return { host, inv: host.querySelector('#inv'), old: host.querySelector('#old'), next: host.querySelector('#new'), transfer: host.querySelector('#transfer') };
  };
  const active = nodes => document.activeElement === nodes.inv ? 'inv' : document.activeElement === nodes.transfer ? 'transfer' : document.activeElement === document.body ? 'body' : document.activeElement?.id || document.activeElement?.localName || null;
  const state = nodes => ({
    source: nodes.inv.matches(':interest-source'), oldTarget: nodes.old.matches(':interest-target'), newTarget: nodes.next.matches(':interest-target'),
    querySource: document.querySelector(':interest-source') === nodes.inv,
    queryOld: document.querySelector(':interest-target') === nodes.old,
    oldPopover: nodes.old.matches(':popover-open'), activeElement: active(nodes),
    invConnected: nodes.inv.isConnected, oldConnected: nodes.old.isConnected,
  });
  const variants = {
    baseline() {},
    retargetConnected(nodes) { nodes.inv.setAttribute('interestfor', 'new'); },
    disconnectOnly(nodes) { nodes.inv.remove(); },
    retargetDisconnect(nodes) { nodes.inv.setAttribute('interestfor', 'new'); nodes.inv.remove(); },
    removeTarget(nodes) { nodes.old.remove(); },
    preventDefault(_nodes, event) { event.preventDefault(); },
  };
  const run = async (name, action) => {
    const nodes = make(), events = { interest: 0, blur: 0, loseinterest: 0, transferFocus: 0 };
    nodes.inv.addEventListener('blur', () => { events.blur++; });
    nodes.old.addEventListener('loseinterest', () => { events.loseinterest++; });
    nodes.transfer.addEventListener('focus', () => { events.transferFocus++; });
    nodes.old.addEventListener('interest', event => { events.interest++; variants[name](nodes, event); });
    try {
      nodes.inv.focus(); await sleep(750);
      const computedEnd = capture(() => getComputedStyle(nodes.inv).getPropertyValue('interest-delay-end'));
      const before = capture(() => state(nodes));
      const actionResult = capture(() => action === 'blur' ? nodes.inv.blur() : nodes.transfer.focus());
      const checkpoints = { at0: capture(() => state(nodes)) };
      await sleep(100); checkpoints.at100 = capture(() => state(nodes));
      await sleep(200); checkpoints.at300 = capture(() => state(nodes));
      await sleep(300); checkpoints.at600 = capture(() => state(nodes));
      await sleep(900); checkpoints.at1500 = capture(() => state(nodes));
      return { name, action, computedEnd, before, actionResult, checkpoints, events };
    } finally { nodes.host.remove(); }
  };
  const cases = {};
  for (const name of Object.keys(variants)) {
    cases[name] = { blur: await run(name, 'blur'), transfer: await run(name, 'transfer') };
  }
  return { cases };
})()
