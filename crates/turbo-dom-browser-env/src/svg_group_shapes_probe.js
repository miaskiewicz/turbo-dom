(async () => {
	const n = "http://www.w3.org/2000/svg";
	const svg = document.createElementNS(n, "svg"), g = document.createElementNS(n, "g"),
		circle = document.createElementNS(n, "circle"), ellipse = document.createElementNS(n, "ellipse"), line = document.createElementNS(n, "line");
	document.body.appendChild(svg); svg.appendChild(g); g.append(circle, ellipse, line);
	circle.setAttribute("r", "5");
	for (const [k,v] of [["cx",20],["cy",5],["rx",3],["ry",4]]) ellipse.setAttribute(k,v);
	for (const [k,v] of [["x1",-20],["y1",70],["x2",-10],["y2",70]]) line.setAttribute(k,v);
	const read = () => { const b=g.getBBox(); return [b.x,b.y,b.width,b.height]; };
	const initial=read(); circle.setAttribute("r","0"); const zeroCircle=read();
	line.remove(); const ellipseOnly=read(); ellipse.setAttribute("ry","0"); const empty=read();
	g.appendChild(line); line.setAttribute("x1","100"); line.setAttribute("y1","100"); line.setAttribute("x2","100"); line.setAttribute("y2","100"); const point=read();
	svg.remove(); return JSON.stringify({initial,zeroCircle,ellipseOnly,empty,point});
})();
