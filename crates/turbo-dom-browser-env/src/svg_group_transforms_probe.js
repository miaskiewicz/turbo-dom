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
	rect.setAttribute("transform", "matrix(0 1 -1 0 0 0)");
	const axisSwap = read();
	rect.setAttribute("transform", "matrix(0 -2 3 0 5 7)");
	const signedSwap = read();
	nested.removeAttribute("transform");
	rect.setAttribute("transform", "matrix(2 -1 3 2 4 -5)");
	const affineRect = read();
	nested.setAttribute("transform", "matrix(0 1 -1 0 0 0)");
	rect.removeAttribute("transform");
	const axisSwapGroup = read();
	nested.setAttribute("transform", "translate(10 20)");
	const turns = [];
	for (const value of [
		"rotate(90)",
		"rotate(-90)",
		"rotate(180)",
		"rotate(270)",
		"rotate(360)",
		"rotate(450)",
		"rotate(-450)",
		"rotate(999990)",
		"rotate(-999990)",
		"rotate(90 1 2)",
		"rotate(-90 -4 5)",
		"rotate(180 1048576 -1048576)",
	]) {
		rect.setAttribute("transform", value);
		turns.push(read());
	}
	rect.setAttribute("transform", "scale(2 3)");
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
	const path = document.createElementNS(n, "path");
	path.setAttribute("d", "M1 2 L5 6");
	path.setAttribute("transform", "matrix(0 1 -1 0 0 0)");
	g.replaceChildren(path);
	const swappedPath = read();
	const circle = document.createElementNS(n, "circle");
	circle.setAttribute("cx", "3");
	circle.setAttribute("cy", "4");
	circle.setAttribute("r", "2");
	circle.setAttribute("transform", "matrix(0 1 -1 0 0 0)");
	g.replaceChildren(circle);
	const swappedCircle = read();
	svg.remove();
	return JSON.stringify({
		translated,
		negativeScale,
		nestedTransform,
		axisSwap,
		signedSwap,
		affineRect,
		axisSwapGroup,
		turns,
		cssOverride,
		zeroScale,
		swappedPath,
		swappedCircle,
	});
})();
