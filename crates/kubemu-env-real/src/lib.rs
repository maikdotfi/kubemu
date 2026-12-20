//! Real [`Env`]: the one crate allowed across the determinism boundary.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::hash::{BuildHasher, Hasher};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use kubemu_env::{Clock, Env, MonoTime, Rng, WallTime, Xoshiro256StarStar};

#[derive(Debug)]
pub struct RealClock {
    origin: Instant,
}

impl Default for RealClock {
    fn default() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl Clock for RealClock {
    fn now(&self) -> MonoTime {
        MonoTime(u64::try_from(self.origin.elapsed().as_nanos()).unwrap_or(u64::MAX))
    }
    fn wall(&self) -> WallTime {
        let d = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        WallTime(u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
    }
}

/// Non-cryptographic RNG seeded from process entropy. The seed is exposed so
/// a real-mode run can still be logged and replayed.
#[derive(Debug)]
pub struct RealRng {
    seed: u64,
    inner: Mutex<Xoshiro256StarStar>,
}

impl RealRng {
    pub fn from_entropy() -> Self {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos(),
        );
        Self::from_seed(h.finish())
    }

    pub fn from_seed(seed: u64) -> Self {
        Self {
            seed,
            inner: Mutex::new(Xoshiro256StarStar::seed_from_u64(seed)),
        }
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }
}

impl Rng for RealRng {
    fn next_u64(&self) -> u64 {
        self.inner.lock().expect("rng poisoned").next_u64()
    }
}

/// Build a real Env. With `seed = None` the RNG is seeded from entropy.
pub fn real_env(seed: Option<u64>) -> (Env, u64) {
    let rng = seed.map_or_else(RealRng::from_entropy, RealRng::from_seed);
    let seed = rng.seed();
    (
        Env::new(Arc::new(RealClock::default()), Arc::new(rng)),
        seed,
    )
}

/// Spawns `program` with piped stdin and stdout and inherited stderr. All
/// process creation goes through this crate (ADR 0001); callers only use the
/// handles they are given.
pub fn spawn_piped(
    program: &std::path::Path,
    args: &[&str],
) -> std::io::Result<std::process::Child> {
    std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
}

/// Processes and pauses for real-mode tools such as the budget benchmarks
/// (`testing/bench`), which measure `kubemu up` from outside.
pub mod process {
    /// Spawns `program` with null stdin and stdout and piped stderr.
    pub fn spawn_stderr_piped(
        program: &std::path::Path,
        args: &[&str],
    ) -> std::io::Result<std::process::Child> {
        std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
    }

    /// Runs `program` to completion with null stdin, capturing its stdout
    /// and stderr.
    pub fn output(
        program: &std::path::Path,
        args: &[&str],
    ) -> std::io::Result<std::process::Output> {
        std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .output()
    }

    /// Runs `program` to completion with `input` on its stdin, capturing its
    /// stdout and stderr (`kubemu faults apply -f -` in `kubemu-helper`).
    pub fn output_with_stdin(
        program: &std::path::Path,
        args: &[&str],
        input: &[u8],
    ) -> std::io::Result<std::process::Output> {
        use std::io::Write;
        let mut child = std::process::Command::new(program)
            .args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()?;
        let written = child
            .stdin
            .take()
            .map_or(Ok(()), |mut s| s.write_all(input));
        let out = child.wait_with_output()?;
        // A program that exits without reading its stdin breaks the pipe;
        // its exit status and stderr say why.
        match written {
            Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e),
            _ => Ok(out),
        }
    }

    /// Reads `r` to its end on a thread of its own and drops what it reads,
    /// so a child that keeps logging to a pipe nobody reads never blocks.
    pub fn discard(mut r: impl std::io::Read + Send + 'static) {
        std::thread::spawn(move || std::io::copy(&mut r, &mut std::io::sink()));
    }

    /// Sends SIGINT, as Ctrl-C does (how `kubemu up` stops cleanly).
    pub fn interrupt(child: &std::process::Child) -> std::io::Result<()> {
        let pid = rustix::process::Pid::from_child(child);
        Ok(rustix::process::kill_process(
            pid,
            rustix::process::Signal::INT,
        )?)
    }

