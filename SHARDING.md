# Sharded file store paths

This fork adds an optional sharded directory layout for `FsStore` blob files.

The default layout is unchanged and remains flat:

```text
<root>/data/<hash>.data
<root>/data/<hash>.obao4
<root>/data/<hash>.sizes4
<root>/data/<hash>.bitfield
```

A shard depth of `2` produces:

```text
<root>/data/ab/cd/<hash>.data
```

Each level consumes two hexadecimal characters of the BLAKE3 hash. Supported
depths are `0..=16`; `0` is flat. Sharding only changes local file paths. The
wire protocol, BAO encoding, tag format, and metadata database do not change,
so a store can be migrated without touching PostgreSQL.

## Enabling sharding

```rust
use iroh_blobs::store::fs::options::Options;

let options = Options::new_sharded(root, 2);
let store = FsStore::load_with_opts(root.join("blobs.db"), options).await?;
```

`PathOptions::sharded(root, depth)` is also available when constructing
`Options` manually. `PathOptions::new(root)` keeps the flat layout. Both types
live in `iroh_blobs::store::fs::options`.

Parent shard directories are created automatically when blob files, outboard
files, sizes files, bitfields, or imported files are written to disk.

## Migrating an existing flat store

Stop the server before migrating, then run:

```bash
cargo run --example shard-migrate -- /path/to/store 2 --dry-run
cargo run --example shard-migrate -- /path/to/store 2
```

The store root is the directory that contains `data/` and `temp/`. The tool
moves every recognized `<64-hex>.<suffix>` file from `data/` into its shard
directory, skips files whose destination already exists, and is safe to rerun.
Use the same depth on every run.

The migration is a local file move only:

- no PostgreSQL migration is required;
- no tag or metadata rewrite is required;
- keep a backup or filesystem snapshot until the sharded store has been
  verified.

To open the migrated store, start the server with the same `Options` and the
same depth. Do not open the store with the flat layout after migration.
