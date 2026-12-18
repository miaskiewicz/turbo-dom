(() => {
	const attempt = (fn) => {
		try {
			return fn();
		} catch (error) {
			return error.name;
		}
	};
	const C = CompositionEvent;
	const descriptor = Object.getOwnPropertyDescriptor(C.prototype, "data");
	const event = new C("old", { bubbles: true, data: "a", detail: 3, extra: 7 });
	const result = {
		parent: Object.getPrototypeOf(C).name,
		prototypeParent: Object.getPrototypeOf(C.prototype).constructor.name,
		prototypeKeys: Reflect.ownKeys(C.prototype).map(String),
		ownKeys: Reflect.ownKeys(event).map(String),
		defaults: [new C("x").data, new C("x", { data: null }).data],
		symbol: attempt(() => new C("x", { data: Symbol() })),
		brand: attempt(() => descriptor.get.call(Object.create(C.prototype))),
		subclass: attempt(() => {
			class Sub extends C {}
			const value = new Sub("z", { data: "q" });
			return [value instanceof Sub, value.data];
		}),
		missing: attempt(() => new C()),
		nullInit: attempt(() => new C("x", null).data),
		badView: attempt(() => new C("x", { view: {} })),
		initLength: C.prototype.initCompositionEvent.length,
		initMissing: attempt(() => event.initCompositionEvent()),
	};
	const invalid = new C("old", { data: "old" });
	result.initInvalid = [
		attempt(() =>
			invalid.initCompositionEvent("new", false, false, window, Symbol()),
		),
		invalid.type,
		invalid.data,
	];
	result.init = attempt(() => {
		event.initCompositionEvent("new", false, true, window, "bye");
		return [
			event.type,
			event.bubbles,
			event.cancelable,
			event.view === window,
			event.data,
			event.detail,
		];
	});
	return result;
})();
