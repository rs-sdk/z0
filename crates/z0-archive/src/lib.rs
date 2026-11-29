//! Safe archive extraction for package tarballs and wheels.
//!
//! Supports uncompressed tar, gzip-compressed tar (detected by magic), and
//! zip. Every entry is validated before any bytes hit the filesystem
//! (SECURITY.md §2/§5):
//!
//! - Entry names must be relative, contain no `..`, no drive/root
//!   components, and no backslashes (cross-platform safety).
//! - Symlink and hardlink targets must resolve lexically inside the
//!   destination; the link's own location is additionally checked against
//!   symlinked ancestors via canonicalization.
//! - Only regular files, directories, symlinks, and hardlinks are
//!   extracted; devices, FIFOs, sockets, and sparse entries are rejected.
//! - Writes are bounded by [`ExtractOptions`] entry-count and total-byte
//!   budgets, enforced *during* the copy so oversized archives fail early.
//!
//! Unix permission bits are preserved for regular files and directories
//! (npm `bin` scripts need their executable bit).

use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};

use flate2::read::MultiGzDecoder;
use z0_core::error::{AppError, ErrorCode};

const COPY_BUF: usize = 64 * 1024;

/// Archive format, detected from magic bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveFormat {
    /// tar, optionally gzip-compressed (magic-sniffed).
    Tar,
    /// zip (including empty archives `PK\x05\x06`).
    Zip,
}

/// Extraction limits. Defaults suit package archives; tighten for
/// untrusted-input paths.
#[derive(Debug, Clone, Copy)]
pub struct ExtractOptions {
    /// Maximum number of entries (files + dirs + links) allowed.
    pub max_entries: u64,
    /// Maximum total uncompressed bytes across all entries.
    pub max_total_bytes: u64,
}

impl Default for ExtractOptions {
    fn default() -> Self {
        Self {
            max_entries: 1_000_000,
            max_total_bytes: 8 * 1024 * 1024 * 1024, // 8 GiB
        }
    }
}

/// What was written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExtractStats {
    /// Entries processed (files + directories + links).
    pub entries: u64,
    /// Regular files written.
    pub files: u64,
    /// Directories created.
    pub dirs: u64,
    /// Symlinks created.
    pub symlinks: u64,
    /// Hardlinks created.
    pub hardlinks: u64,
    /// Total uncompressed bytes written to regular files.
    pub bytes_written: u64,
}

fn invalid(msg: impl Into<String>) -> AppError {
    AppError::new(ErrorCode::ValidationError, msg)
}

fn io_err(ctx: impl Into<String>, e: io::Error) -> AppError {
    AppError::new(ErrorCode::OperationError, format!("{}: {e}", ctx.into()))
}

/// Detects the archive format from magic bytes. Requires a seekable
/// reader; the cursor is restored to the start.
pub fn detect_format<R: Read + Seek>(mut reader: R) -> Result<ArchiveFormat, AppError> {
    let start = reader
        .stream_position()
        .map_err(|e| io_err("seek failed", e))?;
    let mut head = [0u8; 4];
    let n = reader
        .read(&mut head)
        .map_err(|e| io_err("read failed", e))?;
    let format = if n >= 4 && &head[..2] == b"PK" {
        Some(ArchiveFormat::Zip)
    } else if n >= 2 && head[..2] == [0x1f, 0x8b] {
        Some(ArchiveFormat::Tar) // gzip; plain tar also handled by Tar path
    } else {
        // POSIX/GNU tar magic "ustar" at offset 257.
        reader
            .seek(SeekFrom::Start(257))
            .map_err(|e| io_err("seek failed", e))?;
        let mut magic = [0u8; 5];
        let m = reader
            .read(&mut magic)
            .map_err(|e| io_err("read failed", e))?;
        (m == 5 && &magic == b"ustar").then_some(ArchiveFormat::Tar)
    };
    reader
        .seek(SeekFrom::Start(start))
        .map_err(|e| io_err("seek failed", e))?;
    format
        .ok_or_else(|| invalid("unrecognized archive format: expected tar(.gz) or zip magic bytes"))
}

