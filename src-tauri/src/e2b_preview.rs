use reqwest::{Client, Method, StatusCode};
use std::{
    io::{Cursor, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};
use std::{
    pin::Pin,
    task::{Context, Poll},
};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

const MAX_REQUEST_BYTES: usize = 2 * 1024 * 1024;
const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;
const MAX_HEADER_BYTES: usize = 64 * 1024;
const MAX_CONCURRENT_REQUESTS: usize = 16;

pub struct PreviewServer {
    pub url: String,
    shutdown: Arc<AtomicBool>,
}

impl PreviewServer {
    pub fn stop(self) {
        self.shutdown.store(true, Ordering::Release);
    }
}

pub async fn start(
    port: u16,
    sandbox_id: &str,
    domain: &str,
    traffic_token: &str,
) -> Result<PreviewServer, String> {
    if !(1024..=65535).contains(&port) {
        return Err("预览端口需在 1024 到 65535 之间。".into());
    }
    if !sandbox_id
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
        || sandbox_id.is_empty()
    {
        return Err("E2B 沙箱 ID 格式无效。".into());
    }
    if domain.is_empty()
        || domain.len() > 255
        || !domain
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '.' || ch == '-')
        || domain.starts_with('.')
        || domain.ends_with('.')
    {
        return Err("E2B 沙箱域名格式无效。".into());
    }
    if traffic_token.is_empty()
        || traffic_token.len() > 2048
        || traffic_token.chars().any(char::is_control)
    {
        return Err("E2B 未返回有效的端口访问令牌，无法安全预览。".into());
    }
    let host = format!("{port}-{sandbox_id}.{domain}");
    let client = Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let check = client
        .get(format!("https://{host}/"))
        .header("e2b-traffic-access-token", traffic_token)
        .send()
        .await
        .map_err(|e| format!("无法访问远程端口 {port}：{e}"))?;
    if check.status() == StatusCode::BAD_GATEWAY || check.status() == StatusCode::NOT_FOUND {
        return Err(format!(
            "E2B 端口 {port} 没有响应；请先在沙箱中启动 Web 服务。"
        ));
    }
    drop(check);
    let listener =
        TcpListener::bind("127.0.0.1:0").map_err(|e| format!("无法启动本地预览代理：{e}"))?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let local_port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let route_key = uuid::Uuid::new_v4().simple().to_string();
    let shutdown = Arc::new(AtomicBool::new(false));
    let worker_stop = shutdown.clone();
    let active_requests = Arc::new(AtomicUsize::new(0));
    let token = traffic_token.to_owned();
    let route = format!("/{route_key}");
    let worker_route = route.clone();
    thread::Builder::new()
        .name("cupbox-e2b-preview".into())
        .spawn(move || {
            while !worker_stop.load(Ordering::Acquire) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        if active_requests.fetch_add(1, Ordering::AcqRel) >= MAX_CONCURRENT_REQUESTS
                        {
                            active_requests.fetch_sub(1, Ordering::AcqRel);
                            let mut stream = stream;
                            let _ = write_response(
                                &mut stream,
                                StatusCode::SERVICE_UNAVAILABLE,
                                "text/plain",
                                b"Too many preview requests.",
                                &[],
                                false,
                            );
                            continue;
                        }
                        let host = host.clone();
                        let token = token.clone();
                        let route = worker_route.clone();
                        let active = active_requests.clone();
                        let stop = worker_stop.clone();
                        if thread::Builder::new()
                            .name("cupbox-e2b-preview-request".into())
                            .spawn(move || {
                                handle_request(stream, &host, &token, &route, stop);
                                active.fetch_sub(1, Ordering::AcqRel);
                            })
                            .is_err()
                        {
                            active_requests.fetch_sub(1, Ordering::AcqRel);
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(30))
                    }
                    Err(_) => break,
                }
            }
        })
        .map_err(|e| format!("无法启动预览代理线程：{e}"))?;
    Ok(PreviewServer {
        url: format!("http://127.0.0.1:{local_port}{route}/"),
        shutdown,
    })
}

