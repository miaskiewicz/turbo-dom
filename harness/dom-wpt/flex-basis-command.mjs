// Keep the full native report even when its strict comparison fails.
import { spawnSync } from "node:child_process";
import {
	closeSync,
	fstatSync,
	openSync,
	readSync,
	statSync,
	writeFileSync,
} from "node:fs";

export function recordNativeCommand(command, args, options) {
	const output = openSync(options.stdout, "wx");
	let errorOutput;
	let result;
	try {
		errorOutput = openSync(options.stderr, "wx");
		result = spawnSync(command, args, {
			cwd: options.cwd,
			env: options.env,
			timeout: options.timeout ?? 60000,
			stdio: ["ignore", output, errorOutput],
		});
	} catch (error) {
		result = { status: null, signal: null, error };
	} finally {
		closeSync(output);
		if (errorOutput !== undefined) closeSync(errorOutput);
	}
	const receipt = {
		command,
		args,
		cwd: options.cwd,
		status: result.status,
		signal: result.signal,
		error: result.error
			? {
					name: result.error.name,
					code: result.error.code ?? null,
					message: result.error.message,
				}
			: null,
		stdout: { path: options.stdout, bytes: statSync(options.stdout).size },
		stderr: { path: options.stderr, bytes: statSync(options.stderr).size },
		identity: options.identity ?? null,
	};
	writeFileSync(options.receipt, `${JSON.stringify(receipt, null, 2)}\n`, {
		flag: "wx",
	});
	return receipt;
}

export function nativeCommandTail(path) {
	const file = openSync(path, "r");
	try {
		const size = fstatSync(file).size;
		const bytes = Buffer.alloc(Math.min(size, 65536));
		readSync(file, bytes, 0, bytes.length, size - bytes.length);
		return bytes.toString("utf8");
	} finally {
		closeSync(file);
	}
}
