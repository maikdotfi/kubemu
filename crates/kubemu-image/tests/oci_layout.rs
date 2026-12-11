//! The store end to end on OCI-layout fixtures built here: tars written with
//! the `tar` crate, compressed three ways, in a multi-arch index.
//!
//! Tests marked `needs root` and `network` are run by CI's `privileged` job
//! (`sudo -E`, ADR 0004): `cargo test -p kubemu-image -- --include-ignored`.

use std::io::{Read, Write};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use kubemu_env_real::fs;
use kubemu_image::{
    Credentials, Digest, Error, ImageStore, Mode, OciLayout, OverlayStore, Platform, PullPolicy,
    Reference, Registry, Source, archive, layer,
};
use serde_json::json;

/// A fresh directory under the system temp dir, not `target/`: layers need a
/// filesystem that allows whiteouts (0:0 character devices), which rules out
/// overlayfs, and a workspace is often on overlayfs (containers, orbs).
fn scratch(name: &str) -> PathBuf {
    let who = if kubemu_env_real::process::is_root() {
        "root"
    } else {
        "user"
    };
    let dir = fs::temp_dir().join(format!("kubemu-image-test-{name}-{who}"));
    make_writable(&dir);
    match fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => panic!("{}: {e}", dir.display()),
        _ => {}
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Layers hold read-only directories, which a non-root user cannot empty.
fn make_writable(p: &Path) {
    let Ok(m) = fs::symlink_metadata(p) else {
        return;
    };
    if m.is_dir() {
        fs::chmod(p, 0o755).unwrap();
        for name in fs::read_dir_names(p).unwrap() {
            make_writable(&p.join(name));
        }
    }
}

fn exists(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok()
}

fn is_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
}

fn env() -> kubemu_env::Env {
    kubemu_env_real::real_env(None).0
}

// ---------------------------------------------------------------- fixtures

struct Tar(tar::Builder<Vec<u8>>);

impl Tar {
    fn new() -> Self {
        Self(tar::Builder::new(Vec::new()))
    }

    fn header(path: &str, kind: tar::EntryType, mode: u32) -> tar::Header {
        let mut h = tar::Header::new_gnu();
        // Raw bytes: the builder refuses the `..` paths hostile layers carry.
        h.as_old_mut().name[..path.len()].copy_from_slice(path.as_bytes());
        h.set_entry_type(kind);
        h.set_mode(mode);
        h.set_uid(1000);
        h.set_gid(1001);
        h.set_mtime(1_600_000_000);
        h.set_size(0);
        h
    }

    fn append(&mut self, mut h: tar::Header, data: &[u8]) -> &mut Self {
        h.set_size(data.len() as u64);
        h.set_cksum();
        self.0.append(&h, data).unwrap();
        self
    }

    fn dir(&mut self, path: &str, mode: u32) -> &mut Self {
        self.append(Self::header(path, tar::EntryType::Directory, mode), b"")
    }

    fn file(&mut self, path: &str, data: &[u8], mode: u32) -> &mut Self {
        self.append(Self::header(path, tar::EntryType::Regular, mode), data)
    }

    fn link(&mut self, kind: tar::EntryType, path: &str, target: &str) -> &mut Self {
        let mut h = Self::header(path, kind, 0o777);
        h.set_link_name_literal(target).unwrap();
        self.append(h, b"")
    }

    fn device(&mut self, kind: tar::EntryType, path: &str, major: u32, minor: u32) -> &mut Self {
        let mut h = Self::header(path, kind, 0o666);
        h.set_device_major(major).unwrap();
        h.set_device_minor(minor).unwrap();
        self.append(h, b"")
    }

    /// A pax extended header applying to the next entry.
    fn pax(&mut self, records: &[(&str, &[u8])]) -> &mut Self {
        let mut data = Vec::new();
        for (k, v) in records {
            let body_len = k.len() + v.len() + 3; // ' ', '=', '\n'
            let mut len = body_len + 1;
            while len != body_len + len.to_string().len() {
                len = body_len + len.to_string().len();
            }
            data.extend(format!("{len} {k}=").as_bytes());
            data.extend(*v);
            data.push(b'\n');
        }
        self.append(
            Self::header("PaxHeaders/x", tar::EntryType::XHeader, 0o644),
            &data,
        )
    }

    fn finish(&mut self) -> Vec<u8> {
        std::mem::replace(&mut self.0, tar::Builder::new(Vec::new()))
            .into_inner()
            .unwrap()
    }
}

#[derive(Clone, Copy)]
enum Compression {
    None,
    Gzip,
    Zstd,
}

fn compress(tar: &[u8], c: Compression) -> (Vec<u8>, &'static str) {
    match c {
        Compression::None => (tar.to_vec(), "application/vnd.oci.image.layer.v1.tar"),
        Compression::Gzip => {
            let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
            e.write_all(tar).unwrap();
            (
                e.finish().unwrap(),
                "application/vnd.oci.image.layer.v1.tar+gzip",
            )
        }
        Compression::Zstd => (
            ruzstd::encoding::compress_to_vec(tar, ruzstd::encoding::CompressionLevel::Fastest),
            "application/vnd.oci.image.layer.v1.tar+zstd",
        ),
    }
}

struct Layout {
    root: PathBuf,
    /// (platform, manifest descriptor) entries of the image index.
    entries: Vec<serde_json::Value>,
}

impl Layout {
    fn new(root: PathBuf) -> Self {
        fs::write(
            &root.join("oci-layout"),
            br#"{"imageLayoutVersion":"1.0.0"}"#,
        )
        .unwrap();
        fs::create_dir_all(&root.join("blobs/sha256")).unwrap();
        Self {
            root,
            entries: Vec::new(),
        }
    }

