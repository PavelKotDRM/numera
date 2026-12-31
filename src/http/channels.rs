//! Long-lived channels have one outstanding operation per peer. The shared
//! conversion semaphore is held while working, never while awaiting input.
use super::{Gate, HttpResponse, Work, calls, failure, limited};
use crate::{Error, ErrorCode, Response, UiLanguage, limits};
use axum::{
    Extension,
    extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade, close_code},
    http::{HeaderMap, StatusCode, header},
};
use std::{io, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    sync::OwnedSemaphorePermit,
    time::timeout,
};

#[derive(Clone)]
pub(super) struct Connection(pub Arc<OwnedSemaphorePermit>);

fn denied(lang: UiLanguage) -> Error {
    Error::new(ErrorCode::Unauthorized, lang.bearer_required())
}

async fn process(
    gate: &Arc<Gate>,
    lang: UiLanguage,
    bytes: Vec<u8>,
) -> Result<Option<String>, Error> {
    if !gate.charge(1) {
        return Err(lang.with_current(|| Error::limit("rate")));
    }
    let work = gate.acquire(lang)?;
    let gate = gate.clone();
    timeout(
        limits::HTTP_TIME,
        work.run(move || calls::message(&bytes, &gate)),
    )
    .await
    .map_err(|_| lang.with_current(|| Error::limit("http_time")))??
}

pub(super) async fn upgrade(
    Extension(work): Extension<Work>,
    connection: Option<Extension<Connection>>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> HttpResponse {
    let gate = work.gate.clone();
    let lang = work.lang;
    let mut origins = headers.get_all(header::ORIGIN).iter();
    if let Some(origin) = origins.next()
        && (origins.next().is_some()
            || !gate
                .settings
                .ws_origins
                .iter()
                .any(|o| o.as_bytes().eq_ignore_ascii_case(origin.as_bytes())))
    {
        gate.denied
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        return failure(
            StatusCode::FORBIDDEN,
            Error::new(ErrorCode::Unauthorized, lang.server_ws_denied()),
        );
    }
    let Ok(session) = gate.sessions.clone().try_acquire_owned() else {
        return limited(lang, StatusCode::TOO_MANY_REQUESTS, "connections");
    };
    ws.max_frame_size(limits::REQUEST_BYTES)
        .max_message_size(limits::REQUEST_BYTES)
        .on_upgrade(move |socket| async move {
            let _slot = connection.map(|Extension(Connection(permit))| permit);
            let _session = session;
            websocket(socket, gate, lang).await;
        })
}

async fn websocket(mut socket: WebSocket, gate: Arc<Gate>, lang: UiLanguage) {
    let idle = Duration::from_secs(gate.settings.idle_seconds);
    loop {
        let reply = match timeout(idle, socket.recv()).await {
            Ok(Some(Ok(Message::Text(text)))) => {
                match process(&gate, lang, text.as_bytes().to_vec()).await {
                    Ok(Some(data)) => Message::Text(data.into()),
                    Ok(None) => continue,
                    Err(e) => {
                        let close = e.field.as_deref() == Some("rate");
                        let text = calls::encoded(Response::from(Err(e)));
                        if close {
                            let _ =
                                timeout(limits::HTTP_TIME, socket.send(Message::Text(text.into())))
                                    .await;
                            break;
                        }
                        Message::Text(text.into())
                    }
                }
            }
            Ok(Some(Ok(Message::Ping(_) | Message::Pong(_)))) if gate.charge(1) => continue,
            Ok(Some(Ok(Message::Binary(_)))) => Message::Close(Some(CloseFrame {
                code: close_code::UNSUPPORTED,
                reason: "UTF-8 JSON".into(),
            })),
            _ => break,
        };
        let closing = matches!(reply, Message::Close(_));
        if !matches!(
            timeout(limits::HTTP_TIME, socket.send(reply)).await,
            Ok(Ok(()))
        ) || closing
        {
            break;
        }
    }
}

async fn line<S: AsyncRead + Unpin>(
    stream: &mut BufReader<S>,
    idle: Duration,
    max: usize,
) -> io::Result<Option<Vec<u8>>> {
    let mut buf = Vec::new();
    let n = timeout(
        idle,
        (&mut *stream)
            .take(max as u64 + 2)
            .read_until(b'\n', &mut buf),
    )
    .await??;
    if n == 0 {
        return Ok(None);
    }
    if buf.pop() != Some(b'\n') {
        return Err(io::ErrorKind::InvalidData.into());
    }
    if buf.last() == Some(&b'\r') {
        buf.pop();
    }
    if buf.len() > max {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(Some(buf))
}

async fn send_line<S: AsyncWrite + Unpin>(stream: &mut S, mut data: String) -> io::Result<()> {
    data.push('\n');
    timeout(limits::HTTP_TIME, async {
        stream.write_all(data.as_bytes()).await?;
        stream.flush().await
    })
    .await?
}

/// TCP and local IPC use LF-delimited UTF-8. Never pass the authentication
/// line into the conversion engine or reflect credentials in diagnostics.
pub(super) async fn framed<S: AsyncRead + AsyncWrite + Unpin>(
    stream: S,
    gate: Arc<Gate>,
) -> io::Result<()> {
    let mut stream = BufReader::new(stream);
    let lang = UiLanguage::default();
    if gate.token.is_some() {
        let authorized = gate.charge(1) && {
            let header = line(&mut stream, limits::HTTP_TIME, 300).await?;
            gate.authorized(
                header
                    .as_deref()
                    .and_then(|b| std::str::from_utf8(b).ok())
                    .and_then(|s| s.strip_prefix("Authorization: ")),
            )
        };
        if !authorized {
            return send_line(
                stream.get_mut(),
                calls::encoded(Response::from(Err(denied(lang)))),
            )
            .await;
        }
        send_line(stream.get_mut(), r#"{"status":"authenticated"}"#.into()).await?;
    }
    let idle = Duration::from_secs(gate.settings.idle_seconds);
    loop {
        let input = match line(&mut stream, idle, limits::REQUEST_BYTES).await {
            Ok(Some(data)) => data,
            Ok(None) => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                let err = calls::encoded(Response::from(Err(Error::limit("request_bytes"))));
                return send_line(stream.get_mut(), err).await;
            }
            Err(e) => return Err(e),
        };
        match process(&gate, lang, input).await {
            Ok(Some(data)) => send_line(stream.get_mut(), data).await?,
            Ok(None) => (),
            Err(e) => {
                let close = e.field.as_deref() == Some("rate");
                send_line(stream.get_mut(), calls::encoded(Response::from(Err(e)))).await?;
                if close {
                    return Ok(());
                }
            }
        }
    }
}
