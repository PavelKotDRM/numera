//! The CLI and desktop use the same listener lifecycle. Bind every requested
//! endpoint before reporting readiness. Dropping the owner stops the server.
use super::{Gate, Settings, channels, config::Prepared, local, routes};
use crate::limits;
use axum::{Extension, Router, http::Version};
use hyper_util::{
    rt::{TokioExecutor, TokioIo, TokioTimer},
    server::{
        conn::auto::Builder,
        graceful::{GracefulShutdown, Watcher},
    },
    service::TowerToHyperService,
};
use std::{
    io,
    net::SocketAddr,
    sync::{Arc, atomic::Ordering::Relaxed, mpsc},
    thread,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::{TcpListener, TcpStream},
    sync::{Notify, OwnedSemaphorePermit, oneshot},
    time::timeout,
};
use tokio_rustls::TlsAcceptor;
use tokio_util::io::{InspectReader, InspectWriter};

#[derive(Debug, Clone, serde::Serialize)]
pub struct ServerStats {
    pub endpoints: Vec<String>,
    pub uptime_seconds: u64,
    pub connections: usize,
    pub websockets: usize,
    pub active: usize,
    pub calls: u64,
    pub unauthorized: u64,
    pub limited: u64,
    pub authenticated: bool,
}

pub struct RunningServer {
    endpoints: Vec<String>,
    started: Instant,
    active_config: Prepared,
    shutdown: Option<oneshot::Sender<()>>,
    worker: Option<thread::JoinHandle<io::Result<()>>>,
}

impl RunningServer {
    /// Start on a dedicated runtime. No process signal handlers are installed.
    pub fn start(settings: &Settings, token: Option<&str>) -> io::Result<Self> {
        Self::launch(settings.prepare(token)?)
    }

    fn launch(prepared: Prepared) -> io::Result<Self> {
        let active_config = prepared.clone();
        let (shutdown, stop) = oneshot::channel();
        let (ready, receive) = mpsc::sync_channel(1);
        let worker = thread::Builder::new()
            .name("numera-server".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()?;
                runtime.block_on(async move {
                    let (sockets, endpoints) = Listeners::bind(&prepared.gate.settings).await?;
                    if ready.send(endpoints).is_err() {
                        return Ok(());
                    }
                    sockets.serve(prepared, stop).await
                })
            })?;
        let Ok(endpoints) = receive.recv() else {
            join(worker)?;
            return Err(io::Error::other("server startup"));
        };
        Ok(Self {
            endpoints,
            active_config,
            started: Instant::now(),
            shutdown: Some(shutdown),
            worker: Some(worker),
        })
    }

    pub fn endpoints(&self) -> &[String] {
        &self.endpoints
    }

    /// Settings accepted at the last successful start. File paths are
    /// included, but the contents of keys and tokens are never returned.
    pub fn settings(&self) -> &Settings {
        &self.active_config.gate.settings
    }

    // Only the local GUI can restore its own masked input. A credential
    // read from disk must stay in the file, never in the editable field.
    #[cfg(feature = "gui")]
    pub(crate) fn session_token(&self) -> Option<&str> {
        if self.settings().token_file.is_some() {
            return None;
        }
        self.active_config.gate.token.as_deref()
    }

    /// Validate first and restore the previous credentials and listeners on a bind failure.
    pub fn restart(&mut self, settings: &Settings, token: Option<&str>) -> io::Result<()> {
        let next = settings.prepare(token)?;
        self.finish()?;
        match Self::launch(next) {
            Ok(server) => {
                *self = server;
                Ok(())
            }
            Err(error) => {
                *self = Self::launch(self.active_config.clone())
                    .map_err(|other| io::Error::other(format!("{error} (restore: {other})")))?;
                Err(error)
            }
        }
    }

    pub fn stats(&self) -> ServerStats {
        let g = &self.active_config.gate;
        ServerStats {
            endpoints: self.endpoints.clone(),
            uptime_seconds: self.started.elapsed().as_secs(),
            connections: g.settings.max_connections - g.connections.available_permits(),
            websockets: g.settings.max_connections - g.sessions.available_permits(),
            active: g.settings.max_in_flight - g.active.available_permits(),
            calls: g.calls.load(Relaxed),
            unauthorized: g.denied.load(Relaxed),
            limited: g.limited.load(Relaxed),
            authenticated: g.token.is_some(),
        }
    }

    pub fn is_finished(&self) -> bool {
        self.worker
            .as_ref()
            .is_none_or(thread::JoinHandle::is_finished)
    }

    fn finish(&mut self) -> io::Result<()> {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(worker) = self.worker.take() {
            join(worker)?;
        }
        Ok(())
    }

    pub fn stop(mut self) -> io::Result<()> {
        self.finish()
    }
}

fn join(worker: thread::JoinHandle<io::Result<()>>) -> io::Result<()> {
    worker
        .join()
        .map_err(|_| io::Error::other("server thread terminated"))?
}

