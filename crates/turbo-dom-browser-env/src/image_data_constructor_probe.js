(() => {
	const attempt = (fn) => {
		try {
			return fn();
		} catch (error) {
			return error.name;
		}
	};
	const C = ImageData;
	const get = Object.getOwnPropertyDescriptor(C.prototype, "width").get;
	class Sub extends C {}
	const subclass = attempt(() => {
		const x = new Sub(2, 3);
		return [x instanceof Sub, x instanceof C, x.width, x.height];
	});
	const newTarget = attempt(() => {
		function Target() {}
		const x = Reflect.construct(C, [3, 2], Target);
		return [Object.getPrototypeOf(x) === Target.prototype, get.call(x)];
	});
	return {
		source: Function.prototype.toString.call(C),
		name: C.name,
		length: C.length,
		prototypeWritable: Object.getOwnPropertyDescriptor(C, "prototype").writable,
		call: attempt(() => C(2, 2)),
		missing: attempt(() => new C()),
		subclass,
		newTarget,
		dimensions: attempt(() => {
			const x = new C(2, 3);
			return [x.width, x.height, x.data.length];
		}),
	};
})();
