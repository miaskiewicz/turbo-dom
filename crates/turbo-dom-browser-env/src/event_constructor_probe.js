(() => {
	const attempt = (fn) => {
		try {
			return { value: fn() };
		} catch (e) {
			return { error: e.name };
		}
	};
	const reads = [];
	const type = {
		toString() {
			reads.push("type");
			return "x";
		},
	};
	const invalid = attempt(() => new Event(type, 1));
	const fabricated = attempt(() =>
		Event.call(Object.create(Event.prototype), "x"),
	);
	const existing = attempt(() => Event.call(new Event("old"), "x"));
	const plain = attempt(() => Event("x"));
	const target = attempt(() => {
		function Other() {}
		const event = Reflect.construct(Event, ["x"], Other);
		return [
			Object.getPrototypeOf(event) === Other.prototype,
			Object.prototype.toString.call(event),
		];
	});
	const messageBare = attempt(() => MessageEvent("x"));
	const messageFabricated = attempt(() =>
		MessageEvent.call(Object.create(MessageEvent.prototype), "x"),
	);
	const messageSubclass = attempt(() => {
		class Sub extends MessageEvent {}
		const event = new Sub("x", { data: 3 });
		return [event instanceof Sub, event.type, event.data];
	});
	const subclass = attempt(() => {
		class Sub extends Event {}
		const e = new Sub("x", { bubbles: true });
		return [e instanceof Sub, e.type, e.bubbles];
	});
	return {
		invalid,
		reads,
		fabricated,
		existing,
		plain,
		target,
		messageBare,
		messageFabricated,
		messageSubclass,
		subclass,
	};
})();
