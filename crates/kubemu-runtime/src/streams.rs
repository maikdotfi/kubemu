//! `kubectl logs|exec|attach|port-forward` for real pods (ADR 0021):
//! [`RealStreams`] implements the apiserver's `PodStreams` over the
//! executor's state.
//!
//! - **Logs**: the CRI file the executor writes for the instance.
//! - **Exec**: libcontainer's tenant in a zygote worker, with pipes handed
//!   back; the zygote reports the exit, as for containers.
//! - **Attach**: the container's output as the log copiers read it, and,
//!   with `stdin: true`, the write end of its stdin pipe (closed after the
//!   first attach ends when `stdinOnce`).
//! - **Port-forward**: a zygote worker dials `localhost:<port>` inside the
//!   pod's netns and hands the socket back.

use std::io::{self, Read};
use std::os::fd::OwnedFd;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};
use std::task::{Context, Poll};

use kubemu_api::{LogRequest, PodRef, StdStreams};
use kubemu_apiserver::streams::{Conn, Fut, PodStreams, Process, Reader, Writer};
use kubemu_controllers::kubelet::executor::ContainerState;
use kubemu_env_real::{fs, zygote};
use serde_json::json;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt, ReadBuf};
use tokio::net::unix::pipe;
use tokio::sync::{Mutex, broadcast, oneshot};

use crate::Inner;

/// A container's output lines for attached clients: (1 stdout | 2 stderr),
/// the line. Created by the first attach, so containers nobody attaches to
/// do not hold its buffer (#57).
pub(crate) type Attached = Arc<OnceLock<broadcast::Sender<(u8, Arc<[u8]>)>>>;

/// What `kubectl attach` reaches of a running container.
#[derive(Debug)]
pub(crate) struct Attach {
    /// Output lines as the log copiers read them.
    pub(crate) out: Attached,
    /// The write end of its stdin, with `stdin: true`.
    stdin: Option<Arc<Mutex<Option<pipe::Sender>>>>,
    stdin_once: bool,
}

impl Attach {
    pub(crate) fn new(stdin: Option<OwnedFd>, stdin_once: bool) -> Self {
        let stdin = stdin
            .and_then(|fd| pipe::Sender::from_owned_fd(fd).ok())
            .map(|s| Arc::new(Mutex::new(Some(s))));
        Self {
            out: Arc::default(),
            stdin,
            stdin_once,
        }
    }
}

#[derive(Debug)]
pub(crate) struct RealStreams {
    pub(crate) inner: Arc<Inner>,
}

/// A regular file read as it grows: at its end, reads return 0 and later
/// reads see what was appended (`follow`). Reads are short and local, so
/// they run inline.
struct FileReader<F>(F);

impl<F: Read + Unpin> AsyncRead for FileReader<F> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let n = self.0.read(buf.initialize_unfilled())?;
        buf.advance(n);
        Poll::Ready(Ok(()))
    }
}

fn reader(fd: OwnedFd) -> io::Result<Reader> {
    Ok(Box::pin(pipe::Receiver::from_owned_fd(fd)?))
}

impl RealStreams {
    /// Checks that container instance `id` of the pod runs here.
    fn running(&self, pod: &PodRef, container: &str, id: &str) -> io::Result<()> {
        let s = self.inner.lock();
        let ok = s
            .pods
            .get(&pod.uid)
            .and_then(|p| p.containers.get(container))
            .is_some_and(|c| c.id == id && matches!(c.state, ContainerState::Running { .. }));
        match ok {
            true => Ok(()),
            false => Err(io::Error::other(format!(
                "container {container:?} is not running"
            ))),
        }
    }
}

impl PodStreams for RealStreams {
    fn log(&self, pod: &PodRef, log: &LogRequest) -> Fut<io::Result<Reader>> {
        // IDs are `<pod uid>-<container>-<attempt>`; the file is
        // `<restartCount>.log`, attempt - 1 (ADR 0017).
        let attempt = log
            .container_id
            .rsplit('-')
            .next()
            .and_then(|a| a.parse::<u32>().ok())
            .unwrap_or(1);
        let meta =
            json!({"metadata": {"namespace": pod.namespace, "name": pod.name, "uid": pod.uid}});
        let path = self.inner.log_path(&meta, &log.container, attempt);
        let r = fs::open(&path).map(|f| Box::pin(FileReader(f)) as Reader);
        Box::pin(async move { r })
    }

