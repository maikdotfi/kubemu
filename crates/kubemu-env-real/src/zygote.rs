//! The zygote (PLAN.md §2.1, ADR 0016): a single-threaded fork server,
//! forked before any thread exists. Every later fork comes from it.
//!
//! This module is the mechanism only: fork, the socket, fd passing, the
//! reaper. What a request means is the caller's [`Handler`]
//! (`kubemu-runtime`), which runs in a short-lived worker the zygote forks
//! per request.
//!
//! Wire format on the `SOCK_SEQPACKET` socket, one packet per message, up
//! to [`MAX_MESSAGE`] bytes and [`MAX_FDS`] fds:
//! - main → zygote: `id` (u64 LE) then the request;
//! - zygote → main: `0`, `id`, reply (the worker's, with its fds); `1`,
//!   `pid` (i32 LE), wait `status` (i32 LE) for every process the zygote
//!   reaps that is not a worker; `2`, `id`, `status` when a worker exited
//!   without replying.
//!
//! Only the zygote writes to the main socket, and it reports an exit as
//! soon as it reaps it, so an exit always arrives before any later reply
//! naming a process that reuses its pid.
//!
//! A request whose `id` has [`SPAWN`] set forks another zygote instead of
//! a worker ([`Zygote::spawn`]): the request is its `on_close`, the reply
//! its pid with the main end of its socket. Each cluster of a process gets
//! one (ADR 0033), all forked from the one started before any thread.

use std::collections::BTreeMap;
use std::io::{self, IoSlice, IoSliceMut};
use std::mem::MaybeUninit;
use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, OwnedFd};

use rustix::event::{PollFd, PollFlags, poll};
use rustix::net::{
    AddressFamily, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
    SendAncillaryMessage, SendFlags, SocketFlags, SocketType, recvmsg, sendmsg, socketpair,
};

/// Largest message, in bytes.
pub const MAX_MESSAGE: usize = 64 << 10;
/// Most fds attached to one message.
pub const MAX_FDS: usize = 8;

/// Marks a request that forks a zygote rather than a worker.
pub const SPAWN: u64 = 1 << 63;

/// Runs one request in a worker: request bytes and fds in, reply bytes and
/// fds out. It may block; it must not start threads that outlive it.
pub type Handler = fn(&[u8], Vec<OwnedFd>) -> (Vec<u8>, Vec<OwnedFd>);

/// The main process's end of a running zygote.
#[derive(Debug)]
pub struct Zygote {
    pid: i32,
    socket: OwnedFd,
    /// Zygotes spawned so far, for their request ids.
    spawned: u64,
}

/// A message from the zygote.
#[derive(Debug)]
pub enum Message {
    Reply {
        id: u64,
        payload: Vec<u8>,
        fds: Vec<OwnedFd>,
    },
    /// A process other than a worker exited (a container's init).
    Exited { pid: i32, status: i32 },
    /// The worker for request `id` exited (wait status `status`) without
    /// replying.
    WorkerFailed { id: u64, status: i32 },
}

/// Forks the zygote. Must be called while the process has one thread;
/// fails otherwise. `on_close` is a request the zygote runs itself, after
/// killing every process it has, when the main process goes away.
pub fn start(handler: Handler, on_close: Vec<u8>) -> io::Result<Zygote> {
    let threads = std::fs::read_dir("/proc/self/task")?.count();
    if threads != 1 {
        return Err(io::Error::other(format!(
            "the zygote must be forked before any thread starts ({threads} threads running)"
        )));
    }
    let (main, zyg) = socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    )?;
    // SAFETY: the process has one thread (checked above), so the child is
    // a complete copy and may do anything.
    match unsafe { libc::fork() } {
        -1 => Err(io::Error::last_os_error()),
        0 => {
            drop(main);
            serve(zyg, handler, &on_close)
        }
        pid => {
            drop(zyg);
            Ok(Zygote {
                pid,
                socket: main,
                spawned: 0,
            })
        }
    }
}

