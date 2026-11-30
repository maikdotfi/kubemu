//! The kubelet's atomic writer (`pkg/volume/util/atomic_writer.go`,
//! v1.37.3) for the volumes the kubelet core resolves (ADR 0020): the
//! files live in a timestamped directory `..<ts>`, `..data` is a symlink
//! to it, and each top-level path is a symlink `<name> -> ..data/<name>`.
//! An update writes a new `..<ts>`, swaps `..data` with one `rename(2)`,
//! adds and removes top-level symlinks, then removes the old directory, so
//! a reader sees either the old files or the new ones, never a mix.
//! `subPath` mounts bind a file inside one `..<ts>` and keep its content.

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use kubemu_controllers::kubelet::executor::VolumeFiles;
use kubemu_env_real::fs;

const DATA: &str = "..data";
const NEW_DATA: &str = "..data_tmp";

/// `..2006_01_02_15_04_05.<n>` for Unix time `unix`.
pub fn ts_dir_name(unix: u64, n: u64) -> String {
    // `YYYY-MM-DDTHH:MM:SSZ`
    let t = kubemu_api::meta::rfc3339(unix);
    let digits: String = t
        .trim_end_matches('Z')
        .chars()
        .map(|c| if c.is_ascii_digit() { c } else { '_' })
        .collect();
    format!("..{digits}.{n}")
}

fn top(p: &str) -> &str {
    p.split('/').next().unwrap_or(p)
}

/// Writes `files` into `dir` (which exists) in a new directory `ts`.
pub fn write(dir: &Path, ts: &str, files: &VolumeFiles) -> io::Result<()> {
    for p in files.files.keys() {
        if p.is_empty() || p.starts_with('/') || p.split('/').any(|s| s == ".." || s.is_empty()) {
            return Err(io::Error::other(format!("invalid path {p:?}")));
        }
    }
    let data = dir.join(DATA);
    let old = fs::read_link(&data).ok();
    let ts_dir = dir.join(ts);
    fs::create_dir(&ts_dir, 0o755)?;
    fs::chmod(&ts_dir, 0o755)?;
    let own = |p: &Path| match files.fs_group {
        Some(g) => fs::lchown(p, 0, g),
        None => Ok(()),
    };
    own(&ts_dir)?;
    for (p, f) in &files.files {
        let full = ts_dir.join(p);
        // Parent directories, one at a time so each gets its mode and group.
        let mut d = ts_dir.clone();
        for part in p
            .split('/')
            .rev()
            .skip(1)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
        {
            d = d.join(part);
            if fs::symlink_metadata(&d).is_err() {
                fs::create_dir(&d, 0o755)?;
                fs::chmod(&d, 0o755)?;
                own(&d)?;
            }
        }
        fs::write(&full, &f.data)?;
        fs::chmod(&full, f.mode)?;
        own(&full)?;
    }
    let tmp = dir.join(NEW_DATA);
    let _ = fs::remove_file(&tmp);
    fs::symlink(Path::new(ts), &tmp)?;
    fs::rename(&tmp, &data)?;
    let want: BTreeSet<&str> = files.files.keys().map(|p| top(p)).collect();
    for name in &want {
        let link = dir.join(name);
        if fs::symlink_metadata(&link).is_err() {
            fs::symlink(&Path::new(DATA).join(name), &link)?;
            own(&link)?;
        }
    }
    // Top-level symlinks the new content no longer has.
    for n in fs::read_dir_names(dir)? {
        let n = n.to_string_lossy();
        if n.starts_with("..") || want.contains(n.as_ref()) {
            continue;
        }
        let p = dir.join(n.as_ref());
        if fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink()) {
            fs::remove_file(&p)?;
        }
    }
    if let Some(old) = old.filter(|o| o.as_os_str() != ts) {
        fs::remove_dir_all(&dir.join(old))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kubemu_controllers::kubelet::executor::VolumeFile;
    use std::os::unix::fs::PermissionsExt;

    fn files(kv: &[(&str, &str, u32)]) -> VolumeFiles {
        VolumeFiles {
            files: kv
                .iter()
                .map(|(k, v, m)| {
                    let f = VolumeFile {
                        data: v.as_bytes().to_vec(),
                        mode: *m,
                    };
                    ((*k).to_owned(), f)
                })
                .collect(),
            fs_group: None,
        }
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir_names(dir)
            .unwrap()
            .into_iter()
            .map(|n| n.to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn ts_names_are_upstreams() {
        assert_eq!(ts_dir_name(1_796_000_717, 3), "..2026_11_30_01_05_17.3");
    }

    #[test]
    fn updates_swap_the_data_link() {
        let dir = fs::temp_dir().join(format!("kubemu-atomic-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        write(
            &dir,
            "..t1",
            &files(&[("a", "1", 0o644), ("sub/b", "2", 0o400)]),
        )
        .unwrap();
        assert_eq!(names(&dir), ["..data", "..t1", "a", "sub"]);
        assert_eq!(
            fs::read_link(&dir.join("..data")).unwrap(),
            Path::new("..t1")
        );
        assert_eq!(
            fs::read_link(&dir.join("a")).unwrap(),
            Path::new("..data/a")
        );
        assert_eq!(fs::read(&dir.join("sub/b")).unwrap(), b"2");
        let mode = |p: &str| {
            fs::symlink_metadata(&dir.join("..t1").join(p))
                .unwrap()
                .permissions()
                .mode()
                & 0o7777
        };
        assert_eq!(
            (mode("a"), mode("sub/b"), mode("sub")),
            (0o644, 0o400, 0o755)
        );
        // A subPath mount holds the old file open by path into ..t1.
        let held = fs::canonicalize(&dir.join("a")).unwrap();
        assert_eq!(held, fs::canonicalize(&dir).unwrap().join("..t1/a"));

        write(
            &dir,
            "..t2",
            &files(&[("a", "3", 0o644), ("c", "4", 0o644)]),
        )
        .unwrap();
        assert_eq!(names(&dir), ["..data", "..t2", "a", "c"]);
        assert_eq!(fs::read(&dir.join("a")).unwrap(), b"3");
        assert_eq!(fs::read(&dir.join("c")).unwrap(), b"4");
        assert!(write(&dir, "..t3", &files(&[("../x", "", 0o644)])).is_err());
        fs::remove_dir_all(&dir).unwrap();
    }
}