    fn blob(&self, bytes: &[u8]) -> Digest {
        let d = Digest::of(bytes);
        fs::write(&self.root.join("blobs/sha256").join(d.hex()), bytes).unwrap();
        d
    }

    /// Adds an image for `platform` (`os/arch`); `config_diff_ids` overrides
    /// the config's diff_ids. Returns the manifest digest.
    fn image(
        &mut self,
        platform: &str,
        layers: &[(Vec<u8>, Compression)],
        config_diff_ids: Option<Vec<String>>,
    ) -> Digest {
        let mut descs = Vec::new();
        let mut diff_ids = Vec::new();
        for (tar, c) in layers {
            let (blob, media_type) = compress(tar, *c);
            let d = self.blob(&blob);
            descs.push(
                json!({"mediaType": media_type, "digest": d.to_string(), "size": blob.len()}),
            );
            diff_ids.push(Digest::of(tar).to_string());
        }
        let (os, arch) = platform.split_once('/').unwrap();
        let config = json!({
            "os": os, "architecture": arch,
            "config": {"Entrypoint": ["/bin/sh"], "Env": ["PATH=/bin"], "User": "1000"},
            "rootfs": {"type": "layers", "diff_ids": config_diff_ids.unwrap_or(diff_ids)},
        })
        .to_string();
        let cd = self.blob(config.as_bytes());
        let manifest = json!({
            "schemaVersion": 2,
            "mediaType": "application/vnd.oci.image.manifest.v1+json",
            "config": {"mediaType": "application/vnd.oci.image.config.v1+json", "digest": cd.to_string(), "size": config.len()},
            "layers": descs,
        })
        .to_string();
        let md = self.blob(manifest.as_bytes());
        self.entries.push(json!({
            "mediaType": "application/vnd.oci.image.manifest.v1+json",
            "digest": md.to_string(), "size": manifest.len(),
            "platform": {"os": os, "architecture": arch},
        }));
        md
    }

    /// Writes the multi-arch index under `tag`. Returns the index digest.
    fn tag(&self, tag: &str) -> Digest {
        let index = json!({
            "schemaVersion": 2,
            "mediaType": "application/vnd.oci.image.index.v1+json",
            "manifests": self.entries,
        })
        .to_string();
        let d = self.blob(index.as_bytes());
        let top = json!({
            "schemaVersion": 2,
            "manifests": [{
                "mediaType": "application/vnd.oci.image.index.v1+json",
                "digest": d.to_string(), "size": index.len(),
                "annotations": {"org.opencontainers.image.ref.name": tag},
            }],
        });
        fs::write(&self.root.join("index.json"), top.to_string().as_bytes()).unwrap();
        d
    }
}

/// Counts what the store asks its source for.
#[derive(Clone, Default)]
struct Counts {
    manifests: Arc<AtomicUsize>,
    blobs: Arc<AtomicUsize>,
}

struct Counting(OciLayout, Counts);

impl Source for Counting {
    fn manifest(
        &self,
        i: &Reference,
        r: &str,
        c: Option<&Credentials>,
    ) -> Result<kubemu_image::source::Fetched, String> {
        self.1.manifests.fetch_add(1, Ordering::SeqCst);
        self.0.manifest(i, r, c)
    }
    fn blob(
        &self,
        i: &Reference,
        d: &Digest,
        c: Option<&Credentials>,
    ) -> Result<Box<dyn Read + Send>, String> {
        self.1.blobs.fetch_add(1, Ordering::SeqCst);
        self.0.blob(i, d, c)
    }
}

fn open_store(
    root: &Path,
    layout: &Path,
    mode: Mode,
    platform: Platform,
) -> (OverlayStore, Counts) {
    let counts = Counts::default();
    let source = Counting(OciLayout::open(layout).unwrap(), counts.clone());
    let store = OverlayStore::open(root, mode, platform, env(), Box::new(source)).unwrap();
    (store, counts)
}

fn amd64() -> Platform {
    Platform::new("linux", "amd64", None)
}

/// Base layer: a small filesystem.
fn base_layer() -> Vec<u8> {
    Tar::new()
        .dir("./", 0o755)
        .dir("bin/", 0o755)
        .file("bin/sh", b"#!shell", 0o755)
        .link(tar::EntryType::Symlink, "bin/ash", "sh")
        .link(tar::EntryType::Link, "bin/sh2", "bin/sh")
        .dir("etc/", 0o755)
        .file("etc/passwd", b"root:x:0:0", 0o644)
        .file("etc/gone", b"deleted above", 0o644)
        .dir("opq/", 0o755)
        .file("opq/old", b"hidden by the opaque dir above", 0o644)
        .finish()
}

/// Upper layer: whiteouts, an opaque dir, metadata.
fn upper_layer() -> Vec<u8> {
    Tar::new()
        .file("etc/.wh.gone", b"", 0o644)
        .file("opq/.wh..wh..opq", b"", 0o644)
        .file("opq/new", b"fresh", 0o644)
        // Parent directory comes after its child, as some tools write them.
        .file("ro/inside", b"x", 0o644)
        .dir("ro/", 0o555)
        .file("bin/su", b"setuid", 0o4755)
        .pax(&[
            ("SCHILY.xattr.user.kubemu", b"hello"),
            ("mtime", b"1700000000.5"),
        ])
        .file("etc/passwd", b"root:x:0:0\nuser:x:1000:1000", 0o600)
        .device(tar::EntryType::Fifo, "run/fifo", 0, 0)
        .device(tar::EntryType::Char, "dev/null", 1, 3)
        .file(".wh..wh.plnk", b"", 0o644)
        .finish()
}

fn other_arch_layer() -> Vec<u8> {
    Tar::new().file("arch", b"arm64", 0o644).finish()
}

