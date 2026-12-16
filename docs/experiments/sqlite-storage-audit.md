# JSON user-storage audit (v1.0.8 frozen candidate)

Scope: actual code in `rust/src/main.rs` (`load_users_checked`,
`store_users`, `users_api`, `user_by_token`) and `rust/src/traffic.rs`,
at frozen commit a934f6cb2022c82fb764948d95ae8e9496eb1ff5.
Experiment branch `experiment/sqlite-storage`; JSON remains default.

## Schema (users.json, `{"users":[...]}`)

Per user: `name` (unique, ≤64 chars, validated), `token_sha256`
(SHA-256 of a token shown once at creation), `volume_gb` (cap, 0 =
unlimited), `used_bytes`, `up_bytes`, `down_bytes`, `expiry_unix`
(0 = never), `disabled`, `uuid`, `engine_cut_pending`.
Numbers are JSON f64 in the file (counters lose integer precision
above 2^53 bytes ≈ 9 PB — not a practical limit).

## Operations

- Create/delete/disable/usage via `users_api`; every mutation loads
  the whole file, mutates in memory, rewrites the whole file.
- Auth lookup (`user_by_token`): full file load + linear scan with
  constant-time hash compare, then disabled/expiry/cap checks.
- Traffic accounting (`traffic.rs`): engine counters folded into
  up/down/used, cap reached ⇒ `disabled=true`, same whole-file store.
- Expiration: checked at lookup/usage time, no background reaper.

## Concurrency and atomicity

- In-process `USERS_LOCK` mutex + cross-process `flock` on
  `users.json.lock` (panel vs engine-sync).
- Writes: secret file at 0600 via tmp file + fsync + atomic rename.
  A crash mid-write leaves either the old or the new complete file.
- Corruption: parse failure quarantines the file
  (`users.json.corrupt.<ts>`) and errors; a missing file with a
  quarantined copy refuses to start empty (recovery required).

## Backup/restore

Whole-file copy inside the encrypted backup archive; restore is a
file replacement. No incremental or point-in-time backup.

## Measurable weaknesses (to quantify in benchmarks)

1. Every mutation is O(file size): write amplification grows
   linearly with user count; seeding N users one-by-one is O(N²).
2. Every lookup is O(N) load+parse+scan; no index.
3. All writers serialize on one lock; no concurrent readers/writers
   across processes (flock is exclusive for the whole mutation).
4. No transactions spanning multiple records; multi-step updates
   are only as atomic as the single rename.
5. No query capability (expiry/cap sweeps scan everything).

## Strengths to preserve

Zero dependencies, human-inspectable file, trivial backup/copy,
atomic rename crash safety, 0600 permissions, corruption quarantine,
works rootless anywhere the binary runs.
