(() => {
	const image = new ImageData(2, 2);
	return ["width", "height", "colorSpace", "data", "pixelFormat"].map(
		(name) => {
			const getter = Object.getOwnPropertyDescriptor(
				ImageData.prototype,
				name,
			).get;
			const attempt = (fn) => {
				try {
					return fn();
				} catch (error) {
					return error.name;
				}
			};
			return {
				name,
				source: Function.prototype.toString.call(getter),
				ownPrototype: Object.hasOwn(getter, "prototype"),
				construct: attempt(() => {
					new getter();
					return "constructed";
				}),
				invalid: attempt(() => getter.call(Object.create(ImageData.prototype))),
				genuine: attempt(() => getter.call(image) === image[name]),
			};
		},
	);
})();