/// Extracts `reader` into `dest`, auto-detecting tar(.gz) vs zip.
/// `reader` must be seekable (zip needs it; detection rewinds).
pub fn extract<R: Read + Seek>(
    mut reader: R,
    dest: &Path,
    opts: &ExtractOptions,
) -> Result<ExtractStats, AppError> {
    match detect_format(&mut reader)? {
        ArchiveFormat::Tar => extract_tar(reader, dest, opts),
        ArchiveFormat::Zip => extract_zip(reader, dest, opts),
    }
}

/// Extracts a tar archive; gzip-compressed input is detected by magic
/// and decompressed transparently.
pub fn extract_tar<R: Read>(
    reader: R,
    dest: &Path,
    opts: &ExtractOptions,
) -> Result<ExtractStats, AppError> {
    let mut ex = Extractor::new(dest, opts)?;
    let mut buffered = BufReader::new(reader);
    let gz = {
        let buf = buffered.fill_buf().map_err(|e| io_err("read failed", e))?;
        buf.len() >= 2 && buf[..2] == [0x1f, 0x8b]
    };
    let archive: Box<dyn Read> = if gz {
        Box::new(MultiGzDecoder::new(buffered))
    } else {
        Box::new(buffered)
    };
    let mut ar = tar::Archive::new(archive);
    let entries = ar
        .entries()
        .map_err(|e| io_err("failed to read tar entries", e))?;
    for entry in entries {
        let mut entry = entry.map_err(|e| io_err("failed to read tar entry", e))?;
        ex.check_entry_budget()?;
        let entry_type = entry.header().entry_type();
        let path = entry
            .path()
            .map_err(|e| io_err("invalid entry path", e))?
            .into_owned();
        let rel = validate_name(&path)?;
        match entry_type {
            tar::EntryType::Regular | tar::EntryType::Continuous => {
                let mode = entry.header().mode().unwrap_or(0o644);
                ex.write_file(&rel, &mut entry, mode)?;
            }
            tar::EntryType::Directory => {
                ex.make_dir(&rel)?;
            }
            tar::EntryType::Symlink => {
                let target = entry
                    .link_name()
                    .map_err(|e| io_err("invalid link target", e))?
                    .ok_or_else(|| invalid("symlink entry without target"))?
                    .into_owned();
                ex.make_symlink(&rel, &target)?;
            }
            tar::EntryType::Link => {
                let target = entry
                    .link_name()
                    .map_err(|e| io_err("invalid link target", e))?
                    .ok_or_else(|| invalid("hardlink entry without target"))?
                    .into_owned();
                ex.make_hardlink(&rel, &target)?;
            }
            other => {
                return Err(invalid(format!(
                    "unsupported tar entry type {:?} for '{}'",
                    other,
                    path.display()
                )));
            }
        }
    }
    Ok(ex.stats)
}

/// Extracts a zip archive (readers must be seekable).
pub fn extract_zip<R: Read + Seek>(
    reader: R,
    dest: &Path,
    opts: &ExtractOptions,
) -> Result<ExtractStats, AppError> {
    let mut ex = Extractor::new(dest, opts)?;
    let mut ar = zip::ZipArchive::new(reader)
        .map_err(|e| io_err("failed to open zip archive", io::Error::from(e)))?;
    for i in 0..ar.len() {
        ex.check_entry_budget()?;
        let mut file = ar
            .by_index(i)
            .map_err(|e| io_err("failed to read zip entry", io::Error::from(e)))?;
        let rel = validate_name(Path::new(file.name()))?;
        if file.is_dir() || file.name().ends_with('/') {
            ex.make_dir(&rel)?;
        } else if file.is_symlink() {
            let mut target = Vec::new();
            file.read_to_end(&mut target)
                .map_err(|e| io_err("failed to read symlink target", e))?;
            let target = String::from_utf8(target)
                .map_err(|_| invalid("non-UTF-8 symlink target in zip"))?;
            ex.make_symlink(&rel, Path::new(&target))?;
        } else {
            let mode = file.unix_mode().unwrap_or(0o644);
            ex.write_file(&rel, &mut file, mode)?;
        }
    }
    Ok(ex.stats)
}

