//! Images without a registry (ADR 0024, shell): OCI image layouts and
//! `docker save` archives, as a directory or a tar (a file or stdin),
//! written to the store through the same path a registry pull takes.
//!
//! A tar is unpacked into the store's `tmp/` and removed afterwards. Only
//! regular files and directories are written; symlinks and hard links (old
//! `docker save` links duplicate layers) are resolved within the archive,
//! and anything pointing outside it is refused.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use kubemu_env::Env;
use kubemu_env_real::fs;
use serde_json::{Value, json};

use crate::auth::Credentials;
use crate::digest::{Digest, HashingReader};
use crate::layer::Mode;
use crate::manifest::{MAX_MANIFEST_BYTES, OCI_MANIFEST, Platform};
use crate::reference::Reference;
use crate::source::{Fetched, Source};
use crate::store::OverlayStore;
use crate::{Error, Image};

/// Where an archive comes from.
pub enum Input {
    /// An unpacked OCI layout or `docker save` directory.
    Dir(PathBuf),
    /// A tar of one, such as `docker save` output or stdin.
    Tar(Box<dyn Read>),
}

impl std::fmt::Debug for Input {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Input::Dir(d) => f.debug_tuple("Dir").field(d).finish(),
            Input::Tar(_) => f.write_str("Tar(..)"),
        }
    }
}

/// One image in an archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Full references the archive names it by (none for a bare tag).
    pub names: Vec<String>,
    /// What the names point at: a manifest or an index.
    pub digest: Digest,
}

/// An unpacked archive.
#[derive(Debug)]
pub struct Archive {
    root: PathBuf,
    /// Links of an unpacked tar: path in the archive to the file it names.
    links: BTreeMap<PathBuf, PathBuf>,
    /// Blob files by digest (legacy archives; OCI ones use `blobs/`).
    files: BTreeMap<Digest, PathBuf>,
    /// Manifests made up for legacy archives.
    synthesized: BTreeMap<Digest, Vec<u8>>,
    pub images: Vec<Entry>,
}

fn bad(what: impl std::fmt::Display) -> String {
    what.to_string()
}

/// `path` without `.`, refusing `..`, absolute paths and empty ones.
fn clean(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::Normal(n) => out.push(n),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

/// `rel` resolved against `dir` (both inside the archive), lexically.
fn join_inside(dir: &Path, rel: &Path) -> Option<PathBuf> {
    if rel.is_absolute() {
        return None;
    }
    let mut out: Vec<std::ffi::OsString> = dir.iter().map(ToOwned::to_owned).collect();
    for c in rel.components() {
        match c {
            Component::Normal(n) => out.push(n.to_owned()),
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop()?;
            }
            _ => return None,
        }
    }
    (!out.is_empty()).then(|| out.iter().collect())
}

/// Unpacks regular files and directories of a tar into `dest`, returning
/// its links resolved to the regular files they name.
fn unpack(r: impl Read, dest: &Path) -> Result<BTreeMap<PathBuf, PathBuf>, String> {
    let mut files = BTreeSet::new();
    // Path to (target, symlink?).
    let mut raw: BTreeMap<PathBuf, (PathBuf, bool)> = BTreeMap::new();
    let mut tar = tar::Archive::new(r);
    for entry in tar.entries().map_err(bad)? {
        let mut entry = entry.map_err(bad)?;
        let path = entry.path().map_err(bad)?.into_owned();
        let kind = entry.header().entry_type();
        let Some(rel) = clean(&path) else {
            if kind.is_dir() && path.components().all(|c| c == Component::CurDir) {
                continue;
            }
            return Err(format!("unsafe path {} in the archive", path.display()));
        };
        let out = dest.join(&rel);
        if kind.is_dir() {
            fs::create_dir_all(&out).map_err(bad)?;
        } else if kind.is_file() {
            if let Some(dir) = out.parent() {
                fs::create_dir_all(dir).map_err(bad)?;
            }
            let _ = fs::remove_file(&out);
            let mut f =
                fs::create_new(&out, 0o644).map_err(|e| format!("{}: {e}", rel.display()))?;
            io::copy(&mut entry, &mut f).map_err(bad)?;
            raw.remove(&rel);
            files.insert(rel);
        } else if kind.is_symlink() || kind.is_hard_link() {
            let target = entry
                .link_name()
                .map_err(bad)?
                .ok_or_else(|| format!("{}: link without a target", rel.display()))?
                .into_owned();
            files.remove(&rel);
            raw.insert(rel, (target, kind.is_symlink()));
        }
    }
    let mut links = BTreeMap::new();
    for from in raw.keys() {
        let mut at = from.clone();
        let mut hops = 0;
        let resolved = loop {
            if files.contains(&at) {
                break Some(at);
            }
            let Some((target, symlink)) = raw.get(&at) else {
                break None;
            };
            hops += 1;
            if hops > 16 {
                break None;
            }
            let base = if *symlink {
                at.parent().unwrap_or(Path::new("")).to_owned()
            } else {
                PathBuf::new()
            };
            match join_inside(&base, target) {
                Some(next) => at = next,
                None => break None,
            }
        };
        if let Some(to) = resolved {
            links.insert(from.clone(), to);
        }
        // A dangling or escaping link stays unresolved: reading it fails.
    }
    Ok(links)
}

