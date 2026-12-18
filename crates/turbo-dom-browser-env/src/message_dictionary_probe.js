(() => {
	const run = (init) => {
		const reads = [];
		try {
			const event = new MessageEvent(
				{
					toString() {
						reads.push("type");
						return "x";
					},
				},
				init,
			);
			return { reads, data: event.data };
		} catch (e) {
			return { reads, error: e.name };
		}
	};
	return [
		run(null),
		run(undefined),
		run(false),
		run(0),
		run(""),
		run(1),
		run("s"),
		run(Symbol()),
	];
})();