fn handle_request(
    mut stream: TcpStream,
    host: &str,
    token: &str,
    route: &str,
    shutdown: Arc<AtomicBool>,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(15)));
    let result =
        read_request(&mut stream).and_then(|(method, target, headers, body, raw_request)| {
            let Some(remote_path) = target.strip_prefix(route) else {
                return write_response(
                    &mut stream,
                    StatusCode::NOT_FOUND,
                    "text/plain",
                    b"Preview route not found.",
                    &[],
                    false,
                );
            };
            let remote_path = if remote_path.is_empty() || remote_path.starts_with('?') {
                format!("/{remote_path}")
            } else {
                remote_path.to_owned()
            };
            if !remote_path.starts_with('/')
                || remote_path.contains("\r")
                || remote_path.contains("\n")
                || remote_path.starts_with("//")
            {
                return write_response(
                    &mut stream,
                    StatusCode::BAD_REQUEST,
                    "text/plain",
                    b"Invalid path.",
                    &[],
                    false,
                );
            }
            if headers
                .get("upgrade")
                .is_some_and(|value| value.eq_ignore_ascii_case("websocket"))
                && headers.get("connection").is_some_and(|value| {
                    value
                        .to_ascii_lowercase()
                        .split(',')
                        .any(|part| part.trim() == "upgrade")
                })
            {
                return match websocket_response(
                    &mut stream,
                    host,
                    token,
                    &remote_path,
                    &headers,
                    raw_request,
                    shutdown,
                ) {
                    Ok(()) => Ok(()),
                    Err(_) => write_response(
                        &mut stream,
                        StatusCode::BAD_GATEWAY,
                        "text/plain",
                        b"The E2B WebSocket preview failed.",
                        &[],
                        false,
                    ),
                };
            }
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())?;
            let response = runtime.block_on(async {
                let client = Client::builder()
                    .https_only(true)
                    .redirect(reqwest::redirect::Policy::none())
                    .timeout(Duration::from_secs(15))
                    .build()
                    .map_err(|e| e.to_string())?;
                let method = Method::from_bytes(method.as_bytes()).map_err(|e| e.to_string())?;
                let url = format!("https://{host}{remote_path}");
                let mut request = client
                    .request(method.clone(), &url)
                    .header("e2b-traffic-access-token", token)
                    .header("accept-encoding", "identity");
                for key in ["accept", "content-type", "cookie", "origin", "referer"] {
                    if let Some(value) = headers.get(key) {
                        request = request.header(key, value);
                    }
                }
                if !body.is_empty() {
                    request = request.body(body);
                }
                let response = request.send().await.map_err(|e| e.to_string())?;
                if response
                    .content_length()
                    .is_some_and(|len| len > MAX_RESPONSE_BYTES as u64)
                {
                    return Err("Preview response exceeds 8 MiB.".to_string());
                }
                let status = response.status();
                let content_type = response
                    .headers()
                    .get(reqwest::header::CONTENT_TYPE)
                    .and_then(|value| value.to_str().ok())
                    .unwrap_or("application/octet-stream")
                    .to_owned();
                let location = response
                    .headers()
                    .get(reqwest::header::LOCATION)
                    .and_then(|value| value.to_str().ok())
                    .map(str::to_owned);
                let mut response = response;
                let mut bytes = Vec::new();
                while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
                    if bytes.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
                        return Err("Preview response exceeds 8 MiB.".to_string());
                    }
                    bytes.extend_from_slice(&chunk);
                }
                Ok::<_, String>((status, content_type, location, bytes))
            });
            match response {
                Ok((status, content_type, location, mut body)) => {
                    if content_type.to_ascii_lowercase().starts_with("text/html") {
                        if let Ok(html) = String::from_utf8(body.clone()) {
                            let prefix = format!("{route}/");
                            let rewritten = html
                                .replace("href=\"/", &format!("href=\"{prefix}"))
                                .replace("src=\"/", &format!("src=\"{prefix}"))
                                .replace("action=\"/", &format!("action=\"{prefix}"));
                            body = rewritten.into_bytes();
                        }
                    }
                    let headers = location
                        .map(|value| vec![("Location".to_string(), value)])
                        .unwrap_or_default();
                    let head = method == "HEAD";
                    write_response(&mut stream, status, &content_type, &body, &headers, head)
                }
                Err(_) => write_response(
                    &mut stream,
                    StatusCode::BAD_GATEWAY,
                    "text/plain",
                    b"The E2B preview request failed.",
                    &[],
                    false,
                ),
            }
        });
    if result.is_err() {
        let _ = write_response(
            &mut stream,
            StatusCode::BAD_REQUEST,
            "text/plain",
            b"Invalid preview request.",
            &[],
            false,
        );
    }
}

