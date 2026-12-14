(() => {
	const reads = [];
	const inherited = {
		get extraInherited() {
			reads.push("inherited");
			return 2;
		},
	};
	const init = Object.create(inherited);
	Object.defineProperty(init, "extraOwn", {
		enumerable: true,
		get() {
			reads.push("own");
			return 1;
		},
	});
	init.data = "payload";
	const event = new MessageEvent("x", init);
	let proxyResult;
	try {
		const proxy = new Proxy(
			{ data: 7 },
			{
				ownKeys() {
					throw new Error("enumerated");
				},
			},
		);
		const other = new MessageEvent("x", proxy);
		proxyResult = { data: other.data, extra: Object.hasOwn(other, "extraOwn") };
	} catch (error) {
		proxyResult = { error: error.message };
	}
	const order = [];
	const observed = {};
	for (const name of [
		"bubbles",
		"cancelable",
		"composed",
		"data",
		"lastEventId",
		"origin",
		"ports",
		"source",
	]) {
		Object.defineProperty(observed, name, {
			get() {
				order.push(name);
				return undefined;
			},
		});
	}
	new MessageEvent("ordered", observed);
	return {
		reads,
		order,
		data: event.data,
		own: Object.hasOwn(event, "extraOwn"),
		inherited: Object.hasOwn(event, "extraInherited"),
		proxyResult,
	};
})();