/// A layout tagged `v1` with a linux/arm64 and a linux/amd64 image.
fn fixture(dir: &Path) -> (Layout, Digest, Digest) {
    let mut l = Layout::new(dir.join("layout"));
    l.image(
        "linux/arm64",
        &[(other_arch_layer(), Compression::Gzip)],
        None,
    );
    let manifest = l.image(
        "linux/amd64",
        &[
            (base_layer(), Compression::Gzip),
            (upper_layer(), Compression::Zstd),
        ],
        None,
    );
    let index = l.tag("v1");
    (l, index, manifest)
}

fn layer_dir(store: &Path, tar: &[u8]) -> PathBuf {
    store.join("layers/sha256").join(Digest::of(tar).hex())
}

fn xattr(p: &Path, name: &str) -> Option<Vec<u8>> {
    fs::lgetxattr(p, name).unwrap()
}

// ------------------------------------------------------------------- tests

#[test]
fn pulls_the_host_image_from_a_multi_arch_index() {
    let dir = scratch("pull");
    let (l, index, manifest) = fixture(&dir);
    let root = dir.join("store");
    let (store, _) = open_store(&root, &l.root, Mode::Unprivileged, amd64());
    let image = store
        .ensure("example.com/app:v1", PullPolicy::IfNotPresent, None)
        .unwrap();

    assert_eq!(image.repo_digest, index);
    assert_eq!(image.manifest_digest, manifest);
    assert_eq!(image.config.entrypoint, ["/bin/sh"]);
    assert_eq!(image.config.user.as_deref(), Some("1000"));
    let (base, upper) = (
        layer_dir(&root, &base_layer()),
        layer_dir(&root, &upper_layer()),
    );
    // The arm64 layer was never fetched.
    assert!(!exists(&layer_dir(&root, &other_arch_layer())));

    // Base layer: links, contents, modes, mtimes.
    let sh = fs::symlink_metadata(&base.join("bin/sh")).unwrap();
    assert_eq!(sh.mode() & 0o7777, 0o755);
    assert_eq!(sh.mtime(), 1_600_000_000);
    assert_eq!(
        sh.ino(),
        fs::symlink_metadata(&base.join("bin/sh2")).unwrap().ino(),
        "hard link"
    );
    assert_eq!(sh.nlink(), 2);
    assert_eq!(
        fs::read_link(&base.join("bin/ash")).unwrap(),
        Path::new("sh")
    );
    assert_eq!(fs::read(&base.join("etc/gone")).unwrap(), b"deleted above");
    assert_eq!(fs::symlink_metadata(&base).unwrap().mode() & 0o7777, 0o755);

    // Upper layer: overlayfs form.
    assert!(
        layer::is_whiteout(&upper.join("etc/gone")).unwrap(),
        "whiteout is a 0:0 char device"
    );
    assert!(!exists(&upper.join(".wh..wh.plnk")) && !exists(&upper.join("etc/.wh.gone")));
    assert_eq!(
        xattr(&upper.join("opq"), "user.overlay.opaque").as_deref(),
        Some(&b"y"[..])
    );
    assert!(!exists(&upper.join("opq/.wh..wh..opq")));
    assert_eq!(xattr(&base.join("opq"), "user.overlay.opaque"), None);
    let passwd = fs::symlink_metadata(&upper.join("etc/passwd")).unwrap();
    assert_eq!(
        (passwd.mode() & 0o7777, passwd.mtime(), passwd.mtime_nsec()),
        (0o600, 1_700_000_000, 500_000_000)
    );
    assert_eq!(
        xattr(&upper.join("etc/passwd"), "user.kubemu").as_deref(),
        Some(&b"hello"[..])
    );
    assert_eq!(
        fs::symlink_metadata(&upper.join("bin/su")).unwrap().mode() & 0o7777,
        0o4755
    );
    assert_eq!(
        fs::symlink_metadata(&upper.join("ro")).unwrap().mode() & 0o7777,
        0o555
    );
    assert_eq!(fs::read(&upper.join("ro/inside")).unwrap(), b"x");
    assert!(
        fs::symlink_metadata(&upper.join("run/fifo"))
            .unwrap()
            .file_type()
            .is_fifo()
    );
    assert!(
        !exists(&upper.join("dev/null")),
        "no device nodes without root"
    );

    // The rootfs: topmost layer first, directories made, nothing mounted.
    let rootfs = store.rootfs(&image, &dir.join("pod/c1")).unwrap();
    assert_eq!(rootfs.lower, [upper.clone(), base.clone()]);
    assert!(is_dir(&rootfs.upper) && is_dir(&rootfs.work) && is_dir(&rootfs.target));
    assert_eq!(
        rootfs.overlay_options(),
        format!(
            "lowerdir={}:{},upperdir={},workdir={},userxattr",
            upper.display(),
            base.display(),
            rootfs.upper.display(),
            rootfs.work.display()
        )
    );
    store.remove_rootfs(&dir.join("pod/c1")).unwrap();
    assert!(!exists(&dir.join("pod/c1")));

    // Nothing left in progress.
    assert!(fs::read_dir_names(&root.join("tmp")).unwrap().is_empty());
    let version = String::from_utf8(fs::read(&root.join("version")).unwrap()).unwrap();
    assert_eq!(version, r#"{"layerMode":"unprivileged","version":1}"#);
}

#[test]
fn pull_policies() {
    let dir = scratch("policy");
    let (l, _, _) = fixture(&dir);
    let root = dir.join("store");
    let (store, counts) = open_store(&root, &l.root, Mode::Unprivileged, amd64());

    let never = store.ensure("example.com/app:v1", PullPolicy::Never, None);
    assert!(matches!(never, Err(Error::NotPresent(_))), "{never:?}");
    let first = store
        .ensure("example.com/app:v1", PullPolicy::IfNotPresent, None)
        .unwrap();
    // Index, manifest; config and two layers.
    assert_eq!(
        (
            counts.manifests.load(Ordering::SeqCst),
            counts.blobs.load(Ordering::SeqCst)
        ),
        (2, 3)
    );

    // Present: no fetches, from this store or a second process's.
    let (again, counts2) = open_store(&root, &l.root, Mode::Unprivileged, amd64());
    assert_eq!(
        again
            .ensure("example.com/app:v1", PullPolicy::IfNotPresent, None)
            .unwrap(),
        first
    );
    assert_eq!(
        again
            .ensure("example.com/app:v1", PullPolicy::Never, None)
            .unwrap(),
        first
    );
    assert_eq!(counts2.manifests.load(Ordering::SeqCst), 0);
    // Always re-resolves the manifests but reuses stored blobs and layers.
    assert_eq!(
        again
            .ensure("example.com/app:v1", PullPolicy::Always, None)
            .unwrap(),
        first
    );
    assert_eq!(
        (
            counts2.manifests.load(Ordering::SeqCst),
            counts2.blobs.load(Ordering::SeqCst)
        ),
        (2, 0)
    );

    // A digest reference resolves without the tag.
    let by_digest = format!("example.com/app@{}", first.repo_digest);
    assert_eq!(
        store
            .ensure(&by_digest, PullPolicy::IfNotPresent, None)
            .unwrap()
            .manifest_digest,
        first.manifest_digest
    );

    // Other references are independent.
    assert!(matches!(
        store.ensure("example.com/app:v2", PullPolicy::Never, None),
        Err(Error::NotPresent(_))
    ));
    assert!(matches!(
        store.ensure("Bad Ref", PullPolicy::Always, None),
        Err(Error::InvalidReference(_))
    ));
}

#[test]
fn selects_another_platform() {
    let dir = scratch("platform");
    let (l, _, _) = fixture(&dir);
    let root = dir.join("store");
    let (store, _) = open_store(
        &root,
        &l.root,
        Mode::Unprivileged,
        Platform::new("linux", "aarch64", None),
    );
    let image = store
        .ensure("example.com/app:v1", PullPolicy::Always, None)
        .unwrap();
    assert_eq!(
        fs::read(&layer_dir(&root, &other_arch_layer()).join("arch")).unwrap(),
        b"arm64"
    );
    assert_eq!(image.config.architecture, "arm64");
    let (store, _) = open_store(
        &dir.join("s390x"),
        &l.root,
        Mode::Unprivileged,
        Platform::new("linux", "s390x", None),
    );
    let err = store
        .ensure("example.com/app:v1", PullPolicy::Always, None)
        .unwrap_err();
    assert!(
        err.to_string()
            .contains("no manifest for platform linux/s390x"),
        "{err}"
    );
}

#[test]
fn a_layer_used_twice_is_mounted_once_at_its_topmost_place() {
    let dir = scratch("dup");
    let mut l = Layout::new(dir.join("layout"));
    let a = Tar::new().file("a", b"1", 0o644).finish();
    let b = Tar::new().file("b", b"2", 0o644).finish();
    l.image(
        "linux/amd64",
        &[
            (a.clone(), Compression::None),
            (b.clone(), Compression::Gzip),
            (a.clone(), Compression::Zstd),
        ],
        None,
    );
    l.tag("v1");
    let root = dir.join("store");
    let (store, _) = open_store(&root, &l.root, Mode::Unprivileged, amd64());
    let image = store
        .ensure("x.io/dup:v1", PullPolicy::Always, None)
        .unwrap();
    let rootfs = store.rootfs(&image, &dir.join("c")).unwrap();
    assert_eq!(rootfs.lower, [layer_dir(&root, &a), layer_dir(&root, &b)]);
}

#[test]
fn rejects_corrupt_blobs_and_wrong_diff_ids_without_leaving_files() {
    let dir = scratch("corrupt");
    let mut l = Layout::new(dir.join("layout"));
    let good = Tar::new().file("f", b"data", 0o644).finish();
    l.image(
        "linux/amd64",
        &[(good.clone(), Compression::Gzip)],
        Some(vec![Digest::of(b"other").to_string()]),
    );
    l.tag("bad-diffid");
    let root = dir.join("store");
    let (store, _) = open_store(&root, &l.root, Mode::Unprivileged, amd64());
    let err = store
        .ensure("x.io/a:bad-diffid", PullPolicy::Always, None)
        .unwrap_err();
    assert!(err.to_string().contains("but the config says"), "{err}");

    // Layers pulled together each report their own error.
    let other = Tar::new().file("g", b"more", 0o644).finish();
    let mut l = Layout::new(dir.join("layout3"));
    l.image(
        "linux/amd64",
        &[
            (good.clone(), Compression::None),
            (other.clone(), Compression::None),
        ],
        Some(vec![
            Digest::of(b"x").to_string(),
            Digest::of(b"y").to_string(),
        ]),
    );
    l.tag("two-bad");
    let (store, _) = open_store(&root, &l.root, Mode::Unprivileged, amd64());
    let err = store
        .ensure("x.io/a:two-bad", PullPolicy::Always, None)
        .unwrap_err()
        .to_string();
    for t in [&good, &other] {
        assert!(err.contains(&format!("layer {}", Digest::of(t))), "{err}");
    }

    // A blob whose bytes do not match its digest.
    let mut l = Layout::new(dir.join("layout2"));
    l.image("linux/amd64", &[(good.clone(), Compression::None)], None);
    l.tag("v1");
    let path = l.root.join("blobs/sha256").join(Digest::of(&good).hex());
    fs::write(&path, b"tampered").unwrap();
    let (store, _) = open_store(&root, &l.root, Mode::Unprivileged, amd64());
    let err = store
        .ensure("x.io/a:v1", PullPolicy::Always, None)
        .unwrap_err();
    assert!(
        matches!(err, Error::Pull(_)) && err.to_string().contains("arrived as"),
        "{err}"
    );

    assert!(fs::read_dir_names(&root.join("tmp")).unwrap().is_empty());
    assert!(
        fs::read_dir_names(&root.join("layers/sha256"))
            .unwrap()
            .is_empty()
    );
    assert!(!exists(
        &root.join("blobs/sha256").join(Digest::of(&good).hex())
    ));
}

#[test]
fn layers_cannot_write_outside_their_directory() {
    let dir = scratch("escape");
    let outside = dir.join("outside");
    fs::create_dir_all(&outside).unwrap();
    let cases = [
        Tar::new().file("../escaped", b"x", 0o644).finish(),
        Tar::new()
            .link(tar::EntryType::Symlink, "evil", outside.to_str().unwrap())
            .file("evil/escaped", b"x", 0o644)
            .finish(),
        Tar::new()
            .link(tar::EntryType::Symlink, "evil", "..")
            .file("evil/escaped", b"x", 0o644)
            .finish(),
        Tar::new()
            .link(tar::EntryType::Link, "hl", "../outside/x")
            .finish(),
    ];
    for (i, tar) in cases.iter().enumerate() {
        let dest = dir.join(format!("dest{i}"));
        fs::create_dir_all(&dest).unwrap();
        let err = layer::extract(&tar[..], &dest, Mode::Unprivileged).unwrap_err();
        assert!(
            err.to_string().contains("leaves the layer")
                || err.to_string().contains("not a directory"),
            "case {i}: {err}"
        );
    }
    assert!(fs::read_dir_names(&outside).unwrap().is_empty());
    assert!(!exists(&dir.join("escaped")));
}

#[test]
fn a_later_entry_replaces_an_earlier_one() {
    let dir = scratch("replace");
    let tar = Tar::new()
        .dir("x/", 0o755)
        .file("x/child", b"1", 0o644)
        .file("x", b"now a file", 0o644)
        .file("y", b"file", 0o644)
        .dir("y/", 0o700)
        .finish();
    let x = layer::extract(&tar[..], &dir, Mode::Unprivileged).unwrap();
    assert_eq!(x.diff_id, Digest::of(&tar));
    assert_eq!(fs::read(&dir.join("x")).unwrap(), b"now a file");
    assert!(fs::symlink_metadata(&dir.join("y")).unwrap().is_dir());
}

#[test]
fn the_store_keeps_its_layer_mode() {
    let dir = scratch("mode");
    let (l, _, _) = fixture(&dir);
    let root = dir.join("store");
    open_store(&root, &l.root, Mode::Unprivileged, amd64());
    let err = OverlayStore::open(
        &root,
        Mode::Rootful,
        amd64(),
        env(),
        Box::new(OciLayout::open(&l.root).unwrap()),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("holds \"unprivileged\" layers"),
        "{err}"
    );
    fs::write(
        &root.join("version"),
        br#"{"version":2,"layerMode":"unprivileged"}"#,
    )
    .unwrap();
    let err = OverlayStore::open(
        &root,
        Mode::Unprivileged,
        amd64(),
        env(),
        Box::new(OciLayout::open(&l.root).unwrap()),
    )
    .unwrap_err();
    assert!(err.to_string().contains("not supported"), "{err}");
}

#[test]
#[ignore = "needs root (ADR 0004); CI's privileged job runs it with sudo"]
fn rootful_extraction_keeps_ownership_devices_and_trusted_xattrs() {
    assert!(kubemu_env_real::process::is_root(), "run as root: sudo -E");
    let dir = scratch("rootful");
    let (l, _, _) = fixture(&dir);
    let root = dir.join("store");
    let (store, _) = open_store(&root, &l.root, Mode::Rootful, amd64());
    let image = store
        .ensure("example.com/app:v1", PullPolicy::Always, None)
        .unwrap();
    let (base, upper) = (
        layer_dir(&root, &base_layer()),
        layer_dir(&root, &upper_layer()),
    );

    let sh = fs::symlink_metadata(&base.join("bin/sh")).unwrap();
    assert_eq!((sh.uid(), sh.gid()), (1000, 1001));
    let ash = fs::symlink_metadata(&base.join("bin/ash")).unwrap();
    assert_eq!((ash.uid(), ash.gid()), (1000, 1001), "lchown, not chown");
    let root_dir = fs::symlink_metadata(&base).unwrap();
    assert_eq!(
        (root_dir.uid(), root_dir.gid()),
        (1000, 1001),
        "the ./ entry"
    );
    // setuid survives the chown that would clear it.
    let su = fs::symlink_metadata(&upper.join("bin/su")).unwrap();
    assert_eq!((su.mode() & 0o7777, su.uid()), (0o4755, 1000));
    let null = fs::symlink_metadata(&upper.join("dev/null")).unwrap();
    assert!(null.file_type().is_char_device());
    assert_eq!(null.rdev(), (1 << 8) | 3);
    assert!(layer::is_whiteout(&upper.join("etc/gone")).unwrap());
    let gone = fs::symlink_metadata(&upper.join("etc/gone")).unwrap();
    assert_eq!(
        (gone.uid(), gone.mode() & 0o7777),
        (0, 0),
        "whiteouts are root's, mode 0"
    );
    assert_eq!(
        xattr(&upper.join("opq"), "trusted.overlay.opaque").as_deref(),
        Some(&b"y"[..])
    );
    assert_eq!(xattr(&upper.join("opq"), "user.overlay.opaque"), None);
    assert_eq!(
        xattr(&upper.join("etc/passwd"), "user.kubemu").as_deref(),
        Some(&b"hello"[..])
    );
    assert!(!store.rootfs(&image, &dir.join("c")).unwrap().userxattr);

    // trusted.* xattrs from the tar, which only root may set.
    let tar = Tar::new()
        .pax(&[("SCHILY.xattr.trusted.kubemu", b"t")])
        .file("f", b"", 0o644)
        .device(tar::EntryType::Block, "blk", 7, 0)
        .finish();
    let dest = dir.join("x");
    fs::create_dir_all(&dest).unwrap();
    layer::extract(&tar[..], &dest, Mode::Rootful).unwrap();
    assert_eq!(
        xattr(&dest.join("f"), "trusted.kubemu").as_deref(),
        Some(&b"t"[..])
    );
    assert!(
        fs::symlink_metadata(&dest.join("blk"))
            .unwrap()
            .file_type()
            .is_block_device()
    );
}

#[test]
#[ignore = "network: pulls from registry.k8s.io and ghcr.io; CI's privileged job runs it"]
fn pulls_from_real_registries() {
    let dir = scratch("registry");
    let mode = if kubemu_env_real::process::is_root() {
        Mode::Rootful
    } else {
        Mode::Unprivileged
    };
    let store = OverlayStore::open(
        dir.join("store"),
        mode,
        Platform::host(),
        env(),
        Box::new(Registry::new()),
    )
    .unwrap();

    // Anonymous, redirected to Artifact Registry, a Docker manifest list.
    let pause = store
        .ensure("registry.k8s.io/pause:3.10", PullPolicy::Always, None)
        .unwrap();
    assert_eq!(pause.config.entrypoint, ["/pause"]);
    let rootfs = store.rootfs(&pause, &dir.join("pause")).unwrap();
    assert!(
        rootfs.lower.iter().any(|l| exists(&l.join("pause"))),
        "{rootfs:?}"
    );

    // Anonymous bearer token (ghcr.io), pinned by digest.
    let busybox = "ghcr.io/containerd/busybox:1.36";
    let image = store
        .ensure(busybox, PullPolicy::IfNotPresent, None)
        .unwrap();
    let pinned = format!("ghcr.io/containerd/busybox@{}", image.repo_digest);
    let again = store.ensure(&pinned, PullPolicy::Always, None).unwrap();
    assert_eq!(again.manifest_digest, image.manifest_digest);
    let rootfs = store.rootfs(&image, &dir.join("busybox")).unwrap();
    let has_busybox = rootfs.lower.iter().any(|l| exists(&l.join("bin/busybox")));
    assert!(has_busybox, "{rootfs:?}");

    // Unknown tags and repositories fail as pull errors.
    let err = store
        .ensure(
            "ghcr.io/containerd/busybox:no-such-tag",
            PullPolicy::Always,
            None,
        )
        .unwrap_err();
    assert!(matches!(err, Error::Pull(_)), "{err}");
}

// ------------------------------------------------- loading without a registry

/// A directory as a tar, as `tar -C dir -c .` writes it.
fn tar_dir(dir: &Path) -> Vec<u8> {
    let mut b = tar::Builder::new(Vec::new());
    b.append_dir_all(".", dir).unwrap();
    b.into_inner().unwrap()
}

fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    e.write_all(bytes).unwrap();
    e.finish().unwrap()
}

