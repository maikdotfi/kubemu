//! The zygote's protocol (ADR 0016), unprivileged: replies with fds, exits
//! of processes a worker leaves behind, workers that die without replying,
//! the cleanup when the main process goes away, and zygotes spawned from
//! the first, each cleaning up after itself. No test harness: the
//! zygote must be forked while the process has one thread.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::time::Duration;

use kubemu_env_real::zygote::{self, Message};

fn handler(req: &[u8], _fds: Vec<OwnedFd>) -> (Vec<u8>, Vec<OwnedFd>) {
    let req = std::str::from_utf8(req).unwrap();
    let (op, arg) = req.split_once(' ').unwrap_or((req, ""));
    match op {
        "echo" => {
            let (r, w) = kubemu_env_real::linux::pipe().unwrap();
            kubemu_env_real::fs::from_fd(w)
                .write_all(b"through a pipe")
                .unwrap();
            (arg.as_bytes().to_vec(), vec![r])
        }
        // Leaves a process behind that exits with `arg` or sleeps.
        "child" => match unsafe { libc::fork() } {
            0 => {
                if arg == "sleep" {
                    unsafe { libc::pause() };
                }
                unsafe { libc::_exit(arg.parse().unwrap()) }
            }
            pid => (pid.to_string().into_bytes(), Vec::new()),
        },
        "crash" => unsafe { libc::_exit(3) },
        "close" => {
            std::fs::write(arg, b"cleaned up").unwrap();
            (Vec::new(), Vec::new())
        }
        _ => panic!("unknown request {req}"),
    }
}

fn recv(z: &zygote::Zygote) -> Message {
    zygote::recv_message(z.socket())
        .unwrap()
        .expect("zygote alive")
}

/// Messages until the reply to `id`, collecting exits on the way.
fn reply(z: &zygote::Zygote, id: u64, exits: &mut Vec<(i32, i32)>) -> (Vec<u8>, Vec<OwnedFd>) {
    loop {
        match recv(z) {
            Message::Reply {
                id: i,
                payload,
                fds,
            } if i == id => return (payload, fds),
            Message::Exited { pid, status } => exits.push((pid, status)),
            m => panic!("unexpected {m:?}"),
        }
    }
}

fn main() {
    let marker = std::env::temp_dir().join(format!("kubemu-zygote-test-{}", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let mut z = zygote::start(handler, format!("close {}", marker.display()).into_bytes()).unwrap();
    let mut exits = Vec::new();

    // A spawned zygote serves requests on its own socket, and cleans up
    // when its socket closes, while the first one goes on.
    let spawned = |n: u32| marker.with_extension(format!("spawned-{n}"));
    let mut kids = Vec::new();
    for n in 0..2 {
        let _ = std::fs::remove_file(spawned(n));
        let k = z
            .spawn(format!("close {}", spawned(n).display()).as_bytes())
            .unwrap();
        zygote::send_request(k.socket(), 1, b"echo from a spawned zygote", &[]).unwrap();
        let (payload, _) = reply(&k, 1, &mut exits);
        assert_eq!(payload, b"from a spawned zygote");
        kids.push(k);
    }
    drop(kids.remove(0));
    wait_for(&spawned(0));

    zygote::send_request(z.socket(), 1, b"echo hello", &[]).unwrap();
    let (payload, fds) = reply(&z, 1, &mut exits);
    assert_eq!(payload, b"hello");
    let mut s = String::new();
    let mut f = kubemu_env_real::fs::from_fd(fds.into_iter().next().unwrap());
    f.read_to_string(&mut s).unwrap();
    assert_eq!(s, "through a pipe");

    // The worker's child outlives it; the zygote (a subreaper) reports its
    // exit, possibly before the reply that names it.
    zygote::send_request(z.socket(), 2, b"child 7", &[]).unwrap();
    let (payload, _) = reply(&z, 2, &mut exits);
    let pid: i32 = std::str::from_utf8(&payload).unwrap().parse().unwrap();
    while !exits.iter().any(|(p, _)| *p == pid) {
        match recv(&z) {
            Message::Exited { pid, status } => exits.push((pid, status)),
            m => panic!("unexpected {m:?}"),
        }
    }
    let status = exits.iter().find(|(p, _)| *p == pid).unwrap().1;
    assert_eq!(zygote::exit_code(status), 7);

    zygote::send_request(z.socket(), 3, b"crash", &[]).unwrap();
    match recv(&z) {
        Message::WorkerFailed { id, status } => {
            assert_eq!(id, 3);
            assert_eq!(zygote::exit_code(status), 3);
        }
        m => panic!("unexpected {m:?}"),
    }

    zygote::send_request(z.socket(), 4, b"child sleep", &[]).unwrap();
    let (payload, _) = reply(&z, 4, &mut exits);
    let sleeper: i32 = std::str::from_utf8(&payload).unwrap().parse().unwrap();

    // The main process goes away: the zygote kills what it has, runs the
    // close request and exits.
    let zpid = z.pid();
    drop(z);
    drop(kids);
    wait_for(&spawned(1));
    let status = zygote::wait(zpid).unwrap();
    assert_eq!(zygote::exit_code(status), 0);
    assert_eq!(std::fs::read(&marker).unwrap(), b"cleaned up");
    std::fs::remove_file(&marker).unwrap();
    std::thread::sleep(Duration::from_millis(50));
    assert_ne!(
        unsafe { libc::kill(sleeper, 0) },
        0,
        "sleeper survived the zygote"
    );
    println!("zygote protocol: ok");
}

/// Waits for a close request to write `marker`, then removes it.
fn wait_for(marker: &std::path::Path) {
    for _ in 0..200 {
        if std::fs::read(marker).is_ok_and(|b| b == b"cleaned up") {
            std::fs::remove_file(marker).unwrap();
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("{} was never written", marker.display());
}
