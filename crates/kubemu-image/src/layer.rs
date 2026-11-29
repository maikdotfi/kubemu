//! Layer extraction (shell): decompresses a layer blob and unpacks its tar
//! into a directory in overlayfs's form (ADR 0005), computing the diffID
//! on the way. Every file operation goes through `kubemu_env_real::fs`.
//!
//! - `.wh.<name>` becomes a character device 0:0 named `<name>`;
//!   `.wh..wh..opq` marks its directory opaque with an `overlay.opaque`
//!   xattr. Other `.wh..wh.` entries (aufs bookkeeping) are dropped.
//! - Paths are confined to the target: `..` is refused, and so is any
//!   entry whose parent is not a real directory (a symlink planted by an
//!   earlier entry cannot redirect a later one). Symlinks are never followed.
//! - Rootful mode (ADR 0004) keeps ownership, device nodes and every pax
//!   `SCHILY.xattr`, and uses `trusted.overlay.opaque`. Unprivileged mode,
//!   for tests and hosts without root, drops ownership, skips device nodes,
//!   keeps only `user.*` xattrs and uses `user.overlay.opaque` (overlay's
//!   `userxattr` mount option).

use std::io::{self, BufRead, BufReader, Read};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Component, Path, PathBuf};

use kubemu_env_real::fs;
use ruzstd::decoding::FrameDecoder;
use ruzstd::decoding::errors::{FrameDecoderError, ReadFrameHeaderError};

use crate::digest::{Digest, HashingReader};

const WHITEOUT_PREFIX: &str = ".wh.";
const OPAQUE: &str = ".wh..wh..opq";

/// How much of a layer's metadata extraction keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Ownership, device nodes, all xattrs, `trusted.overlay.opaque`.
    Rootful,
    /// No ownership or device nodes, `user.*` xattrs, `user.overlay.opaque`.
    Unprivileged,
}

impl Mode {
    pub fn opaque_xattr(self) -> &'static str {
        match self {
            Mode::Rootful => "trusted.overlay.opaque",
            Mode::Unprivileged => "user.overlay.opaque",
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Mode::Rootful => "rootful",
            Mode::Unprivileged => "unprivileged",
        }
    }
}

/// Decompresses gzip (multi-member), zstd (multi-frame) or plain tar,
/// detected from the magic bytes rather than trusted from the media type.
pub fn decompress<'a>(r: impl Read + 'a) -> io::Result<Box<dyn Read + 'a>> {
    let mut r = BufReader::with_capacity(256 * 1024, r);
    let head = r.fill_buf()?;
    Ok(if head.starts_with(&[0x1f, 0x8b]) {
        Box::new(flate2::bufread::MultiGzDecoder::new(r))
    } else if head.starts_with(&[0x28, 0xb5, 0x2f, 0xfd]) {
        Box::new(ZstdFrames {
            src: r,
            dec: FrameDecoder::new(),
            in_frame: false,
        })
    } else {
        Box::new(r)
    })
}

/// Reads concatenated zstd frames, skipping skippable frames.
struct ZstdFrames<R> {
    src: R,
    dec: FrameDecoder,
    in_frame: bool,
}

impl<R: BufRead> Read for ZstdFrames<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            if self.in_frame {
                if self.dec.can_collect() > 0 {
                    return self.dec.read(buf);
                }
                if !self.dec.is_finished() {
                    self.dec
                        .decode_blocks(
                            &mut self.src,
                            ruzstd::decoding::BlockDecodingStrategy::UptoBlocks(1),
                        )
                        .map_err(io::Error::other)?;
                    continue;
                }
                self.in_frame = false;
            }
            if self.src.fill_buf()?.is_empty() {
                return Ok(0);
            }
            match self.dec.init(&mut self.src) {
                Ok(()) => self.in_frame = true,
                Err(FrameDecoderError::ReadFrameHeaderError(ReadFrameHeaderError::SkipFrame {
                    length,
                    ..
                })) => {
                    io::copy(&mut (&mut self.src).take(length.into()), &mut io::sink())?;
                }
                Err(e) => return Err(io::Error::other(e)),
            }
        }
    }
}

