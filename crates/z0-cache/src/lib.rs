//! Content-addressed blob storage (CAS) for immutable package blobs and
//! build artifacts, per ADR-0003 and SECURITY.md §5.
//!
//! Layout: `<root>/<algo>/<first-2-hex>/<remaining-hex>` where `algo` is
//! `sha256`, `sha384`, or `sha512`. Blobs are immutable once written.
//!
//! Write path: stream to a temp file in the destination directory while
//! hashing, optionally compare against an expected [`Digest`], `fsync`,
//! atomic rename, `fsync` the directory. A failed or mismatched write
//! leaves no partial blob.
//!
//! Read path: `get`/`verify` re-hash stored content and compare against the
//! requested digest — corruption surfaces as `OPERATION_ERROR`, never as
//! silently wrong bytes.

use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use base64::Engine;
use sha2::{Digest as Sha2Digest, Sha256, Sha384, Sha512};
use z0_core::error::{AppError, ErrorCode};

const SHARD_LEN: usize = 2;

/// Hash algorithm for content identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HashAlgo {
    /// SHA-256 (64 hex chars).
    Sha256,
    /// SHA-384 (96 hex chars).
    Sha384,
    /// SHA-512 (128 hex chars) — npm `dist.integrity` default.
    Sha512,
}

impl HashAlgo {
    /// Directory name for this algorithm.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sha256 => "sha256",
            Self::Sha384 => "sha384",
            Self::Sha512 => "sha512",
        }
    }

    /// Expected hex digest length.
    const fn hex_len(self) -> usize {
        match self {
            Self::Sha256 => 64,
            Self::Sha384 => 96,
            Self::Sha512 => 128,
        }
    }

    fn from_str(s: &str) -> Option<Self> {
        match s {
            "sha256" => Some(Self::Sha256),
            "sha384" => Some(Self::Sha384),
            "sha512" => Some(Self::Sha512),
            _ => None,
        }
    }
}

/// A content digest: algorithm + lowercase hex.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Digest {
    algo: HashAlgo,
    hex: String,
}

impl Digest {
    /// Creates a digest, validating algorithm and hex shape.
    pub fn new(algo: HashAlgo, hex: impl Into<String>) -> Result<Self, AppError> {
        let hex = hex.into();
        let valid = hex.len() == algo.hex_len()
            && hex
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase());
        if !valid {
            return Err(AppError::new(
                ErrorCode::ValidationError,
                format!(
                    "invalid {} digest: expected {} lowercase hex chars",
                    algo.as_str(),
                    algo.hex_len()
                ),
            ));
        }
        Ok(Self { algo, hex })
    }

    /// Parses `"<algo>:<hex>"` (e.g. `sha256:abc…`).
    pub fn parse(s: &str) -> Result<Self, AppError> {
        let (algo, hex) = s.split_once(':').ok_or_else(|| {
            AppError::new(
                ErrorCode::ValidationError,
                format!("malformed digest '{s}': expected '<algo>:<hex>'"),
            )
        })?;
        let algo = HashAlgo::from_str(algo).ok_or_else(|| {
            AppError::new(
                ErrorCode::ValidationError,
                format!("unsupported digest algorithm '{algo}'"),
            )
        })?;
        Self::new(algo, hex)
    }

    /// Parses Subresource Integrity form `"<algo>-<base64>"`
    /// (npm `dist.integrity`, e.g. `sha512-abc…=`).
    pub fn parse_sri(s: &str) -> Result<Self, AppError> {
        let (algo, b64) = s.split_once('-').ok_or_else(|| {
            AppError::new(
                ErrorCode::ValidationError,
                format!("malformed SRI '{s}': expected '<algo>-<base64>'"),
            )
        })?;
        let algo = HashAlgo::from_str(algo).ok_or_else(|| {
            AppError::new(
                ErrorCode::ValidationError,
                format!("unsupported SRI algorithm '{algo}'"),
            )
        })?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .map_err(|e| {
                AppError::new(
                    ErrorCode::ValidationError,
                    format!("invalid base64 in SRI '{s}': {e}"),
                )
            })?;
        Self::new(algo, hex_encode(&bytes))
    }

    /// Renders as SRI `"<algo>-<base64>"`.
    pub fn to_sri(&self) -> String {
        let bytes = hex_decode(&self.hex).expect("digest hex is valid");
        format!(
            "{}-{}",
            self.algo.as_str(),
            base64::engine::general_purpose::STANDARD.encode(bytes)
        )
    }

    /// Algorithm of this digest.
    pub const fn algo(&self) -> HashAlgo {
        self.algo
    }

    /// Lowercase hex digest.
    pub fn hex(&self) -> &str {
        &self.hex
    }
}

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.algo.as_str(), self.hex)
    }
}

