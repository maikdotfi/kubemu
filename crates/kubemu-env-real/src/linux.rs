//! Linux primitives for the real executor (`kubemu-runtime`, ADR 0017):
//! mounts, pod namespaces, pidfds. Most of them need root (ADR 0004) and
//! run in the zygote's workers (ADR 0016), never in the threaded main
//! process, except the pidfd and filesystem checks.

use std::ffi::CString;
use std::io;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rustix::mount::{
    FsMountFlags, FsOpenFlags, MountAttrFlags, MountFlags, MoveMountFlags, UnmountFlags,
};

const OVERLAYFS_SUPER_MAGIC: i64 = 0x794c_7630;

/// Whether `path` is on overlayfs (where the image store and pod state
/// must not be, ADR 0005 and 0017).
pub fn is_overlayfs(path: &Path) -> io::Result<bool> {
    let s = rustix::fs::statfs(path)?;
    Ok(s.f_type as i64 == OVERLAYFS_SUPER_MAGIC)
}

/// Mounts an overlay of `lower` (topmost first) at `target`. When the
/// options do not fit in one page, the layers are added one at a time
/// with `lowerdir+` (Linux 6.8+).
pub fn mount_overlay(
    lower: &[PathBuf],
    upper: &Path,
    work: &Path,
    target: &Path,
    userxattr: bool,
) -> io::Result<()> {
    let lowers: Vec<String> = lower.iter().map(|p| p.display().to_string()).collect();
    let mut data = format!(
        "lowerdir={},upperdir={},workdir={}",
        lowers.join(":"),
        upper.display(),
        work.display()
    );
    if userxattr {
        data.push_str(",userxattr");
    }
    if data.len() < 4000 {
        let data = CString::new(data).map_err(io::Error::other)?;
        rustix::mount::mount("overlay", target, "overlay", MountFlags::empty(), &*data)?;
        return Ok(());
    }
    let fs = rustix::mount::fsopen("overlay", FsOpenFlags::FSOPEN_CLOEXEC)?;
    for l in lower {
        rustix::mount::fsconfig_set_string(&fs, "lowerdir+", l)?;
    }
    rustix::mount::fsconfig_set_string(&fs, "upperdir", upper)?;
    rustix::mount::fsconfig_set_string(&fs, "workdir", work)?;
    if userxattr {
        rustix::mount::fsconfig_set_flag(&fs, "userxattr")?;
    }
    rustix::mount::fsconfig_create(&fs)?;
    let m = rustix::mount::fsmount(&fs, FsMountFlags::FSMOUNT_CLOEXEC, MountAttrFlags::empty())?;
    rustix::mount::move_mount(
        &m,
        "",
        rustix::fs::CWD,
        target,
        MoveMountFlags::MOVE_MOUNT_F_EMPTY_PATH,
    )?;
    Ok(())
}

/// Mounts a tmpfs at `target` (which must exist), its root with `mode`.
pub fn mount_tmpfs(target: &Path, mode: u32) -> io::Result<()> {
    let data = CString::new(format!("mode={mode:o}")).map_err(io::Error::other)?;
    rustix::mount::mount(
        "tmpfs",
        target,
        "tmpfs",
        MountFlags::NOSUID | MountFlags::NODEV,
        &*data,
    )?;
    Ok(())
}

/// Lazily unmounts `target`; not mounted is not an error.
pub fn unmount(target: &Path) -> io::Result<()> {
    match rustix::mount::unmount(target, UnmountFlags::DETACH) {
        Ok(()) | Err(rustix::io::Errno::INVAL | rustix::io::Errno::NOENT) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Mount points under `dir` (from `/proc/self/mountinfo`), deepest first.
pub fn mounts_under(dir: &Path) -> Vec<PathBuf> {
    let info = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    let mut v: Vec<PathBuf> = info
        .lines()
        .filter_map(|l| l.split(' ').nth(4))
        .map(|p| PathBuf::from(p.replace("\\040", " ")))
        .filter(|p| p.starts_with(dir))
        .collect();
    v.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    v
}

/// Creates a pod's network, IPC and UTS namespaces in this process, sets
/// the hostname, brings `lo` up, and pins each namespace at
/// `dir/{net,ipc,uts}` so containers join them by path. The calling
/// process (a zygote worker) is left in the new namespaces.
pub fn create_pod_namespaces(dir: &Path, hostname: &str) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for ns in ["net", "ipc", "uts"] {
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join(ns))?;
    }
    // SAFETY: no file-descriptor table or fs sharing changes; the worker
    // has one thread.
    unsafe {
        rustix::thread::unshare_unsafe(
            rustix::thread::UnshareFlags::NEWNET
                | rustix::thread::UnshareFlags::NEWIPC
                | rustix::thread::UnshareFlags::NEWUTS,
        )?;
    }
    rustix::system::sethostname(hostname.as_bytes())?;
    loopback_up()?;
    for ns in ["net", "ipc", "uts"] {
        rustix::mount::mount_bind(format!("/proc/self/ns/{ns}"), dir.join(ns))?;
    }
    Ok(())
}