fn load(
    root: &Path,
    input: archive::Input,
    name: Option<&str>,
) -> Result<Vec<kubemu_image::Image>, Error> {
    archive::load(root, Mode::Unprivileged, &amd64(), &env(), input, name)
}

fn tmp_is_empty(root: &Path) -> bool {
    fs::read_dir_names(&root.join("tmp")).unwrap().is_empty()
}

#[test]
fn loads_oci_layouts_by_their_names_or_by_name() {
    let dir = scratch("load-oci");
    let root = dir.join("store");

    // buildx writes a bare tag, which names no repository.
    let (l, index, manifest) = fixture(&dir);
    let err = load(&root, archive::Input::Dir(l.root.clone()), None).unwrap_err();
    assert!(err.to_string().contains("--name"), "{err}");
    let images = load(
        &root,
        archive::Input::Dir(l.root.clone()),
        Some("example.com/app:dev"),
    )
    .unwrap();
    assert_eq!(images.len(), 1);
    assert_eq!(images[0].repo_digest, index);
    assert_eq!(images[0].manifest_digest, manifest);
    assert_eq!(images[0].image_id(), format!("example.com/app@{index}"));

    // A full reference in the layout, as a gzipped tar on "stdin"; the
    // pod's short name finds it.
    l.tag("app:v2");
    let tar = gzip(&tar_dir(&l.root));
    let images = load(
        &root,
        archive::Input::Tar(Box::new(std::io::Cursor::new(tar.clone()))),
        None,
    )
    .unwrap();
    assert_eq!(images[0].reference.to_string(), "docker.io/library/app:v2");
    assert!(tmp_is_empty(&root));

    // `ensure` finds both without asking the source.
    let empty = dir.join("empty");
    Layout::new(empty.clone());
    let (store, counts) = open_store(&root, &empty, Mode::Unprivileged, amd64());
    for (r, policy) in [
        ("example.com/app:dev", PullPolicy::Never),
        ("app:v2", PullPolicy::IfNotPresent),
    ] {
        let got = store.ensure(r, policy, None).unwrap();
        assert_eq!(
            (got.repo_digest, got.manifest_digest),
            (index.clone(), manifest.clone())
        );
    }
    assert_eq!(counts.manifests.load(Ordering::SeqCst), 0);
}