/// Content-addressed blob store rooted at a directory.
#[derive(Debug, Clone)]
pub struct BlobStore {
    root: PathBuf,
}

impl BlobStore {
    /// Opens (creating if needed) a blob store at `root`.
    pub fn open(root: impl AsRef<Path>) -> Result<Self, AppError> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed to create cache dir '{}': {e}", root.display()),
            )
        })?;
        Ok(Self { root })
    }

    /// Root directory of the store.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Computes the path a digest would occupy (may not exist).
    pub fn path_for(&self, digest: &Digest) -> PathBuf {
        let hex = digest.hex();
        self.root
            .join(digest.algo.as_str())
            .join(&hex[..SHARD_LEN])
            .join(&hex[SHARD_LEN..])
    }

    /// Returns true if the blob exists on disk.
    pub fn exists(&self, digest: &Digest) -> bool {
        self.path_for(digest).is_file()
    }

    /// Streams `reader` into the store under `algo`, returning the digest.
    ///
    /// If a blob with the same digest already exists the write is skipped
    /// (idempotent). Integrity of existing blobs is assumed from the
    /// atomic+verified write path; use [`Self::verify`] to re-check.
    pub fn put<R: Read>(&self, reader: R, algo: HashAlgo) -> Result<Digest, AppError> {
        self.put_inner(reader, algo, None)
    }

    /// Like [`Self::put`], but additionally requires the computed digest to
    /// equal `expected` (e.g. a registry-provided integrity value). A
    /// mismatch deletes the temp file and returns `VALIDATION_ERROR`.
    pub fn put_with_expected<R: Read>(
        &self,
        reader: R,
        expected: &Digest,
    ) -> Result<Digest, AppError> {
        self.put_inner(reader, expected.algo, Some(expected))
    }

    fn put_inner<R: Read>(
        &self,
        mut reader: R,
        algo: HashAlgo,
        expected: Option<&Digest>,
    ) -> Result<Digest, AppError> {
        // Pass 1: hash while writing to a temp file in a scratch dir, then
        // move into place once the digest is known. Simpler alternative —
        // hash fully in memory first — is rejected: blobs can be large.
        let scratch = self.root.join(".incoming");
        fs::create_dir_all(&scratch).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed to create '{}': {e}", scratch.display()),
            )
        })?;
        let mut tmp = tempfile::NamedTempFile::new_in(&scratch).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed to create temp file in '{}': {e}", scratch.display()),
            )
        })?;
        let mut hasher = Hasher::new(algo);
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = reader.read(&mut buf).map_err(|e| {
                AppError::new(
                    ErrorCode::OperationError,
                    format!("failed reading blob input: {e}"),
                )
            })?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            tmp.write_all(&buf[..n]).map_err(|e| {
                AppError::new(
                    ErrorCode::OperationError,
                    format!("failed writing temp blob: {e}"),
                )
            })?;
        }
        tmp.as_file().sync_all().map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed syncing temp blob: {e}"),
            )
        })?;
        let digest = Digest::new(algo, hasher.finish_hex())?;

        if let Some(exp) = expected {
            if exp != &digest {
                return Err(AppError::new(
                    ErrorCode::ValidationError,
                    format!("integrity mismatch: content hashes to {digest}, expected {exp}"),
                ));
            }
        }

        let final_path = self.path_for(&digest);
        if final_path.is_file() {
            // Already stored; temp file is dropped (deleted) automatically.
            return Ok(digest);
        }
        if let Some(parent) = final_path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                AppError::new(
                    ErrorCode::OperationError,
                    format!("failed to create '{}': {e}", parent.display()),
                )
            })?;
        }
        // persist() performs an atomic rename within the same filesystem.
        tmp.persist(&final_path).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!(
                    "failed to move blob into '{}': {}",
                    final_path.display(),
                    e.error
                ),
            )
        })?;
        sync_dir(&final_path).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!(
                    "failed to sync cache dir for '{}': {e}",
                    final_path.display()
                ),
            )
        })?;
        Ok(digest)
    }

    /// Reads a blob and verifies its content against `digest`.
    ///
    /// A hash mismatch means on-disk corruption: returns
    /// `OPERATION_ERROR` rather than serving wrong bytes.
    pub fn get(&self, digest: &Digest) -> Result<Vec<u8>, AppError> {
        let path = self.path_for(digest);
        let mut file = File::open(&path).map_err(|e| {
            if e.kind() == io::ErrorKind::NotFound {
                AppError::new(
                    ErrorCode::OperationError,
                    format!("cache miss: blob {digest} not found"),
                )
                .with_hint("The blob may not have been downloaded yet")
            } else {
                AppError::new(
                    ErrorCode::OperationError,
                    format!("failed to open '{}': {e}", path.display()),
                )
            }
        })?;
        let mut data = Vec::new();
        file.read_to_end(&mut data).map_err(|e| {
            AppError::new(
                ErrorCode::OperationError,
                format!("failed to read '{}': {e}", path.display()),
            )
        })?;
        let actual = Hasher::digest_bytes(digest.algo, &data);
        if actual != digest.hex {
            return Err(AppError::new(
                ErrorCode::OperationError,
                format!(
                    "cache integrity check failed for {}: stored content does not match its digest",
                    path.display()
                ),
            ));
        }
        Ok(data)
    }

    /// Re-hashes a stored blob without loading callers' expectations.
    /// Returns `Ok(())` when present and intact, errors otherwise.
    pub fn verify(&self, digest: &Digest) -> Result<(), AppError> {
        self.get(digest).map(|_| ())
    }
}

