//! The content-addressed image store (shell, ADR 0005).
//!
//! ```text
//! <root>/version                 {"version":1,"layerMode":"rootful"}
//! <root>/blobs/sha256/<hex>      manifests, indexes, configs, compressed layers
//! <root>/layers/sha256/<diffid>/ extracted layer trees, overlayfs form
//! <root>/refs/<escaped ref>      {"repoDigest":..,"manifest":..} per reference
//! <root>/tmp/                    in-progress writes
//! ```
//!
//! Everything is written under `tmp/` and renamed into place, so a crash
//! leaves no partial entry and concurrent kubemu processes on one host only
//! race to an identical result. Nothing is deleted yet: the store only grows
//! until a prune command exists.

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use kubemu_env::Env;
use kubemu_env_real::fs;
use serde_json::{Value, json};

use crate::auth::Credentials;
use crate::digest::{Digest, HashingReader};
use crate::layer::{self, Mode};
use crate::manifest::{self, Descriptor, MAX_MANIFEST_BYTES, Parsed, Platform};
use crate::reference::Reference;
use crate::source::Source;
use crate::{Error, Image, ImageStore, PullPolicy, Rootfs};

/// Bumped when the layout changes; a later kubemu migrates or rebuilds.
pub const STORE_VERSION: u64 = 1;

/// Overlay's practical lower-layer limit (ADR 0005).
pub const MAX_LAYERS: usize = 500;

/// Layers one pull downloads at once, as containerd's
/// `max_concurrent_downloads` default.
pub const CONCURRENT_LAYERS: usize = 3;

/// Plain overlay over extracted layers (ADR 0005, option 1).
pub struct OverlayStore {
    root: PathBuf,
    mode: Mode,
    platform: Platform,
    env: Env,
    source: Box<dyn Source>,
    cancelled: Arc<AtomicBool>,
}

/// Fails every read once its store's pulls are cancelled.
struct Cancellable<'a, R>(R, &'a AtomicBool);

impl<R: Read> Read for Cancellable<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.1.load(Ordering::Relaxed) {
            return Err(io::Error::other("pull cancelled"));
        }
        self.0.read(buf)
    }
}

/// Copies everything read through it to `out`, counting it.
struct Tee<R, W> {
    inner: R,
    out: W,
    n: u64,
}

impl<R: Read, W: io::Write> Read for Tee<R, W> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.out.write_all(&buf[..n])?;
        self.n += n as u64;
        Ok(n)
    }
}

impl std::fmt::Debug for OverlayStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OverlayStore")
            .field("root", &self.root)
            .field("mode", &self.mode)
            .field("platform", &self.platform)
            .finish_non_exhaustive()
    }
}

fn store_err(what: impl std::fmt::Display, e: impl std::fmt::Display) -> Error {
    Error::Store(format!("{what}: {e}"))
}

impl OverlayStore {
    /// Opens or creates the store at `root`. `env.rng` names temporary
    /// files. A store keeps one layer mode for its lifetime: opening it in
    /// the other mode is an error, since its layers would be in the wrong
    /// form.
    pub fn open(
        root: impl Into<PathBuf>,
        mode: Mode,
        platform: Platform,
        env: Env,
        source: Box<dyn Source>,
    ) -> Result<Self, Error> {
        let store = Self {
            root: root.into(),
            mode,
            platform,
            env,
            source,
            cancelled: Arc::default(),
        };
        for d in ["blobs/sha256", "layers/sha256", "refs", "tmp"] {
            let p = store.root.join(d);
            fs::create_dir_all(&p).map_err(|e| store_err(p.display(), e))?;
        }
        let version = store.root.join("version");
        let want = json!({"version": STORE_VERSION, "layerMode": mode.name()});
        match fs::read(&version) {
            Ok(bytes) => {
                let have: Value =
                    serde_json::from_slice(&bytes).map_err(|e| store_err(version.display(), e))?;
                if have.get("version").and_then(Value::as_u64) != Some(STORE_VERSION) {
                    return Err(store_err(
                        version.display(),
                        format!("store version {have} is not supported (want {STORE_VERSION})"),
                    ));
                }
                if have.get("layerMode") != want.get("layerMode") {
                    return Err(store_err(
                        version.display(),
                        format!(
                            "store holds {} layers, not {}",
                            have["layerMode"],
                            mode.name()
                        ),
                    ));
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                store
                    .write_atomic(&version, want.to_string().as_bytes())
                    .map_err(|e| store_err(version.display(), e))?;
            }
            Err(e) => return Err(store_err(version.display(), e)),
        }
        Ok(store)
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Setting this flag abandons the store's pulls, in progress and later:
    /// downloads and extractions fail at their next read and remove their
    /// temporary files, so a shutdown need not wait for them.
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancelled)
    }