impl Archive {
    /// Reads an unpacked OCI layout or `docker save` directory.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self, String> {
        Self::with_links(root.into(), BTreeMap::new())
    }

    fn with_links(root: PathBuf, links: BTreeMap<PathBuf, PathBuf>) -> Result<Self, String> {
        let mut a = Self {
            root,
            links,
            files: BTreeMap::new(),
            synthesized: BTreeMap::new(),
            images: Vec::new(),
        };
        if a.exists("oci-layout") {
            a.read_oci()?;
        } else if a.exists("manifest.json") {
            a.read_docker()?;
        } else {
            return Err(
                "neither an OCI image layout (oci-layout) nor a docker save archive (manifest.json)"
                    .into(),
            );
        }
        if a.images.is_empty() {
            return Err("no images in the archive".into());
        }
        Ok(a)
    }

    /// Where `rel` is: a regular file, or what the link there names.
    fn path(&self, rel: &Path) -> Result<PathBuf, String> {
        let rel = clean(rel).ok_or_else(|| format!("unsafe path {}", rel.display()))?;
        let rel = self.links.get(&rel).cloned().unwrap_or(rel);
        Ok(self.root.join(rel))
    }

    fn exists(&self, rel: &str) -> bool {
        self.path(Path::new(rel))
            .is_ok_and(|p| fs::symlink_metadata(&p).is_ok())
    }

    fn read_small(&self, rel: &Path) -> Result<Vec<u8>, String> {
        let p = self.path(rel)?;
        let f = fs::open(&p).map_err(|e| format!("{}: {e}", rel.display()))?;
        let mut buf = Vec::new();
        f.take(MAX_MANIFEST_BYTES + 1)
            .read_to_end(&mut buf)
            .map_err(|e| format!("{}: {e}", rel.display()))?;
        if buf.len() as u64 > MAX_MANIFEST_BYTES {
            return Err(format!("{}: too large", rel.display()));
        }
        Ok(buf)
    }

    fn json(&self, rel: &str) -> Result<Value, String> {
        serde_json::from_slice(&self.read_small(Path::new(rel))?).map_err(|e| format!("{rel}: {e}"))
    }

    fn read_oci(&mut self) -> Result<(), String> {
        let layout = self.json("oci-layout")?;
        if layout.get("imageLayoutVersion").and_then(Value::as_str) != Some("1.0.0") {
            return Err("unsupported OCI layout version".into());
        }
        let index = self.json("index.json")?;
        for m in index
            .get("manifests")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let digest = Digest::parse(m.get("digest").and_then(Value::as_str).unwrap_or(""))?;
            let ann = |k: &str| m.pointer(&format!("/annotations/{}", k.replace('/', "~1")));
            let name = ann("io.containerd.image.name")
                .and_then(Value::as_str)
                .or_else(|| {
                    // A full reference; a bare tag (`latest`) names no repository.
                    ann("org.opencontainers.image.ref.name")
                        .and_then(Value::as_str)
                        .filter(|n| n.contains(['/', ':']))
                });
            self.images.push(Entry {
                names: name.map(str::to_owned).into_iter().collect(),
                digest,
            });
        }
        Ok(())
    }

    /// The legacy format: a config and uncompressed layer tars per image,
    /// for which an OCI manifest is made up.
    fn read_docker(&mut self) -> Result<(), String> {
        let manifest = self.json("manifest.json")?;
        let images = manifest
            .as_array()
            .ok_or("manifest.json is not a list")?
            .clone();
        for img in images {
            let config = img
                .get("Config")
                .and_then(Value::as_str)
                .ok_or("manifest.json: an image has no Config")?;
            let config_bytes = self.read_small(Path::new(config))?;
            let cd = Digest::of(&config_bytes);
            self.files.insert(cd.clone(), PathBuf::from(config));
            let mut layers = Vec::new();
            for l in img
                .get("Layers")
                .and_then(Value::as_array)
                .ok_or("manifest.json: an image has no Layers")?
            {
                let rel = l.as_str().ok_or("manifest.json: a layer is not a path")?;
                let f = fs::open(&self.path(Path::new(rel))?).map_err(|e| format!("{rel}: {e}"))?;
                let mut r = HashingReader::new(f);
                let size = io::copy(&mut r, &mut io::sink()).map_err(|e| format!("{rel}: {e}"))?;
                let d = r.finish().map_err(|e| format!("{rel}: {e}"))?;
                self.files.insert(d.clone(), PathBuf::from(rel));
                // Extraction detects compression itself; diffIDs of plain
                // tars equal their digests.
                layers.push(json!({
                    "mediaType": "application/vnd.oci.image.layer.v1.tar",
                    "digest": d.to_string(),
                    "size": size,
                }));
            }
            let m = json!({
                "schemaVersion": 2,
                "mediaType": OCI_MANIFEST,
                "config": {
                    "mediaType": "application/vnd.oci.image.config.v1+json",
                    "digest": cd.to_string(),
                    "size": config_bytes.len(),
                },
                "layers": layers,
            })
            .to_string()
            .into_bytes();
            let digest = Digest::of(&m);
            self.synthesized.insert(digest.clone(), m);
            let names = img
                .get("RepoTags")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
            self.images.push(Entry { names, digest });
        }
        Ok(())
    }

    fn blob_rel(&self, d: &Digest) -> PathBuf {
        self.files
            .get(d)
            .cloned()
            .unwrap_or_else(|| Path::new("blobs/sha256").join(d.hex()))
    }
}

