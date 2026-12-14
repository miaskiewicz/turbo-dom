(async () => {
    const ns = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(ns, 'svg');
    const path = document.createElementNS(ns, 'path');
    document.body.appendChild(svg);
    svg.appendChild(path);
    const out = [];
    for (let i = 1; i <= 40; i++) {
        const v = Array.from({length: 16}, (_, j) => ((i * (37 + 22 * j) % (201 + 2 * j)) - 100 - j) / 64);
        const first = i % 2 ? `Q${v[2]} ${v[3]} ${v[4]} ${v[5]}` : `C${v[2]} ${v[3]} ${v[4]} ${v[5]} ${v[6]} ${v[7]}`;
        const second = i % 3 ? `C${v[10]} ${v[11]} ${v[12]} ${v[13]} ${v[14]} ${v[15]}` : `Q${v[10]} ${v[11]} ${v[12]} ${v[13]}`;
        const d = `M${v[0]} ${v[1]} ${first} ${i % 4 ? '' : 'Z'} M${v[8]} ${v[9]} ${second} ${i % 5 ? '' : 'Z'}`;
        path.setAttribute('d', d);
        const b = path.getBBox();
        out.push([d, b.x, b.y, b.width, b.height]);
    }
    for (const d of [
        'M1 2 Z M20 30 Q30 40 40 30',
        'M1 2 M20 30 Q30 40 40 30',
        'M1 2 Q10 20 20 2 M50 60 M20 30 Q30 40 40 30',
        'M1 2 Q10 20 20 2 M50 60',
        'M1 2 Q10 20 20 2 Z m20 30 q10 10 20 0',
        'M1 2 Z M100 200 Z M300 400 Q320 420 340 400'
    ]) {
        path.setAttribute('d', d);
        const b = path.getBBox();
        out.push([d, b.x, b.y, b.width, b.height]);
    }
    const group = document.createElementNS(ns, 'g');
    svg.appendChild(group);
    group.appendChild(path);
    for (const d of ['M1 2 Q10 20 20 2 M50 60', 'M1 2 C10 20 15 20 20 2 M50 60', 'M1 2 Q10 20 20 2 M50 60 M60 70']) {
        path.setAttribute('d', d);
        const b = group.getBBox();
        out.push([d, b.x, b.y, b.width, b.height]);
    }
    const rect = document.createElementNS(ns, 'rect');
    rect.setAttribute('x', '-10');
    rect.setAttribute('y', '-20');
    rect.setAttribute('width', '5');
    rect.setAttribute('height', '10');
    group.appendChild(rect);
    path.setAttribute('d', 'M1 2 Q10 20 20 2 M50 60');
    const grouped = group.getBBox();
    out.push(['with rect', grouped.x, grouped.y, grouped.width, grouped.height]);
    svg.remove();
    return JSON.stringify(out);
})();
