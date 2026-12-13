(() => {
	const describe = (format) => {
		const image = new ImageData(2, 2, { pixelFormat: format });
		const fields = {};
		for (const name of [
			"data",
			"width",
			"height",
			"colorSpace",
			"pixelFormat",
		]) {
			const own = Object.getOwnPropertyDescriptor(image, name);
			const proto = Object.getOwnPropertyDescriptor(ImageData.prototype, name);
			fields[name] = {
				own: own
					? {
							value: "value" in own,
							writable: own.writable,
							enumerable: own.enumerable,
							configurable: own.configurable,
						}
					: null,
				prototype: proto
					? {
							getter: typeof proto.get,
							setter: typeof proto.set,
							enumerable: proto.enumerable,
							configurable: proto.configurable,
						}
					: null,
			};
		}
		return { keys: Reflect.ownKeys(image).map(String), fields };
	};
	return { unorm8: describe("rgba-unorm8"), float16: describe("rgba-float16") };
})();
