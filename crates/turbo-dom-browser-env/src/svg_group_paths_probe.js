(async () => {
	const n = "http://www.w3.org/2000/svg";
	const svg = document.createElementNS(n, "svg"),
		g = document.createElementNS(n, "g"),
		rect = document.createElementNS(n, "rect"),
		path = document.createElementNS(n, "path"),
		polyline = document.createElementNS(n, "polyline"),
		polygon = document.createElementNS(n, "polygon");
	document.body.appendChild(svg);
	svg.appendChild(g);
	g.append(rect, path, polyline, polygon);
	for (const [k, v] of [
		["x", 10],
		["y", 20],
		["width", 10],
		["height", 10],
	])
		rect.setAttribute(k, v);
	const read = (node = g) => {
		const b = node.getBBox();
		return [b.x, b.y, b.width, b.height];
	};
	const empty = read();
	path.setAttribute("d", "M100 100");
	const move = read(),
		directMove = read(path);
	path.setAttribute("d", "M100 100 M200 200");
	const multipleMoves = read();
	path.setAttribute("d", "M100 100 L110 100 M200 200");
	const segment = read();
	path.setAttribute("d", "M1 2 Z M100 200");
	const closedMove = read(),
		directClosed = read(path);
	path.setAttribute("d", "M1 2 L2 2 M100 200 Z M300 400");
	const closedAfterLine = read();
	path.setAttribute("d", "");
	polyline.setAttribute("points", "100,100");
	const point = read(),
		directPolyline = read(polyline);
	polyline.setAttribute("points", "");
	polygon.setAttribute("points", "100,100 110,100");
	const polygonLine = read(),
		directPolygon = read(polygon);
	polygon.setAttribute("points", "");
	path.style.setProperty("d", "path('M30 40 L50 40')");
	const css = read();
	path.style.removeProperty("d");
	path.setAttribute("d", "M0 0 C0 20 20 20 20 0");
	const cubic = read();
	path.setAttribute("d", "M-20 0 Q0 20 20 0");
	const quadratic = read();
	path.setAttribute("d", "M0 0 A10 10 0 0 1 20 0");
	const arc = read();
	svg.remove();
	return JSON.stringify({
		empty,
		move,
		directMove,
		multipleMoves,
		segment,
		closedMove,
		directClosed,
		closedAfterLine,
		point,
		directPolyline,
		polygonLine,
		directPolygon,
		css,
		cubic,
		quadratic,
		arc,
	});
})();
