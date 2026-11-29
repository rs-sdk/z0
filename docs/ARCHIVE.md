# Safe archive extraction (`z0-archive`)

`z0-archive` materializes package archives (npm tarballs `.tgz`, Python
wheels `.whl` / sdists) into a destination directory without allowing
archives to escape it. Contract per SECURITY.md §2/§5.

## API

```rust
use z0_archive::{extract, extract_tar, extract_zip, ExtractOptions};

// Auto-detect format from magic bytes (requires Read + Seek):
let stats = extract(reader, dest_dir, &ExtractOptions::default())?;

// Or pick explicitly:
let stats = extract_tar(reader, dest_dir, &opts)?;   // tar, .tar.gz sniffed
let stats = extract_zip(reader, dest_dir, &opts)?;   // zip
```

`extract` sniffs `PK` (zip), gzip magic `1f 8b` (→ tar+gzip), and the
`ustar` magic at offset 257 (plain tar); anything else is
`VALIDATION_ERROR`. `extract_tar` accepts plain tar or gzip without
requiring seek.

`ExtractStats` reports entries/files/dirs/symlinks/hardlinks and bytes
written.

## Safety rules (all enforced before/while writing)

| Threat | Rule |
|---|---|
| Path traversal (`../`, absolute, drive letters) | Entry names must be relative; `..`, root/prefix components rejected → `VALIDATION_ERROR` (exit 4) |
| Backslash separators | `\` rejected in names and link targets — a Unix filename byte that is a separator on Windows |
| Symlink escape | Link target resolved lexically relative to the link's directory must stay inside dest; absolute targets rejected |
| Hardlink escape | Target validated as a safe archive-root-relative path |
| Symlinked-directory redirect | Before each write, ancestor dirs are created then *canonicalized* and verified under the canonical dest — a planted `dir -> /outside` symlink cannot redirect later entries |
| File types | Only regular files, directories, symlinks, hardlinks extracted; devices/FIFOs/sockets/sparse → `VALIDATION_ERROR` |
| Decompression bombs | `ExtractOptions { max_entries, max_total_bytes }` budgets enforced *during* copy — oversized archives abort mid-stream, not after |

Errors are `AppError`s: unsafe content → `VALIDATION_ERROR` (4); I/O and
corrupt archives → `OPERATION_ERROR` (6). Extraction is all-or-error:
the first violation aborts (already-written entries remain — callers
that need atomicity should extract to a scratch dir and rename).

## Compatibility notes

- Unix permission bits preserved on regular files/dirs (npm `bin` exec
  bits); non-Unix ignores modes.
- Tar hardlink targets are archive-root-relative (tar semantics); zip
  has no hardlink concept.
- Zip symlink entries (unix mode `S_IFLNK`) supported; encrypted entries
  fail on read.
- Long-name/PAX/GNU tar extensions handled by the `tar` crate.
- Not supported: zip64 is handled by `zip` crate; 7z extraction is a
  later task (sevenz-rust2 audited in ADR-0005); tar.bz2/xz not wired.
