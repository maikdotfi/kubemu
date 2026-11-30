//! Removing provisioned volume directories (ADR 0018): the shell's half of
//! a `Delete` reclaim. The core's `VolumeSweepController` says which paths
//! volumes still hold; [`DirSweeper`] removes every `pvc-*` directory under
//! the cluster's volume root that is not one of them. Only `pvc-*` entries,
//! the names the provisioner gives: anything else a user put under the
//! root is left alone. The first call, at startup, removes what volumes
//! deleted while no kubemu ran left behind.

use std::collections::BTreeSet;
use std::path::PathBuf;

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
            if let Err(e) = fs::remove_dir_all(&dir) {
                eprintln!("kubemu: removing volume directory {}: {e}", dir.display());
            }
        }
    }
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
}
