# Mutation sweep SDK routing for Chrome 158

The mutation workflow previously selected the historical upstream V8 150 archive.
The candidate routing generates the checksum-pinned 158 Rust crate and requires
an explicit reviewed archive/binding pair for browser shards. Receipts include
the 158 pins, generator, source archive and generated tree; aggregation checks
the checkout and reviewed SDK identities as well as shard consistency. The
existing 25-shard plan, inventory, budgets and failure rules are unchanged.

The 35 focused script tests passed (log SHA256
`68bf2ee813b3d0d81242c05da1ec7bead8654ee4df5accbe7c27b23052dcc094`). The
broader 109 script tests passed on retry (log SHA256
`20fa83e43b81d9a605d494698598423b607f5672d3e3b8cf57b7e99a65334e78`); the
initial failure exposed a test fixture without Git identity and is retained
with SHA256 `322365e6e9c2c4f63b31c9b4287543054bb728b91c919ff8152585411f9744c7`.
Missing SDK inputs failed closed (log SHA256
`557326a63ecd7a5cf673a2590db675413d61451fcac490ab286ff31b16d218aa`), and the
local pinned macOS SDK pair passed verification (log SHA256
`ae69863f8a3c178889aba24d8061881346ce6ae955c55aa4536bea8126eb2c83`).
The generated full matrix contains 25 planned shards (SHA256
`7f97577ca2db3adc756dc7c4eab0b9f2cec3a0d4b8a6f29bdd2258f218cc8cf4`).
No mutation shard or aggregate has been run as part of this evidence.

The existing hosted runner is Linux x86_64, for which this branch has no
reviewed Chrome 158 SDK pin or provisioning route. Browser shards intentionally
fail closed until a real compatible pair is built, verified, pinned and made
available to the runner. This does not establish mutation or release acceptance.