#[test]
fn loads_legacy_docker_archives_with_linked_layers() {
    let dir = scratch("load-docker");
    let root = dir.join("store");
    let (base, upper) = (base_layer(), upper_layer());
    let config = json!({
        "os": "linux", "architecture": "amd64",
        "config": {"Entrypoint": ["/bin/sh"]},
        "rootfs": {"type": "layers", "diff_ids": [
            Digest::of(&base).to_string(), Digest::of(&upper).to_string(),
        ]},
    })
    .to_string();
    let manifest = json!([{
        "Config": "cfg.json",
        "RepoTags": ["myapp:dev", "registry.local:5000/team/myapp:dev"],
        "Layers": ["l1/layer.tar", "l2/layer.tar"],
    }])
    .to_string();
    // Old `docker save` links a layer it already wrote: `../<id>/layer.tar`.
    let archive = Tar::new()
        .file("manifest.json", manifest.as_bytes(), 0o644)
        .file("cfg.json", config.as_bytes(), 0o644)
        .dir("l1/", 0o755)
        .file("l1/layer.tar", &base, 0o644)
        .dir("real/", 0o755)
        .file("real/upper.tar", &upper, 0o644)
        .dir("l2/", 0o755)
        .link(tar::EntryType::Symlink, "l2/layer.tar", "../real/upper.tar")
        .finish();

    let images = load(
        &root,
        archive::Input::Tar(Box::new(std::io::Cursor::new(archive.clone()))),
        None,
    )
    .unwrap();
    let refs: Vec<String> = images.iter().map(|i| i.reference.to_string()).collect();
    assert_eq!(
        refs,
        [
            "docker.io/library/myapp:dev",
            "registry.local:5000/team/myapp:dev"
        ]
    );
    assert_eq!(images[0].config_digest, Digest::of(config.as_bytes()));
    assert_eq!(images[0].repo_digest, images[1].repo_digest);
    assert!(tmp_is_empty(&root));

    let empty = dir.join("empty");
    Layout::new(empty.clone());
    let (store, _) = open_store(&root, &empty, Mode::Unprivileged, amd64());
    let img = store.ensure("myapp:dev", PullPolicy::Never, None).unwrap();
    let rootfs = store.rootfs(&img, &dir.join("ctr")).unwrap();
    assert_eq!(
        rootfs.lower,
        [layer_dir(&root, &upper), layer_dir(&root, &base)]
    );
    assert!(exists(&layer_dir(&root, &base).join("bin/sh")));
    assert!(exists(&layer_dir(&root, &upper).join("opq/new")));
}

