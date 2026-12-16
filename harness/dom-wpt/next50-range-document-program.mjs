// Exact authored scripts and Chrome 158 subtest inventory.
export const NEXT50_RANGE_DOCUMENT_SOURCES=Object.freeze({
  "dom/nodes/DOMImplementation-createDocument-no-browsing-context.html": {
    "sha256": "1afbcf15078b0c567e87a77d0818ec02bcb1dd5b085dd763ae533b4f1ab90abf",
    "count": 5,
    "namesSha256": "ea8bfd490397c872b12e09f114535a3738bbe06678a8e5f0ef885b95e39a82c4",
    "program": [
      {
        "kind": "inline",
        "path": "dom/nodes/DOMImplementation-createDocument-no-browsing-context.html#inline-0",
        "sha256": "7066f6905796539d12c3b4290be5abb30f34add5c22761237fee6e66a0d50be0"
      }
    ],
    "helpers": {},
    "programSha256": "92ea2edaa9cb32517f7ff8058f73e1a1534449a8834f1e14220157f39c889dd8"
  },
  "dom/nodes/getElementsByClassName-30.htm": {
    "sha256": "1e78ee40885b8cd21f7980da7b68a6d7e2ec2b0fbabd75c6ab6ec2273addeabd",
    "count": 1,
    "namesSha256": "10b53fe43abeebeaaf218dd9b844586be4cd2cab16687211ff3666782795f812",
    "program": [
      {
        "kind": "inline",
        "path": "dom/nodes/getElementsByClassName-30.htm#inline-0",
        "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
      },
      {
        "kind": "inline",
        "path": "dom/nodes/getElementsByClassName-30.htm#inline-1",
        "sha256": "cd9a1121bddaa7391f6e8504ac4236682039fa19b75ed137949a7958e742fdfa"
      }
    ],
    "helpers": {},
    "programSha256": "811d9e6d5e34bbedf943fc0029e8283eb3f4af5e46507e4c1ab26bfe7345a452"
  },
  "dom/nodes/moveBefore/live-range-updates.html": {
    "sha256": "8419ff0d0ce5116b01d1a91ce123e60f9632d2ab2b4c5982cd56549da11ea9c2",
    "count": 3,
    "namesSha256": "6e1ff3ef2a7952d6d4d7f3afd4877b84a5ac2d94d05d630c26ba624171662b3e",
    "program": [
      {
        "kind": "inline",
        "path": "dom/nodes/moveBefore/live-range-updates.html#inline-0",
        "sha256": "c0c35dbb590671ae49011d583b9856b500a194f77fd1e54c694f436f780ce14d"
      }
    ],
    "helpers": {},
    "programSha256": "bad08801906c4d260adef03f4f28885d82d32bc234c065595f0c3cd218bcaa2e",
    "namedGlobals": [
      "old_parent",
      "start",
      "middle",
      "end",
      "movable_div",
      "new_parent"
    ]
  }
});
export const NEXT50_RANGE_DOCUMENT_CASES=Object.freeze(Object.keys(NEXT50_RANGE_DOCUMENT_SOURCES));
