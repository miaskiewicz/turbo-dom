(() => {
	const run = (init, typeFails = false) => {
		const reads = [];
		const type = {
			toString() {
				reads.push("type");
				if (typeFails) throw new RangeError();
				return "x";
			},
		};
		const value =
			init === "primitive"
				? 1
				: new Proxy(init, {
						get(target, key) {
							reads.push(String(key));
							return target[key];
						},
					});
		try {
			const event = new ClipboardEvent(type, value);
			return { reads, data: event.clipboardData === null };
		} catch (error) {
			return { reads, error: error.name };
		}
	};
	return [
		run("primitive"),
		run("primitive", true),
		run({}),
		run({ clipboardData: {} }),
		run({ bubbles: true, clipboardData: null }),
	];
})();
