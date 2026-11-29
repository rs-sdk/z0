use std::fs;
use std::io::{Cursor, Write};

use z0_archive::{ArchiveFormat, ExtractOptions, detect_format, extract, extract_tar, extract_zip};

fn opts() -> ExtractOptions {
    ExtractOptions::default()
}

// ---------- tar builders ----------

fn tar_bytes(build: impl FnOnce(&mut tar::Builder<Vec<u8>>)) -> Vec<u8> {
    let mut b = tar::Builder::new(Vec::new());
    build(&mut b);
    b.into_inner().unwrap()
}

fn add_file(b: &mut tar::Builder<Vec<u8>>, name: &str, data: &[u8], mode: u32) {
    let mut h = tar::Header::new_gnu();
    h.set_size(data.len() as u64);
    h.set_mode(mode);
    h.set_entry_type(tar::EntryType::Regular);
    b.append_data(&mut h, name, data).unwrap();
}

fn add_dir(b: &mut tar::Builder<Vec<u8>>, name: &str) {
    let mut h = tar::Header::new_gnu();
    h.set_entry_type(tar::EntryType::Directory);
    h.set_size(0);
    h.set_mode(0o755);
    h.set_path(name).unwrap();
    h.set_cksum();
    b.append(&h, std::io::empty()).unwrap();
}

fn add_link(b: &mut tar::Builder<Vec<u8>>, name: &str, target: &str, ty: tar::EntryType) {
    let mut h = tar::Header::new_gnu();
    h.set_entry_type(ty);
    h.set_size(0);
    h.set_mode(0o777);
    b.append_link(&mut h, name, target).unwrap();
}

fn add_symlink(b: &mut tar::Builder<Vec<u8>>, name: &str, target: &str) {
    add_link(b, name, target, tar::EntryType::Symlink);
}

fn add_hardlink(b: &mut tar::Builder<Vec<u8>>, name: &str, target: &str) {
    add_link(b, name, target, tar::EntryType::Link);
}

/// Raw tar entry for names the `tar` builder refuses (`..`, absolute,
/// backslashes) — the whole point of these tests.
fn raw_tar_entry(name: &[u8], typeflag: u8, linkname: &[u8], data: &[u8]) -> Vec<u8> {
    let mut h = [0u8; 512];
    let n = name.len().min(100);
    h[..n].copy_from_slice(&name[..n]);
    for (off, v) in [
        (100u8, 0o644u64),
        (108, 0),
        (116, 0),
        (124, data.len() as u64),
        (136, 0),
    ] {
        let s = format!("{:011o}\0", v);
        h[off as usize..off as usize + 12].copy_from_slice(s.as_bytes());
    }
    for b in &mut h[148..156] {
        *b = b' ';
    }
    h[156] = typeflag;
    let l = linkname.len().min(100);
    h[157..157 + l].copy_from_slice(&linkname[..l]);
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    let sum: u32 = h.iter().map(|&b| b as u32).sum();
    let s = format!("{:06o}\0 ", sum);
    h[148..156].copy_from_slice(s.as_bytes());
    let mut out = h.to_vec();
    out.extend_from_slice(data);
    out.resize(out.len() + (512 - data.len() % 512) % 512, 0);
    out
}

fn raw_tar(entries: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for e in entries {
        out.extend_from_slice(e);
    }
    out.resize(out.len() + 1024, 0); // two zero blocks
    out
}

fn gzip(data: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    e.write_all(data).unwrap();
    e.finish().unwrap()
}

fn zip_bytes(build: impl FnOnce(&mut zip::ZipWriter<Cursor<Vec<u8>>>)) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    build(&mut w);
    w.finish().unwrap().into_inner()
}

// ---------- helpers ----------

fn dest() -> (tempfile::TempDir, std::path::PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let d = t.path().join("out");
    (t, d)
}

fn err_code(
    r: Result<z0_archive::ExtractStats, z0_core::error::AppError>,
) -> z0_core::error::ErrorCode {
    r.unwrap_err().code
}

// ---------- happy paths ----------

#[test]
fn tar_gz_roundtrip_preserves_files_and_modes() {
    let archive = gzip(&tar_bytes(|b| {
        add_dir(b, "pkg/");
        add_dir(b, "pkg/bin");
        add_file(b, "pkg/index.js", b"console.log(1)", 0o644);
        add_file(b, "pkg/bin/cli.js", b"#!/usr/bin/env node\n", 0o755);
    }));
    let (_t, d) = dest();
    let stats = extract(Cursor::new(archive), &d, &opts()).unwrap();
    assert_eq!(stats.files, 2);
    assert!(stats.dirs >= 2);
    assert_eq!(fs::read(d.join("pkg/index.js")).unwrap(), b"console.log(1)");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(d.join("pkg/bin/cli.js"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o755
        );
    }
}