/// One image of an archive as a [`Source`]: a tag resolves to `top`.
struct Pinned {
    archive: Arc<Archive>,
    top: Digest,
}

impl Source for Pinned {
    fn manifest(
        &self,
        _image: &Reference,
        reference: &str,
        _creds: Option<&Credentials>,
    ) -> Result<Fetched, String> {
        let digest = Digest::parse(reference).unwrap_or_else(|_| self.top.clone());
        let bytes = match self.archive.synthesized.get(&digest) {
            Some(b) => b.clone(),
            None => self.archive.read_small(&self.archive.blob_rel(&digest))?,
        };
        let actual = Digest::of(&bytes);
        if actual != digest {
            return Err(format!("manifest {digest} has digest {actual}"));
        }
        Ok(Fetched {
            bytes,
            content_type: None,
            digest,
        })
    }

    fn blob(
        &self,
        _image: &Reference,
        digest: &Digest,
        _creds: Option<&Credentials>,
    ) -> Result<Box<dyn Read + Send>, String> {
        let p = self.archive.path(&self.archive.blob_rel(digest))?;
        let f = fs::open(&p).map_err(|e| format!("blob {digest}: {e}"))?;
        Ok(Box::new(f))
    }
}

/// A source for opening the store before there is an archive.
struct Nowhere;

impl Source for Nowhere {
    fn manifest(&self, i: &Reference, _: &str, _: Option<&Credentials>) -> Result<Fetched, String> {
        Err(format!("{i}: not in the archive"))
    }
    fn blob(
        &self,
        i: &Reference,
        _: &Digest,
        _: Option<&Credentials>,
    ) -> Result<Box<dyn Read + Send>, String> {
        Err(format!("{i}: not in the archive"))
    }
}

/// Loads every image of `input` into the store at `root` under the names
/// the archive gives, or under `name` when it holds one image. Returns the
/// stored images, one per name.
pub fn load(
    root: &Path,
    mode: Mode,
    platform: &Platform,
    env: &Env,
    input: Input,
    name: Option<&str>,
) -> Result<Vec<Image>, Error> {
    let open = |source: Box<dyn Source>| {
        OverlayStore::open(root, mode, platform.clone(), env.clone(), source)
    };
    let pull = |e: String| Error::Pull(e);
    match input {
        Input::Dir(dir) => {
            let archive = Archive::open(&dir).map_err(pull)?;
            load_archive(Arc::new(archive), name, open)
        }
        Input::Tar(r) => {
            let store = open(Box::new(Nowhere))?;
            let tmp = store.temp_dir()?;
            // `docker save | gzip` works too.
            let res = crate::layer::decompress(r)
                .map_err(bad)
                .and_then(|r| unpack(r, &tmp))
                .and_then(|links| Archive::with_links(tmp.clone(), links))
                .map_err(|e| Error::Pull(format!("reading the archive: {e}")))
                .and_then(|a| load_archive(Arc::new(a), name, open));
            let _ = fs::remove_dir_all(&tmp);
            res
        }
    }
}

fn load_archive(
    archive: Arc<Archive>,
    name: Option<&str>,
    open: impl Fn(Box<dyn Source>) -> Result<OverlayStore, Error>,
) -> Result<Vec<Image>, Error> {
    let mut wanted: BTreeSet<(String, Digest)> = BTreeSet::new();
    match name {
        Some(n) => {
            let digests: BTreeSet<&Digest> = archive.images.iter().map(|i| &i.digest).collect();
            if digests.len() != 1 {
                return Err(Error::Pull(format!(
                    "--name {n}: the archive holds {} images; --name needs exactly one",
                    digests.len()
                )));
            }
            wanted.insert((n.to_owned(), archive.images[0].digest.clone()));
        }
        None => {
            for i in &archive.images {
                if i.names.is_empty() {
                    return Err(Error::Pull(format!(
                        "image {} in the archive has no name (only a bare tag or none); pass --name REF",
                        i.digest
                    )));
                }
                for n in &i.names {
                    wanted.insert((n.clone(), i.digest.clone()));
                }
            }
        }
    }
    let mut out = Vec::new();
    for (n, top) in wanted {
        let r = Reference::parse(&n).map_err(Error::InvalidReference)?;
        let store = open(Box::new(Pinned {
            archive: Arc::clone(&archive),
            top,
        }))?;
        out.push(store.pull(&r, None)?);
    }
    Ok(out)
}
