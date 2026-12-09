// LLVM can repeat one source branch for separate generic/feature instantiations.
export function rustSourceBranches(files) {
	const sources = new Map();
	for (const file of files) {
		let source = sources.get(file.filename);
		if (!source) {
			source = new Map();
			sources.set(file.filename, source);
		}
		for (const branch of file.branches) {
			const key = [...branch.slice(0, 4), branch[8]].join(":");
			const old = source.get(key);
			if (old) {
				old[4] += branch[4];
				old[5] += branch[5];
			} else source.set(key, branch.slice());
		}
	}
	return [...sources].map(([filename, branches]) => ({
		filename,
		branches: [...branches.values()],
	}));
}