/// What [`extract`] found in a layer.
#[derive(Debug)]
pub struct Extracted {
    /// Digest of the uncompressed tar stream.
    pub diff_id: Digest,
}

/// Unpacks the (compressed) layer `blob` into `dest`, an existing empty
/// directory.
pub fn extract(blob: impl Read, dest: &Path, mode: Mode) -> io::Result<Extracted> {
    let mut archive = tar::Archive::new(HashingReader::new(decompress(blob)?));
    let mut x = Extractor {
        dest,
        mode,
        dirs: Vec::new(),
    };
    for entry in archive.entries()? {
        let entry = entry?;
        let name = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
        x.entry(entry)
            .map_err(|e| io::Error::new(e.kind(), format!("{name}: {e}")))?;
    }
    // Directory metadata last: creating children changes a directory's
    // mtime, and a read-only directory would refuse them. Deepest first.
    let mut dirs = std::mem::take(&mut x.dirs);
    dirs.sort_by(|a, b| b.0.cmp(&a.0));
    for (path, meta) in &dirs {
        x.apply_meta(path, meta, false)?;
    }
    Ok(Extracted {
        diff_id: archive.into_inner().finish()?,
    })
}

#[derive(Clone, Debug, Default)]
struct Meta {
    mode: u32,
    uid: u32,
    gid: u32,
    mtime: (i64, u32),
    xattrs: Vec<(String, Vec<u8>)>,
}

struct Extractor<'a> {
    dest: &'a Path,
    mode: Mode,
    dirs: Vec<(PathBuf, Meta)>,
}

