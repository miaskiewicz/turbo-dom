(async () => {
	const shape = (object) => {
		const keys = object ? Reflect.ownKeys(object) : [];
		return {
			keys: keys.map(String),
			fixed: keys
				.filter(
					(key) =>
						key !== "prototype" &&
						!Object.getOwnPropertyDescriptor(object, key).configurable,
				)
				.map(String),
		};
	};
	const result = {};
	for (const name of [
		"CharacterData",
		"UIEvent",
		"TransitionEvent",
		"AnimationEvent",
		"SVGElement",
		"MathMLElement",
		"CanvasPaintEvent",
		"ElementGeometryUpdateEvent",
		"ElementImage",
		"NodeFilter",
		"Document",
		"Element",
		"HTMLElement",
		"HTMLCanvasElement",
		"Navigator",
		"ReadableStreamBYOBReader",
		"ReadableStreamDefaultReader",
		"ShadowRoot",
	]) {
		const ctor = globalThis[name];
		result[name] = { interface: shape(ctor), prototype: shape(ctor.prototype) };
	}
	return JSON.stringify(result);
})();