/// Validates an entry name and returns the safe relative path.
/// Rejects absolute paths, `..`, drive/root components, empty results,
/// and backslashes (a Windows separator that is a plain filename byte on
/// Unix — rejecting keeps archives portable and unambiguous).
fn validate_name(path: &Path) -> Result<PathBuf, AppError> {
    let lossy = path.to_string_lossy();
    if lossy.contains('\\') {
        return Err(invalid(format!(
            "archive entry '{}' contains a backslash",
            lossy
        )));
    }
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Normal(c) => out.push(c),
            Component::CurDir => {}
            other => {
                return Err(invalid(format!(
                    "unsafe archive entry path '{}': {other:?} component",
                    path.display()
                )));
            }
        }
    }
    if out.as_os_str().is_empty() {
        return Err(invalid(format!(
            "archive entry '{}' resolves to nothing",
            path.display()
        )));
    }
    Ok(out)
}

/// Stateful extractor holding the canonicalized destination root and
/// budget accounting.
struct Extractor<'a> {
    dest: &'a Path,
    dest_canonical: PathBuf,
    opts: &'a ExtractOptions,
    stats: ExtractStats,
    remaining_bytes: u64,
}

impl<'a> Extractor<'a> {
    fn new(dest: &'a Path, opts: &'a ExtractOptions) -> Result<Self, AppError> {
        fs::create_dir_all(dest)
            .map_err(|e| io_err(format!("failed to create '{}'", dest.display()), e))?;
        let dest_canonical = fs::canonicalize(dest)
            .map_err(|e| io_err(format!("failed to canonicalize '{}'", dest.display()), e))?;
        Ok(Self {
            dest,
            dest_canonical,
            opts,
            stats: ExtractStats::default(),
            remaining_bytes: opts.max_total_bytes,
        })
    }

    fn check_entry_budget(&mut self) -> Result<(), AppError> {
        if self.stats.entries >= self.opts.max_entries {
            return Err(invalid(format!(
                "archive exceeds max_entries ({})",
                self.opts.max_entries
            )));
        }
        self.stats.entries += 1;
        Ok(())
    }