/// fsyncs the directory containing `path` so the rename is durable.
fn sync_dir(path: &Path) -> io::Result<()> {
    let dir = path.parent().unwrap_or(path);
    File::open(dir)?.sync_all()
}

/// Streaming hasher over the supported algorithms.
enum Hasher {
    Sha256(Sha256),
    Sha384(Sha384),
    Sha512(Sha512),
}

impl Hasher {
    fn new(algo: HashAlgo) -> Self {
        match algo {
            HashAlgo::Sha256 => Self::Sha256(Sha256::new()),
            HashAlgo::Sha384 => Self::Sha384(Sha384::new()),
            HashAlgo::Sha512 => Self::Sha512(Sha512::new()),
        }
    }

    fn update(&mut self, data: &[u8]) {
        match self {
            Self::Sha256(h) => Sha2Digest::update(h, data),
            Self::Sha384(h) => Sha2Digest::update(h, data),
            Self::Sha512(h) => Sha2Digest::update(h, data),
        }
    }

    fn finish_hex(self) -> String {
        match self {
            Self::Sha256(h) => hex_encode(&Sha2Digest::finalize(h)),
            Self::Sha384(h) => hex_encode(&Sha2Digest::finalize(h)),
            Self::Sha512(h) => hex_encode(&Sha2Digest::finalize(h)),
        }
    }

    fn digest_bytes(algo: HashAlgo, data: &[u8]) -> String {
        match algo {
            HashAlgo::Sha256 => hex_encode(&Sha256::digest(data)),
            HashAlgo::Sha384 => hex_encode(&Sha384::digest(data)),
            HashAlgo::Sha512 => hex_encode(&Sha512::digest(data)),
        }
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0xf) as usize] as char);
    }
    s
}

