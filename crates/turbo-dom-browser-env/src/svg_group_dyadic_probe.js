(async () => {
    const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),root=document.createElementNS(ns,'g'),outer=document.createElementNS(ns,'g'),inner=document.createElementNS(ns,'g');
    document.body.appendChild(svg);svg.appendChild(root);root.appendChild(outer);outer.appendChild(inner);
    const sibling=document.createElementNS(ns,'rect');for(const [k,v] of Object.entries({x:-10.015625,y:-20.03125,width:2.046875,height:3.0625}))sibling.setAttribute(k,v);
    const shapes=[
      ['rect',{x:1.015625,y:-2.046875,width:4.03125,height:6.0625,rx:1}],
      ['circle',{cx:10.015625,cy:20.03125,r:5.046875}],
      ['ellipse',{cx:10.015625,cy:20.03125,rx:5.046875,ry:10.0625}],
      ['line',{x1:0.015625,y1:10.03125,x2:10.046875,y2:0.0625}],
      ['path',{d:'M0.015625 10.03125 L10.046875 0.0625'}],
      ['polyline',{points:'0.015625,10.03125 10.046875,0.0625 20.015625,10.03125'}],
      ['polygon',{points:'0.015625,10.03125 10.046875,0.0625 20.015625,10.03125'}],
      ['path',{d:'M0.015625 0.03125 Q10.015625 20.03125 20.015625 0.03125'}]
    ];
    const parents=[['translate(0 0)','translate(0 0)']];
    const matrices=['translate(0.015625 -0.03125)','scale(0.5 1.25)','matrix(0.5 0.25 -0.75 1.25 0.125 -0.375)','matrix(-1.5 0.5 0.25 -0.75 2.5 3.125)','matrix(1.015625 0 0 0.984375 0 0)','matrix(0.5 0.5 0.5 0.5 0 0)','scale(0 0.5)'];
    const out=[];
    for(const [a,b] of parents){outer.setAttribute('transform',a);inner.setAttribute('transform',b);
      for(const withSibling of [false,true]){if(withSibling)inner.appendChild(sibling);else sibling.remove();
       for(const [tag,attrs] of shapes){const node=document.createElementNS(ns,tag);inner.appendChild(node);for(const [k,v] of Object.entries(attrs))node.setAttribute(k,v);
        for(const matrix of matrices){node.setAttribute('transform',matrix);const box=root.getBBox();out.push([a,b,withSibling,tag,matrix,box.x,box.y,box.width,box.height]);}node.remove();
       }
      }
    }
    for (const x of [2045.015625,-2046.015625]) {const g=document.createElementNS(ns,'g'),r=document.createElementNS(ns,'rect');svg.appendChild(g);g.appendChild(r);r.setAttribute('x',x);r.setAttribute('y','0.015625');r.setAttribute('width','1');r.setAttribute('height','1');r.setAttribute('transform','translate(0.015625 0)');const box=g.getBBox();out.push(['edge',x,box.x,box.y,box.width,box.height]);g.remove();}
    svg.remove();return JSON.stringify(out);
})();
