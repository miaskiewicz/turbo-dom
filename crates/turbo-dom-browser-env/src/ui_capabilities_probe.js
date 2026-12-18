(() => {
	const cap = new InputDeviceCapabilities({ firesTouchEvents: true });
	return [
		"UIEvent",
		"MouseEvent",
		"KeyboardEvent",
		"InputEvent",
		"FocusEvent",
		"CompositionEvent",
	].map((name) => {
		const reads = [],
			options = new Proxy(
				{ sourceCapabilities: cap },
				{
					get(target, key) {
						reads.push(key);
						return target[key];
					},
				},
			);
		const event = new globalThis[name]("x", options);
		return [name, event.sourceCapabilities === cap, reads.slice(0, 6)];
	});
})();