    fn exec(
        &self,
        pod: &PodRef,
        container: &str,
        container_id: &str,
        command: &[String],
        streams: StdStreams,
    ) -> Fut<io::Result<Process>> {
        let ready = self.running(pod, container, container_id);
        let inner = Arc::clone(&self.inner);
        let req = json!({"op": "exec_stream", "root": inner.cfg.containers_dir(),
                         "id": container_id, "args": command});
        Box::pin(async move {
            ready?;
            let (v, fds) = inner.call(req).await.map_err(io::Error::other)?;
            let pid = v["pid"].as_i64().unwrap_or(0) as i32;
            let [stdin, stdout, stderr]: [OwnedFd; 3] = fds
                .try_into()
                .map_err(|_| io::Error::other("bad exec reply"))?;
            let (tx, rx) = oneshot::channel();
            {
                let mut s = inner.lock();
                match s.early.remove(&pid) {
                    Some(status) => {
                        let _ = tx.send(status);
                    }
                    None => {
                        s.execs.insert(pid, tx);
                    }
                }
            }
            let stdin = match streams.stdin {
                true => Some(Box::pin(pipe::Sender::from_owned_fd(stdin)?) as Writer),
                // Dropping it closes the process's stdin.
                false => None,
            };
            Ok(Process {
                stdin,
                stdout: Some(reader(stdout)?),
                stderr: Some(reader(stderr)?),
                exit: Box::pin(async move {
                    let status = rx
                        .await
                        .map_err(|_| io::Error::other("the zygote is gone"))?;
                    Ok(zygote::exit_code(status))
                }),
            })
        })
    }

    fn attach(
        &self,
        pod: &PodRef,
        container: &str,
        container_id: &str,
        streams: StdStreams,
    ) -> Fut<io::Result<Process>> {
        let found = self.running(pod, container, container_id).and_then(|()| {
            let s = self.inner.lock();
            let a = s
                .pods
                .get(&pod.uid)
                .and_then(|p| p.containers.get(container))
                .and_then(|c| c.attach.as_ref())
                .ok_or_else(|| io::Error::other("the container's output is not available"))?;
            let out = a.out.get_or_init(|| broadcast::channel(1024).0);
            Ok((out.subscribe(), a.stdin.clone(), a.stdin_once))
        });
        Box::pin(async move {
            let (mut out, stdin, stdin_once) = found?;
            let (out_w, out_r) = tokio::io::duplex(64 << 10);
            let (err_w, err_r) = tokio::io::duplex(64 << 10);
            let pump = tokio::spawn(async move {
                let (mut out_w, mut err_w) = (out_w, err_w);
                loop {
                    match out.recv().await {
                        Ok((1, b)) => {
                            if out_w.write_all(&b).await.is_err() {
                                break;
                            }
                        }
                        Ok((_, b)) => {
                            if err_w.write_all(&b).await.is_err() {
                                break;
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => {}
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
            let stdin = match (streams.stdin, stdin) {
                (true, Some(target)) => {
                    let (w, mut r) = tokio::io::duplex(64 << 10);
                    tokio::spawn(async move {
                        let mut buf = vec![0; 16 << 10];
                        loop {
                            let n = match r.read(&mut buf).await {
                                Ok(n) if n > 0 => n,
                                _ => break,
                            };
                            let mut t = target.lock().await;
                            let Some(p) = t.as_mut() else { break };
                            if p.write_all(&buf[..n]).await.is_err() {
                                break;
                            }
                        }
                        if stdin_once {
                            // Closes the container's stdin.
                            target.lock().await.take();
                        }
                    });
                    Some(Box::pin(w) as Writer)
                }
                _ => None,
            };
            Ok(Process {
                stdin,
                stdout: Some(Box::pin(out_r)),
                stderr: Some(Box::pin(err_r)),
                exit: Box::pin(async move {
                    let _ = pump.await;
                    Ok(0)
                }),
            })
        })
    }

    fn port_forward(&self, pod: &PodRef, port: u16) -> Fut<io::Result<Box<dyn Conn>>> {
        let inner = Arc::clone(&self.inner);
        let netns = inner.cfg.pods_dir().join(&pod.uid).join("ns").join("net");
        let known = inner.lock().pods.contains_key(&pod.uid);
        Box::pin(async move {
            if !known {
                return Err(io::Error::other("the pod has no sandbox"));
            }
            let (_, fds) = inner
                .call(json!({"op": "dial", "netns": netns, "port": port}))
                .await
                .map_err(io::Error::other)?;
            let fd = fds
                .into_iter()
                .next()
                .ok_or_else(|| io::Error::other("bad dial reply"))?;
            let s = tokio::net::TcpStream::from_std(kubemu_env_real::net::tcp_from_fd(fd)?)?;
            Ok(Box::new(s) as Box<dyn Conn>)
        })
    }
}