impl Drop for RunningServer {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

struct Listeners {
    http: Option<TcpListener>,
    tcp: Option<TcpListener>,
    local: Option<local::Listener>,
}

async fn bind(
    address: Option<SocketAddr>,
    scheme: &str,
    endpoints: &mut Vec<String>,
) -> io::Result<Option<TcpListener>> {
    let Some(address) = address else {
        return Ok(None);
    };
    let socket = TcpListener::bind(address)
        .await
        .map_err(|e| io::Error::new(e.kind(), format!("{scheme}://{address}: {e}")))?;
    endpoints.push(format!("{scheme}://{}", socket.local_addr()?));
    Ok(Some(socket))
}

async fn accept(listener: &Option<TcpListener>) -> io::Result<TcpStream> {
    match listener {
        Some(listener) => Ok(listener.accept().await?.0),
        None => std::future::pending().await,
    }
}

async fn accept_local(listener: &mut Option<local::Listener>) -> io::Result<local::Stream> {
    match listener {
        Some(listener) => listener.accept().await,
        None => std::future::pending().await,
    }
}

impl Listeners {
    async fn bind(settings: &Settings) -> io::Result<(Self, Vec<String>)> {
        let mut endpoints = Vec::new();
        let tls = settings.tls_cert.is_some();
        let http = bind(
            settings.bind,
            if tls { "https" } else { "http" },
            &mut endpoints,
        )
        .await?;
        let tcp = bind(
            settings.tcp_bind,
            if tls { "tls" } else { "tcp" },
            &mut endpoints,
        )
        .await?;
        let local = if let Some(path) = &settings.local {
            endpoints.push(format!("local:{}", path.display()));
            Some(local::Listener::bind(path)?)
        } else {
            None
        };
        Ok((Self { http, tcp, local }, endpoints))
    }

    async fn serve(
        mut self,
        prepared: Prepared,
        mut stop: oneshot::Receiver<()>,
    ) -> io::Result<()> {
        let Prepared {
            gate,
            https,
            tls_tcp,
        } = prepared;
        let app = routes(gate.clone());
        let graceful = GracefulShutdown::new();
        loop {
            tokio::select! {
                _ = &mut stop => break,
                result = accept(&self.http) => {
                    let stream = match result {
                        Ok(stream) => stream,
                        Err(e) if transient(&e) => continue,
                        Err(e) => return Err(e),
                    };
                    if let Some(permit) = connection(&gate) {
                        let app = app.clone().layer(Extension(channels::Connection(Arc::new(permit))));
                        let idle = Duration::from_secs(gate.settings.idle_seconds);
                        tokio::spawn(web(stream, https.clone(), app, idle, graceful.watcher()));
                    }
                }
                result = accept(&self.tcp) => {
                    let stream = match result {
                        Ok(stream) => stream,
                        Err(e) if transient(&e) => continue,
                        Err(e) => return Err(e),
                    };
                    if let Some(permit) = connection(&gate) {
                        tokio::spawn(tcp(stream, tls_tcp.clone(), gate.clone(), permit));
                    }
                }
                result = accept_local(&mut self.local) => {
                    let stream = result?;
                    if let Some(permit) = connection(&gate) {
                        let gate = gate.clone();
                        tokio::spawn(async move {
                            let _permit = permit;
                            let _ = channels::framed(stream, gate).await;
                        });
                    }
                }
            }
        }
        drop(self);
        let _ = timeout(limits::HTTP_TIME, graceful.shutdown()).await;
        Ok(())
    }
}

fn transient(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::ConnectionAborted
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::Interrupted
            | io::ErrorKind::WouldBlock
    )
}

fn connection(gate: &Gate) -> Option<OwnedSemaphorePermit> {
    gate.connections
        .clone()
        .try_acquire_owned()
        .map_err(|_| {
            gate.limited.fetch_add(1, Relaxed);
        })
        .ok()
}

async fn tcp(
    stream: TcpStream,
    tls: Option<TlsAcceptor>,
    gate: Arc<Gate>,
    _permit: OwnedSemaphorePermit,
) {
    if let Some(tls) = tls {
        if let Ok(Ok(stream)) = timeout(limits::HTTP_TIME, tls.accept(stream)).await {
            let _ = channels::framed(stream, gate).await;
        }
    } else {
        let _ = channels::framed(stream, gate).await;
    }
}

async fn web(
    stream: TcpStream,
    tls: Option<TlsAcceptor>,
    app: Router,
    idle: Duration,
    watcher: Watcher,
) {
    if let Some(tls) = tls {
        if let Ok(Ok(stream)) = timeout(limits::HTTP_TIME, tls.accept(stream)).await {
            let version = match stream.get_ref().1.alpn_protocol() {
                Some(b"h2") => Version::HTTP_2,
                _ => Version::HTTP_11,
            };
            http(stream, app.layer(Extension(version)), idle, watcher).await;
        }
    } else {
        http(stream, app, idle, watcher).await;
    }
}

async fn http<S: AsyncRead + AsyncWrite + Send + Unpin + 'static>(
    stream: S,
    app: Router,
    idle: Duration,
    watcher: Watcher,
) {
    // The idle clock also covers incomplete HTTP/2 prefaces and stalled writes.
    let activity = Arc::new(Notify::new());
    let read = activity.clone();
    let write = activity.clone();
    let stream = InspectReader::new(stream, move |_| read.notify_one());
    let stream = InspectWriter::new(stream, move |_| write.notify_one());
    let mut builder = Builder::new(TokioExecutor::new());
    builder
        .http1()
        .timer(TokioTimer::new())
        .header_read_timeout(limits::HTTP_TIME)
        .max_buf_size(limits::REQUEST_BYTES);
    builder
        .http2()
        .timer(TokioTimer::new())
        .max_concurrent_streams(32)
        .max_header_list_size(limits::REQUEST_BYTES as u32);
    let service = TowerToHyperService::new(app);
    let connection = builder.serve_connection_with_upgrades(TokioIo::new(stream), service);
    let idle_timeout = async { while timeout(idle, activity.notified()).await.is_ok() {} };
    tokio::select! {
        _ = watcher.watch(connection) => (),
        _ = idle_timeout => (),
    }
}
