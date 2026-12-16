# JSON → SQLite migration and rollback (experimental)

Tool: `experiments/sqlite-storage` binary, `migrate` subcommand.
Research only; production data is never migrated by this experiment.

```
gg-sqlite-experiment migrate <users.json> <users.db> [--dry-run]
```

## Guarantees

- Source JSON is opened read-only and never modified.
- Every record is validated before anything is written: envelope
  shape, non-empty unique names, 64-char token hash. Any invalid
  record aborts the whole migration with an explicit error; records
  are never silently discarded.
- `--dry-run` validates and reports the count, writes nothing.
- Idempotent: re-running skips byte-identical existing rows and
  errors on conflicting rows instead of overwriting them.
- Post-migration consistency check re-reads every destination row
  and compares it field-by-field with the source record.
- Destination DB and aux files (`-wal`, `-shm`) are chmod 0600.
- Schema version stored in `meta` table (`schema_version=1`);
  unknown versions are refused.

## Rollback

Rollback is trivial by design: the original `users.json` is
untouched, so reverting means pointing the panel back at JSON
(the production default) and deleting the experimental DB.
No reverse migration is needed because JSON was never replaced.

## Interrupted migration

Migration inserts row-by-row inside SQLite transactions per row;
killing it mid-run leaves a partial DB. Re-running completes it
(idempotent skip), or delete the DB and start over. The JSON
source remains authoritative throughout.

## Tested

Synthetic legacy datasets (20 users, counters/quotas/expiry
preserved), dry-run writes nothing, double-run idempotent,
malformed records and garbage input rejected. See selftest output
in the research report evidence.
