# GrandStore architecture discussion (public draft — not published)

Grandgetta today stores users in JSON. It works, it is inspectable, and
at the scale Grandgetta targets (weak servers, small panels) the fsync
on every commit dominates every engine we measured. So why research a
custom storage engine at all?

Because two costs grow with users: JSON rewrites the whole file per
accounting update, and every alternative we benchmarked trades something
away — bundled SQLite roughly doubles the binary, system SQLite breaks
the single-binary/rootless story, redb and fjall add 600KB+ and a
dependency tree to audit.

GrandStore is a research prototype, not a product: a versioned binary
snapshot plus a write-ahead log of transaction frames, CRC32 checksums,
atomic checkpointing, an inter-process advisory lock, indexed token
lookup, and group commit that acknowledges nothing before fsync. Safe
Rust, zero dependencies, zero unsafe.

What we measured (fresh process per engine, real fsync, btrfs):
accounting frames of ~25 bytes instead of a full-file rewrite, the
smallest disk footprint at 100k users, and a binary only ~35KB above
the JSON baseline. What we also measured: update latency is fsync-bound
for every engine, startup replay is slower than SQLite/redb at 100k,
and the in-memory index costs ~1KB per user.

Honest limitations: CRC32 detects corruption, it does not authenticate
(anyone who can write the files can forge frames; 0600 permissions are
the boundary, same as JSON today). No encryption at rest. Single
writer. Power-loss behavior on consumer SSD/SD hardware is unverified.
A custom engine means owning every bug forever.

Our current recommendation is boring on purpose: keep JSON primary;
adopt redb if real deployments pass ~1,000 users; keep GrandStore as
research until it has independent review and hardware power-loss
testing. We are publishing the benchmarks and the failure tests so
others can reproduce or refute them. Corrections welcome — especially
measurements on weak hardware, which is the environment that matters.