fn loopback_up() -> io::Result<()> {
    // SAFETY: a plain socket and two ioctls on a zeroed ifreq.
    unsafe {
        let s = libc::socket(libc::AF_INET, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0);
        if s < 0 {
            return Err(io::Error::last_os_error());
        }
        let s = OwnedFd::from_raw_fd(s);
        let mut req: libc::ifreq = std::mem::zeroed();
        for (i, b) in b"lo\0".iter().enumerate() {
            req.ifr_name[i] = *b as libc::c_char;
        }
        if libc::ioctl(s.as_raw_fd(), libc::SIOCGIFFLAGS, &mut req) < 0 {
            return Err(io::Error::last_os_error());
        }
        req.ifr_ifru.ifru_flags |= (libc::IFF_UP | libc::IFF_RUNNING) as libc::c_short;
        if libc::ioctl(s.as_raw_fd(), libc::SIOCSIFFLAGS, &req) < 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

/// Moves this process into the network namespace pinned at `path`.
pub fn enter_netns(path: &Path) -> io::Result<()> {
    let f = std::fs::File::open(path)?;
    rustix::thread::move_into_link_name_space(
        f.as_fd(),
        Some(rustix::thread::LinkNameSpaceType::Network),
    )?;
    Ok(())
}

/// A pipe, both ends close-on-exec: (read, write).
pub fn pipe() -> io::Result<(OwnedFd, OwnedFd)> {
    Ok(rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC)?)
}

pub fn pidfd_open(pid: i32) -> io::Result<OwnedFd> {
    let pid = rustix::process::Pid::from_raw(pid).ok_or_else(|| io::Error::other("pid 0"))?;
    Ok(rustix::process::pidfd_open(
        pid,
        rustix::process::PidfdFlags::empty(),
    )?)
}

/// Sends SIGTERM (`kill == false`) or SIGKILL to the process behind
/// `pidfd`. A process that already exited is not an error.
pub fn pidfd_signal(pidfd: BorrowedFd<'_>, kill: bool) -> io::Result<()> {
    let sig = if kill {
        rustix::process::Signal::KILL
    } else {
        rustix::process::Signal::TERM
    };
    match rustix::process::pidfd_send_signal(pidfd, sig) {
        Ok(()) | Err(rustix::io::Errno::SRCH) => Ok(()),
        Err(e) => Err(e.into()),
    }
}

/// Waits up to `timeout` for the process behind `pidfd` to exit; returns
/// whether it did.
pub fn pidfd_wait(pidfd: BorrowedFd<'_>, timeout: Duration) -> io::Result<bool> {
    let mut fds = [rustix::event::PollFd::new(
        &pidfd,
        rustix::event::PollFlags::IN,
    )];
    let ts = rustix::event::Timespec {
        tv_sec: timeout.as_secs() as i64,
        tv_nsec: i64::from(timeout.subsec_nanos()),
    };
    Ok(rustix::event::poll(&mut fds, Some(&ts))? > 0)
}

/// Waits for this process's child `pid`; returns its wait status.
pub fn waitpid(pid: i32) -> io::Result<i32> {
    let mut status = 0;
    loop {
        // SAFETY: plain syscall.
        if unsafe { libc::waitpid(pid, &mut status, 0) } >= 0 {
            return Ok(status);
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// SIGKILLs every thread in the cgroup tree at `dir` (by `cgroup.threads`,
/// which threaded cgroups have too, unlike `cgroup.kill`) until it is
/// empty or `timeout` passed. Returns whether it is empty.
pub fn kill_cgroup_tree(dir: &Path, timeout: Duration) -> bool {
    fn tids(dir: &Path, out: &mut Vec<i32>) {
        let threads = std::fs::read_to_string(dir.join("cgroup.threads")).unwrap_or_default();
        out.extend(threads.lines().filter_map(|l| l.trim().parse::<i32>().ok()));
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                tids(&e.path(), out);
            }
        }
    }
    let step = Duration::from_millis(20);
    let mut waited = Duration::ZERO;
    loop {
        let mut v = Vec::new();
        tids(dir, &mut v);
        if v.is_empty() {
            return true;
        }
        if waited >= timeout {
            return false;
        }
        for tid in v {
            if let Some(pid) = rustix::process::Pid::from_raw(tid) {
                let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
            }
        }
        std::thread::sleep(step);
        waited += step;
    }
}

/// Removes an empty directory (a cgroup).
pub fn remove_dir(path: &Path) -> io::Result<()> {
    std::fs::remove_dir(path)
}
