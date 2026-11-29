# CACHE.md — Content-Addressed Blob Store Contract

`z0-cache` implements the immutable blob layer of the shared cache
(ADR-0003, ARCHITECTURE.md §7, SECURITY.md §5/§2). Crate:
`crates/z0-cache`. Mutable project state, indexes, locks, and GC are
separate concerns (Z0-012+).

## Layout

```
<root>/sha256/<hh>/<remaining-62-hex>
<root>/sha384/<hh>/<remaining-90-hex>
<root>/sha512/<hh>/<remaining-122-hex>
<root>/.incoming/             # temp files during writes
```

Two-hex-char sharding keeps directories small. Blobs are immutable: a
digest maps to exactly one byte string forever.

## API

```rust
let store = BlobStore::open(root)?;                    // creates root
let digest = store.put(reader, HashAlgo::Sha256)?;     // stream → CAS
let digest = store.put_with_expected(reader, &expected)?; // verify vs registry integrity
let bytes = store.get(&digest)?;                       // verifies on read
store.exists(&digest);
store.verify(&digest)?;                                // re-hash stored blob
```

## Digests

`Digest { algo, hex }` — lowercase hex, algorithm-validated lengths
(64/96/128). Text forms:

- `Digest::parse("sha512:<hex>")` — canonical `algo:hex`.
- `Digest::parse_sri("sha512-<base64>")` — Subresource Integrity form used
  by npm `dist.integrity`.
- `Display`/`to_string()` → `algo:hex`; `to_sri()` → `algo-base64`.

Algorithm/version domain separation per ADR-0003: the algo is part of the
key, so a SHA-256 and SHA-512 of the same bytes are distinct entries.

## Integrity policy

- **Write**: content is hashed while streaming to a temp file; with
  `put_with_expected`, a mismatch deletes the temp file and fails with
  `VALIDATION_ERROR` (exit 4) before anything is published.
- **Publish**: `fsync` file → atomic `rename` (same filesystem) →
  `fsync` parent dir. Interrupted writes leave temp files in `.incoming/`,
  never partial blobs at final paths.
- **Read**: `get`/`verify` re-hash stored bytes and compare to the digest;
  mismatch → `OPERATION_ERROR` (exit 6) "cache integrity check failed".
  Callers must not bypass `get` for untrusted paths.
- **Existing blobs**: `put` skips rewriting when the digest already exists
  (idempotent); integrity of existing entries rests on the verified
  write path — run `verify` for audit/quarantine flows.

## Error mapping

| Condition | `ErrorCode` | Exit |
|---|---|---|
| Malformed digest/SRI, integrity mismatch on put | `VALIDATION_ERROR` | 4 |
| Cache miss, I/O failure, on-disk corruption | `OPERATION_ERROR` | 6 |

## Cross-process locking (Z0-012)

`BlobStore` provides per-key exclusive locks for cache writes
(SECURITY.md §5):

```rust
let guard = store.lock_key("npm:lodash@4.17.21")?;   // blocks
let maybe = store.try_lock_key(key)?;                // Ok(None) if held
let v = store.with_key_lock(key, || { /* mutate */ Ok(()) })?;
```

- Lock files live at `<root>/locks/<2-hex>/<rest>.lock`; the key is
  SHA-256-hashed so arbitrary key strings (package ids, cache keys) always
  produce safe path components.
- Implementation: `fs2` OS file locks (`flock`/`LockFileEx`) — blocking
  `lock_exclusive`, non-blocking `try_lock_exclusive` (`WouldBlock` →
  `Ok(None)`).
- **Crash recovery is implicit**: OS file locks release on process death,
  so a killed/crashed holder never wedges a key. Stale `.lock` files are
  inert and need no cleanup; their contents (pid + timestamp) are
  informational only.
- Canonical write pattern: `with_key_lock` (or manual guard) → mutate →
  release. Keep lock scope short; lock ordering across multiple keys is
  the caller's responsibility (document when multi-key flows exist).

## Not in scope (later tasks)

- Archive extraction — Z0-013. Registry fetch → `put_with_expected` —
  resolver tasks Z0-014/015. Garbage collection/reference tracking —
  later cache tasks. Quota/eviction — open decision in CONTEXT.md §6.
