# SQLite storage experiment (research for a possible v1.1.0)

Separate crate; the production `rust/` crate stays zero-dependency
and JSON remains the default backend. Nothing here is merged,
tagged, or released without explicit approval.

## Build variants

```
export PATH=$HOME/.cargo/bin:$PATH
cargo build --release                                   # rusqlite bundled SQLite 3.46.0
cargo build --release --no-default-features             # JSON only (size baseline)
cargo build --release --no-default-features --features sqlite-system
#   ^ links system libsqlite3; needs libsqlite3-dev (or equivalent)
#     at build time and libsqlite3.so.0 at runtime
```

## Run

```
./target/release/gg-sqlite-experiment selftest
./target/release/gg-sqlite-experiment bench benchmarks.csv
./target/release/gg-sqlite-experiment migrate users.json users.db [--dry-run]
bash run-failure-injection.sh ./target/release/gg-sqlite-experiment
```

Synthetic data only. Benchmarks run locally in temp dirs, never on
the production server.
