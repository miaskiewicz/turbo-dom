// Range controls use Blink's bounded decimal spelling, not Number.toPrecision.
import { formRegexMatch, formString } from "./form-intrinsics.mjs";
const BigIntValue = BigInt,
	NumberValue = Number,
	apply = Reflect.apply;
const min = Math.min;
const toString = BigInt.prototype.toString;
const digitsOf = (value) => apply(toString, value, []);

function displayParts(text) {
	const match = formRegexMatch(
		/^(-?)([0-9]*)(?:\.([0-9]+))?(?:e([+-]?[0-9]+))?$/i,
		text,
	);
	const fraction = match[3] || "";
	let start = 0;
	while (start < match[2].length && match[2][start] === "0") start++;
	const raw = formString("slice", match[2], start) + fraction;
	const count = min(18, raw.length);
	const coefficient = BigIntValue(formString("slice", raw, 0, count) || "0");
	const exponent =
		NumberValue(match[4] || 0) - fraction.length + raw.length - count;
	return { sign: match[1], coefficient, exponent };
}

function roundedFraction(coefficient, exponent) {
	const digits = digitsOf(coefficient);
	if (exponent < 0 && digits.length > 15) {
		const drop = digits.length - 15;
		const retained = BigIntValue(formString("slice", digits, 0, 15));
		coefficient = retained + (digits[15] >= "5" ? 1n : 0n);
		exponent += drop;
	}
	while (exponent < 0 && coefficient !== 0n && coefficient % 10n === 0n) {
		coefficient /= 10n;
		exponent++;
	}
	return { coefficient, exponent };
}

function fixedDigits(digits, exponent) {
	const point = digits.length + exponent;
	if (point <= 0) return "0." + formString("repeat", "0", -point) + digits;
	if (point >= digits.length)
		return digits + formString("repeat", "0", point - digits.length);
	return (
		formString("slice", digits, 0, point) +
		"." +
		formString("slice", digits, point)
	);
}

export function rangeDisplayString(text) {
	const parsed = displayParts(text);
	const { coefficient, exponent } = roundedFraction(
		parsed.coefficient,
		parsed.exponent,
	);
	if (coefficient === 0n) return "0";
	let digits = digitsOf(coefficient);
	const order = exponent + digits.length - 1;
	if (exponent <= 0 && order >= -6)
		return parsed.sign + fixedDigits(digits, exponent);
	while (digits.length > 1 && digits[digits.length - 1] === "0")
		digits = formString("slice", digits, 0, -1);
	const significand =
		digits[0] + (digits.length > 1 ? "." + formString("slice", digits, 1) : "");
	return (
		parsed.sign +
		significand +
		// Fixed notation handled order zero; this path has order > 0 or < -6.
		"e" +
		(order >= 0 ? "+" : "") +
		order
	);
}
