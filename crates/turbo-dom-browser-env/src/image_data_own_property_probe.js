(() => {
	const formats = ["rgba-unorm8", "rgba-float16"];
	return formats.map((pixelFormat) => {
		try {
			const image = new ImageData(2, 1, { pixelFormat });
			const original = image.data;
			const getter = Object.getOwnPropertyDescriptor(
				ImageData.prototype,
				"data",
			).get;
			const descriptor = Object.getOwnPropertyDescriptor(image, "data");
			const before = {
				pixelFormat: image.pixelFormat,
				ownKeys: Object.keys(image),
				ownDescriptor: descriptor
					? {
							valueIdentity: descriptor.value === original,
							writable: descriptor.writable,
							enumerable: descriptor.enumerable,
							configurable: descriptor.configurable,
						}
					: null,
				getterIdentity: getter.call(image) === original,
			};
			Object.defineProperty(image, "data", {
				configurable: true,
				value: "shadow",
			});
			const shadow = [image.data, getter.call(image) === original];
			const removed = delete image.data;
			const after = [
				removed,
				Object.hasOwn(image, "data"),
				image.data === original,
				getter.call(image) === original,
			];
			return { before, shadow, after };
		} catch (error) {
			return { error: error.name };
		}
	});
})();
