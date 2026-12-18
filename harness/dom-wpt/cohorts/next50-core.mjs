// Exact authored source and script boundaries. No frame or parser-time shim.
export const NEXT50_CORE_MAIN_SOURCES = Object.freeze({
  "dom/nodes/insert-adjacent.html": {
    "sha256": "cd925a26d60ca01fc3b9d0b23ef2e5f4bf04a1d84b215502ef701ee554f40bcf",
    "count": 14,
    "namesSha256": "7bf98c0aafd28ee9dba7f8a604d5dff9eb7bd1a4fc1738b14b22d76c2bb26ea3",
    "program": [
      {
        "kind": "inline",
        "path": "dom/nodes/insert-adjacent.html#inline-0",
        "sha256": "d0d06bdaf615fde8df6ba4cd3ce92e69c6d65e1a075c8190d4a787b4b8915e7e"
      }
    ],
    "helpers": {},
    "programSha256": "1939bcd7e9d852d8894239e00bd579f29bdd3c685e8f29d9b3b0cef4ea7fda07"
  },
  "dom/nodes/moveBefore/moveBefore-disconnected-id-map.html": {
    "sha256": "c94ce1ee309200864b631b124f101a00a5ed08a9e67c4c341c03929a02314cc6",
    "count": 4,
    "namesSha256": "7073613fbb185ccb7feb0c9be335ac68ffc557a7b1b2d0ca41c1da4545fed768",
    "program": [
      {
        "kind": "inline",
        "path": "dom/nodes/moveBefore/moveBefore-disconnected-id-map.html#inline-0",
        "sha256": "07f38c11b81256d371175ec5355abc25a21dad1f7bd174947e0a8bc8edec582c"
      }
    ],
    "helpers": {},
    "programSha256": "b9cbc22100a80bd9808f223fae9644df5bd44c57fe9d94fe9694bb216c78b024"
  },
  "dom/nodes/moveBefore/moveBefore-shadow-host-id-map.html": {
    "sha256": "c68a74d1c07b85203707a704d2b5eda3fab9a64337412e4b106e894113af6f46",
    "count": 4,
    "namesSha256": "aa8fc89961515a286676937d670d995b6ffdb69ef877734eaf3dc36d503cd041",
    "program": [
      {
        "kind": "inline",
        "path": "dom/nodes/moveBefore/moveBefore-shadow-host-id-map.html#inline-0",
        "sha256": "b5e81712e1c20cf932f1814c4428db9495b2378058c145bc3a88f88b00a8eaca"
      }
    ],
    "helpers": {},
    "programSha256": "a2f6d1f17ba3e2dbd537639510a32139d7ab7beacff9a482e83c6c7af3872d19"
  },
  "dom/nodes/moveBefore/moveBefore-shadow-boundary-id-change.html": {
    "sha256": "43b357dc8e79a40b6aa94dc133ab690ac9f90e7353f1cd7ab8cd9e3cb2fb7f39",
    "count": 2,
    "namesSha256": "a9bb2d1c9380ab99a3d424a6379410b2badd7433f2686815c6f7ad2a896cf3d8",
    "program": [
      {
        "kind": "inline",
        "path": "dom/nodes/moveBefore/moveBefore-shadow-boundary-id-change.html#inline-0",
        "sha256": "e4683f32eab2a0c9d14871b07b6dace605700c682d8c14e8f0b5558f170144e6"
      }
    ],
    "helpers": {},
    "programSha256": "9ddfa7448b48aa6b50f4284cc9ec4952aff447cc08364c6448725f7c91234f99"
  }
});
export const NEXT50_CORE_DOCUMENT_CASES=Object.freeze(Object.keys(NEXT50_CORE_MAIN_SOURCES));
export const CASES=Object.freeze(NEXT50_CORE_DOCUMENT_CASES.map(path=>Object.freeze({
 path,support:Object.freeze({npm:'reviewed',browserEnv:'reviewed',chrome:'reviewed'}),
 reason:'Original synchronous authored source uses exact resource and script guards, real tree lookup, and captured assertion failure delivery. No frame or parser-time shim.',
})));
