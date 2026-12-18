(() => {
	const attempt = (fn) => {
		try {
			return fn();
		} catch (error) {
			return error.name;
		}
	};
	const transfer = new DataTransfer();
	const event = new ClipboardEvent("x", { clipboardData: transfer, extra: 7 });
	const getter = Object.getOwnPropertyDescriptor(
		ClipboardEvent.prototype,
		"clipboardData",
	).get;
	const result = {
		parent: Object.getPrototypeOf(ClipboardEvent).name,
		own: Reflect.ownKeys(event).map(String),
		keys: Reflect.ownKeys(ClipboardEvent.prototype).map(String),
		same: event.clipboardData === transfer,
		defaultValue: new ClipboardEvent("x").clipboardData,
		spoof: attempt(
			() =>
				new ClipboardEvent("x", {
					clipboardData: Object.create(DataTransfer.prototype),
				}),
		),
		nonobject: attempt(() => new ClipboardEvent("x", { clipboardData: 1 })),
		badReceiver: attempt(() =>
			getter.call(Object.create(ClipboardEvent.prototype)),
		),
		subclass: attempt(() => {
			class Sub extends ClipboardEvent {}
			const value = new Sub("z");
			return [value instanceof Sub, value.clipboardData];
		}),
	};
	Object.setPrototypeOf(transfer, null);
	result.changedPrototype = attempt(
		() =>
			new ClipboardEvent("x", { clipboardData: transfer }).clipboardData ===
			transfer,
	);
	return result;
})();
