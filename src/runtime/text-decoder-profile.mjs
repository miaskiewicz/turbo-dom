import { exposeInterface } from "./webidl-descriptors.mjs";
import { getParser } from "./parser.mjs";
const families = new WeakMap();
const ownDescriptor = Object.getOwnPropertyDescriptor,
	prototypeOf = Object.getPrototypeOf;
const memberKeys = ["decode", "encoding", "fatal", "ignoreBOM"];
export function isProfileTextDecoder(value) {
	const record = apply(get, families, [value]);
	if (!record || prototypeOf(record.prototype) !== record.parent) return false;
	for (let i = 0; i < memberKeys.length; i++) {
		const actual = ownDescriptor(record.prototype, memberKeys[i]),
			expected = record.members[i];
		if (
			!actual ||
			actual.value !== expected.value ||
			actual.get !== expected.get ||
			actual.set !== expected.set
		)
			return false;
	}
	return true;
}
const Host = globalThis.TextDecoder,
	apply = Reflect.apply;
const states = new WeakMap(),
	get = WeakMap.prototype.get,
	set = WeakMap.prototype.set,
	has = WeakMap.prototype.has;
const U8 = Uint8Array,
	AB = ArrayBuffer,
	isView = ArrayBuffer.isView;
const typed = Object.getPrototypeOf(U8.prototype),
	descriptor = Object.getOwnPropertyDescriptor;
const typedBuffer = descriptor(typed, "buffer").get,
	typedOffset = descriptor(typed, "byteOffset").get,
	typedLength = descriptor(typed, "byteLength").get;
const dvBuffer = descriptor(DataView.prototype, "buffer").get,
	dvOffset = descriptor(DataView.prototype, "byteOffset").get,
	dvLength = descriptor(DataView.prototype, "byteLength").get;
const abLength = descriptor(AB.prototype, "byteLength").get;
const sabLength =
	typeof SharedArrayBuffer === "function"
		? descriptor(SharedArrayBuffer.prototype, "byteLength").get
		: null;
const typedSet = typed.set;
const abResizable = descriptor(AB.prototype, "resizable")?.get;
const sabGrowable =
	typeof SharedArrayBuffer === "function"
		? descriptor(SharedArrayBuffer.prototype, "growable")?.get
		: null;
const hostDecode = Host?.prototype.decode;
const hostEncoding = Host && descriptor(Host.prototype, "encoding").get,
	hostFatal = Host && descriptor(Host.prototype, "fatal").get,
	hostBom = Host && descriptor(Host.prototype, "ignoreBOM").get;
const TypeErrorType = TypeError;
const stringCode = String.prototype.charCodeAt,
	stringSlice = String.prototype.slice;