    /// Resident set size of a live process in bytes, from `/proc` (Linux).
    pub fn rss_bytes(pid: u32) -> std::io::Result<u64> {
        let status = std::fs::read_to_string(format!("/proc/{pid}/status"))?;
        status
            .lines()
            .find_map(|l| l.strip_prefix("VmRSS:"))
            .and_then(|v| v.trim().strip_suffix("kB"))
            .and_then(|kb| kb.trim().parse::<u64>().ok())
            .map(|kb| kb * 1024)
            .ok_or_else(|| std::io::Error::other("no VmRSS in /proc status"))
    }

    pub fn sleep(d: std::time::Duration) {
        std::thread::sleep(d);
    }

    /// Runs `f` on every item, on at most `workers` threads at once, and
    /// returns the results in item order once all have run. Blocking: for
    /// synchronous shell code (layer downloads) that is already off the
    /// async runtime. One item, or one worker, runs on the calling thread.
    pub fn map_concurrent<T: Sync, R: Send>(
        items: &[T],
        workers: usize,
        f: impl Fn(&T) -> R + Sync,
    ) -> Vec<R> {
        let workers = workers.min(items.len());
        if workers <= 1 {
            return items.iter().map(f).collect();
        }
        let next = std::sync::atomic::AtomicUsize::new(0);
        let out: Vec<std::sync::Mutex<Option<R>>> =
            items.iter().map(|_| std::sync::Mutex::new(None)).collect();
        std::thread::scope(|s| {
            for _ in 0..workers {
                s.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(item) = items.get(i) else { break };
                        let r = f(item);
                        *out[i].lock().unwrap_or_else(|e| e.into_inner()) = Some(r);
                    }
                });
            }
        });
        out.into_iter()
            .map(|m| {
                m.into_inner()
                    .unwrap_or_else(|e| e.into_inner())
                    .expect("every item ran")
            })
            .collect()
    }

    /// Whether this process runs as root (effective UID 0), which privileged
    /// paths such as rootful layer extraction need (ADR 0004).
    pub fn is_root() -> bool {
        rustix::process::geteuid().is_root()
    }
}

#[cfg(feature = "zygote")]
pub mod linux;
#[cfg(feature = "zygote")]
pub mod netlink;
#[cfg(feature = "zygote")]
pub mod zygote;

/// File access for build scripts (`build.rs`), which run at compile time
/// and so sit outside the runtime determinism boundary, but are linted like
/// everything else. Not for runtime code.
pub mod build_script {
    use std::path::{Path, PathBuf};

    /// `OUT_DIR`, as Cargo sets it for a running build script.
    pub fn out_dir() -> PathBuf {
        std::env::var_os("OUT_DIR")
            .map(PathBuf::from)
            .expect("OUT_DIR is set for build scripts")
    }

    /// Reads a file and tells Cargo to rerun the build script when it changes.
    pub fn read_tracked(path: &Path) -> std::io::Result<Vec<u8>> {
        println!("cargo::rerun-if-changed={}", path.display());
        std::fs::read(path)
    }

    /// Writes `contents` unless the file already holds exactly that, so
    /// dependents are not rebuilt for nothing.
    pub fn write_if_changed(path: &Path, contents: &[u8]) -> std::io::Result<()> {
        if std::fs::read(path).is_ok_and(|old| old == contents) {
            return Ok(());
        }
        std::fs::write(path, contents)
    }
}

/// Sockets for shell crates. They wrap the returned std sockets into
/// their async runtime (`tokio::net::TcpListener::from_std`).
pub mod net {
    /// Where a shell opens its outgoing TCP connections (ADR 0032): the
    /// host's network namespace ([`Host`]), or a cluster's
    /// (`linux::NetNs`, which reaches its pods and Services).
    pub trait Dialer: Send + Sync + std::fmt::Debug {
        /// A connected, non-blocking TCP stream, connecting within
        /// `timeout` (blocking; callers run it from `spawn_blocking`).
        fn connect_tcp_timeout(
            &self,
            addr: std::net::SocketAddr,
            timeout: std::time::Duration,
        ) -> std::io::Result<std::net::TcpStream>;
    }

    /// Connections from the host's network namespace, or rather from the
    /// calling thread's, which kubemu never moves.
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Host;

    impl Dialer for Host {
        fn connect_tcp_timeout(
            &self,
            addr: std::net::SocketAddr,
            timeout: std::time::Duration,
        ) -> std::io::Result<std::net::TcpStream> {
            connect_tcp_timeout(addr, timeout)
        }
    }

