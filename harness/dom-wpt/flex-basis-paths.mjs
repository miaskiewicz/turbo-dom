// A shared WPT reference still belongs to each case's separate parser run.
export function caseSnapshotName(parser, mode, source, role, resource) {
	return `${parser}-${mode}-${source}-${role}-${resource}`;
}