    /// A fresh empty directory under `tmp/`; the caller removes it.
    pub fn temp_dir(&self) -> Result<PathBuf, Error> {
        self.with_temp(|p| fs::create_dir(p, 0o700))
            .map(|(p, ())| p)
            .map_err(|e| store_err("tmp", e))
    }

    fn blob_path(&self, d: &Digest) -> PathBuf {
        self.root.join("blobs/sha256").join(d.hex())
    }

    fn layer_path(&self, diff_id: &Digest) -> PathBuf {
        self.root.join("layers/sha256").join(diff_id.hex())
    }

    fn ref_path(&self, r: &Reference) -> PathBuf {
        let name: String = r
            .to_string()
            .bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-' | b'_' => {
                    (b as char).to_string()
                }
                b => format!("%{b:02X}"),
            })
            .collect();
        self.root.join("refs").join(name)
    }

    /// A fresh name under `tmp/`, created by `create` (which must fail if
    /// the name exists, so concurrent processes never share one).
    fn with_temp<T>(
        &self,
        mut create: impl FnMut(&Path) -> io::Result<T>,
    ) -> io::Result<(PathBuf, T)> {
        for _ in 0..16 {
            let p = self
                .root
                .join("tmp")
                .join(format!("{:016x}", self.env.rng.next_u64()));
            match create(&p) {
                Ok(t) => return Ok((p, t)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other("no free temporary name"))
    }

    fn write_atomic(&self, dest: &Path, bytes: &[u8]) -> io::Result<()> {
        let (tmp, mut f) = self.with_temp(|p| fs::create_new(p, 0o644))?;
        let res = io::Write::write_all(&mut f, bytes).and_then(|()| fs::rename(&tmp, dest));
        if res.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        res
    }

    /// Stores `bytes` (already verified) under its digest.
    fn put_bytes(&self, d: &Digest, bytes: &[u8]) -> Result<(), Error> {
        let path = self.blob_path(d);
        if fs::symlink_metadata(&path).is_ok() {
            return Ok(());
        }
        self.write_atomic(&path, bytes).map_err(|e| store_err(d, e))
    }

    /// Downloads a blob unless present, checking its size and digest.
    fn ensure_blob(
        &self,
        image: &Reference,
        desc: &Descriptor,
        creds: Option<&Credentials>,
    ) -> Result<PathBuf, Error> {
        let path = self.blob_path(&desc.digest);
        if fs::symlink_metadata(&path).is_ok() {
            return Ok(path);
        }
        let body = self
            .source
            .blob(image, &desc.digest, creds)
            .map_err(|e| Error::Pull(format!("{image}: {e}")))?;
        let (tmp, mut f) = self
            .with_temp(|p| fs::create_new(p, 0o644))
            .map_err(|e| store_err("tmp", e))?;
        let res = (|| {
            let mut r = HashingReader::new(Cancellable(body, &self.cancelled).take(desc.size + 1));
            let n = io::copy(&mut r, &mut f)
                .map_err(|e| Error::Pull(format!("{image}: blob {}: {e}", desc.digest)))?;
            let got = r.finish().map_err(|e| store_err(&desc.digest, e))?;
            if n != desc.size || got != desc.digest {
                return Err(Error::Pull(format!(
                    "{image}: blob {} arrived as {got} ({n} bytes, want {})",
                    desc.digest, desc.size
                )));
            }
            fs::rename(&tmp, &path).map_err(|e| store_err(&desc.digest, e))
        })();
        if res.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        res.map(|()| path)
    }

    fn read_small(&self, path: &Path) -> Result<Vec<u8>, Error> {
        let f = fs::open(path).map_err(|e| store_err(path.display(), e))?;
        let mut buf = Vec::new();
        f.take(MAX_MANIFEST_BYTES + 1)
            .read_to_end(&mut buf)
            .map_err(|e| store_err(path.display(), e))?;
        if buf.len() as u64 > MAX_MANIFEST_BYTES {
            return Err(store_err(path.display(), "larger than a manifest may be"));
        }
        Ok(buf)
    }

    /// Extracts a layer unless its tree is already there: from its stored
    /// blob, or as it downloads, writing the blob on the way, so extraction
    /// ends when the download does. Blob and tree are renamed into place
    /// only once the blob's digest and the tree's diffID both match.
    fn ensure_layer(
        &self,
        image: &Reference,
        desc: &Descriptor,
        diff_id: &Digest,
        creds: Option<&Credentials>,
    ) -> Result<(), Error> {
        let dest = self.layer_path(diff_id);
        if fs::symlink_metadata(&dest).is_ok() {
            return Ok(());
        }
        let blob = self.blob_path(&desc.digest);
        let stored = fs::symlink_metadata(&blob).is_ok();
        let body = if stored {
            None
        } else {
            let body = self
                .source
                .blob(image, &desc.digest, creds)
                .map_err(|e| Error::Pull(format!("{image}: {e}")))?;
            Some(body)
        };
        let (tree, ()) = self
            .with_temp(|p| fs::create_dir(p, 0o755))
            .map_err(|e| store_err("tmp", e))?;
        let mut blob_tmp = None;
        let res = (|| {
            let unpacked = match body {
                None => {
                    let f = fs::open(&blob).map_err(|e| store_err(&desc.digest, e))?;
                    layer::extract(Cancellable(f, &self.cancelled), &tree, self.mode)
                }
                Some(body) => {
                    let (tmp, f) = self
                        .with_temp(|p| fs::create_new(p, 0o644))
                        .map_err(|e| store_err("tmp", e))?;
                    blob_tmp = Some(tmp);
                    let mut r = Tee {
                        inner: HashingReader::new(
                            Cancellable(body, &self.cancelled).take(desc.size + 1),
                        ),
                        out: f,
                        n: 0,
                    };
                    let unpacked = layer::extract(&mut r, &tree, self.mode);
                    // The rest of the blob (compression trailers), also after
                    // a failed extraction: a corrupt download explains it.
                    io::copy(&mut r, &mut io::sink())
                        .map_err(|e| Error::Pull(format!("{image}: blob {}: {e}", desc.digest)))?;
                    let n = r.n;
                    let got = r.inner.finish().map_err(|e| store_err(&desc.digest, e))?;
                    if n != desc.size || got != desc.digest {
                        return Err(Error::Pull(format!(
                            "{image}: blob {} arrived as {got} ({n} bytes, want {})",
                            desc.digest, desc.size
                        )));
                    }
                    unpacked
                }
            };
            let x = unpacked
                .map_err(|e| Error::Pull(format!("{image}: layer {}: {e}", desc.digest)))?;
            if &x.diff_id != diff_id {
                return Err(Error::Pull(format!(
                    "{image}: layer {} unpacks to {}, but the config says {diff_id}",
                    desc.digest, x.diff_id
                )));
            }
            if let Some(tmp) = &blob_tmp {
                fs::rename(tmp, &blob).map_err(|e| store_err(&desc.digest, e))?;
            }
            match fs::rename(&tree, &dest) {
                Ok(()) => Ok(()),
                // Another process (or pull) extracted it first.
                Err(_) if fs::symlink_metadata(&dest).is_ok() => {
                    let _ = fs::remove_dir_all(&tree);
                    Ok(())
                }
                Err(e) => Err(store_err(diff_id, e)),
            }
        })();
        if res.is_err() {
            let _ = fs::remove_dir_all(&tree);
            if let Some(tmp) = &blob_tmp {
                let _ = fs::remove_file(tmp);
            }
        }
        res
    }

    /// Resolves the reference to the host's manifest, storing every
    /// document it reads. Returns (repo digest, manifest digest, manifest).
    fn resolve(
        &self,
        r: &Reference,
        creds: Option<&Credentials>,
    ) -> Result<(Digest, Digest, manifest::Manifest), Error> {
        let pull = |e: String| Error::Pull(format!("{r}: {e}"));
        let top = self
            .source
            .manifest(r, &r.manifest_ref(), creds)
            .map_err(pull)?;
        self.put_bytes(&top.digest, &top.bytes)?;
        match manifest::parse(&top.bytes, top.content_type.as_deref()).map_err(pull)? {
            Parsed::Manifest(m) => Ok((top.digest.clone(), top.digest, m)),
            Parsed::Index(entries) => {
                let chosen = manifest::select(&entries, &self.platform).map_err(pull)?;
                let m = self
                    .source
                    .manifest(r, &chosen.digest.to_string(), creds)
                    .map_err(pull)?;
                if m.digest != chosen.digest {
                    return Err(pull(format!(
                        "manifest {} arrived as {}",
                        chosen.digest, m.digest
                    )));
                }
                self.put_bytes(&m.digest, &m.bytes)?;
                match manifest::parse(&m.bytes, m.content_type.as_deref()).map_err(pull)? {
                    Parsed::Manifest(parsed) => Ok((top.digest, m.digest, parsed)),
                    Parsed::Index(_) => Err(pull("nested index".to_owned())),
                }
            }
        }
    }

    fn image_from(
        &self,
        r: &Reference,
        repo_digest: Digest,
        manifest_digest: Digest,
        m: &manifest::Manifest,
        config_bytes: &[u8],
    ) -> Result<Image, Error> {
        let config =
            manifest::parse_config(config_bytes).map_err(|e| Error::Pull(format!("{r}: {e}")))?;
        if config.diff_ids.len() != m.layers.len() {
            return Err(Error::Pull(format!(
                "{r}: manifest has {} layers, config has {} diff_ids",
                m.layers.len(),
                config.diff_ids.len()
            )));
        }
        if config.diff_ids.len() > MAX_LAYERS {
            return Err(Error::Pull(format!(
                "{r}: {} layers is more than overlay supports ({MAX_LAYERS})",
                config.diff_ids.len()
            )));
        }
        Ok(Image {
            reference: r.clone(),
            repo_digest,
            manifest_digest,
            config_digest: m.config.digest.clone(),
            config,
            size: m.config.size + m.layers.iter().map(|l| l.size).sum::<u64>(),
        })
    }

    pub fn pull(&self, r: &Reference, creds: Option<&Credentials>) -> Result<Image, Error> {
        let (repo_digest, manifest_digest, m) = self.resolve(r, creds)?;
        let config_path = self.ensure_blob(r, &m.config, creds)?;
        let config_bytes = self.read_small(&config_path)?;
        let image = self.image_from(r, repo_digest, manifest_digest, &m, &config_bytes)?;
        // Each distinct layer once: two pulls of one layer would download it
        // twice and race to rename the same tree.
        let mut layers: Vec<(&Descriptor, &Digest)> = Vec::new();
        for (desc, diff_id) in m.layers.iter().zip(&image.config.diff_ids) {
            if !layers.iter().any(|(_, d)| *d == diff_id) {
                layers.push((desc, diff_id));
            }
        }
        let mut errors: Vec<Error> = kubemu_env_real::process::map_concurrent(
            &layers,
            CONCURRENT_LAYERS,
            |(desc, diff_id)| self.ensure_layer(r, desc, diff_id, creds),
        )
        .into_iter()
        .filter_map(Result::err)
        .collect();
        match errors.len() {
            0 => {}
            1 => return Err(errors.remove(0)),
            _ => {
                let all: Vec<String> = errors.iter().map(ToString::to_string).collect();
                return Err(Error::Pull(all.join("; ")));
            }
        }
        let record = json!({
            "repoDigest": image.repo_digest.to_string(),
            "manifest": image.manifest_digest.to_string(),
        });
        let path = self.ref_path(r);
        self.write_atomic(&path, record.to_string().as_bytes())
            .map_err(|e| store_err(path.display(), e))?;
        Ok(image)
    }

    /// The stored image for `r`, if it and all its layers are present.
    pub fn lookup(&self, r: &Reference) -> Result<Option<Image>, Error> {
        let path = self.ref_path(r);
        let record = match fs::read(&path) {
            Ok(b) => b,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(store_err(path.display(), e)),
        };
        let v: Value = serde_json::from_slice(&record).map_err(|e| store_err(path.display(), e))?;
        let digest = |k: &str| {
            Digest::parse(v.get(k).and_then(Value::as_str).unwrap_or_default())
                .map_err(|e| store_err(path.display(), e))
        };
        let (repo_digest, manifest_digest) = (digest("repoDigest")?, digest("manifest")?);
        let bytes = self.read_small(&self.blob_path(&manifest_digest))?;
        let Ok(Parsed::Manifest(m)) = manifest::parse(&bytes, None) else {
            return Err(store_err(
                &manifest_digest,
                "stored manifest does not parse",
            ));
        };
        let config_bytes = match self.read_small(&self.blob_path(&m.config.digest)) {
            Ok(b) => b,
            Err(_) => return Ok(None),
        };
        let image = self.image_from(r, repo_digest, manifest_digest, &m, &config_bytes)?;
        let complete = image
            .config
            .diff_ids
            .iter()
            .all(|d| fs::symlink_metadata(&self.layer_path(d)).is_ok());
        Ok(complete.then_some(image))
    }
}

impl ImageStore for OverlayStore {
    fn ensure(
        &self,
        image: &str,
        policy: PullPolicy,
        creds: Option<&Credentials>,
    ) -> Result<Image, Error> {
        let r = Reference::parse(image).map_err(Error::InvalidReference)?;
        match policy {
            PullPolicy::Always => self.pull(&r, creds),
            PullPolicy::IfNotPresent => match self.lookup(&r)? {
                Some(i) => Ok(i),
                None => self.pull(&r, creds),
            },
            PullPolicy::Never => self.lookup(&r)?.ok_or_else(|| {
                Error::NotPresent(format!("{r} is not present and the pull policy is Never"))
            }),
        }
    }

    fn rootfs(&self, image: &Image, dir: &Path) -> Result<Rootfs, Error> {
        let mut lower: Vec<PathBuf> = Vec::new();
        // Topmost first, as overlay wants. A layer that appears twice keeps
        // only its topmost copy: the lower copy adds nothing visible, and
        // overlay refuses a directory used twice.
        for d in image.config.diff_ids.iter().rev() {
            let p = self.layer_path(d);
            if !lower.contains(&p) {
                lower.push(p);
            }
        }
        if lower.is_empty() {
            return Err(Error::Pull(format!(
                "{}: image has no layers",
                image.reference
            )));
        }
        let rootfs = Rootfs {
            lower,
            upper: dir.join("upper"),
            work: dir.join("work"),
            target: dir.join("rootfs"),
            userxattr: self.mode == Mode::Unprivileged,
        };
        for p in [&rootfs.upper, &rootfs.work, &rootfs.target] {
            fs::create_dir_all(p).map_err(|e| store_err(p.display(), e))?;
        }
        Ok(rootfs)
    }

    fn remove_rootfs(&self, dir: &Path) -> Result<(), Error> {
        match fs::remove_dir_all(dir) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(store_err(dir.display(), e)),
            _ => Ok(()),
        }
    }
}
