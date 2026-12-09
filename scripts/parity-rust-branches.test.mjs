import { strict as assert } from "node:assert";
import { test } from "node:test";
import { rustSourceBranches } from "./parity-rust-branches.mjs";
const branch = (yes, no, column = 3) => [7, column, 7, 18, yes, no, 0, 0, 4];

test("cold instantiations do not erase a covered source outcome", () => {
	const files = [
		{ filename: "a.rs", branches: [branch(3, 0), branch(0, 5)] },
		{ filename: "a.rs", branches: [branch(0, 0)] },
	];
	assert.deepEqual(rustSourceBranches(files), [
		{ filename: "a.rs", branches: [branch(3, 5)] },
	]);
	assert.deepEqual(files[0].branches, [branch(3, 0), branch(0, 5)]);
});
test("a never-observed outcome stays uncovered", () => {
	assert.deepEqual(
		rustSourceBranches([
			{ filename: "a.rs", branches: [branch(2, 0), branch(4, 0)] },
		]),
		[{ filename: "a.rs", branches: [branch(6, 0)] }],
	);
});
test("distinct source regions and files stay distinct", () => {
	const files = [
		{ filename: "a.rs", branches: [branch(1, 0), branch(0, 2, 5)] },
		{ filename: "b.rs", branches: [branch(3, 4)] },
	];
	assert.deepEqual(rustSourceBranches(files), files);
});