impl Zygote {
    pub fn pid(&self) -> i32 {
        self.pid
    }

    /// The socket, blocking (tests and simple callers).
    pub fn socket(&self) -> BorrowedFd<'_> {
        self.socket.as_fd()
    }

    /// Forks another zygote from this one, with its own socket and
    /// `on_close`. Only for a zygote whose socket is still blocking and
    /// used by nobody else; exits it reports meanwhile are dropped (its
    /// only other children are zygotes it spawned).
    pub fn spawn(&mut self, on_close: &[u8]) -> io::Result<Zygote> {
        self.spawned += 1;
        let id = SPAWN | self.spawned;
        send_request(self.socket.as_fd(), id, on_close, &[])?;
        loop {
            match recv_message(self.socket.as_fd())? {
                Some(Message::Reply {
                    id: got,
                    payload,
                    mut fds,
                }) if got == id => {
                    let pid = payload
                        .get(..4)
                        .and_then(|b| b.try_into().ok())
                        .map(i32::from_le_bytes);
                    return match (pid, fds.pop()) {
                        (Some(pid), Some(socket)) => Ok(Zygote {
                            pid,
                            socket,
                            spawned: 0,
                        }),
                        _ => Err(io::Error::other("malformed spawn reply")),
                    };
                }
                Some(Message::WorkerFailed { id: got, .. }) if got == id => {
                    return Err(io::Error::other("the zygote could not fork"));
                }
                Some(_) => {}
                None => return Err(io::Error::other("the zygote is gone")),
            }
        }
    }

    /// The socket, non-blocking, for an async reader.
    pub fn into_socket(self) -> io::Result<(i32, OwnedFd)> {
        rustix::io::ioctl_fionbio(&self.socket, true)?;
        Ok((self.pid, self.socket))
    }
}