    /// Returns `dest.join(rel)` after verifying that every existing
    /// ancestor directory really lives under the canonical destination —
    /// this defeats symlinked-directory escapes planted earlier in the
    /// same archive.
    fn materialize_path(&self, rel: &Path) -> Result<PathBuf, AppError> {
        let candidate = self.dest.join(rel);
        if let Some(parent) = candidate.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| io_err(format!("failed to create '{}'", parent.display()), e))?;
            let canon = fs::canonicalize(parent)
                .map_err(|e| io_err(format!("failed to canonicalize '{}'", parent.display()), e))?;
            if !canon.starts_with(&self.dest_canonical) {
                return Err(invalid(format!(
                    "archive entry '{}' escapes destination via symlinked directory",
                    rel.display()
                )));
            }
        }
        Ok(candidate)
    }

    /// Lexically verifies a link target stays inside the destination when
    /// resolved relative to `entry_rel`'s parent directory.
    fn check_link_target(&self, entry_rel: &Path, target: &Path) -> Result<(), AppError> {
        let lossy = target.to_string_lossy();
        if lossy.contains('\\') || target.is_absolute() {
            return Err(invalid(format!("unsafe link target '{}'", lossy)));
        }
        let mut cur = entry_rel.parent().unwrap_or(Path::new("")).to_path_buf();
        for comp in target.components() {
            match comp {
                Component::Normal(c) => cur.push(c),
                Component::CurDir => {}
                Component::ParentDir => {
                    if !cur.pop() {
                        return Err(invalid(format!(
                            "link target '{}' escapes destination",
                            lossy
                        )));
                    }
                }
                other => {
                    return Err(invalid(format!(
                        "unsafe link target '{}': {other:?} component",
                        lossy
                    )));
                }
            }
        }
        Ok(())
    }

    fn write_file(&mut self, rel: &Path, reader: &mut dyn Read, mode: u32) -> Result<(), AppError> {
        let path = self.materialize_path(rel)?;
        let mut out = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .map_err(|e| io_err(format!("failed to create '{}'", path.display()), e))?;
        let written = self.copy_bounded(reader, &mut out)?;
        out.flush().map_err(|e| io_err("flush failed", e))?;
        set_mode(&path, mode)?;
        self.stats.files += 1;
        self.stats.bytes_written += written;
        Ok(())
    }

    fn copy_bounded(
        &mut self,
        reader: &mut dyn Read,
        writer: &mut dyn Write,
    ) -> Result<u64, AppError> {
        let mut buf = vec![0u8; COPY_BUF];
        let mut total = 0u64;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| io_err("failed reading entry data", e))?;
            if n == 0 {
                return Ok(total);
            }
            if (n as u64) > self.remaining_bytes {
                return Err(invalid(format!(
                    "archive exceeds max_total_bytes ({})",
                    self.opts.max_total_bytes
                )));
            }
            self.remaining_bytes -= n as u64;
            writer
                .write_all(&buf[..n])
                .map_err(|e| io_err("failed writing entry data", e))?;
            total += n as u64;
        }
    }

    fn make_dir(&mut self, rel: &Path) -> Result<(), AppError> {
        let path = self.materialize_path(rel)?;
        fs::create_dir_all(&path)
            .map_err(|e| io_err(format!("failed to create dir '{}'", path.display()), e))?;
        self.stats.dirs += 1;
        Ok(())
    }

    fn make_symlink(&mut self, rel: &Path, target: &Path) -> Result<(), AppError> {
        self.check_link_target(rel, target)?;
        let path = self.materialize_path(rel)?;
        // Replace an existing non-directory entry so re-extraction works.
        if fs::symlink_metadata(&path).is_ok() {
            fs::remove_file(&path)
                .map_err(|e| io_err(format!("failed to replace '{}'", path.display()), e))?;
        }
        symlink_file(target, &path)
            .map_err(|e| io_err(format!("failed to create symlink '{}'", path.display()), e))?;
        self.stats.symlinks += 1;
        Ok(())
    }

    fn make_hardlink(&mut self, rel: &Path, target: &Path) -> Result<(), AppError> {
        // Tar hardlink targets are archive-root-relative, not relative
        // to the link's directory — validate as a safe entry name.
        let target = validate_name(target)?;
        let target_path = self.materialize_path(&target)?;
        let link_path = self.materialize_path(rel)?;
        if fs::symlink_metadata(&link_path).is_ok() {
            fs::remove_file(&link_path)
                .map_err(|e| io_err(format!("failed to replace '{}'", link_path.display()), e))?;
        }
        fs::hard_link(&target_path, &link_path).map_err(|e| {
            io_err(
                format!(
                    "failed to create hardlink '{}' -> '{}'",
                    link_path.display(),
                    target_path.display()
                ),
                e,
            )
        })?;
        self.stats.hardlinks += 1;
        Ok(())
    }
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode & 0o7777))
        .map_err(|e| io_err(format!("failed to set mode on '{}'", path.display()), e))
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: u32) -> Result<(), AppError> {
    Ok(())
}

#[cfg(unix)]
fn symlink_file(target: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[cfg(windows)]
fn symlink_file(target: &Path, link: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_file(target, link)
}
