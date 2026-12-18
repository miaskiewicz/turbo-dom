(async()=>{const ns='http://www.w3.org/2000/svg',s=document.createElementNS(ns,'svg'),p=document.createElementNS(ns,'path');document.body.appendChild(s);s.appendChild(p);const out=[];for(let i=1;i<=500;i++){let x1=((i*197%20001)-10000)/100,y1=((i*991%20001)-10000)/100,x2=((i*367%20001)-10000)/100,y2=((i*829%20001)-10000)/100,rx=1+(i*137%10000)/100,ry=1+(i*293%10000)/100,angle=(i*127%1441)-720;const d=`M${x1} ${y1} A${rx} ${ry} ${angle} ${i%2} ${(i>>1)%2} ${x2} ${y2}`;p.setAttribute('d',d);const b=p.getBBox();if(Math.max(Math.abs(b.x),Math.abs(b.y),Math.abs(b.x+b.width),Math.abs(b.y+b.height))<=2000)out.push([d,b.x,b.y,b.width,b.height]);}for(const d of [
'M0 0 L40 0 A30 20 30 1 1 40 40 L0 40 Z',
'M-5 10 Q5 -40 25 10 A20 10 0 0 1 65 10 C75 40 80 -20 90 10 Z',
'M0 0 A20 20 0 1 1 40 0 M-50 -40 Q-30 20 -10 -40',
'M0 0 A20 20 0 0 1 40 0 a20 20 0 0 1 -40 0 Z',
'M1 2 A0 10 0 0 1 20 30 Q30 40 40 30',
'M1 2 A10 10 0 0 1 1 2 Q30 40 40 30',
'M1 2 A10 10 0 0 1 20 30 M50 60',
'M1 2 A10 10 0 0 1 20 30 M50 60 M60 70',
'M-100 -100 A0.0001 100 -720 1 0 100 100',
'M1 2 A1 1 0 0 1 1.001 2'
]){p.setAttribute('d',d);const b=p.getBBox();if(Math.max(Math.abs(b.x),Math.abs(b.y),Math.abs(b.x+b.width),Math.abs(b.y+b.height))<=2000)out.push([d,b.x,b.y,b.width,b.height]);}
for (const [rx,ry] of [[0.0001,101],[101,0.0001]]) for (const [x1,y1,x2,y2] of [[-100,-100,100,100],[0,0,0.0011,0],[0,0,0.002,0.001]]) for(const angle of [0,89.999,90,90.001,-90,179.999,180,720]) for(const large of [0,1]) for(const sweep of [0,1]) {const d=`M${x1} ${y1} A${rx} ${ry} ${angle} ${large} ${sweep} ${x2} ${y2}`;p.setAttribute('d',d);const b=p.getBBox();if(Math.max(Math.abs(b.x),Math.abs(b.y),Math.abs(b.x+b.width),Math.abs(b.y+b.height))<=2000)out.push([d,b.x,b.y,b.width,b.height]);}
const g=document.createElementNS(ns,'g'),r=document.createElementNS(ns,'rect');s.appendChild(g);g.append(p,r);r.setAttribute('x','-20');r.setAttribute('y','-30');r.setAttribute('width','10');r.setAttribute('height','20');for(const d of ['M0 0 A20 20 0 0 1 40 0','M1 2 A10 10 0 0 1 20 30 M50 60']){p.setAttribute('d',d);const b=g.getBBox();if(Math.max(Math.abs(b.x),Math.abs(b.y),Math.abs(b.x+b.width),Math.abs(b.y+b.height))<=2000)out.push([d,b.x,b.y,b.width,b.height]);}
s.remove();return JSON.stringify(out);})();