fn invalid(msg: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

/// A tar path as a relative path without `.` components; `..` is an error.
fn clean(raw: &[u8]) -> io::Result<PathBuf> {
    let mut out = PathBuf::new();
    for c in Path::new(std::ffi::OsStr::from_bytes(raw)).components() {
        match c {
            Component::Normal(n) => out.push(n),
            Component::RootDir | Component::CurDir => {}
            Component::ParentDir | Component::Prefix(_) => {
                return Err(invalid(format!(
                    "layer entry {:?} leaves the layer",
                    String::from_utf8_lossy(raw)
                )));
            }
        }
    }
    Ok(out)
}

impl Extractor<'_> {
    fn entry<R: Read>(&mut self, mut e: tar::Entry<'_, R>) -> io::Result<()> {
        let rel = clean(&e.path_bytes())?;
        let kind = e.header().entry_type();
        let mut meta = Meta {
            mode: e.header().mode()?,
            uid: u32::try_from(e.header().uid()?).unwrap_or(u32::MAX),
            gid: u32::try_from(e.header().gid()?).unwrap_or(u32::MAX),
            mtime: (i64::try_from(e.header().mtime()?).unwrap_or(0), 0),
            xattrs: Vec::new(),
        };
        if let Some(pax) = e.pax_extensions()? {
            for ext in pax {
                let ext = ext?;
                let Ok(key) = ext.key() else { continue };
                let value = ext.value().unwrap_or_default();
                match key {
                    "uid" => meta.uid = value.parse().unwrap_or(meta.uid),
                    "gid" => meta.gid = value.parse().unwrap_or(meta.gid),
                    "mtime" => meta.mtime = parse_pax_time(value).unwrap_or(meta.mtime),
                    k => {
                        if let Some(name) = k.strip_prefix("SCHILY.xattr.") {
                            meta.xattrs
                                .push((name.to_owned(), ext.value_bytes().to_vec()));
                        }
                    }
                }
            }
        }
        let name = rel.file_name().map(|n| n.as_bytes()).unwrap_or_default();
        if let Some(target) = name.strip_prefix(WHITEOUT_PREFIX.as_bytes()) {
            let parent = rel.parent().unwrap_or(Path::new(""));
            let dir = self.ensure_parents(&rel)?;
            if name == OPAQUE.as_bytes() {
                return fs::lsetxattr(&dir, self.mode.opaque_xattr(), b"y");
            }
            if target.starts_with(WHITEOUT_PREFIX.as_bytes()) {
                return Ok(()); // .wh..wh.plnk and friends
            }
            let path = self
                .dest
                .join(parent)
                .join(std::ffi::OsStr::from_bytes(target));
            self.remove_existing(&path, false)?;
            return fs::mknod(&path, fs::NodeKind::Char, 0, 0, 0).map_err(|e| {
                io::Error::new(
                    e.kind(),
                    format!(
                        "creating whiteout: {e} (the image store cannot be on overlayfs, \
                         which refuses 0:0 character devices)"
                    ),
                )
            });
        }
        if rel.as_os_str().is_empty() {
            // The layer root itself (`./`).
            if kind.is_dir() {
                self.dirs.push((self.dest.to_owned(), meta));
            }
            return Ok(());
        }
        self.ensure_parents(&rel)?;
        let path = self.dest.join(&rel);
        use tar::EntryType as T;
        match kind {
            T::Directory => {
                self.remove_existing(&path, true)?;
                if fs::symlink_metadata(&path).is_err() {
                    fs::create_dir(&path, 0o700)?;
                }
                self.dirs.push((path, meta));
                return Ok(());
            }
            T::Regular | T::Continuous | T::GNUSparse => {
                self.remove_existing(&path, false)?;
                let mut f = fs::create_new(&path, 0o600)?;
                io::copy(&mut e, &mut f)?;
            }
            T::Symlink => {
                let target = e
                    .link_name_bytes()
                    .ok_or_else(|| invalid(format!("symlink {rel:?} has no target")))?;
                self.remove_existing(&path, false)?;
                fs::symlink(Path::new(std::ffi::OsStr::from_bytes(&target)), &path)?;
            }
            T::Link => {
                let target = e
                    .link_name_bytes()
                    .ok_or_else(|| invalid(format!("hard link {rel:?} has no target")))?;
                let target = self.dest.join(clean(&target)?);
                self.remove_existing(&path, false)?;
                // A hard link shares the inode, so it gets no metadata of
                // its own.
                return fs::hard_link(&target, &path).map_err(|err| {
                    io::Error::new(
                        err.kind(),
                        format!("hard link {rel:?} -> {target:?}: {err}"),
                    )
                });
            }
            T::Char | T::Block | T::Fifo => {
                let node = match kind {
                    T::Char => fs::NodeKind::Char,
                    T::Block => fs::NodeKind::Block,
                    _ => fs::NodeKind::Fifo,
                };
                if node != fs::NodeKind::Fifo && self.mode == Mode::Unprivileged {
                    return Ok(());
                }
                self.remove_existing(&path, false)?;
                let major = e.header().device_major()?.unwrap_or(0);
                let minor = e.header().device_minor()?.unwrap_or(0);
                fs::mknod(&path, node, 0o600, major, minor)?;
            }
            T::XGlobalHeader => return Ok(()),
            other => {
                return Err(invalid(format!(
                    "layer entry {rel:?} has unsupported type {other:?}"
                )));
            }
        }
        self.apply_meta(&path, &meta, kind.is_symlink())
    }

    /// Checks that every ancestor of `rel` inside the target is a real
    /// directory, creating missing ones; returns the parent's path.
    fn ensure_parents(&self, rel: &Path) -> io::Result<PathBuf> {
        let mut dir = self.dest.to_owned();
        let Some(parent) = rel.parent() else {
            return Ok(dir);
        };
        for c in parent.components() {
            dir.push(c);
            match fs::symlink_metadata(&dir) {
                Ok(m) if m.is_dir() => {}
                Ok(_) => {
                    return Err(invalid(format!(
                        "layer entry {rel:?} is under {dir:?}, which is not a directory"
                    )));
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => fs::create_dir(&dir, 0o755)?,
                Err(e) => return Err(e),
            }
        }
        Ok(dir)
    }

    /// Makes room for a new entry at `path`. A directory stays when the new
    /// entry is a directory too (tar merges them); otherwise anything there
    /// is removed, as a later entry in the same layer replaces an earlier one.
    fn remove_existing(&mut self, path: &Path, keep_dir: bool) -> io::Result<()> {
        match fs::symlink_metadata(path) {
            Ok(m) if m.is_dir() => {
                if keep_dir {
                    return Ok(());
                }
                self.dirs.retain(|(p, _)| !p.starts_with(path));
                fs::remove_dir_all(path)
            }
            Ok(_) => fs::remove_file(path),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }

    fn apply_meta(&self, path: &Path, meta: &Meta, symlink: bool) -> io::Result<()> {
        if self.mode == Mode::Rootful {
            fs::lchown(path, meta.uid, meta.gid)?;
        }
        for (name, value) in &meta.xattrs {
            if self.mode == Mode::Rootful || name.starts_with("user.") {
                fs::lsetxattr(path, name, value).map_err(|e| {
                    io::Error::new(e.kind(), format!("xattr {name} on {path:?}: {e}"))
                })?;
            }
        }
        // After chown, which clears setuid and setgid.
        if !symlink {
            fs::chmod(path, meta.mode)?;
        }
        fs::set_mtime_nofollow(path, meta.mtime.0, meta.mtime.1)
    }
}

/// `1700000000.123456789` (pax `mtime`).
fn parse_pax_time(v: &str) -> Option<(i64, u32)> {
    let (secs, frac) = v.split_once('.').unwrap_or((v, ""));
    let secs = secs.parse().ok()?;
    let digits: String = frac.chars().take(9).collect();
    let nanos = if digits.is_empty() {
        0
    } else {
        digits.parse::<u32>().ok()? * 10u32.pow(9 - digits.len() as u32)
    };
    Some((secs, nanos))
}

/// Whether `path` is an overlayfs whiteout (character device 0:0).
pub fn is_whiteout(path: &Path) -> io::Result<bool> {
    let m = fs::symlink_metadata(path)?;
    Ok(m.file_type().is_char_device() && m.rdev() == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_paths() {
        assert_eq!(clean(b"./a/./b/").unwrap(), Path::new("a/b"));
        assert_eq!(clean(b"/etc/passwd").unwrap(), Path::new("etc/passwd"));
        assert_eq!(clean(b"./").unwrap(), Path::new(""));
        assert!(clean(b"a/../../b").is_err());
        assert!(clean(b"../x").is_err());
    }

    #[test]
    fn pax_times() {
        assert_eq!(parse_pax_time("17"), Some((17, 0)));
        assert_eq!(parse_pax_time("17.5"), Some((17, 500_000_000)));
        assert_eq!(parse_pax_time("17.0000000019"), Some((17, 1)));
        assert_eq!(parse_pax_time("x"), None);
    }

    #[test]
    fn decompresses_multi_frame_zstd_and_multi_member_gzip() {
        use std::io::Write;
        let mut z = ruzstd::encoding::compress_to_vec(
            &b"hello "[..],
            ruzstd::encoding::CompressionLevel::Fastest,
        );
        // A skippable frame between two data frames.
        z.extend([0x50, 0x2a, 0x4d, 0x18, 3, 0, 0, 0, 9, 9, 9]);
        z.extend(ruzstd::encoding::compress_to_vec(
            &b"world"[..],
            ruzstd::encoding::CompressionLevel::Fastest,
        ));
        let mut out = String::new();
        decompress(&z[..])
            .unwrap()
            .read_to_string(&mut out)
            .unwrap();
        assert_eq!(out, "hello world");

        let mut g = Vec::new();
        for part in [&b"ab"[..], b"cd"] {
            let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            enc.write_all(part).unwrap();
            g.extend(enc.finish().unwrap());
        }
        let mut out = String::new();
        decompress(&g[..])
            .unwrap()
            .read_to_string(&mut out)
            .unwrap();
        assert_eq!(out, "abcd");

        let mut out = String::new();
        decompress(&b"plain"[..])
            .unwrap()
            .read_to_string(&mut out)
            .unwrap();
        assert_eq!(out, "plain");
    }
}