#[test]
fn refuses_archives_that_reach_outside_themselves() {
    let dir = scratch("load-hostile");
    let root = dir.join("store");
    let escape = Tar::new()
        .file("manifest.json", b"[]", 0o644)
        .file("../../evil", b"x", 0o644)
        .finish();
    let err = load(
        &root,
        archive::Input::Tar(Box::new(std::io::Cursor::new(escape.clone()))),
        None,
    )
    .unwrap_err();
    assert!(err.to_string().contains("unsafe path"), "{err}");
    assert!(!exists(&root.join("evil")) && !exists(&dir.join("evil")));

    // A layer linked to a file outside the archive is not read.
    fs::write(&dir.join("secret.tar"), &base_layer()).unwrap();
    let manifest = json!([{"Config": "cfg.json", "RepoTags": ["x:1"], "Layers": ["l.tar"]}]);
    let linked = Tar::new()
        .file("manifest.json", manifest.to_string().as_bytes(), 0o644)
        .file("cfg.json", b"{}", 0o644)
        .link(tar::EntryType::Symlink, "l.tar", "../../../secret.tar")
        .finish();
    assert!(
        load(
            &root,
            archive::Input::Tar(Box::new(std::io::Cursor::new(linked.clone()))),
            None
        )
        .is_err()
    );
    assert!(tmp_is_empty(&root));

    let neither = Tar::new().file("hello", b"x", 0o644).finish();
    let err = load(
        &root,
        archive::Input::Tar(Box::new(std::io::Cursor::new(neither.clone()))),
        None,
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("neither an OCI image layout"),
        "{err}"
    );
}

