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
/// `dir/{net,ipc,uts}` so containers join them by path. With `net`, the
/// pod shares that pinned network namespace instead of a new one (a
/// `hostNetwork` pod and its cluster's, ADR 0042). The calling process (a
/// zygote worker) is left in the new namespaces.
pub fn create_pod_namespaces(dir: &Path, hostname: &str, net: Option<&Path>) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for ns in ["net", "ipc", "uts"] {
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join(ns))?;
    }
    let mut flags = rustix::thread::UnshareFlags::NEWIPC | rustix::thread::UnshareFlags::NEWUTS;
    if net.is_none() {
        flags |= rustix::thread::UnshareFlags::NEWNET;
    }
    // SAFETY: no file-descriptor table or fs sharing changes; the worker
    // has one thread.
    unsafe { rustix::thread::unshare_unsafe(flags)? };
    rustix::system::sethostname(hostname.as_bytes())?;
    match net {
        Some(net) => rustix::mount::mount_bind(net, dir.join("net"))?,
        None => {
            loopback_up()?;
            rustix::mount::mount_bind("/proc/self/ns/net", dir.join("net"))?;
        }
    }
    for ns in ["ipc", "uts"] {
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

/// Gives a pipe (or file) to `uid:gid`, as runc's `fixStdioPermissions`
/// does for a container's stdio, so a non-root process can reopen it
/// through `/dev/stdout` or `/proc/self/fd`.
pub fn fchown(fd: BorrowedFd<'_>, uid: u32, gid: u32) -> io::Result<()> {
    Ok(rustix::fs::fchown(
        fd,
        Some(rustix::fs::Uid::from_raw(uid)),
        Some(rustix::fs::Gid::from_raw(gid)),
    )?)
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

/// A network namespace held open by fd, with one long-lived thread inside
/// it that creates sockets on request (ADR 0032). A socket stays in the
/// namespace it was created in, so callers bind or connect what the thread
/// hands back from any thread, and the namespace of every other thread is
/// left alone.
#[derive(Debug)]
pub struct NetNs {
    fd: OwnedFd,
    path: Option<PathBuf>,
    jobs: std::sync::mpsc::Sender<Job>,
}

type Job = Box<dyn FnOnce() + Send>;

impl NetNs {
    /// Creates a namespace, brings its `lo` up and pins it by bind-mounting
    /// it at `path` (created, with its parents), so `nsenter --net=<path>`
    /// and zygote workers ([`enter_netns`]) reach it. Dropping the `NetNs`
    /// unmounts and removes `path`.
    pub fn create(path: &Path) -> io::Result<Self> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        let p = path.to_owned();
        Self::start(Some(path.to_owned()), move || {
            // SAFETY: only the network namespace, of this thread alone.
            unsafe { rustix::thread::unshare_unsafe(rustix::thread::UnshareFlags::NEWNET)? };
            loopback_up()?;
            rustix::mount::mount_bind("/proc/thread-self/ns/net", &p)?;
            Ok(())
        })
        .inspect_err(|_| remove_pinned_netns(path))
    }

    /// The calling thread's namespace, such as the host's, behind the same
    /// interface.
    pub fn current() -> io::Result<Self> {
        Self::start(None, || Ok(()))
    }

    /// Starts the thread, which runs `enter` and then serves jobs. A new
    /// thread starts in its creator's namespace.
    fn start(
        path: Option<PathBuf>,
        enter: impl FnOnce() -> io::Result<()> + Send + 'static,
    ) -> io::Result<Self> {
        let (jobs, rx) = std::sync::mpsc::channel::<Job>();
        let (ready_tx, ready) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("kubemu-netns".into())
            .spawn(move || {
                let fd = enter().and_then(|()| {
                    Ok(OwnedFd::from(std::fs::File::open(
                        "/proc/thread-self/ns/net",
                    )?))
                });
                let ok = fd.is_ok();
                let _ = ready_tx.send(fd);
                if ok {
                    for job in rx {
                        job();
                    }
                }
            })?;
        let fd = ready
            .recv()
            .map_err(|_| io::Error::other("the network namespace thread died"))??;
        Ok(Self { fd, path, jobs })
    }

    /// Where the namespace is pinned, if it was created here.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Runs `f` on the namespace's thread and returns its result: what it
    /// creates there (sockets, netlink and nftables sockets, `/proc/sys/net`
    /// files) belongs to the namespace. `f` must be short: every caller of
    /// this namespace waits behind it.
    pub fn run<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static) -> io::Result<T> {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        self.jobs
            .send(Box::new(move || {
                let _ = tx.send(f());
            }))
            .map_err(|_| io::Error::other("the network namespace thread is gone"))?;
        rx.recv()
            .map_err(|_| io::Error::other("the network namespace thread is gone"))
    }

    /// A bound, non-blocking TCP listener in this namespace.
    pub fn bind_tcp(&self, addr: std::net::SocketAddr) -> io::Result<crate::net::Listener> {
        self.run(move || crate::net::bind_tcp(&addr.to_string()))?
    }

    /// A bound, non-blocking UDP socket in this namespace.
    pub fn bind_udp(&self, addr: std::net::SocketAddr) -> io::Result<std::net::UdpSocket> {
        self.run(move || crate::net::bind_udp(addr))?
    }
}

/// Connections from this namespace: the socket is made on its thread, the
/// connect waits on the caller's.
impl crate::net::Dialer for NetNs {
    fn connect_tcp_timeout(
        &self,
        addr: std::net::SocketAddr,
        timeout: Duration,
    ) -> io::Result<std::net::TcpStream> {
        use rustix::net::{AddressFamily, SocketFlags, SocketType};
        let family = match addr {
            std::net::SocketAddr::V4(_) => AddressFamily::INET,
            std::net::SocketAddr::V6(_) => AddressFamily::INET6,
        };
        let fd = self.run(move || {
            rustix::net::socket_with(
                family,
                SocketType::STREAM,
                SocketFlags::CLOEXEC | SocketFlags::NONBLOCK,
                None,
            )
        })??;
        match rustix::net::connect(&fd, &addr) {
            Ok(()) => {}
            Err(rustix::io::Errno::INPROGRESS) => {
                let ts = rustix::event::Timespec {
                    tv_sec: timeout.as_secs() as i64,
                    tv_nsec: i64::from(timeout.subsec_nanos()),
                };
                let mut fds = [rustix::event::PollFd::new(
                    &fd,
                    rustix::event::PollFlags::OUT,
                )];
                if rustix::event::poll(&mut fds, Some(&ts))? == 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        "connection timed out",
                    ));
                }
                rustix::net::sockopt::socket_error(&fd)??;
            }
            Err(e) => return Err(e.into()),
        }
        Ok(std::net::TcpStream::from(fd))
    }
}

impl AsFd for NetNs {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.fd.as_fd()
    }
}

impl Drop for NetNs {
    fn drop(&mut self) {
        if let Some(p) = &self.path {
            remove_pinned_netns(p);
        }
    }
}

/// Unpins a network namespace pinned at `path` and removes the file; the
/// namespace, and every link in it, goes once nothing else holds it.
pub fn remove_pinned_netns(path: &Path) {
    let _ = unmount(path);
    let _ = std::fs::remove_file(path);
}
