import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

export const WPT_REVISION = 'e4262470e942d456c363f674c6b5eec749845aca';
export const MANIFEST_SHA256 = '9e6e71988fcc9e52e0792d38d03f90ff16a0caca7ebc6ab793811f12b624e89f';
// Use one source entry per file, preserving WPT-generated test variant URLs.
export function parseOfficialManifest(manifest) {
  if (manifest.version !== 9 || manifest.url_base !== '/' || !manifest.items) throw new Error('unsupported WPT manifest format');
  const files = [];
  function walk(type, node, path) {
    if (Array.isArray(node)) {
      if (typeof node[0] !== 'string') throw new Error(`bad WPT source record: ${path}`);
      const variants = type === 'support' ? [] : node.slice(1).map(entry => {
        if (!Array.isArray(entry) || (entry[0] !== null && typeof entry[0] !== 'string')) throw new Error(`bad WPT variant: ${path}`);
        const url = entry[0] === null ? `/${path}` : `/${entry[0].replace(/^\//, '')}`;
        return { url, metadata: entry.slice(1) };
      });
      files.push({ path, type, gitBlob: node[0], variants });
      return;
    }
    if (!node || typeof node !== 'object') throw new Error(`bad WPT tree: ${path}`);
    for (const [name, child] of Object.entries(node)) walk(type, child, path ? `${path}/${name}` : name);
  }
  for (const [type, tree] of Object.entries(manifest.items)) {
    if (tree.dom) walk(type, tree.dom, 'dom');
    if (tree.domxpath) walk(type, tree.domxpath, 'domxpath');
    if (tree.css?.selectors) walk(type, tree.css.selectors, 'css/selectors');
  }
  files.sort((a, b) => a.path.localeCompare(b.path));
  if (new Set(files.map(x => x.path)).size !== files.length) throw new Error('duplicate WPT source path');
  return files;
}

export function loadOfficialManifest(path, root) {
  const revision = execFileSync('git', ['-C', root, 'rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
  if (revision !== WPT_REVISION) throw new Error('WPT revision mismatch');
  const bytes = readFileSync(path);
  const digest = createHash('sha256').update(bytes).digest('hex');
  if (digest !== MANIFEST_SHA256) throw new Error('official manifest hash mismatch');
  const files = parseOfficialManifest(JSON.parse(bytes));
  const tree = execFileSync('git', ['-C', root, 'ls-tree', '-r', '-z', 'HEAD', 'dom', 'domxpath', 'css/selectors'], { encoding: 'utf8' });
  const paths = new Map(tree.split('\0').filter(Boolean).map(row => {
    const match = /^(\d+) blob ([0-9a-f]{40})\t(.*)$/.exec(row);
    if (!match) throw new Error('unexpected WPT git tree entry');
    return [match[3], match[2]];
  }));
  if (paths.size !== files.length) throw new Error('official manifest file count differs from WPT tree');
  for (const file of files) if (paths.get(file.path) !== file.gitBlob) throw new Error(`official manifest source hash mismatch: ${file.path}`);
  return files;
}
