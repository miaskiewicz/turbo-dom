(() => {
	const run = (values) => {
		const reads = [];
		const init = new Proxy(values, {
			get(target, key) {
				reads.push(String(key));
				return target[key];
			},
		});
		try {
			const event = new CompositionEvent(
				{
					toString() {
						reads.push("type");
						return "event";
					},
				},
				init,
			);
			return {
				reads,
				data: event.data,
				detail: event.detail,
				sourceIsNull: event.sourceCapabilities === null,
			};
		} catch (error) {
			return { reads, error: error.name };
		}
	};
	return [
		run({}),
		run({ sourceCapabilities: {} }),
		run({ sourceCapabilities: null, detail: 4, data: "d" }),
	];
})();