    /// A bound, non-blocking TCP listener, handed to a shell crate.
    #[derive(Debug)]
    pub struct Listener(std::net::TcpListener);

    impl Listener {
        pub fn local_addr(&self) -> std::io::Result<std::net::SocketAddr> {
            self.0.local_addr()
        }

        /// For `tokio::net::TcpListener::from_std`.
        pub fn into_std(self) -> std::net::TcpListener {
            self.0
        }
    }

    pub fn bind_tcp(addr: &str) -> std::io::Result<Listener> {
        let l = std::net::TcpListener::bind(addr)?;
        l.set_nonblocking(true)?;
        Ok(Listener(l))
    }

    /// Connects a non-blocking TCP stream (shell tests, clients).
    pub fn connect_tcp(addr: std::net::SocketAddr) -> std::io::Result<std::net::TcpStream> {
        let s = std::net::TcpStream::connect(addr)?;
        s.set_nonblocking(true)?;
        Ok(s)
    }

    /// A connected, non-blocking TCP stream, connecting within `timeout`
    /// (blocking; the Service proxy calls it from `spawn_blocking`).
    pub fn connect_tcp_timeout(
        addr: std::net::SocketAddr,
        timeout: std::time::Duration,
    ) -> std::io::Result<std::net::TcpStream> {
        let s = std::net::TcpStream::connect_timeout(&addr, timeout)?;
        s.set_nonblocking(true)?;
        Ok(s)
    }

    /// A non-blocking TCP stream from a connected socket's fd (one the
    /// zygote dialled inside a pod's netns, ADR 0021).
    pub fn tcp_from_fd(fd: std::os::fd::OwnedFd) -> std::io::Result<std::net::TcpStream> {
        let s = std::net::TcpStream::from(fd);
        s.set_nonblocking(true)?;
        Ok(s)
    }

    /// A bound, non-blocking UDP socket (cluster DNS), for
    /// `tokio::net::UdpSocket::from_std`.
    pub fn bind_udp(addr: std::net::SocketAddr) -> std::io::Result<std::net::UdpSocket> {
        let s = std::net::UdpSocket::bind(addr)?;
        s.set_nonblocking(true)?;
        Ok(s)
    }

    /// A TCP probe: connects within `timeout`.
    pub fn probe_tcp(
        addr: std::net::SocketAddr,
        timeout: std::time::Duration,
    ) -> std::io::Result<()> {
        std::net::TcpStream::connect_timeout(&addr, timeout).map(drop)
    }

    /// An HTTP probe: `GET path` with `headers` (a `Host` among them
    /// replaces the default), all within `timeout`; returns the status code.
    /// With `tls`, over TLS with that client configuration and server name
    /// (HTTPS probes; the kubelet does not verify the certificate, so the
    /// caller's configuration doesn't either).
    #[cfg(feature = "zygote")]
    pub fn probe_http(
        addr: std::net::SocketAddr,
        path: &str,
        headers: &[(String, String)],
        timeout: std::time::Duration,
        tls: Option<(
            std::sync::Arc<rustls::ClientConfig>,
            rustls::pki_types::ServerName<'static>,
        )>,
    ) -> std::io::Result<u16> {
        let s = std::net::TcpStream::connect_timeout(&addr, timeout)?;
        s.set_read_timeout(Some(timeout))?;
        s.set_write_timeout(Some(timeout))?;
        match tls {
            None => http_status(s, addr, path, headers),
            Some((cfg, name)) => {
                let conn =
                    rustls::ClientConnection::new(cfg, name).map_err(std::io::Error::other)?;
                http_status(rustls::StreamOwned::new(conn, s), addr, path, headers)
            }
        }
    }

