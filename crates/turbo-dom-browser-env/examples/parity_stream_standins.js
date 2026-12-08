(() => {
	const sinks = new WeakMap(),
		streams = new WeakMap();
	class WritableStream {
		constructor(sink) {
			sinks.set(this, sink);
		}
		getWriter() {
			return new Writer(this);
		}
	}
	class Writer {
		constructor(stream) {
			streams.set(this, stream);
		}
		write(chunk) {
			return Promise.resolve().then(() =>
				sinks.get(streams.get(this)).write?.(chunk),
			);
		}
		close() {
			return Promise.resolve().then(() =>
				sinks.get(streams.get(this)).close?.(),
			);
		}
		abort() {
			return Promise.resolve().then(() =>
				sinks.get(streams.get(this)).abort?.(),
			);
		}
	}
	Object.defineProperty(WritableStream.prototype, Symbol.toStringTag, {
		value: "WritableStream",
	});
	globalThis.WritableStream = WritableStream;
	globalThis.DOMMatrix = class DOMMatrix {};
})();
