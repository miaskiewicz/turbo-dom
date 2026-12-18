(() => {
	const ns = "http://www.w3.org/2000/svg";
	const outer = document.createElementNS(ns, "svg"),
		inner = document.createElementNS(ns, "svg"),
		rect = document.createElementNS(ns, "rect"),
		anim = document.createElementNS(ns, "animate");
	rect.setAttribute("x", "5");
	rect.setAttribute("width", "10");
	rect.setAttribute("height", "10");
	for (const [k, v] of [
		["attributeName", "x"],
		["attributeType", "CSS"],
		["from", "10"],
		["to", "110"],
		["dur", "2s"],
		["fill", "freeze"],
	])
		anim.setAttribute(k, v);
	inner.appendChild(rect);
	outer.appendChild(inner);
	document.body.appendChild(outer);
	outer.pauseAnimations();
	outer.setCurrentTime(1);
	inner.pauseAnimations();
	inner.setCurrentTime(1);
	const read = () => [
		rect.x.animVal.value,
		getComputedStyle(rect).x,
		rect.getBBox().x,
	];
	const beforeAppend = read();
	rect.appendChild(anim);
	const afterAppend = read();
	inner.setCurrentTime(1);
	const afterSeek = read();
	rect.remove();
	inner.appendChild(rect);
	const reinsert = read();
	inner.setCurrentTime(1);
	const reseek = read();
	anim.setAttribute("to", "210");
	const changed = read();
	outer.setCurrentTime(0.5);
	const outerSeek = read();
	inner.remove();
	outer.appendChild(inner);
	const nestedReinsert = read();
	return {
		beforeAppend,
		afterAppend,
		afterSeek,
		reinsert,
		reseek,
		changed,
		outerSeek,
		nestedReinsert,
	};
})();
