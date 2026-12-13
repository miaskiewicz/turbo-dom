(() => {
	const attempt = (fn) => {
		try {
			return fn();
		} catch (error) {
			return error.name;
		}
	};
	const C = InputDeviceCapabilities,
		prototype = C.prototype;
	const getter = Object.getOwnPropertyDescriptor(
		prototype,
		"firesTouchEvents",
	).get;
	const instance = new C({ firesTouchEvents: true });
	const result = {
		name: C.name,
		length: C.length,
		source: Function.prototype.toString.call(C),
		ownKeys: Reflect.ownKeys(instance).map(String),
		protoKeys: Reflect.ownKeys(prototype).map(String),
		value: instance.firesTouchEvents,
		default: new C().firesTouchEvents,
		call: attempt(() => C()),
		brand: attempt(() => getter.call(Object.create(prototype))),
		prototypeWritable: Object.getOwnPropertyDescriptor(C, "prototype").writable,
		composition: attempt(
			() =>
				new CompositionEvent("x", { sourceCapabilities: instance })
					.sourceCapabilities === instance,
		),
		fake: attempt(
			() =>
				new CompositionEvent("x", {
					sourceCapabilities: Object.create(prototype),
				}),
		),
	};
	Object.setPrototypeOf(instance, null);
	result.changedPrototype = attempt(
		() =>
			new CompositionEvent("x", { sourceCapabilities: instance })
				.sourceCapabilities === instance,
	);
	return result;
})();
