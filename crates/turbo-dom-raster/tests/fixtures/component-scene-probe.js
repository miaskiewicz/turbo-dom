// Trusted fixture capture: closed-root references are retained at creation, never
// recovered through a guest-visible shadowRoot bypass or HTML serialization.
(() => {
  let roots;
  let selected;
  let forest;
  let elements;
  let hosts;
  const identities = new WeakMap();
  let nextId;

  function styleOf(element) {
    const declaration = getComputedStyle(element);
    const style = {};
    for (const name of declaration) style[name] = declaration.getPropertyValue(name);
    const zero = (value) => value.split(',').every((item) => Number.parseFloat(item) === 0);
    // StyleInput normally omits inert defaults. This trusted projection only
    // removes transition defaults when there are no sampled effects and both
    // timing longhands are zero; the original values are recorded separately.
    if (style['transition-property'] === 'all' && zero(style['transition-duration']) && zero(style['transition-delay'])) {
      delete style['transition-property'];
    }
    return style;
  }

  function childrenOf(element) {
    const shadow = roots.get(element);
    if (shadow) return [...shadow.childNodes];
    if (element instanceof HTMLSlotElement) {
      const assigned = element.assignedNodes({ flatten: true });
      if (assigned.length) return assigned;
    }
    return [...element.childNodes];
  }

  function capture(node) {
    if (node.nodeType === Node.TEXT_NODE) {
      const id = nextId++;
      return { id, text: node.data };
    }
    if (!(node instanceof Element)) return null;
    const id = nextId++;
    identities.set(node, id);
    elements.push(node);
    const attributes = [...node.attributes].map((attribute) => [attribute.name, attribute.value]);
    return { id, tag: node.localName, attributes, style: styleOf(node), children: childrenOf(node).map(capture).filter(Boolean) };
  }

  function attach(host, mode, html) {
    const root = host.attachShadow({ mode });
    roots.set(host, root);
    hosts.push({ element: host, mode });
    root.innerHTML = html;
    return root;
  }

  function lightCase(name) {
    document.body.innerHTML = '<div id="context" style="display:flex;position:relative;width:80px;height:60px;transform:translate(10px,10px);overflow:hidden;opacity:.5;background:blue"><div style="flex:none;width:30px;height:20px;background:green"></div><div id="selected" style="flex:none;width:20px;height:20px;background:red"><div style="position:absolute;left:50px;top:30px;width:10px;height:10px;background:yellow"></div></div></div>';
    const target = document.getElementById('selected');
    if (name === 'light-relative') target.style.position = 'relative';
    if (name === 'light-transformed-item') target.style.transform = 'translate(0px,0px)';
    if (name === 'light-static-block') {
      document.getElementById('context').style.display = 'block';
      target.style.marginLeft = '30px';
    }
    return target;
  }

  function shadowCase(mode) {
    document.body.innerHTML = '<div style="position:absolute;left:0;top:0;width:10px;height:10px;background:purple"></div><div id="host" style="position:absolute;left:10px;top:10px;display:block;width:60px;height:40px;background:blue;--tone:rgb(255,0,0)"><div slot="first" style="display:block;flex:none;width:20px;height:20px;background:var(--tone)"></div><div slot="unused" style="width:60px;height:40px;background:purple"></div></div>';
    const host = document.getElementById('host');
    const shadow = attach(host, mode, '<style>slot{display:contents}</style><div style="display:flex;width:60px;height:40px"><slot name="first"></slot><div id="nested" style="display:block;flex:none;width:20px;height:20px"></div></div>');
    attach(shadow.getElementById('nested'), mode === 'open' ? 'closed' : 'open', '<div style="display:block;width:20px;height:20px;background:green"></div>');
    return host;
  }

  globalThis.__captureComponentScene = (name) => {
    roots = new WeakMap(); elements = []; hosts = []; nextId = 1;
    document.documentElement.style.cssText = 'margin:0;background:transparent;view-transition-name:none';
    document.body.style.cssText = 'margin:0;background:transparent';
    selected = name.startsWith('light') ? lightCase(name) : shadowCase(name);
    if (document.getAnimations().length !== 0) throw Error('fixture has active animations');
    forest = [capture(document.documentElement)];
    const rect = selected.getBoundingClientRect();
    const hostReports = hosts.map(({ element, mode }) => ({ id: identities.get(element), mode, guestVisible: element.shadowRoot !== null }));
    if (hostReports.some((host) => host.guestVisible !== (host.mode === 'open'))) throw Error('invalid root-access control');
    const boxes = elements.filter((element) => {
      const display = getComputedStyle(element).display;
      return element !== document.documentElement && element !== document.body && display !== 'none' && display !== 'contents';
    }).map((element) => {
      const box = element.getBoundingClientRect();
      const role = element === selected ? 'selected' : element === selected.firstElementChild ? 'descendant' : element.id;
      return { id: identities.get(element), role, rect: [box.x, box.y, box.width, box.height] };
    });
    return { name, forest, selected: identities.get(selected), hosts: hostReports, boxes, selectedRect: [rect.x, rect.y, rect.width, rect.height], activeAnimations: 0, projection: 'all computed longhands; remove only inert transition-property:all when duration/delay=0 and getAnimations empty', rawShadowRootSources: 0 };
  };

  function descendants(node, out) {
    if (node instanceof Element) out.add(node);
    if (node instanceof Element) for (const child of childrenOf(node)) descendants(child, out);
  }

  globalThis.__isolateComponentScene = () => {
    const members = new Set(); descendants(selected, members);
    const visible = new Set(elements.filter((element) => getComputedStyle(element).visibility === 'visible'));
    for (const element of elements) element.style.setProperty('visibility', 'hidden', 'important');
    for (const element of members) if (visible.has(element)) element.style.setProperty('visibility', 'visible', 'important');
    const rect = selected.getBoundingClientRect();
    return [rect.x, rect.y, rect.width, rect.height];
  };
})();
