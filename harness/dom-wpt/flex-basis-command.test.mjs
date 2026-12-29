import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import {
	nativeCommandTail,
	recordNativeCommand,
} from "./flex-basis-command.mjs";

function temporaryCommand(run) {
	const cwd = mkdtempSync(join(tmpdir(), "flex-wpt-command-"));
	try {
		const options = {
			cwd,
			stdout: join(cwd, "stdout.log"),
			stderr: join(cwd, "stderr.log"),
			receipt: join(cwd, "command.json"),
			identity: { probe: "harness-control" },
		};
		run(options);
	} finally {
		rmSync(cwd, { recursive: true, force: true });
	}
}

test("stream full oversized output and retain a real failing status", () => {
	temporaryCommand((options) => {
		const size = 2 * 1024 * 1024;
		const source = `require('node:fs').writeFileSync(1,'x'.repeat(${size})+'\\nSTDOUT-END');require('node:fs').writeFileSync(2,'e'.repeat(${size})+'\\nSTDERR-END');process.exitCode=7`;
		const receipt = recordNativeCommand(
			process.execPath,
			["-e", source],
			options,
		);
		assert.equal(receipt.status, 7);
		assert.equal(receipt.signal, null);
		assert.equal(receipt.error, null);
		assert.equal(receipt.stdout.bytes, size + 11);
		assert.equal(receipt.stderr.bytes, size + 11);
		assert.equal(
			readFileSync(options.stdout, "utf8"),
			`${"x".repeat(size)}\nSTDOUT-END`,
		);
		assert.equal(
			readFileSync(options.stderr, "utf8"),
			`${"e".repeat(size)}\nSTDERR-END`,
		);
		assert.match(nativeCommandTail(options.stdout), /STDOUT-END$/);
		assert.equal(Buffer.byteLength(nativeCommandTail(options.stdout)), 65536);
		assert.deepEqual(JSON.parse(readFileSync(options.receipt)), receipt);
		assert.throws(
			() => recordNativeCommand(process.execPath, ["-e", ""], options),
			{ code: "EEXIST" },
		);
		assert.deepEqual(JSON.parse(readFileSync(options.receipt)), receipt);
	});
});

test("retain a success summary without buffering the command output", () => {
	temporaryCommand((options) => {
		const receipt = recordNativeCommand(
			process.execPath,
			["-e", "console.log('test result: ok. 1 passed; 0 failed;')"],
			options,
		);
		assert.equal(receipt.status, 0);
		assert.equal(receipt.error, null);
		assert.match(nativeCommandTail(options.stdout), /1 passed; 0 failed/);
		assert.equal(nativeCommandTail(options.stderr), "");
	});
});

test("retain spawn failure as failure with its own receipt", () => {
	temporaryCommand((options) => {
		const receipt = recordNativeCommand(
			join(options.cwd, "not-an-executable"),
			[],
			options,
		);
		assert.equal(receipt.status, null);
		assert.equal(receipt.error.code, "ENOENT");
		assert.equal(receipt.stdout.bytes, 0);
		assert.equal(nativeCommandTail(options.stdout), "");
		assert.deepEqual(JSON.parse(readFileSync(options.receipt)), receipt);
	});
});

test("retain timeout status and logs without reporting a comparison pass", () => {
	temporaryCommand((options) => {
		const receipt = recordNativeCommand(
			process.execPath,
			["-e", "setInterval(()=>{},1000)"],
			{ ...options, timeout: 100 },
		);
		assert.equal(receipt.status, null);
		assert.equal(receipt.error.code, "ETIMEDOUT");
		assert.equal(receipt.signal, "SIGTERM");
		assert.deepEqual(JSON.parse(readFileSync(options.receipt)), receipt);
	});
});
