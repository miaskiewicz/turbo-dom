(() => {
	const attempt = (fn) => {
		try {
			return fn();
		} catch (error) {
			return error.name;
		}
	};
	const getter = Object.getOwnPropertyDescriptor(
		ImageData.prototype,
		"data",
	).get;
	const local = new ImageData(1, 1);
	const localFloat = new ImageData(1, 1, { pixelFormat: "rgba-float16" });
	const borrowed = new ImageData(foreignPixels, 1);
	const data = getter.call(foreignImage);
	const own = Object.getOwnPropertyDescriptor(foreignImage, "data");
	return {
		foreignInstance: foreignImage instanceof ImageData,
		foreignView: foreignPixels instanceof Uint8ClampedArray,
		borrowedIdentity: borrowed.data === foreignPixels,
		parentGetter: getter.call(foreignImage) === foreignImage.data,
		foreignGetter: foreignGetter.call(local) === local.data,
		own: [own.value === data, own.writable, own.enumerable, own.configurable],
		spoof: attempt(() => getter.call(Object.create(ImageData.prototype))),
		proxy: attempt(() => getter.call(new Proxy(foreignImage, {}))),
		values: Array.from(data),
		floatForeignInstance: foreignFloat instanceof ImageData,
		floatForeignView: foreignFloat.data instanceof Float16Array,
		floatOwnKeys: Object.keys(foreignFloat),
		floatParentGetter: getter.call(foreignFloat) === foreignFloat.data,
		floatForeignGetter: foreignGetter.call(localFloat) === localFloat.data,
		floatBytes: foreignFloat.data.BYTES_PER_ELEMENT,
	};
})();
