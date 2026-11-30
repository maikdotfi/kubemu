//! What the shell needs from a container runtime to serve pod streams
//! (ADR 0021): [`PodStreams`], and [`SimStreams`] for the sim executor.
//!
//! The core has already resolved the request (`kubemu_api::StreamRequest`):
//! which pod, container and container instance. Implementations only open
//! the bytes.

use std::fmt;
use std::io;
use std::pin::Pin;

use kubemu_api::{LogRequest, PodRef, StdStreams};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub type Reader = Pin<Box<dyn AsyncRead + Send>>;
pub type Writer = Pin<Box<dyn AsyncWrite + Send>>;
pub type Fut<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// A bidirectional byte stream (a port-forwarded connection).
pub trait Conn: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Conn for T {}

/// A started exec, or an attach to a container's own stdio.
pub struct Process {
    /// Present when stdin was asked for; dropping it closes the process's
    /// stdin.
    pub stdin: Option<Writer>,
    pub stdout: Option<Reader>,
    pub stderr: Option<Reader>,
    /// The exit code; for an attach, 0 once the container's output ends.
    pub exit: Fut<io::Result<i64>>,
}

impl fmt::Debug for Process {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Process")
            .field("stdin", &self.stdin.is_some())
            .field("stdout", &self.stdout.is_some())
            .field("stderr", &self.stderr.is_some())
            .finish_non_exhaustive()
    }
}

/// A container runtime's streams, as the shell sees them.
pub trait PodStreams: Send + Sync + fmt::Debug {
    /// The CRI-format log of container instance `log.container_id`.
    fn log(&self, pod: &PodRef, log: &LogRequest) -> Fut<io::Result<Reader>>;
    /// Runs `command` in the running container instance `container_id`.
    fn exec(
        &self,
        pod: &PodRef,
        container: &str,
        container_id: &str,
        command: &[String],
        streams: StdStreams,
    ) -> Fut<io::Result<Process>>;
    /// Attaches to the container's own stdin and output.
    fn attach(
        &self,
        pod: &PodRef,
        container: &str,
        container_id: &str,
        streams: StdStreams,
    ) -> Fut<io::Result<Process>>;
    /// A connection to `localhost:<port>` inside the pod's network
    /// namespace.
    fn port_forward(&self, pod: &PodRef, port: u16) -> Fut<io::Result<Box<dyn Conn>>>;
}

/// Streams of the sim executor, which runs no processes (ADR 0021): logs
/// are lifecycle lines from the container instance's state, exec runs a
/// few builtins, attach and port-forward echo. Everything says it is the
/// sim.
#[derive(Debug, Default)]
pub struct SimStreams;

/// What every sim stream says about itself.
pub const SIM_NOTE: &str = "the sim executor runs no processes (use --executor real)";

/// `metav1.Time` to the CRI log's RFC 3339 with nanoseconds.
fn cri_time(t: &str) -> String {
    format!("{}.000000000Z", t.trim_end_matches('Z'))
}

/// The sim's log of a container instance: when it started, and how it
/// ended.
pub fn sim_log(log: &LogRequest) -> String {
    let c = &log.container;
    let mut out = String::new();
    let (started, finished) = match (log.state.get("running"), log.state.get("terminated")) {
        (Some(r), _) => (r["startedAt"].as_str(), None),
        (None, Some(t)) => (t["startedAt"].as_str(), Some(t)),
        (None, None) => (None, None),
    };
    if let Some(s) = started {
        out.push_str(&format!(
            "{} stdout F kubemu sim: container {c} started; {SIM_NOTE}\n",
            cri_time(s)
        ));
    }
    if let Some(t) = finished
        && let Some(at) = t["finishedAt"].as_str()
    {
        out.push_str(&format!(
            "{} stdout F kubemu sim: container {c} exited with code {} ({})\n",
            cri_time(at),
            t["exitCode"].as_i64().unwrap_or(0),
            t["reason"].as_str().unwrap_or("")
        ));
    }
    out
}