#[test]
fn plain_tar_and_auto_detect() {
    let tar = tar_bytes(|b| add_file(b, "a.txt", b"hi", 0o644));
    let (_t, d) = dest();
    assert_eq!(
        detect_format(Cursor::new(&tar)).unwrap(),
        ArchiveFormat::Tar
    );
    let stats = extract_tar(Cursor::new(&tar), &d, &opts()).unwrap();
    assert_eq!(stats.files, 1);
    assert_eq!(fs::read(d.join("a.txt")).unwrap(), b"hi");
}

#[test]
fn zip_roundtrip_and_symlink() {
    let z = zip_bytes(|w| {
        w.start_file(
            "pkg/a.txt",
            zip::write::SimpleFileOptions::default().unix_permissions(0o100644),
        )
        .unwrap();
        w.write_all(b"zipdata").unwrap();
        w.add_directory("pkg/dir/", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.add_symlink(
            "pkg/link",
            "a.txt",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    });
    let (_t, d) = dest();
    let stats = extract_zip(Cursor::new(z), &d, &opts()).unwrap();
    assert_eq!(stats.files, 1);
    assert_eq!(stats.symlinks, 1);
    assert_eq!(fs::read(d.join("pkg/a.txt")).unwrap(), b"zipdata");
    #[cfg(unix)]
    {
        let meta = fs::symlink_metadata(d.join("pkg/link")).unwrap();
        assert!(meta.file_type().is_symlink());
        assert_eq!(fs::read(d.join("pkg/link")).unwrap(), b"zipdata");
    }
}

#[test]
fn empty_zip_is_valid() {
    let z = zip_bytes(|_| {});
    let (_t, d) = dest();
    let stats = extract_zip(Cursor::new(z), &d, &opts()).unwrap();
    assert_eq!(stats.entries, 0);
}

#[test]
fn detect_format_rejects_garbage() {
    let garbage = b"this is not an archive at all, just text".to_vec();
    assert!(detect_format(Cursor::new(&garbage)).is_err());
    let (_t, d) = dest();
    assert!(extract(Cursor::new(garbage), &d, &opts()).is_err());
}

#[test]
fn tar_symlink_and_hardlink_inside_dest_work() {
    let tar = tar_bytes(|b| {
        add_file(b, "real.txt", b"data", 0o644);
        add_symlink(b, "alias.txt", "real.txt");
        add_symlink(b, "sub/deep.txt", "../real.txt");
        add_hardlink(b, "hard.txt", "real.txt");
    });
    let (_t, d) = dest();
    let stats = extract_tar(Cursor::new(tar), &d, &opts()).unwrap();
    assert_eq!(stats.symlinks, 2);
    assert_eq!(stats.hardlinks, 1);
    #[cfg(unix)]
    {
        assert_eq!(fs::read(d.join("alias.txt")).unwrap(), b"data");
        assert_eq!(fs::read(d.join("sub/deep.txt")).unwrap(), b"data");
        assert_eq!(fs::read(d.join("hard.txt")).unwrap(), b"data");
    }
}

// ---------- traversal / escape attacks ----------

#[test]
fn tar_dotdot_entry_rejected_and_writes_nothing_outside() {
    let tar = raw_tar(&[raw_tar_entry(b"../evil.txt", b'0', b"", b"evil")]);
    let t = tempfile::tempdir().unwrap();
    let d = t.path().join("out");
    let r = extract_tar(Cursor::new(tar), &d, &opts());
    assert_eq!(err_code(r), z0_core::error::ErrorCode::ValidationError);
    assert!(!t.path().join("evil.txt").exists());
}

#[test]
fn tar_absolute_path_rejected() {
    let tar = raw_tar(&[raw_tar_entry(b"/tmp/z0-evil-abs", b'0', b"", b"evil")]);
    let (_t, d) = dest();
    let r = extract_tar(Cursor::new(tar), &d, &opts());
    assert_eq!(err_code(r), z0_core::error::ErrorCode::ValidationError);
}

#[test]
fn tar_backslash_name_rejected() {
    let tar = raw_tar(&[raw_tar_entry(b"..\\evil.txt", b'0', b"", b"evil")]);
    let t = tempfile::tempdir().unwrap();
    let d = t.path().join("out");
    let r = extract_tar(Cursor::new(tar), &d, &opts());
    assert_eq!(err_code(r), z0_core::error::ErrorCode::ValidationError);
    assert!(!t.path().join("..\\evil.txt").exists());
}

#[test]
fn tar_symlink_escape_rejected() {
    // raw entry: builder may refuse `..` link targets too
    let tar = raw_tar(&[
        raw_tar_entry(b"escape", b'2', b"../../etc/passwd", b""),
        raw_tar_entry(b"ok.txt", b'0', b"", b"ok"),
    ]);
    let (_t, d) = dest();
    let r = extract_tar(Cursor::new(tar), &d, &opts());
    assert_eq!(err_code(r), z0_core::error::ErrorCode::ValidationError);
    assert!(!fs::symlink_metadata(d.join("escape")).is_ok());
}

#[test]
fn tar_symlinked_dir_cannot_redirect_writes() {
    let outside = tempfile::tempdir().unwrap();
    let tar = tar_bytes(|b| {
        add_symlink(b, "linkdir", outside.path().to_str().unwrap());
        add_file(b, "linkdir/pwned.txt", b"pwned", 0o644);
    });
    let (_t, d) = dest();
    let r = extract_tar(Cursor::new(tar), &d, &opts());
    assert_eq!(err_code(r), z0_core::error::ErrorCode::ValidationError);
    assert!(!outside.path().join("pwned.txt").exists());
}

#[cfg(unix)]
#[test]
fn tar_absolute_symlink_target_rejected() {
    let tar = raw_tar(&[raw_tar_entry(b"abs", b'2', b"/etc/passwd", b"")]);
    let (_t, d) = dest();
    let r = extract_tar(Cursor::new(tar), &d, &opts());
    assert_eq!(err_code(r), z0_core::error::ErrorCode::ValidationError);
}

#[test]
fn tar_hardlink_escape_rejected() {
    let tar = raw_tar(&[raw_tar_entry(b"hard", b'1', b"../outside.txt", b"")]);
    let (_t, d) = dest();
    let r = extract_tar(Cursor::new(tar), &d, &opts());
    assert_eq!(err_code(r), z0_core::error::ErrorCode::ValidationError);
}

#[test]
fn tar_device_node_rejected() {
    let tar = tar_bytes(|b| {
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(tar::EntryType::character_special());
        h.set_size(0);
        h.set_mode(0o644);
        h.set_path("dev/ttyX").unwrap();
        h.set_cksum();
        b.append(&h, std::io::empty()).unwrap();
    });
    let (_t, d) = dest();
    let r = extract_tar(Cursor::new(tar), &d, &opts());
    assert_eq!(err_code(r), z0_core::error::ErrorCode::ValidationError);
}

#[test]
fn zip_dotdot_and_symlink_escape_rejected() {
    let z = zip_bytes(|w| {
        w.start_file("../evil.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(b"evil").unwrap();
    });
    let t = tempfile::tempdir().unwrap();
    let d = t.path().join("out");
    let r = extract_zip(Cursor::new(z), &d, &opts());
    assert_eq!(err_code(r), z0_core::error::ErrorCode::ValidationError);
    assert!(!t.path().join("evil.txt").exists());

    let z2 = zip_bytes(|w| {
        w.add_symlink(
            "link",
            "../../etc/passwd",
            zip::write::SimpleFileOptions::default(),
        )
        .unwrap();
    });
    let (_t2, d2) = dest();
    let r2 = extract_zip(Cursor::new(z2), &d2, &opts());
    assert_eq!(err_code(r2), z0_core::error::ErrorCode::ValidationError);
}

// ---------- budgets ----------

#[test]
fn entry_budget_enforced() {
    let tar = tar_bytes(|b| {
        add_file(b, "a", b"1", 0o644);
        add_file(b, "b", b"2", 0o644);
    });
    let (_t, d) = dest();
    let o = ExtractOptions {
        max_entries: 1,
        ..opts()
    };
    let r = extract_tar(Cursor::new(tar), &d, &o);
    assert_eq!(err_code(r), z0_core::error::ErrorCode::ValidationError);
}

#[test]
fn byte_budget_enforced_during_copy() {
    let tar = tar_bytes(|b| add_file(b, "big.bin", &vec![0u8; 4096], 0o644));
    let (_t, d) = dest();
    let o = ExtractOptions {
        max_total_bytes: 100,
        ..opts()
    };
    let r = extract_tar(Cursor::new(tar), &d, &o);
    assert_eq!(err_code(r), z0_core::error::ErrorCode::ValidationError);
}

#[test]
fn garbage_input_is_error_not_panic() {
    let (_t, d) = dest();
    let r = extract_tar(Cursor::new(b"garbage".to_vec()), &d, &opts());
    assert!(r.is_err());
}
