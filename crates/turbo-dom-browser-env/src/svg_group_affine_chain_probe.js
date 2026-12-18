(async () => {
    const ns = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(ns, 'svg');
    const group = document.createElementNS(ns, 'g');
    document.body.appendChild(svg); svg.appendChild(group);
    const first = document.createElementNS(ns, 'g');
    const second = document.createElementNS(ns, 'g');
    first.setAttribute('transform', 'matrix(1 1 1 2 7 -3)');
    second.setAttribute('transform', 'matrix(2 -1 1 1 -5 9)');
    group.appendChild(first); first.appendChild(second);
    const sibling = document.createElementNS(ns, 'rect');
    sibling.setAttribute('x', '-80'); sibling.setAttribute('y', '-80');
    sibling.setAttribute('width', '5'); sibling.setAttribute('height', '10');
    group.appendChild(sibling);
    const shapes = [
        ['rect', {x: 5, y: 10, width: 20, height: 30, rx: 5}],
        ['circle', {cx: 10, cy: 20, r: 5}],
        ['ellipse', {cx: 10, cy: 20, rx: 5, ry: 10}],
        ['line', {x1: 0, y1: 10, x2: 10, y2: 0}],
        ['path', {d: 'M0 10 L10 0'}],
        ['polyline', {points: '0,10 10,0 20,10'}],
        ['polygon', {points: '0,10 10,0 20,10'}],
        ['path', {d: 'M0 0 Q10 20 20 0'}]
    ];
    const matrices = ['matrix(1 1 1 2 0 0)', 'matrix(1 -2 -1 1 10 -20)',
        'matrix(0 1 1 1 0 0)', 'matrix(-1 -1 2 -1 4 7)', 'matrix(1 2 -2 -4 1 1)'];
    const out = [];
    for (const [outerTransform, innerTransform] of [
        ['matrix(1 1 1 2 7 -3)', 'matrix(2 -1 1 1 -5 9)'],
        ['matrix(1 0 1 1 0 0)', 'matrix(1 0 -1 1 0 0)'],
        ['matrix(-1 -2 1 1 3 -5)', 'rotate(90)']
    ]) {
      first.setAttribute('transform', outerTransform); second.setAttribute('transform', innerTransform);
      if (!sibling.parentNode) group.appendChild(sibling);
      for (const withSibling of [true, false]) {
      if (!withSibling) sibling.remove();
      for (const [tag, attrs] of shapes) {
        const node = document.createElementNS(ns, tag); second.appendChild(node);
        for (const [name, value] of Object.entries(attrs)) node.setAttribute(name, value);
        for (const matrix of matrices) {
            node.setAttribute('transform', matrix);
            const b = group.getBBox(); out.push([tag, matrix, b.x, b.y, b.width, b.height]);
        }
        node.remove();
      }
    }
    }
    svg.remove(); return JSON.stringify(out);
})();