    #[cfg(feature = "zygote")]
    fn http_status(
        mut s: impl std::io::Read + std::io::Write,
        addr: std::net::SocketAddr,
        path: &str,
        headers: &[(String, String)],
    ) -> std::io::Result<u16> {
        let mut req = format!("GET {path} HTTP/1.1\r\n");
        if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("host")) {
            req.push_str(&format!("Host: {addr}\r\n"));
        }
        if !headers
            .iter()
            .any(|(k, _)| k.eq_ignore_ascii_case("user-agent"))
        {
            req.push_str("User-Agent: kube-probe/1.37\r\n");
        }
        for (k, v) in headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        req.push_str("Connection: close\r\n\r\n");
        s.write_all(req.as_bytes())?;
        s.flush()?;
        let mut head = [0u8; 12];
        s.read_exact(&mut head)?;
        std::str::from_utf8(&head[9..12])
            .ok()
            .and_then(|c| c.parse().ok())
            .ok_or_else(|| std::io::Error::other("malformed HTTP status line"))
    }

    /// A blocking `GET` over a fresh connection; returns the status code
    /// (readiness probes in real-mode tools).
    pub fn http_get_status(addr: std::net::SocketAddr, path: &str) -> std::io::Result<u16> {
        use std::io::{Read, Write};
        let mut s = std::net::TcpStream::connect(addr)?;
        write!(
            s,
            "GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
        )?;
        let mut head = [0u8; 12];
        s.read_exact(&mut head)?;
        std::str::from_utf8(&head[9..12])
            .ok()
            .and_then(|c| c.parse().ok())
            .ok_or_else(|| std::io::Error::other("malformed HTTP status line"))
    }

    /// A blocking HTTP/1.0 `GET` (so the body is never chunked); returns the
    /// status code and the body (`kubemu kubeconfig` reading the CA).
    pub fn http_get(addr: &str, path: &str) -> std::io::Result<(u16, Vec<u8>)> {
        http_request(addr, "GET", path, None)
    }

    /// A blocking HTTP/1.0 request with an optional JSON body; returns the
    /// status code and the body (the CLI calling `kubemu up`'s control API).
    pub fn http_request(
        addr: &str,
        method: &str,
        path: &str,
        json: Option<&[u8]>,
    ) -> std::io::Result<(u16, Vec<u8>)> {
        use std::io::{Read, Write};
        let mut s = std::net::TcpStream::connect(addr)?;
        write!(s, "{method} {path} HTTP/1.0\r\nHost: {addr}\r\n")?;
        if let Some(b) = json {
            write!(
                s,
                "Content-Type: application/json\r\nContent-Length: {}\r\n",
                b.len()
            )?;
        }
        s.write_all(b"\r\n")?;
        if let Some(b) = json {
            s.write_all(b)?;
        }
        let mut raw = Vec::new();
        s.read_to_end(&mut raw)?;
        let bad = || std::io::Error::other("malformed HTTP response");
        let end = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or_else(bad)?;
        let status = std::str::from_utf8(raw.get(9..12).ok_or_else(bad)?)
            .ok()
            .and_then(|c| c.parse().ok())
            .ok_or_else(bad)?;
        Ok((status, raw.split_off(end + 4)))
    }
}

/// Files: what the CLI writes for the user (kubeconfigs), and the primitives
/// the image store (`kubemu-image`, ADR 0005) builds its layer store and layer
/// extraction from. Callers use the returned `File` handles only as
/// `Read`/`Write`.
pub mod fs {
    use std::ffi::OsString;
    use std::fs::File;
    use std::io;
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
    use std::path::Path;