fn hex_decode(hex: &str) -> Option<Vec<u8>> {
    if hex.len() % 2 != 0 {
        return None;
    }
    let val = |c: u8| -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            _ => None,
        }
    };
    let bytes = hex.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        out.push((val(pair[0])? << 4) | val(pair[1])?);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::time::Duration;

    #[test]
    fn put_get_roundtrip_sha256() {
        let tmp = tempfile::tempdir().unwrap();
        let store = BlobStore::open(tmp.path()).unwrap();
        let data = b"hello z0 cache";
        let digest = store.put(Cursor::new(data), HashAlgo::Sha256).unwrap();
        assert_eq!(digest.algo(), HashAlgo::Sha256);
        assert_eq!(digest.hex().len(), 64);
        assert!(store.exists(&digest));
        assert_eq!(store.get(&digest).unwrap(), data);
        // Sharded layout: root/sha256/<2>/<62>
        let rel = store.path_for(&digest);
        assert!(rel.starts_with(tmp.path().join("sha256")));
    }

    #[test]
    fn put_with_expected_accepts_match_rejects_mismatch() {
        let tmp = tempfile::tempdir().unwrap();
        let store = BlobStore::open(tmp.path()).unwrap();
        let data = b"expected content";
        let d = store.put(Cursor::new(data), HashAlgo::Sha512).unwrap();
        // Same content, expected digest → ok, idempotent.
        let d2 = store.put_with_expected(Cursor::new(data), &d).unwrap();
        assert_eq!(d, d2);
        // Wrong expected → validation error, nothing stored under wrong key.
        let other = store
            .put(Cursor::new(b"different"), HashAlgo::Sha512)
            .unwrap();
        let err = store
            .put_with_expected(Cursor::new(data), &other)
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::ValidationError);
    }

    #[test]
    fn get_detects_on_disk_corruption() {
        let tmp = tempfile::tempdir().unwrap();
        let store = BlobStore::open(tmp.path()).unwrap();
        let digest = store
            .put(Cursor::new(b"original"), HashAlgo::Sha256)
            .unwrap();
        // Corrupt the stored blob.
        fs::write(store.path_for(&digest), b"tampered!").unwrap();
        let err = store.get(&digest).unwrap_err();
        assert_eq!(err.code, ErrorCode::OperationError);
        assert!(err.message.contains("integrity"));
    }

    #[test]
    fn get_missing_blob_is_operation_error() {
        let tmp = tempfile::tempdir().unwrap();
        let store = BlobStore::open(tmp.path()).unwrap();
        let d = Digest::new(HashAlgo::Sha256, "ab".repeat(32)).unwrap();
        let err = store.get(&d).unwrap_err();
        assert_eq!(err.code, ErrorCode::OperationError);
        assert!(err.message.contains("cache miss"));
    }

    #[test]
    fn digest_parse_and_sri_roundtrip() {
        let d = Digest::new(HashAlgo::Sha256, "a".repeat(64)).unwrap();
        assert_eq!(Digest::parse(&d.to_string()).unwrap(), d);
        let sri = d.to_sri();
        assert!(sri.starts_with("sha256-"));
        assert_eq!(Digest::parse_sri(&sri).unwrap(), d);
        // sha512 SRI (npm style)
        let d512 = Digest::new(HashAlgo::Sha512, "b".repeat(128)).unwrap();
        let sri512 = d512.to_sri();
        assert!(sri512.starts_with("sha512-"));
        assert_eq!(Digest::parse_sri(&sri512).unwrap(), d512);
    }

    #[test]
    fn digest_rejects_bad_input() {
        assert!(Digest::parse("sha256:xyz").is_err());
        assert!(Digest::parse(&format!("sha1:{}", "a".repeat(40))).is_err());
        assert!(Digest::parse_sri("sha512-not-base64!!!").is_err());
        assert!(Digest::new(HashAlgo::Sha256, "A".repeat(64)).is_err()); // uppercase
        assert!(Digest::new(HashAlgo::Sha256, "a".repeat(63)).is_err()); // short
    }

    #[test]
    fn large_blob_streams_without_full_buffer() {
        let tmp = tempfile::tempdir().unwrap();
        let store = BlobStore::open(tmp.path()).unwrap();
        // 5 MiB patterned input.
        let data: Vec<u8> = vec![0xabu8; 1024 * 1024].repeat(5);
        let digest = store.put(Cursor::new(&data), HashAlgo::Sha256).unwrap();
        assert_eq!(store.get(&digest).unwrap().len(), data.len());
    }

    #[test]
    fn idempotent_put_skills_existing() {
        let tmp = tempfile::tempdir().unwrap();
        let store = BlobStore::open(tmp.path()).unwrap();
        let d1 = store.put(Cursor::new(b"same"), HashAlgo::Sha256).unwrap();
        let mtime = fs::metadata(store.path_for(&d1))
            .unwrap()
            .modified()
            .unwrap();
        std::thread::sleep(Duration::from_millis(10));
        let d2 = store.put(Cursor::new(b"same"), HashAlgo::Sha256).unwrap();
        assert_eq!(d1, d2);
        // Existing blob untouched (no rewrite).
        assert_eq!(
            fs::metadata(store.path_for(&d2))
                .unwrap()
                .modified()
                .unwrap(),
            mtime
        );
    }
}
