(async () => {
    const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),root=document.createElementNS(ns,'g'),group=document.createElementNS(ns,'g');
    document.body.appendChild(svg);svg.appendChild(root);root.appendChild(group);
    const shape=document.createElementNS(ns,'rect');shape.setAttribute('x','10');shape.setAttribute('y','20');shape.setAttribute('width','30');shape.setAttribute('height','40');group.appendChild(shape);
    const outside=document.createElementNS(ns,'rect');outside.setAttribute('x','-100');outside.setAttribute('y','-100');outside.setAttribute('width','5');outside.setAttribute('height','5');
    const inside=shape.cloneNode();inside.setAttribute('x','80');inside.setAttribute('y','90');
    const out=[];
    for (const matrix of ['scale(0 1)','scale(1 0)','scale(0 0)','matrix(1 1 1 1 0 0)','matrix(2 -1 -4 2 3 5)'])
      for(const withInside of [false,true])for(const withOutside of [false,true]){
        group.setAttribute('transform',matrix);if(withInside)group.appendChild(inside);else inside.remove();if(withOutside)root.appendChild(outside);else outside.remove();
        const b=root.getBBox();out.push([matrix,withInside,withOutside,b.x,b.y,b.width,b.height]);
      }
    svg.remove();return JSON.stringify(out);
})();