    /// Writes `contents`, creating parent directories.
    pub fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, contents)
    }

    /// The system temporary directory (`$TMPDIR`, else `/tmp`).
    pub fn temp_dir() -> std::path::PathBuf {
        std::env::temp_dir()
    }

    pub fn read(path: &Path) -> io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    /// Opens a file for reading.
    pub fn open(path: &Path) -> io::Result<File> {
        File::open(path)
    }

    /// Creates a file for writing; fails if anything exists at `path`.
    pub fn create_new(path: &Path, mode: u32) -> io::Result<File> {
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(path)
    }

    /// Takes an exclusive `flock` on `path`, creating it and its parent
    /// directories, and waits while another process holds it. The lock
    /// lasts until the returned file is dropped, or the process dies.
    pub fn lock(path: &Path) -> io::Result<File> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        let f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        f.lock()?;
        Ok(f)
    }

    /// Creates one directory (the parent must exist).
    pub fn create_dir(path: &Path, mode: u32) -> io::Result<()> {
        std::fs::DirBuilder::new().mode(mode).create(path)
    }

    pub fn create_dir_all(path: &Path) -> io::Result<()> {
        std::fs::create_dir_all(path)
    }

    pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    pub fn remove_file(path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    /// Opens a file for appending, creating it (container logs).
    pub fn open_append(path: &Path) -> io::Result<File> {
        std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
    }

    /// A `File` over an fd this process owns (a pipe's read end).
    pub fn from_fd(fd: std::os::fd::OwnedFd) -> File {
        File::from(fd)
    }

    pub fn remove_dir_all(path: &Path) -> io::Result<()> {
        std::fs::remove_dir_all(path)
    }

    /// `lstat`: does not follow a final symlink.
    pub fn symlink_metadata(path: &Path) -> io::Result<std::fs::Metadata> {
        std::fs::symlink_metadata(path)
    }

    /// Entry names of a directory, sorted.
    pub fn read_dir_names(path: &Path) -> io::Result<Vec<OsString>> {
        let mut names = std::fs::read_dir(path)?
            .map(|e| e.map(|e| e.file_name()))
            .collect::<io::Result<Vec<_>>>()?;
        names.sort();
        Ok(names)
    }

    /// The absolute path with every symlink resolved.
    pub fn canonicalize(path: &Path) -> io::Result<std::path::PathBuf> {
        std::fs::canonicalize(path)
    }

    pub fn read_link(path: &Path) -> io::Result<std::path::PathBuf> {
        std::fs::read_link(path)
    }

    pub fn symlink(target: &Path, link: &Path) -> io::Result<()> {
        std::os::unix::fs::symlink(target, link)
    }

    pub fn hard_link(original: &Path, link: &Path) -> io::Result<()> {
        std::fs::hard_link(original, link)
    }

    /// Kinds of special file [`mknod`] creates.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum NodeKind {
        Char,
        Block,
        Fifo,
    }

    /// Creates a device node or FIFO. Device nodes need `CAP_MKNOD`, except
    /// a character device 0:0 (an overlayfs whiteout) on Linux 5.8+.
    pub fn mknod(path: &Path, kind: NodeKind, mode: u32, major: u32, minor: u32) -> io::Result<()> {
        use rustix::fs::{CWD, FileType, Mode, makedev, mknodat};
        let ft = match kind {
            NodeKind::Char => FileType::CharacterDevice,
            NodeKind::Block => FileType::BlockDevice,
            NodeKind::Fifo => FileType::Fifo,
        };
        mknodat(
            CWD,
            path,
            ft,
            Mode::from_raw_mode(mode & 0o7777),
            makedev(major, minor),
        )
        .map_err(io::Error::from)
    }

    /// Copies a regular file's contents and permission bits. On Linux this
    /// is `copy_file_range`, which shares the data (a reflink) on
    /// filesystems that can, such as btrfs and XFS, and copies it on others.
    pub fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
        std::fs::copy(from, to).map(drop)
    }

    /// `lchown`: changes the owner of a symlink itself, not its target.
    pub fn lchown(path: &Path, uid: u32, gid: u32) -> io::Result<()> {
        std::os::unix::fs::lchown(path, Some(uid), Some(gid))
    }

    /// `chmod`, including setuid, setgid and sticky bits. Follows symlinks,
    /// so callers skip it for them.
    pub fn chmod(path: &Path, mode: u32) -> io::Result<()> {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode & 0o7777))
    }

    /// Sets access and modification time without following a final symlink.
    pub fn set_mtime_nofollow(path: &Path, secs: i64, nanos: u32) -> io::Result<()> {
        use rustix::fs::{AtFlags, CWD, Timespec, Timestamps, utimensat};
        let t = Timespec {
            tv_sec: secs,
            tv_nsec: nanos.into(),
        };
        let times = Timestamps {
            last_access: t,
            last_modification: t,
        };
        utimensat(CWD, path, &times, AtFlags::SYMLINK_NOFOLLOW).map_err(io::Error::from)
    }

    /// `lsetxattr`. `trusted.*` names need `CAP_SYS_ADMIN`.
    pub fn lsetxattr(path: &Path, name: &str, value: &[u8]) -> io::Result<()> {
        rustix::fs::lsetxattr(path, name, value, rustix::fs::XattrFlags::empty())
            .map_err(io::Error::from)
    }

    /// `lgetxattr`; `None` when the attribute is not set.
    pub fn lgetxattr(path: &Path, name: &str) -> io::Result<Option<Vec<u8>>> {
        let mut buf = vec![0u8; 64 * 1024];
        match rustix::fs::lgetxattr(path, name, &mut buf[..]) {
            Ok(n) => {
                buf.truncate(n);
                Ok(Some(buf))
            }
            Err(rustix::io::Errno::NODATA) => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

/// A blocking HTTPS client for registry pulls (`kubemu-image`, ADR 0005).
/// Callers run it off the async runtime (`spawn_blocking`).
#[cfg(feature = "http")]
pub mod http {
    use std::io::{self, Read, Write};
    use std::net::{IpAddr, SocketAddr, TcpStream};
    use std::sync::Arc;
    use std::time::Duration;

    use ureq::unversioned::resolver::DefaultResolver;
    use ureq::unversioned::transport::{
        Buffers, ConnectProxyConnector, ConnectionDetails, Connector, LazyBuffers, NextTimeout,
        RustlsConnector, TcpConnector, Transport,
    };

    /// A response with its status, headers (names lowercased, in order) and
    /// a streaming body.
    pub struct Response {
        pub status: u16,
        pub headers: Vec<(String, String)>,
        pub body: Box<dyn Read + Send>,
    }

    impl std::fmt::Debug for Response {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("Response")
                .field("status", &self.status)
                .field("headers", &self.headers)
                .finish_non_exhaustive()
        }
    }

    /// Connections made somewhere other than the host's network namespace
    /// (ADR 0043): to the IPs `through` accepts, with `dialer`.
    pub struct Route {
        pub dialer: Arc<dyn crate::net::Dialer>,
        pub through: Box<dyn Fn(IpAddr) -> bool + Send + Sync>,
    }

    impl std::fmt::Debug for Route {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("Route")
                .field("dialer", &self.dialer)
                .finish_non_exhaustive()
        }
    }

    #[derive(Debug)]
    pub struct Client(ureq::Agent);

    const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

    impl Client {
        /// Follows up to 10 redirects, forwarding `Authorization` only to the
        /// same host (registries redirect blobs to object storage); honours
        /// the `*_PROXY` environment variables. Non-2xx statuses are returned
        /// as responses, not errors. URLs whose host is a literal IP that
        /// `route` takes are dialed through it, bypassing any proxy.
        pub fn new(user_agent: &str, route: Option<Route>) -> Self {
            let config = ureq::Agent::config_builder()
                .http_status_as_error(false)
                .max_redirects(10)
                .redirect_auth_headers(ureq::config::RedirectAuthHeaders::SameHost)
                .user_agent(user_agent)
                .timeout_connect(Some(CONNECT_TIMEOUT))
                .timeout_recv_response(Some(Duration::from_secs(60)))
                .build();
            let Some(route) = route else {
                return Self(config.into());
            };
            // ureq's default chain, with the routed connection first: a
            // connector that gets a transport passes it on unchanged.
            let connector =
                ().chain(Routed(route))
                    .chain(ConnectProxyConnector::default())
                    .chain(TcpConnector::default())
                    .chain(RustlsConnector::default());
            Self(ureq::Agent::with_parts(
                config,
                connector,
                DefaultResolver::default(),
            ))
        }

        pub fn get(&self, url: &str, headers: &[(&str, &str)]) -> io::Result<Response> {
            let mut req = self.0.get(url);
            for (k, v) in headers {
                req = req.header(*k, *v);
            }
            let res = req.call().map_err(|e| match e {
                ureq::Error::Io(e) => e,
                e => io::Error::other(e),
            })?;
            let status = res.status().as_u16();
            let headers = res
                .headers()
                .iter()
                .filter_map(|(k, v)| Some((k.as_str().to_owned(), v.to_str().ok()?.to_owned())))
                .collect();
            Ok(Response {
                status,
                headers,
                body: Box::new(res.into_body().into_reader()),
            })
        }
    }

    /// Whether `e`, from [`Client::get`] on an `https://` URL, means the
    /// server answered the TLS handshake with something other than TLS,
    /// such as a plain HTTP reply (rustls' `InvalidContentType`).
    pub fn plain_http_reply(e: &io::Error) -> bool {
        e.get_ref()
            .and_then(|inner| inner.downcast_ref::<rustls::Error>())
            == Some(&rustls::Error::InvalidMessage(
                rustls::InvalidMessage::InvalidContentType,
            ))
    }

    /// Opens the connection with the route's dialer when the URL's host is
    /// a literal IP it takes; otherwise leaves it to the rest of the chain.
    #[derive(Debug)]
    struct Routed(Route);

    impl Connector<()> for Routed {
        type Out = RoutedTransport;

        fn connect(
            &self,
            details: &ConnectionDetails,
            _: Option<()>,
        ) -> Result<Option<RoutedTransport>, ureq::Error> {
            let uri = details.uri;
            let Some(ip) = uri
                .host()
                .and_then(|h| h.trim_start_matches('[').trim_end_matches(']').parse().ok())
            else {
                return Ok(None);
            };
            if !(self.0.through)(ip) {
                return Ok(None);
            }
            let port = uri
                .port_u16()
                .unwrap_or(if details.needs_tls() { 443 } else { 80 });
            let timeout = details
                .timeout
                .not_zero()
                .map_or(CONNECT_TIMEOUT, |t| (*t).min(CONNECT_TIMEOUT));
            let stream = self
                .0
                .dialer
                .connect_tcp_timeout(SocketAddr::new(ip, port), timeout)?;
            // Dialers hand out non-blocking streams; ureq's I/O blocks with
            // socket timeouts.
            stream.set_nonblocking(false)?;
            stream.set_nodelay(true)?;
            let config = details.config;
            Ok(Some(RoutedTransport {
                stream,
                buffers: LazyBuffers::new(config.input_buffer_size(), config.output_buffer_size()),
            }))
        }
    }

    /// A blocking TCP stream as a ureq transport: what ureq's own TCP
    /// transport does, which it does not export.
    struct RoutedTransport {
        stream: TcpStream,
        buffers: LazyBuffers,
    }

    impl std::fmt::Debug for RoutedTransport {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("RoutedTransport")
                .field("stream", &self.stream)
                .finish_non_exhaustive()
        }
    }

    fn io_error(e: io::Error, timeout: NextTimeout) -> ureq::Error {
        match e.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => {
                ureq::Error::Timeout(timeout.reason)
            }
            _ => e.into(),
        }
    }

    impl Transport for RoutedTransport {
        fn buffers(&mut self) -> &mut dyn Buffers {
            &mut self.buffers
        }

        fn transmit_output(
            &mut self,
            amount: usize,
            timeout: NextTimeout,
        ) -> Result<(), ureq::Error> {
            let timeout = timeout.for_write();
            self.stream
                .set_write_timeout(timeout.not_zero().map(|t| *t))?;
            (&self.stream)
                .write_all(&self.buffers.output()[..amount])
                .map_err(|e| io_error(e, timeout))
        }

        fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, ureq::Error> {
            let timeout = timeout.for_read();
            self.stream
                .set_read_timeout(timeout.not_zero().map(|t| *t))?;
            let n = loop {
                match (&self.stream).read(self.buffers.input_append_buf()) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    r => break r.map_err(|e| io_error(e, timeout))?,
                }
            };
            self.buffers.input_appended(n);
            Ok(n > 0)
        }

        /// Open while a non-blocking peek finds neither EOF nor stray data.
        fn is_open(&mut self) -> bool {
            if self.stream.set_nonblocking(true).is_err() {
                return false;
            }
            let open = matches!(
                self.stream.peek(&mut [0u8; 1]),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock
            );
            self.stream.set_nonblocking(false).is_ok() && open
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Serves one connection: reads the request (or ClientHello), then
        /// writes `reply` and closes.
        fn serve_once(reply: &'static [u8]) -> SocketAddr {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = l.local_addr().unwrap();
            std::thread::spawn(move || {
                let (mut s, _) = l.accept().unwrap();
                let _ = s.read(&mut [0u8; 4096]);
                let _ = s.write_all(reply);
            });
            addr
        }

        #[test]
        fn tells_a_plain_http_reply_to_https_from_other_failures() {
            let client = Client::new("test", None);
            // registry:2's answer to a ClientHello.
            let http = serve_once(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n");
            let e = client.get(&format!("https://{http}/v2/"), &[]).unwrap_err();
            assert!(plain_http_reply(&e), "{e}");

            let closed = serve_once(b"");
            let e = client
                .get(&format!("https://{closed}/v2/"), &[])
                .unwrap_err();
            assert!(!plain_http_reply(&e), "{e}");
        }
    }
}