fn read_request(
    stream: &mut TcpStream,
) -> Result<
    (
        String,
        String,
        std::collections::HashMap<String, String>,
        Vec<u8>,
        Vec<u8>,
    ),
    String,
> {
    let mut buffer = Vec::new();
    let header_end = loop {
        if let Some(index) = buffer.windows(4).position(|part| part == b"\r\n\r\n") {
            break index + 4;
        }
        if buffer.len() >= MAX_HEADER_BYTES {
            return Err("HTTP headers exceed limit.".into());
        }
        let mut chunk = [0; 4096];
        let count = stream.read(&mut chunk).map_err(|e| e.to_string())?;
        if count == 0 {
            return Err("Incomplete HTTP request.".into());
        }
        buffer.extend_from_slice(&chunk[..count]);
    };
    let header_text = std::str::from_utf8(&buffer[..header_end]).map_err(|e| e.to_string())?;
    let mut lines = header_text.split("\r\n");
    let request_line = lines.next().ok_or("Missing request line")?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    if !matches!(
        method,
        "GET" | "HEAD" | "POST" | "PUT" | "PATCH" | "DELETE" | "OPTIONS"
    ) || target.len() > 8192
        || !target.starts_with('/')
    {
        return Err("Unsupported request.".into());
    }
    let mut headers = std::collections::HashMap::new();
    let mut content_length = 0usize;
    for line in lines {
        if line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            return Err("Invalid HTTP header.".into());
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        if key == "transfer-encoding" {
            return Err("Chunked requests are not supported.".into());
        }
        if key == "content-length" {
            content_length = value.parse().map_err(|_| "Invalid content length")?;
        }
        if [
            "accept",
            "content-type",
            "cookie",
            "origin",
            "referer",
            "upgrade",
            "connection",
            "sec-websocket-protocol",
            "authorization",
        ]
        .contains(&key.as_str())
        {
            headers.insert(key, value.to_owned());
        }
    }
    if content_length > MAX_REQUEST_BYTES {
        return Err("Preview request body exceeds 2 MiB.".into());
    }
    let raw_request = buffer.clone();
    let mut body = buffer[header_end..].to_vec();
    if body.len() < content_length {
        body.resize(content_length, 0);
        stream
            .read_exact(&mut body[buffer[header_end..].len()..])
            .map_err(|e| e.to_string())?;
    }
    body.truncate(content_length);
    Ok((
        method.to_owned(),
        target.to_owned(),
        headers,
        body,
        raw_request,
    ))
}

const MAX_WEBSOCKET_MESSAGE_BYTES: usize = 8 * 1024 * 1024;
const MAX_WEBSOCKET_FRAME_BYTES: usize = 2 * 1024 * 1024;

