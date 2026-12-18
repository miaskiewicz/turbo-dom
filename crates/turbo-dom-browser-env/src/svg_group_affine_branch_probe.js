(async () => {
    const ns = 'http://www.w3.org/2000/svg';
    const svg = document.createElementNS(ns, 'svg');
    const root = document.createElementNS(ns, 'g');
    document.body.appendChild(svg); svg.appendChild(root);
    const make = (name, attrs, parent) => {const e=document.createElementNS(ns,name); for(const [k,v] of Object.entries(attrs))e.setAttribute(k,v);parent.appendChild(e);return e;};
    const outer=make('g',{},root),inner=make('g',{},outer);
    const a=make('rect',{x:0,y:0,width:10,height:20},inner);
    const b=make('rect',{x:50,y:70,width:20,height:10},inner);
    const c=make('circle',{cx:-20,cy:40,r:5},outer);
    const d=make('line',{x1:80,y1:-30,x2:90,y2:-20},root);
    const out=[];
    for (const outerMatrix of ['matrix(1 1 1 2 7 -3)','matrix(1 0 1 1 0 0)','matrix(-1 -2 1 1 3 -5)'])
      for (const innerMatrix of ['matrix(2 -1 1 1 -5 9)','matrix(1 0 -1 1 0 0)','rotate(90)'])
       for(const shapeMatrix of ['matrix(1 1 1 2 0 0)','matrix(1 -2 -1 1 10 -20)','translate(3 5)']) {
        outer.setAttribute('transform',outerMatrix);inner.setAttribute('transform',innerMatrix);a.setAttribute('transform',shapeMatrix);
        const box=root.getBBox();out.push([outerMatrix,innerMatrix,shapeMatrix,box.x,box.y,box.width,box.height]);
       }
    for (const t of ['matrix(1 1 1 2 0 0)','matrix(1 0 -1 1 0 0)']) {
        outer.setAttribute('transform',t); inner.remove(); c.remove(); d.remove();
        const line=make('line',{x1:0,y1:0,x2:0,y2:0},outer);
        const positive=make('rect',{x:20,y:30,width:10,height:10},root);
        let box=root.getBBox();out.push(['zero-line',t,box.x,box.y,box.width,box.height]);
        line.remove();positive.remove(); outer.appendChild(inner);outer.appendChild(c);root.appendChild(d);
    }
    svg.remove();return JSON.stringify(out);
})();