/// Cancels its store's pulls once the blob `cancel_in` has started arriving.
struct CancelMidBlob {
    layout: OciLayout,
    cancel_in: Digest,
    flag: Arc<std::sync::OnceLock<Arc<std::sync::atomic::AtomicBool>>>,
}

struct CancelAfterFirstRead(Box<dyn Read + Send>, Arc<std::sync::atomic::AtomicBool>);

impl Read for CancelAfterFirstRead {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.0.read(buf)?;
        self.1.store(true, Ordering::SeqCst);
        Ok(n)
    }
}

impl Source for CancelMidBlob {
    fn manifest(
        &self,
        i: &Reference,
        r: &str,
        c: Option<&Credentials>,
    ) -> Result<kubemu_image::source::Fetched, String> {
        self.layout.manifest(i, r, c)
    }
    fn blob(
        &self,
        i: &Reference,
        d: &Digest,
        c: Option<&Credentials>,
    ) -> Result<Box<dyn Read + Send>, String> {
        let body = self.layout.blob(i, d, c)?;
        if *d != self.cancel_in {
            return Ok(body);
        }
        let flag = Arc::clone(self.flag.get().expect("set after opening"));
        Ok(Box::new(CancelAfterFirstRead(body, flag)))
    }
}

/// Issue #31: a shutdown abandons a download mid-blob instead of waiting
/// for it, leaving nothing behind, and a later pull still succeeds.
#[test]
fn a_cancelled_pull_stops_mid_blob_and_leaves_no_files() {
    let dir = scratch("cancel");
    let mut l = Layout::new(dir.join("layout"));
    // Uncompressed and large, so the blob takes many reads.
    let big = Tar::new().file("big", &vec![7u8; 1 << 20], 0o644).finish();
    // A second layer, in flight at the same time, stops too.
    let big2 = Tar::new().file("big2", &vec![8u8; 1 << 20], 0o644).finish();
    l.image(
        "linux/amd64",
        &[
            (big.clone(), Compression::None),
            (big2.clone(), Compression::None),
        ],
        None,
    );
    l.tag("v1");
    let root = dir.join("store");
    let flag = Arc::new(std::sync::OnceLock::new());
    let source = CancelMidBlob {
        layout: OciLayout::open(&l.root).unwrap(),
        cancel_in: Digest::of(&big),
        flag: Arc::clone(&flag),
    };
    let store =
        OverlayStore::open(&root, Mode::Unprivileged, amd64(), env(), Box::new(source)).unwrap();
    flag.set(store.cancel_flag()).unwrap();
    let err = store
        .ensure("x.io/a:v1", PullPolicy::Always, None)
        .unwrap_err();
    assert!(
        matches!(err, Error::Pull(_)) && err.to_string().contains("pull cancelled"),
        "{err}"
    );
    assert!(tmp_is_empty(&root));
    for t in [&big, &big2] {
        assert!(!exists(
            &root.join("blobs/sha256").join(Digest::of(t).hex())
        ));
        assert!(!exists(&layer_dir(&root, t)));
    }

    // Cancelling is the store's, not the cache's: a new store pulls.
    let (store, _) = open_store(&root, &l.root, Mode::Unprivileged, amd64());
    store.ensure("x.io/a:v1", PullPolicy::Always, None).unwrap();
    assert!(is_dir(&layer_dir(&root, &big)));
}

