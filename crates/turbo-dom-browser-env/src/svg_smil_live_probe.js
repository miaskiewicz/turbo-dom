(async () => {
	const ns = "http://www.w3.org/2000/svg",
		root = document.createElementNS(ns, "svg"),
		rect = document.createElementNS(ns, "rect"),
		anim = document.createElementNS(ns, "animate");
	rect.setAttribute("x", "5");
	for (const [k, v] of Object.entries({
		attributeName: "x",
		from: "10",
		to: "110",
		dur: "20s",
		fill: "freeze",
	}))
		anim.setAttribute(k, v);
	rect.appendChild(anim);
	root.appendChild(rect);
	const unattached = root.getCurrentTime() === 0;
	document.body.appendChild(root);
	const tick = () => new Promise((resolve) => requestAnimationFrame(resolve));
	await tick();
	await tick();
	await tick();
	const before = root.getCurrentTime(),
		advanced = before > 0;
	root.pauseAnimations();
	const hold = root.getCurrentTime();
	await tick();
	await tick();
	const paused = root.getCurrentTime() === hold;
	root.setCurrentTime(1);
	const sought = root.getCurrentTime() === 1;
	root.unpauseAnimations();
	await tick();
	await tick();
	const resumed = root.getCurrentTime() > 1;
	root.remove();
	const detachedAt = root.getCurrentTime();
	await tick();
	await tick();
	const detached =
		root.getCurrentTime() > detachedAt && rect.x.animVal.value === 5;
	document.body.appendChild(root);
	const reattached = rect.x.animVal.value === 5;
	await tick();
	await tick();
	const reactivated = rect.x.animVal.value > 10;
	return {
		unattached,
		advanced,
		paused,
		sought,
		resumed,
		detached,
		reattached,
		reactivated,
	};
})();