fn websocket_response(
    stream: &mut TcpStream,
    host: &str,
    token: &str,
    remote_path: &str,
    headers: &std::collections::HashMap<String, String>,
    raw_request: Vec<u8>,
    shutdown: Arc<AtomicBool>,
) -> Result<(), String> {
    let socket = stream.try_clone().map_err(|e| e.to_string())?;
    stream.set_nonblocking(true).map_err(|e| e.to_string())?;
    socket.set_nonblocking(true).map_err(|e| e.to_string())?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime.block_on(async move {
        use tokio_tungstenite::{connect_async_with_config, tungstenite::{client::IntoClientRequest, handshake::server::{Request, Response}, http::HeaderValue, protocol::WebSocketConfig, Message}, accept_hdr_async_with_config};
        use futures_util::{SinkExt, StreamExt};
        let mut config = WebSocketConfig::default();
        config.max_message_size = Some(MAX_WEBSOCKET_MESSAGE_BYTES);
        config.max_frame_size = Some(MAX_WEBSOCKET_FRAME_BYTES);
        let mut request = format!("wss://{host}{remote_path}").into_client_request().map_err(|e| e.to_string())?;
        request.headers_mut().insert("e2b-traffic-access-token", HeaderValue::from_str(token).map_err(|e| e.to_string())?);
        for key in ["cookie", "authorization", "sec-websocket-protocol"] {
            if let Some(value) = headers.get(key) { request.headers_mut().insert(key, HeaderValue::from_str(value).map_err(|_| format!("Invalid {key} header"))?); }
        }
        if let Some(origin) = headers.get("origin") { request.headers_mut().insert("origin", HeaderValue::from_str(origin).map_err(|_| "Invalid Origin header")?); }
        let (mut upstream, upstream_response) = tokio::time::timeout(Duration::from_secs(10), connect_async_with_config(request, Some(config.clone()), false)).await.map_err(|_| "E2B WebSocket 连接超时".to_owned())?.map_err(|e| format!("E2B WebSocket 连接失败：{e}"))?;
        let socket = tokio::net::TcpStream::from_std(socket).map_err(|e| e.to_string())?;
        let replay = ReplayStream { prefix: Cursor::new(raw_request), inner: socket };
        let selected_protocol = upstream_response.headers().get("sec-websocket-protocol").cloned();
        let mut browser = accept_hdr_async_with_config(replay, move |_request: &Request, mut response: Response| {
            if let Some(protocol) = selected_protocol { response.headers_mut().insert("sec-websocket-protocol", protocol); }
            Ok(response)
        }, Some(config)).await.map_err(|e| format!("本机 WebSocket 握手失败：{e}"))?;
        loop {
            tokio::select! {
                _ = async { loop { if shutdown.load(Ordering::Acquire) { break; } tokio::time::sleep(Duration::from_millis(250)).await; } } => { let _ = browser.close(None).await; let _ = upstream.close(None).await; break; }
                message = browser.next() => match message {
                    Some(Ok(Message::Close(frame))) => { let _ = upstream.send(Message::Close(frame)).await; break; }
                    Some(Ok(message)) => if upstream.send(message).await.is_err() { break; },
                    Some(Err(_)) | None => break,
                },
                message = upstream.next() => match message {
                    Some(Ok(Message::Close(frame))) => { let _ = browser.send(Message::Close(frame)).await; break; }
                    Some(Ok(message)) => if browser.send(message).await.is_err() { break; },
                    Some(Err(_)) | None => break,
                },
            }
        }
        let _ = browser.close(None).await;
        let _ = upstream.close(None).await;
        Ok(())
    })
}

struct ReplayStream {
    prefix: Cursor<Vec<u8>>,
    inner: tokio::net::TcpStream,
}

impl AsyncRead for ReplayStream {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let this = self.as_mut().get_mut();
        if (this.prefix.position() as usize) < this.prefix.get_ref().len() {
            let count = std::io::Read::read(&mut this.prefix, buffer.initialize_unfilled())?;
            buffer.advance(count);
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut this.inner).poll_read(cx, buffer)
    }
}

impl AsyncWrite for ReplayStream {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.as_mut().get_mut().inner).poll_write(cx, bytes)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.as_mut().get_mut().inner).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.as_mut().get_mut().inner).poll_shutdown(cx)
    }
}

fn write_response(
    stream: &mut TcpStream,
    status: StatusCode,
    content_type: &str,
    body: &[u8],
    extra: &[(String, String)],
    head: bool,
) -> Result<(), String> {
    let reason = status.canonical_reason().unwrap_or("Response");
    write!(stream, "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nX-Content-Type-Options: nosniff\r\n", status.as_u16(), reason, content_type.replace(['\r','\n'], ""), body.len()).map_err(|e| e.to_string())?;
    for (key, value) in extra {
        if !key.contains(['\r', '\n']) && !value.contains(['\r', '\n']) {
            write!(stream, "{key}: {value}\r\n").map_err(|e| e.to_string())?;
        }
    }
    stream.write_all(b"\r\n").map_err(|e| e.to_string())?;
    if !head {
        stream.write_all(body).map_err(|e| e.to_string())?;
    }
    Ok(())
}