/// Waits for the zygote (a child of this process) to exit.
pub fn wait(pid: i32) -> io::Result<i32> {
    let mut status = 0;
    // SAFETY: plain syscall on our own child.
    if unsafe { libc::waitpid(pid, &mut status, 0) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(status)
}

/// A container-style exit code from a wait status: the code, or 128 plus
/// the signal.
pub fn exit_code(status: i32) -> i64 {
    if libc::WIFSIGNALED(status) {
        128 + i64::from(libc::WTERMSIG(status))
    } else {
        i64::from(libc::WEXITSTATUS(status))
    }
}

fn send(sock: BorrowedFd<'_>, bytes: &[u8], fds: &[OwnedFd]) -> io::Result<()> {
    if bytes.len() > MAX_MESSAGE || fds.len() > MAX_FDS {
        return Err(io::Error::other("zygote message too large"));
    }
    let mut space = [MaybeUninit::<u8>::uninit(); rustix::cmsg_space!(ScmRights(MAX_FDS))];
    let mut anc = SendAncillaryBuffer::new(&mut space);
    let borrowed: Vec<BorrowedFd<'_>> = fds.iter().map(AsFd::as_fd).collect();
    if !borrowed.is_empty() {
        anc.push(SendAncillaryMessage::ScmRights(&borrowed));
    }
    sendmsg(sock, &[IoSlice::new(bytes)], &mut anc, SendFlags::NOSIGNAL)?;
    Ok(())
}

/// One packet, or `None` at end-of-file.
fn recv(sock: BorrowedFd<'_>, flags: RecvFlags) -> io::Result<Option<(Vec<u8>, Vec<OwnedFd>)>> {
    let mut space = [MaybeUninit::<u8>::uninit(); rustix::cmsg_space!(ScmRights(MAX_FDS))];
    let mut anc = RecvAncillaryBuffer::new(&mut space);
    let mut buf = vec![0u8; MAX_MESSAGE];
    let r = recvmsg(
        sock,
        &mut [IoSliceMut::new(&mut buf)],
        &mut anc,
        flags | RecvFlags::CMSG_CLOEXEC,
    )?;
    let mut fds = Vec::new();
    for m in anc.drain() {
        if let RecvAncillaryMessage::ScmRights(f) = m {
            fds.extend(f);
        }
    }
    if r.bytes == 0 && fds.is_empty() {
        return Ok(None);
    }
    buf.truncate(r.bytes);
    Ok(Some((buf, fds)))
}

/// Sends request `id` (main side; the socket is non-blocking, so this may
/// fail with `WouldBlock`).
pub fn send_request(
    sock: BorrowedFd<'_>,
    id: u64,
    request: &[u8],
    fds: &[OwnedFd],
) -> io::Result<()> {
    let mut b = id.to_le_bytes().to_vec();
    b.extend_from_slice(request);
    send(sock, &b, fds)
}

/// Tells the zygote at the other end of `sock` that its main process is
/// done with it, as if the socket closed: it kills what it runs, cleans
/// up and exits, while copies of the socket stay open.
pub fn close(sock: BorrowedFd<'_>) -> io::Result<()> {
    rustix::net::shutdown(sock, rustix::net::Shutdown::Write)?;
    Ok(())
}

/// Reads one message (main side), or `None` when the zygote is gone.
pub fn recv_message(sock: BorrowedFd<'_>) -> io::Result<Option<Message>> {
    let Some((b, fds)) = recv(sock, RecvFlags::empty())? else {
        return Ok(None);
    };
    let bad = || io::Error::other("malformed zygote message");
    let u64_at = |i: usize| -> io::Result<u64> {
        Ok(u64::from_le_bytes(
            b.get(i..i + 8)
                .ok_or_else(bad)?
                .try_into()
                .map_err(|_| bad())?,
        ))
    };
    let i32_at = |i: usize| -> io::Result<i32> {
        Ok(i32::from_le_bytes(
            b.get(i..i + 4)
                .ok_or_else(bad)?
                .try_into()
                .map_err(|_| bad())?,
        ))
    };
    match b.first() {
        Some(0) => Ok(Some(Message::Reply {
            id: u64_at(1)?,
            payload: b[9..].to_vec(),
            fds,
        })),
        Some(1) => Ok(Some(Message::Exited {
            pid: i32_at(1)?,
            status: i32_at(5)?,
        })),
        Some(2) => Ok(Some(Message::WorkerFailed {
            id: u64_at(1)?,
            status: i32_at(9)?,
        })),
        _ => Err(bad()),
    }
}

#[derive(Debug)]
struct Worker {
    id: u64,
    sock: OwnedFd,
    replied: bool,
}

/// Signals blocked in the zygote and handled through a signalfd.
fn sigchld_set() -> libc::sigset_t {
    // SAFETY: sigset_t is plain data, initialised by sigemptyset.
    unsafe {
        let mut set = MaybeUninit::<libc::sigset_t>::zeroed().assume_init();
        libc::sigemptyset(&mut set);
        libc::sigaddset(&mut set, libc::SIGCHLD);
        set
    }
}

/// What a worker (and every container process it starts) inherits must
/// look like a fresh process: no blocked signals, default dispositions.
fn reset_signals() {
    let set = sigchld_set();
    // SAFETY: plain syscalls on this process's own signal state.
    unsafe {
        libc::sigprocmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
        for s in [libc::SIGPIPE, libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            libc::signal(s, libc::SIG_DFL);
        }
    }
}

fn exit_now(code: i32) -> ! {
    // SAFETY: ends the process without running the parent's destructors.
    unsafe { libc::_exit(code) }
}

fn forward(main: BorrowedFd<'_>, id: u64, payload: &[u8], fds: &[OwnedFd]) -> io::Result<()> {
    let mut b = vec![0u8];
    b.extend_from_slice(&id.to_le_bytes());
    b.extend_from_slice(payload);
    send(main, &b, fds)
}

/// The zygote's main loop.
fn serve(main: OwnedFd, handler: Handler, on_close: &[u8]) -> ! {
    let _ = rustix::process::setsid();
    let _ = rustix::process::set_child_subreaper(rustix::process::Pid::from_raw(1));
    let _ = rustix::thread::set_name(c"kubemu-zygote");
    let set = sigchld_set();
    // SAFETY: blocking SIGCHLD and reading it from a signalfd; the zygote
    // has one thread.
    let sigfd = unsafe {
        libc::sigprocmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
        for s in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            libc::signal(s, libc::SIG_IGN);
        }
        let fd = libc::signalfd(-1, &set, libc::SFD_CLOEXEC | libc::SFD_NONBLOCK);
        if fd < 0 {
            exit_now(1);
        }
        OwnedFd::from_raw_fd(fd)
    };
    let mut workers: BTreeMap<i32, Worker> = BTreeMap::new();
    // Zygotes this one spawned: they clean up after themselves.
    let mut zygotes = std::collections::BTreeSet::new();
    loop {
        let mut ready = vec![false; workers.len()];
        let (main_ready, sig_ready) = {
            let mut fds = vec![
                PollFd::new(&main, PollFlags::IN),
                PollFd::new(&sigfd, PollFlags::IN),
            ];
            fds.extend(
                workers
                    .values()
                    .map(|w| PollFd::new(&w.sock, PollFlags::IN)),
            );
            match poll(&mut fds, None) {
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => continue,
                Err(_) => break,
            }
            for (i, f) in fds[2..].iter().enumerate() {
                ready[i] = !f.revents().is_empty();
            }
            (!fds[0].revents().is_empty(), !fds[1].revents().is_empty())
        };
        if main_ready {
            match recv(main.as_fd(), RecvFlags::DONTWAIT) {
                Ok(Some((b, fds))) if b.len() >= 8 => {
                    let id = u64::from_le_bytes(b[..8].try_into().unwrap_or_default());
                    if id & SPAWN != 0 {
                        let ok = match spawn_zygote(handler, &main, &sigfd, &workers, &b[8..]) {
                            Some((pid, sock)) => {
                                zygotes.insert(pid);
                                forward(main.as_fd(), id, &pid.to_le_bytes(), &[sock])
                            }
                            None => send_failed(main.as_fd(), id, 255),
                        };
                        if ok.is_err() {
                            break;
                        }
                    } else if let Some((pid, w)) =
                        spawn_worker(handler, main.as_fd(), id, &b[8..], fds)
                    {
                        workers.insert(pid, w);
                    } else if send_failed(main.as_fd(), id, 255).is_err() {
                        break;
                    }
                }
                Ok(Some(_)) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted
                    ) => {}
                Ok(None) | Err(_) => break,
            }
        }
        let mut lost = false;
        for (w, _) in workers.values_mut().zip(&ready).filter(|(_, r)| **r) {
            lost |= relay(main.as_fd(), w).is_err();
        }
        if sig_ready {
            let mut buf = [0u8; 128];
            while rustix::io::read(&sigfd, &mut buf).is_ok_and(|n| n > 0) {}
            lost |= reap(main.as_fd(), &mut workers, &mut zygotes).is_err();
        }
        if lost {
            break;
        }
    }
    shutdown(handler, on_close, &zygotes)
}

