//! The image store (ADR 0005): a registry client, a content-addressed blob
//! and layer store, and layer extraction into overlayfs's form.
//!
//! Callers ask for "a rootfs for this image at this path" through
//! [`ImageStore`]: [`ImageStore::ensure`] makes an image present according
//! to the pull policy, and [`ImageStore::rootfs`] lays out a container's
//! overlay directories and says what to mount. Mounting is the executor's
//! job (`kubemu-runtime`).
//!
//! Reference parsing, manifests, platform selection, auth parsing and
//! registry hosts ([`reference`], [`manifest`], [`auth`], [`digest`],
//! [`hosts`]) are deterministic
//! and do no I/O, so they can move to a core crate when the kubelet needs
//! them. Downloads ([`source`]), extraction ([`layer`]) and the store
//! ([`store`]) and loading archives without a registry ([`archive`], ADR
//! 0024) are shell: blocking, and every file, socket and syscall goes
//! through `kubemu_env_real`.

use std::fmt;
use std::path::{Path, PathBuf};

pub mod archive;
pub mod auth;
pub mod digest;
pub mod hosts;
pub mod layer;
pub mod manifest;
pub mod reference;
pub mod source;
pub mod store;

pub use auth::Credentials;
pub use digest::Digest;
pub use layer::Mode;
pub use manifest::{ImageConfig, Platform};
pub use reference::Reference;
pub use source::{OciLayout, Registry, Source};
pub use store::OverlayStore;

/// A container's `imagePullPolicy`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullPolicy {
    Always,
    IfNotPresent,
    Never,
}

impl PullPolicy {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "Always" => Some(Self::Always),
            "IfNotPresent" => Some(Self::IfNotPresent),
            "Never" => Some(Self::Never),
            _ => None,
        }
    }
}

/// A pulled image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub reference: Reference,
    /// Digest of what the reference names (the index for multi-arch
    /// images): the kubelet's `imageID` is `<repository>@<repo_digest>`.
    pub repo_digest: Digest,
    /// Digest of the host platform's manifest.
    pub manifest_digest: Digest,
    /// The image ID, as the CRI reports it.
    pub config_digest: Digest,
    pub config: ImageConfig,
    /// Bytes of its config and (compressed) layers, the kubelet's
    /// `Image size` (containerd also counts the manifests, a few KB).
    pub size: u64,
}

impl Image {
    /// The kubelet's `imageID`: the reference's repository at the digest it
    /// resolved to, as containerd reports it.
    pub fn image_id(&self) -> String {
        let r = &self.reference;
        format!("{}/{}@{}", r.registry, r.repository, self.repo_digest)
    }
}

/// What a container's root filesystem is made of. The executor mounts
/// `overlay` with [`Rootfs::overlay_options`] on `target`, and unmounts it
/// before [`ImageStore::remove_rootfs`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rootfs {
    /// Layer trees, topmost first (overlay's `lowerdir` order).
    pub lower: Vec<PathBuf>,
    pub upper: PathBuf,
    pub work: PathBuf,
    pub target: PathBuf,
    /// The layers mark opaque directories with `user.overlay.opaque`
    /// (unprivileged store), so the mount needs `userxattr`.
    pub userxattr: bool,
}

impl Rootfs {
    /// Mount data for `mount -t overlay`. It must fit in one page (4096
    /// bytes), about 35 layers at the default store path; deeper images need
    /// the new mount API's `lowerdir+` (Linux 6.8+) one layer at a time.
    pub fn overlay_options(&self) -> String {
        let lower: Vec<String> = self.lower.iter().map(|p| p.display().to_string()).collect();
        let mut o = format!(
            "lowerdir={},upperdir={},workdir={}",
            lower.join(":"),
            self.upper.display(),
            self.work.display()
        );
        if self.userxattr {
            o.push_str(",userxattr");
        }
        o
    }
}

/// How the kubelet sees image failures; each maps to a container waiting
/// reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `InvalidImageName`.
    InvalidReference(String),
    /// `ErrImageNeverPull`.
    NotPresent(String),
    /// `ErrImagePull`: the registry, the network, or a bad image.
    Pull(String),
    /// The local store failed (disk, permissions); also `ErrImagePull`.
    Store(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::InvalidReference(m)
            | Error::NotPresent(m)
            | Error::Pull(m)
            | Error::Store(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for Error {}

/// "A rootfs for this image at this path" (ADR 0005). The layout behind it
/// can change (EROFS lower layers) without touching the executor.
pub trait ImageStore: Send + Sync {
    /// Makes `image` present as `policy` says, pulling with `creds` (from
    /// the pod's `imagePullSecrets`) when needed. Blocking.
    fn ensure(
        &self,
        image: &str,
        policy: PullPolicy,
        creds: Option<&Credentials>,
    ) -> Result<Image, Error>;

    /// Creates `dir/upper`, `dir/work` and `dir/rootfs` for one container and
    /// returns what to mount there.
    fn rootfs(&self, image: &Image, dir: &Path) -> Result<Rootfs, Error>;

    /// Removes a container's directories (after the executor unmounted).
    fn remove_rootfs(&self, dir: &Path) -> Result<(), Error>;
}