function emptyInfo() {
	return { buffer: new AB(0), offset: 0, length: 0 };
}
function checkedBuffer(buffer, allowShared, view = false) {
	let ordinary = false;
	try {
		apply(abLength, buffer, []);
		ordinary = true;
	} catch {}
	if (ordinary) {
		if (abResizable && apply(abResizable, buffer, []))
			throw new TypeErrorType("Resizable buffer is not allowed");
		return abLength;
	}
	return checkedShared(buffer, allowShared, view);
}
function checkedShared(buffer, allowShared, view) {
	if (!sabLength) throw new TypeErrorType("Expected BufferSource");
	apply(sabLength, buffer, []);
	// DOM-DEVIATION:text-decoder-shared-input
	// The standard allows fixed shared input; pinned Chrome158 rejects it.
	if (!allowShared)
		throw new TypeErrorType(
			view
				? "Failed to execute 'decode' on 'TextDecoder': The provided ArrayBufferView value must not be shared."
				: "Shared buffer is not allowed",
		);
	if (sabGrowable && apply(sabGrowable, buffer, []))
		throw new TypeErrorType("Growable buffer is not allowed");
	return sabLength;
}
function viewInfo(input, allowShared) {
	let buffer,
		typedView = true;
	try {
		buffer = apply(typedBuffer, input, []);
	} catch {
		typedView = false;
		buffer = apply(dvBuffer, input, []);
	}
	checkedBuffer(buffer, allowShared, true);
	try {
		return {
			buffer,
			offset: apply(typedView ? typedOffset : dvOffset, input, []),
			length: apply(typedView ? typedLength : dvLength, input, []),
		};
	} catch {
		return emptyInfo();
	}
}
function bufferInfo(input, allowShared) {
	if (input === undefined) return emptyInfo();
	if (isView(input)) return viewInfo(input, allowShared);
	const length = checkedBuffer(input, allowShared);
	return { buffer: input, offset: 0, length: apply(length, input, []) };
}
function copyBytes(info) {
	let view;
	try {
		view = new U8(info.buffer, info.offset, info.length);
	} catch {
		return new U8(0);
	}
	const bytes = new U8(info.length);
	apply(typedSet, bytes, [view]);
	return bytes;
}
function streamOption(options) {
	if (options == null) return false;
	if (typeof options !== "object" && typeof options !== "function")
		throw new TypeErrorType("Expected decoder options");
	return !!options.stream;
}
function freshDecoder(state) {
	const Constructor = getParser().TextDecoderState;
	if (typeof Constructor !== "function")
		throw new TypeErrorType(
			"Parser binding lacks streaming text codec support",
		);
	const label = new U8(state.encoding.length);
	for (let i = 0; i < label.length; i++)
		label[i] = apply(stringCode, state.encoding, [i]);
	return new Constructor(label);
}
// DOM-DEVIATION:text-decoder-fatal-reset
// Spec drops rejected stream state; Chrome retains it.
function failed(state) {
	if (state.strictReset) {
		state.streaming = false;
		state.native = null;
	}
}
function stripBom(state, out) {
	if (
		!state.ignoreBOM &&
		!state.bomSeen &&
		out.length &&
		(state.encoding === "utf-8" ||
			state.encoding === "utf-16le" ||
			state.encoding === "utf-16be")
	) {
		state.bomSeen = true;
		if (apply(stringCode, out, [0]) === 0xfeff)
			return apply(stringSlice, out, [1]);
	}
	return out;
}
function codecChunk(state, input, options) {
	const info = bufferInfo(input, state.allowShared),
		stream = streamOption(options),
		bytes = copyBytes(info);
	if (!state.streaming) {
		state.native = null;
		state.bomSeen = false;
	}
	if (state.native === null) state.native = freshDecoder(state);
	state.streaming = stream;
	const out = state.native.decode(bytes, !stream, state.fatal);
	if (out == null) {
		failed(state);
		throw new TypeErrorType("The encoded data was not valid");
	}
	return stripBom(state, out);
}
function nonfatalChunk(state, input, options) {
	const info = bufferInfo(input, state.allowShared),
		stream = streamOption(options),
		bytes = copyBytes(info);
	return apply(hostDecode, state.native, [bytes, { stream }]);
}
export function createProfileTextDecoder(strictReset, allowShared = false) {
	if (typeof Host !== "function") return undefined;
	class TextDecoder {
		constructor(label = undefined, options = undefined) {
			const native = new Host(label, options),
				encoding = apply(hostEncoding, native, []),
				fatal = apply(hostFatal, native, []),
				ignoreBOM = apply(hostBom, native, []);
			const state = {
				native: fatal || encoding === "iso-2022-jp" ? null : native,
				encoding,
				fatal,
				shared: fatal || encoding === "iso-2022-jp",
				ignoreBOM,
				strictReset,
				allowShared,
				streaming: false,
				bomSeen: false,
			};
			apply(set, states, [this, state]);
		}
		get encoding() {
			return apply(get, states, [this]).encoding;
		}
		get fatal() {
			return apply(get, states, [this]).fatal;
		}
		get ignoreBOM() {
			return apply(get, states, [this]).ignoreBOM;
		}
		decode(input = undefined, options = undefined) {
			const state = apply(get, states, [this]);
			return state.shared
				? codecChunk(state, input, options)
				: nonfatalChunk(state, input, options);
		}
	}
	exposeInterface(TextDecoder, "TextDecoder", (value) =>
		apply(has, states, [value]),
	);
	const members = { __proto__: null };
	for (let i = 0; i < memberKeys.length; i++)
		members[i] = ownDescriptor(TextDecoder.prototype, memberKeys[i]);
	apply(set, families, [
		TextDecoder,
		{
			prototype: TextDecoder.prototype,
			parent: prototypeOf(TextDecoder.prototype),
			members,
		},
	]);
	return TextDecoder;
}