/// Forks a zygote that serves a new socket, whose main end it returns.
fn spawn_zygote(
    handler: Handler,
    main: &OwnedFd,
    sigfd: &OwnedFd,
    workers: &BTreeMap<i32, Worker>,
    on_close: &[u8],
) -> Option<(i32, OwnedFd)> {
    let (ours, theirs) = socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    )
    .ok()?;
    // SAFETY: the zygote has one thread.
    match unsafe { libc::fork() } {
        -1 => None,
        0 => {
            drop(ours);
            // SAFETY: the new zygote never uses its parent's sockets or
            // signalfd; their owners live on in frames serve never leaves.
            unsafe {
                libc::close(main.as_raw_fd());
                libc::close(sigfd.as_raw_fd());
                for w in workers.values() {
                    libc::close(w.sock.as_raw_fd());
                }
            }
            serve(theirs, handler, on_close)
        }
        pid => Some((pid, ours)),
    }
}

/// Forwards a worker's reply, if one is waiting.
fn relay(main: BorrowedFd<'_>, w: &mut Worker) -> io::Result<()> {
    if w.replied {
        return Ok(());
    }
    if let Ok(Some((b, fds))) = recv(w.sock.as_fd(), RecvFlags::DONTWAIT) {
        w.replied = true;
        forward(main, w.id, &b, &fds)?;
    }
    Ok(())
}