/// What [`Gated`]'s blob bodies saw.
#[derive(Default)]
struct GateState {
    started: usize,
    in_flight: usize,
    max_in_flight: usize,
    /// Layers whose first file was on disk before their blob ended.
    extracted_before_eof: usize,
}

#[derive(Default)]
struct Gate {
    state: std::sync::Mutex<GateState>,
    cv: std::sync::Condvar,
}

/// Serves blobs from a layout; each layer body holds its first read until
/// three layers have started (or 10 s pass), and at its end checks the
/// store's `tmp/` for the layer's file `f<i>`.
struct Gated {
    layout: OciLayout,
    gate: Arc<Gate>,
    store: PathBuf,
    /// Layer blob digest → the file name it holds.
    files: Vec<(Digest, String)>,
}

struct GatedBody {
    inner: Box<dyn Read + Send>,
    gate: Arc<Gate>,
    tmp: PathBuf,
    file: String,
    started: bool,
    ended: bool,
}

impl Read for GatedBody {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if !self.started {
            self.started = true;
            let mut s = self.gate.state.lock().unwrap();
            s.started += 1;
            s.in_flight += 1;
            s.max_in_flight = s.max_in_flight.max(s.in_flight);
            self.gate.cv.notify_all();
            let (s, _) = self
                .gate
                .cv
                .wait_timeout_while(s, std::time::Duration::from_secs(10), |s| s.started < 3)
                .unwrap();
            drop(s);
        }
        let n = self.inner.read(buf)?;
        if n == 0 && !self.ended {
            self.ended = true;
            let early = fs::read_dir_names(&self.tmp)
                .unwrap()
                .iter()
                .any(|d| exists(&self.tmp.join(d).join(&self.file)));
            let mut s = self.gate.state.lock().unwrap();
            s.in_flight -= 1;
            s.extracted_before_eof += usize::from(early);
        }
        Ok(n)
    }
}

impl Source for Gated {
    fn manifest(
        &self,
        i: &Reference,
        r: &str,
        c: Option<&Credentials>,
    ) -> Result<kubemu_image::source::Fetched, String> {
        self.layout.manifest(i, r, c)
    }
    fn blob(
        &self,
        i: &Reference,
        d: &Digest,
        c: Option<&Credentials>,
    ) -> Result<Box<dyn Read + Send>, String> {
        let body = self.layout.blob(i, d, c)?;
        let Some((_, file)) = self.files.iter().find(|(f, _)| f == d) else {
            return Ok(body);
        };
        Ok(Box::new(GatedBody {
            inner: body,
            gate: Arc::clone(&self.gate),
            tmp: self.store.join("tmp"),
            file: file.clone(),
            started: false,
            ended: false,
        }))
    }
}

/// Issue #64: a pull downloads up to three layers at once, and extracts
/// each while it downloads.
#[test]
fn pulls_three_layers_at_once_and_extracts_while_downloading() {
    let dir = scratch("parallel");
    let mut l = Layout::new(dir.join("layout"));
    // Uncompressed and larger than extraction's read buffer, so a layer's
    // first file is written long before its blob ends.
    let tars: Vec<(Vec<u8>, String)> = (0..4u8)
        .map(|i| {
            let name = format!("f{i}");
            let tar = Tar::new().file(&name, &vec![i; 1 << 20], 0o644).finish();
            (tar, name)
        })
        .collect();
    let layers: Vec<(Vec<u8>, Compression)> = tars
        .iter()
        .map(|(t, _)| (t.clone(), Compression::None))
        .collect();
    l.image("linux/amd64", &layers, None);
    l.tag("v1");
    let root = dir.join("store");
    let gate = Arc::new(Gate::default());
    let source = Gated {
        layout: OciLayout::open(&l.root).unwrap(),
        gate: Arc::clone(&gate),
        store: root.clone(),
        files: tars
            .iter()
            .map(|(t, n)| (Digest::of(t), n.clone()))
            .collect(),
    };
    let store =
        OverlayStore::open(&root, Mode::Unprivileged, amd64(), env(), Box::new(source)).unwrap();
    let image = store.ensure("x.io/a:v1", PullPolicy::Always, None).unwrap();
    let s = gate.state.lock().unwrap();
    assert_eq!(s.started, 4);
    assert_eq!(s.max_in_flight, 3, "layers at once");
    assert_eq!(
        s.extracted_before_eof, 4,
        "layers extracted while downloading"
    );
    drop(s);
    assert!(tmp_is_empty(&root));
    for (t, name) in &tars {
        assert!(exists(&layer_dir(&root, t).join(name)));
        assert!(exists(&root.join("blobs/sha256").join(Digest::of(t).hex())));
    }
    assert_eq!(store.lookup(&image.reference).unwrap(), Some(image));
}
