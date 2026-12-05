//! Removing provisioned volume directories (ADR 0018): the shell's half of
//! a `Delete` reclaim. The core's `VolumeSweepController` says which paths
//! volumes still hold; [`DirSweeper`] removes every `pvc-*` directory under
//! the cluster's volume root that is not one of them. Only `pvc-*` entries,
//! the names the provisioner gives: anything else a user put under the
//! root is left alone. The first call, at startup, removes what volumes
//! deleted while no kubemu ran left behind.
//!
//! Also snapshots' volumes (ADR 0033): [`copy_volumes`] copies a
//! cluster's provisioned directories into a snapshot, and
//! [`mount_overlays`] gives a fork each of them as an overlay, the
//! snapshot's copy below and the fork's changes in
//! `<root>/.overlay/<name>`.

use std::collections::BTreeSet;
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use kubemu_controllers::volume::VolumeDirs;
use kubemu_env_real::fs;

#[derive(Debug)]
pub struct DirSweeper {
    root: PathBuf,
}

impl DirSweeper {
    /// `root`: the cluster's volume root (`--volume-dir`/`<cluster>`).
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }
}

impl VolumeDirs for DirSweeper {
    fn keep(&mut self, paths: &BTreeSet<String>) {
        let Ok(names) = fs::read_dir_names(&self.root) else {
            return; // Not created yet: nothing was provisioned.
        };
        for name in names {
            if !name.to_string_lossy().starts_with("pvc-") {
                continue;
            }
            let dir = self.root.join(&name);
            if paths.contains(dir.to_string_lossy().as_ref()) {
                continue;
            }
            // A fork's volume is an overlay (ADR 0033).
            let _ = kubemu_env_real::linux::unmount(&dir);
            let _ = fs::remove_dir_all(&self.root.join(OVERLAY).join(&name));
            if let Err(e) = fs::remove_dir_all(&dir) {
                eprintln!("kubemu: removing volume directory {}: {e}", dir.display());
            }
        }
    }
}

/// Where a fork keeps its overlays' upper and work directories, under its
/// volume root.
const OVERLAY: &str = ".overlay";

fn provisioned(root: &Path) -> Vec<std::ffi::OsString> {
    fs::read_dir_names(root)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.to_string_lossy().starts_with("pvc-"))
        .collect()
}

/// Copies every provisioned volume under `from` into `to` (created),
/// keeping owners, modes and symlinks; file data is shared where the
/// filesystem can (reflinks). Sockets, FIFOs and devices are skipped.
/// Freeze the volumes' users first, so the copy is of one instant.
pub fn copy_volumes(from: &Path, to: &Path) -> io::Result<usize> {
    fs::create_dir_all(to)?;
    let names = provisioned(from);
    for n in &names {
        copy_tree(&from.join(n), &to.join(n))?;
    }
    Ok(names.len())
}

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    let m = fs::symlink_metadata(from)?;
    let t = m.file_type();
    if t.is_symlink() {
        fs::symlink(&fs::read_link(from)?, to)?;
    } else if t.is_dir() {
        fs::create_dir(to, 0o700)?;
        for n in fs::read_dir_names(from)? {
            copy_tree(&from.join(&n), &to.join(&n))?;
        }
        fs::chmod(to, m.permissions().mode())?;
    } else if t.is_file() {
        fs::copy_file(from, to)?;
    } else {
        return Ok(());
    }
    fs::lchown(to, m.uid(), m.gid())?;
    if t.is_file() {
        // chown clears setuid and setgid bits.
        fs::chmod(to, m.permissions().mode())?;
    }
    Ok(())
}

/// Mounts each provisioned volume of snapshot directory `lower` at
/// `<root>/<name>` as an overlay with its own upper directory, whose root
/// takes the lower root's owner and mode. Returns how many it mounted.
pub fn mount_overlays(lower: &Path, root: &Path) -> io::Result<usize> {
    let names = provisioned(lower);
    for n in &names {
        let (target, base) = (root.join(n), root.join(OVERLAY).join(n));
        let (upper, work) = (base.join("upper"), base.join("work"));
        for d in [&target, &upper, &work] {
            fs::create_dir_all(d)?;
        }
        let m = fs::symlink_metadata(&lower.join(n))?;
        fs::lchown(&upper, m.uid(), m.gid())?;
        fs::chmod(&upper, m.permissions().mode())?;
        kubemu_env_real::linux::mount_overlay(&[lower.join(n)], &upper, &work, &target, false)?;
    }
    Ok(names.len())
}

/// Unmounts a fork's overlays under `root` and removes the directory.
pub fn remove_root(root: &Path) {
    for n in provisioned(root) {
        let _ = kubemu_env_real::linux::unmount(&root.join(n));
    }
    let _ = fs::remove_dir_all(root);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_only_unreferenced_provisioned_dirs() {
        let root = fs::temp_dir().join(format!("kubemu-sweep-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for d in ["pvc-kept/data", "pvc-gone/data", "mine"] {
            fs::create_dir_all(&root.join(d)).unwrap();
        }
        let kept = root.join("pvc-kept").to_string_lossy().into_owned();
        DirSweeper::new(root.clone()).keep(&BTreeSet::from([kept]));
        let left: Vec<_> = fs::read_dir_names(&root)
            .unwrap()
            .into_iter()
            .map(|n| n.to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, ["mine", "pvc-kept"]);
        fs::remove_dir_all(&root).unwrap();
        // A root that does not exist yet is not an error.
        DirSweeper::new(root).keep(&BTreeSet::new());
    }

    /// A snapshot's copy keeps the tree, modes and symlinks; only
    /// provisioned volumes are copied.
    #[test]
    fn copies_provisioned_volumes() {
        let base = fs::temp_dir().join(format!("kubemu-copy-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let (from, to) = (base.join("from"), base.join("to"));
        fs::write(&from.join("pvc-a/pgdata/PG_VERSION"), b"18").unwrap();
        fs::write(&from.join("other/x"), b"not a volume").unwrap();
        fs::chmod(&from.join("pvc-a/pgdata"), 0o700).unwrap();
        fs::symlink(Path::new("pgdata/PG_VERSION"), &from.join("pvc-a/link")).unwrap();
        assert_eq!(copy_volumes(&from, &to).unwrap(), 1);
        assert_eq!(fs::read(&to.join("pvc-a/link")).unwrap(), b"18");
        let mode = fs::symlink_metadata(&to.join("pvc-a/pgdata"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o7777, 0o700);
        assert!(fs::symlink_metadata(&to.join("other")).is_err());
        fs::remove_dir_all(&base).unwrap();
    }
}