fn send_failed(main: BorrowedFd<'_>, id: u64, status: i32) -> io::Result<()> {
    let mut b = vec![2u8];
    b.extend_from_slice(&id.to_le_bytes());
    b.extend_from_slice(&status.to_le_bytes());
    send(main, &b, &[])
}

fn reap(
    main: BorrowedFd<'_>,
    workers: &mut BTreeMap<i32, Worker>,
    zygotes: &mut std::collections::BTreeSet<i32>,
) -> io::Result<()> {
    loop {
        let mut status = 0;
        // SAFETY: plain syscall.
        let pid = unsafe { libc::waitpid(-1, &mut status, libc::WNOHANG) };
        if pid <= 0 {
            return Ok(());
        }
        zygotes.remove(&pid);
        if let Some(mut w) = workers.remove(&pid) {
            relay(main, &mut w)?;
            if !w.replied {
                send_failed(main, w.id, status)?;
            }
        } else {
            let mut b = vec![1u8];
            b.extend_from_slice(&pid.to_le_bytes());
            b.extend_from_slice(&status.to_le_bytes());
            send(main, &b, &[])?;
        }
    }
}

fn spawn_worker(
    handler: Handler,
    main: BorrowedFd<'_>,
    id: u64,
    req: &[u8],
    fds: Vec<OwnedFd>,
) -> Option<(i32, Worker)> {
    let (ours, theirs) = socketpair(
        AddressFamily::UNIX,
        SocketType::SEQPACKET,
        SocketFlags::CLOEXEC,
        None,
    )
    .ok()?;
    // SAFETY: the zygote has one thread.
    match unsafe { libc::fork() } {
        -1 => None,
        0 => {
            drop(ours);
            // The main socket must close when the zygote dies, not when its
            // slowest worker does.
            // SAFETY: the worker never uses the zygote's main socket.
            unsafe { libc::close(main.as_raw_fd()) };
            reset_signals();
            let (reply, rfds) = handler(req, fds);
            let code = i32::from(send(theirs.as_fd(), &reply, &rfds).is_err());
            exit_now(code)
        }
        pid => Some((
            pid,
            Worker {
                id,
                sock: ours,
                replied: false,
            },
        )),
    }
}

/// Pids of this process's children.
fn children() -> Vec<i32> {
    let me = std::process::id();
    std::fs::read_to_string(format!("/proc/{me}/task/{me}/children"))
        .unwrap_or_default()
        .split_whitespace()
        .filter_map(|p| p.parse().ok())
        .collect()
}

/// The main process is gone: kill everything but the zygotes spawned
/// (which see it too and clean up after themselves), wait for all of
/// them, clean up, exit.
fn shutdown(handler: Handler, on_close: &[u8], zygotes: &std::collections::BTreeSet<i32>) -> ! {
    loop {
        let kids = children();
        for &pid in kids.iter().filter(|p| !zygotes.contains(p)) {
            // SAFETY: plain syscall on our own child.
            unsafe { libc::kill(pid, libc::SIGKILL) };
        }
        let mut status = 0;
        // SAFETY: plain syscall.
        let r = unsafe { libc::waitpid(-1, &mut status, 0) };
        if r < 0 && io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
            break;
        }
    }
    if !on_close.is_empty() {
        let _ = handler(on_close, Vec::new());
    }
    exit_now(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes() {
        assert_eq!(exit_code(3 << 8), 3);
        assert_eq!(exit_code(libc::SIGKILL), 137);
        assert_eq!(exit_code(libc::SIGTERM), 143);
        assert_eq!(exit_code(0), 0);
    }
}