/// A process whose stdio are in-memory pipes; `run` gets the other ends.
fn sim_process<F>(streams: StdStreams, run: F) -> Process
where
    F: FnOnce(Reader, Writer, Writer) -> Fut<i64> + Send + 'static,
{
    let (stdin_w, stdin_r) = tokio::io::duplex(64 << 10);
    let (stdout_w, stdout_r) = tokio::io::duplex(64 << 10);
    let (stderr_w, stderr_r) = tokio::io::duplex(64 << 10);
    let exit = tokio::spawn(run(
        Box::pin(stdin_r),
        Box::pin(stdout_w),
        Box::pin(stderr_w),
    ));
    Process {
        stdin: streams.stdin.then(|| Box::pin(stdin_w) as Writer),
        stdout: Some(Box::pin(stdout_r)),
        stderr: Some(Box::pin(stderr_r)),
        exit: Box::pin(async move { exit.await.map_err(io::Error::other) }),
    }
}

/// The sim's exec builtins: `echo`, `cat`, `true`, `false`, `hostname`
/// and `sh -c 'exit N'`; anything else exits 127.
fn sim_exec(
    pod: &str,
    command: &[String],
) -> impl FnOnce(Reader, Writer, Writer) -> Fut<i64> + use<> {
    let pod = pod.to_owned();
    let command = command.to_vec();
    move |mut stdin, mut stdout, mut stderr| {
        Box::pin(async move {
            let args: Vec<&str> = command.iter().map(String::as_str).collect();
            let shell_exit = match args.as_slice() {
                ["sh" | "/bin/sh", "-c", script] => script
                    .trim()
                    .strip_prefix("exit")
                    .and_then(|n| n.trim().parse::<i64>().ok()),
                _ => None,
            };
            let (out, code) = match args.as_slice() {
                ["echo", rest @ ..] => (format!("{}\n", rest.join(" ")), 0),
                ["true"] => (String::new(), 0),
                ["false"] => (String::new(), 1),
                ["hostname"] => (format!("{pod}\n"), 0),
                ["cat"] => {
                    let _ = tokio::io::copy(&mut stdin, &mut stdout).await;
                    (String::new(), 0)
                }
                _ => match shell_exit {
                    Some(n) => (String::new(), n),
                    None => {
                        let msg = format!("kubemu sim: {}: {SIM_NOTE}\n", args.join(" "));
                        let _ = stderr.write_all(msg.as_bytes()).await;
                        (String::new(), 127)
                    }
                },
            };
            let _ = stdout.write_all(out.as_bytes()).await;
            code
        })
    }
}

impl PodStreams for SimStreams {
    fn log(&self, _pod: &PodRef, log: &LogRequest) -> Fut<io::Result<Reader>> {
        let text = sim_log(log).into_bytes();
        Box::pin(async move { Ok(Box::pin(io::Cursor::new(text)) as Reader) })
    }

    fn exec(
        &self,
        pod: &PodRef,
        _container: &str,
        _container_id: &str,
        command: &[String],
        streams: StdStreams,
    ) -> Fut<io::Result<Process>> {
        let p = sim_process(streams, sim_exec(&pod.name, command));
        Box::pin(async move { Ok(p) })
    }

    fn attach(
        &self,
        _pod: &PodRef,
        container: &str,
        _container_id: &str,
        streams: StdStreams,
    ) -> Fut<io::Result<Process>> {
        let banner =
            format!("kubemu sim: attached to {container}, which echoes stdin; {SIM_NOTE}\n");
        let p = sim_process(streams, move |mut stdin, mut stdout, _| {
            Box::pin(async move {
                let _ = stdout.write_all(banner.as_bytes()).await;
                if streams.stdin {
                    let _ = tokio::io::copy(&mut stdin, &mut stdout).await;
                } else {
                    // Like a container that never writes again, until the
                    // client goes away.
                    while stdout.write(b"").await.is_ok() {
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    }
                }
                0
            })
        });
        Box::pin(async move { Ok(p) })
    }

    fn port_forward(&self, _pod: &PodRef, _port: u16) -> Fut<io::Result<Box<dyn Conn>>> {
        let (client, mut server) = tokio::io::duplex(64 << 10);
        tokio::spawn(async move {
            let mut buf = vec![0; 16 << 10];
            loop {
                match server.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        if server.write_all(&buf[..n]).await.is_err() {
                            break;
                        }
                    }
                }
            }
            let _ = server.shutdown().await;
        });
        Box::pin(async move { Ok(Box::new(client) as Box<dyn Conn>) })
    }
}
