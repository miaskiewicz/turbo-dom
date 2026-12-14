(async () => {
	const n = "http://www.w3.org/2000/svg";
	const svg = document.createElementNS(n, "svg"),
		g = document.createElementNS(n, "g"),
		nested = document.createElementNS(n, "g"),
		rect = document.createElementNS(n, "rect");
	document.body.appendChild(svg);
	svg.appendChild(g);
	g.appendChild(nested);
	nested.appendChild(rect);
	for (const [k, v] of [
		["x", 1],
		["y", 2],
		["width", 4],
		["height", 6],
	])
		rect.setAttribute(k, v);
	const read = () => {
		const b = g.getBBox();
		return [b.x, b.y, b.width, b.height];
	};
	rect.setAttribute("transform", "translate(5 7)");
	const translated = read();
	rect.setAttribute("transform", "matrix(-2 0 0 2 7 11)");
	const negativeScale = read();
	nested.setAttribute("transform", "translate(10 20)");
	rect.setAttribute("transform", "scale(2 3)");
	const nestedTransform = read();
	rect.style.transform = "none";
	const cssOverride = read();
	rect.style.transform = "";
	nested.removeAttribute("transform");
	rect.setAttribute("transform", "scale(0)");
	const sibling = document.createElementNS(n, "rect");
	for (const [k, v] of [
		["x", 10],
		["y", 20],
		["width", 10],
		["height", 10],
	])
		sibling.setAttribute(k, v);
	g.appendChild(sibling);
	const zeroScale = read();
	svg.remove();
	return JSON.stringify({
		translated,
		negativeScale,
		nestedTransform,
		cssOverride,
		zeroScale,
	});
})();
