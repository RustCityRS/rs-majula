use crate::device;
use crate::socket::handshake;
use crate::{ConnectionGuard, REVISION, ServerIO, Socket};
#[cfg(since_647)]
use futures_util::{SinkExt, StreamExt};
use rs_db::LoginDevice;
use rs_io::crc::getcrc;
use rs_pack::cache::{CacheStore, StaticAssets};
use rs_pack::static_asset_content_type;
use rs_protocol::network::game::MAX_PACKET_SIZE;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, LazyLock};
use std::time::Duration;
#[cfg(has_client)]
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, timeout};
use tokio_tungstenite::accept_hdr_async_with_config;
#[cfg(since_647)]
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tracing::{debug, warn};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);

const MAX_HEAD: usize = 8 * 1024;
const PEEK_RETRY: Duration = Duration::from_millis(5);

#[allow(clippy::field_reassign_with_default)]
fn ws_config() -> WebSocketConfig {
    let mut config = WebSocketConfig::default();
    config.read_buffer_size = 4 * 1024;
    config.max_message_size = Some(MAX_PACKET_SIZE);
    config.max_frame_size = Some(MAX_PACKET_SIZE);
    config
}

pub(crate) enum Body {
    Empty,
    Owned(Vec<u8>),
    Shared(Arc<[u8]>),
}

impl Body {
    fn len(&self) -> usize {
        match self {
            Body::Empty => 0,
            Body::Owned(v) => v.len(),
            Body::Shared(a) => a.len(),
        }
    }

    pub(crate) fn as_bytes(&self) -> &[u8] {
        match self {
            Body::Empty => &[],
            Body::Owned(v) => v,
            Body::Shared(a) => a,
        }
    }
}

#[cfg(rev = "291")]
pub const NO_CLIENT: &str =
    "Revision 291 has no known client. Game logins and replays are disabled.";

/// This revision's web client page, as rs-lazarus built it. It loads `client.js` from beside it,
/// and the client reads its parameters from the world's `/jav_config.ws`.
#[cfg(has_client)]
const CLIENT_HTML: &str = include_str!(concat!("../../../public/", env!("REV"), "/client.html"));

/// The page's script tag for the client, which [`render_client`] points at this world's
/// versioned client.js, after device.js.
#[cfg(has_client)]
const CLIENT_SCRIPT: &str = "<script type=\"module\" src=\"client.js\"></script>";

pub async fn serve(
    host: String,
    port: u16,
    server_state: ServerIO,
    guard: ConnectionGuard,
    js5_guard: ConnectionGuard,
    http_guard: ConnectionGuard,
    jaggrab_only: bool,
    real_ip_header: Option<&'static str>,
    site_origin: Option<&'static str>,
) {
    let listener = match TcpListener::bind((host, port)).await {
        Ok(l) => l,
        Err(e) => {
            warn!("Failed to bind HTTP server on: {} - {}", port, e);
            return;
        }
    };

    loop {
        let (stream, addr) = match listener.accept().await {
            Ok(conn) => conn,
            Err(e) => {
                warn!("HTTP accept error: {e}");
                sleep(Duration::from_millis(100)).await;
                continue;
            }
        };

        let server_state = server_state.clone();
        let guard = guard.clone();
        let js5_guard = js5_guard.clone();
        let http_guard = http_guard.clone();

        tokio::spawn(async move {
            handle_connection(
                stream,
                server_state,
                addr,
                guard,
                js5_guard,
                http_guard,
                jaggrab_only,
                real_ip_header,
                site_origin,
            )
            .await;
        });
    }
}

#[allow(clippy::too_many_arguments)]
async fn handle_connection(
    mut stream: TcpStream,
    server_state: ServerIO,
    peer: SocketAddr,
    guard: ConnectionGuard,
    js5_guard: ConnectionGuard,
    http_guard: ConnectionGuard,
    jaggrab_only: bool,
    real_ip_header: Option<&'static str>,
    site_origin: Option<&'static str>,
) {
    stream.set_nodelay(true).ok();

    // Without a proxy the peer is the client, so it is limited before any
    // bytes are read. Behind one, the limit waits for the forwarded address.
    let permit = match real_ip_header {
        Some(_) => None,
        None => {
            let Some(permit) = http_guard.try_acquire(peer.ip()) else {
                debug!("HTTP {} connection limit reached", peer);
                return;
            };
            Some(permit)
        }
    };

    // Peek first to check if it's a WebSocket upgrade
    let mut buf = vec![0; MAX_HEAD];
    let n = match timeout(HANDSHAKE_TIMEOUT, peek_head(&stream, &mut buf)).await {
        Ok(Ok(0)) => return,
        Ok(Ok(n)) => n,
        Ok(Err(e)) => {
            debug!("peek error: {}", e);
            return;
        }
        Err(_) => {
            debug!("HTTP {} handshake timeout", peer);
            return;
        }
    };
    if !head_ends(&buf[..n]) {
        debug!("HTTP {} request head over {} bytes refused", peer, MAX_HEAD);
        let _ = stream
            .write_all(b"HTTP/1.1 431 Request Header Fields Too Large\r\nConnection: close\r\nContent-Length: 0\r\n\r\n")
            .await;
        return;
    }

    let raw = String::from_utf8_lossy(&buf[..n]).into_owned();
    drop(buf);
    let addr = client_addr(&raw, real_ip_header, peer);
    let Some(_permit) = permit.or_else(|| http_guard.try_acquire(addr.ip())) else {
        debug!("HTTP {} connection limit reached", addr);
        return;
    };
    debug!("HTTP {:?} connected", addr);

    if raw.to_ascii_lowercase().contains("upgrade: websocket") {
        // The web client opens its lobby socket at this world's `/lobby`.
        // The request head was only peeked, so the lobby reads it unchanged.
        #[cfg(since_647)]
        if let Some(lobby) = LOBBY_HTTP.get()
            && (raw.starts_with("GET /lobby ") || raw.starts_with("GET /lobby?"))
        {
            if let Ok(mut upstream) = TcpStream::connect(lobby.as_str()).await {
                let _ = tokio::io::copy_bidirectional(&mut stream, &mut upstream).await;
            }
            return;
        }
        #[allow(clippy::result_large_err)]
        let upgrade = accept_hdr_async_with_config(
            stream,
            |req: &Request, mut res: Response| {
                if !same_origin(req) {
                    debug!(
                        "WebSocket from {} refused: origin {:?} isn't this host",
                        addr,
                        req.headers().get("Origin")
                    );
                    let mut refused = ErrorResponse::new(None);
                    *refused.status_mut() = StatusCode::FORBIDDEN;
                    return Err(refused);
                }
                if let Some(protocol) = req.headers().get("Sec-WebSocket-Protocol") {
                    res.headers_mut()
                        .insert("Sec-WebSocket-Protocol", protocol.clone());
                }
                Ok(res)
            },
            Some(ws_config()),
        );
        match timeout(HANDSHAKE_TIMEOUT, upgrade).await {
            Ok(Ok(ws)) => {
                debug!("WebSocket handshake complete for {}", addr);
                let mut connection = Socket::from_ws(ws, addr, server_state, guard, js5_guard);
                connection.device = login_device(&raw);
                // kept for handing a lobby login on this socket to the lobby (socket.rs)
                #[cfg(since_647)]
                if LOBBY_HTTP.get().is_some() {
                    connection.request_head = Some(raw.clone());
                }
                if let Err(e) = handshake(connection).await {
                    debug!("Connection {} closed: {}", addr, e);
                }
            }
            Ok(Err(e)) => {
                debug!("WebSocket handshake failed: {}", e);
            }
            Err(_) => {
                debug!("WebSocket handshake timed out for {}", addr);
            }
        }
        return;
    }

    loop {
        let mut buf = [0; 1024];

        // Disconnect if idle for 30 seconds
        let n = match timeout(Duration::from_secs(30), stream.read(&mut buf)).await {
            Ok(Ok(0)) | Err(_) | Ok(Err(_)) => {
                debug!("HTTP {:?} closed", addr);
                break;
            } // connection closed
            Ok(Ok(n)) => n,
        };

        let raw = String::from_utf8_lossy(&buf[..n]);
        let first_line = raw.lines().next().unwrap_or("");

        let mut parts = first_line.split_whitespace();
        let method = parts.next().unwrap_or("");
        let full_path = parts.next().unwrap_or("/");

        let (path, query) = match full_path.find('?') {
            Some(i) => (&full_path[..i], &full_path[i + 1..]),
            None => (full_path, ""),
        };

        if method != "GET" {
            let _ = stream
                .write_all(
                    b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
                )
                .await;
            break;
        }

        let (status, headers, body) =
            route(path, query, &server_state, jaggrab_only, site_origin).await;

        // Check if client wants to close
        let connection_close = raw.to_ascii_lowercase().contains("connection: close");

        let header = format!(
            "HTTP/1.1 {}\r\nConnection: {}\r\n{SECURITY_HEADERS}{ISOLATION_HEADERS}{}\r\n",
            status,
            if connection_close {
                "close"
            } else {
                "keep-alive"
            },
            headers
        );
        let header_bytes = header.as_bytes();
        let body_bytes = body.as_bytes();
        let write = async {
            stream.write_all(header_bytes).await?;
            if !body_bytes.is_empty() {
                stream.write_all(body_bytes).await?;
            }
            stream.flush().await
        };
        match timeout(WRITE_TIMEOUT, write).await {
            Ok(Ok(())) => {}
            Ok(Err(_)) | Err(_) => {
                debug!("HTTP {:?} write failed or stalled", addr);
                break;
            }
        }

        if connection_close {
            debug!("HTTP {:?} closed", addr);
            break;
        }
    }
}

/// The lobby's HTTP listener, set by a world (never by the lobby itself).
#[cfg(since_647)]
pub static LOBBY_HTTP: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Relays a browser's lobby login, made on this world's socket, to the lobby: a WebSocket to the
/// lobby asking for the same address and headers (its device checks read them, and its origin
/// check compares the browser's Origin with its Host), the key exchange the world already did
/// with the browser done again with the lobby (`exchange`: the lobby wants it before a login; its
/// reply, `exchanged`, is not passed on, as the browser had it from the world, unless the lobby
/// answers anything else, which is its refusal), the bytes the world already read, then every
/// message either way until one side closes. The client picks the lobby by address and port,
/// and in live mode (43594/443) the browser can't tell its lobby from its world, so the lobby
/// login reaches the world (as `/lobby` takes the office ports' one).
#[cfg(since_647)]
pub(crate) async fn relay_to_lobby(
    mut browser: tokio_tungstenite::WebSocketStream<TcpStream>,
    exchange: &[u8],
    exchanged: &[u8],
    first: Vec<u8>,
    head: &str,
    lobby: &str,
) -> anyhow::Result<()> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    use tokio_tungstenite::tungstenite::http::{HeaderName, HeaderValue};

    let target = head
        .lines()
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .unwrap_or("/");
    let mut request = format!("ws://{lobby}{target}").into_client_request()?;
    for line in head.lines().skip(1).take_while(|line| !line.is_empty()) {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let lower = name.trim().to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "connection"
                | "upgrade"
                | "content-length"
                | "sec-websocket-key"
                | "sec-websocket-version"
                | "sec-websocket-extensions"
        ) {
            continue;
        }
        let (Ok(name), Ok(value)) = (
            HeaderName::from_bytes(lower.as_bytes()),
            HeaderValue::from_str(value.trim()),
        ) else {
            continue;
        };
        if lower == "host" {
            request.headers_mut().insert(name, value);
        } else {
            request.headers_mut().append(name, value);
        }
    }
    let upstream = TcpStream::connect(lobby).await?;
    let (mut lobby_ws, _) =
        tokio_tungstenite::client_async_with_config(request, upstream, Some(ws_config())).await?;
    lobby_ws
        .send(Message::Binary(exchange.to_vec().into()))
        .await?;
    loop {
        match timeout(HANDSHAKE_TIMEOUT, lobby_ws.next()).await? {
            Some(Ok(Message::Binary(reply))) if reply.as_ref() == exchanged => break,
            Some(Ok(Message::Binary(refusal))) => {
                browser.send(Message::Binary(refusal)).await?;
                let _ = tokio_tungstenite::WebSocketStream::close(&mut browser, None).await;
                return Ok(());
            }
            Some(Ok(Message::Close(_))) | None => return Ok(()),
            Some(Err(e)) => return Err(e.into()),
            Some(Ok(_)) => {}
        }
    }
    lobby_ws.send(Message::Binary(first.into())).await?;
    loop {
        tokio::select! {
            message = browser.next() => match message {
                Some(Ok(message @ (Message::Binary(_) | Message::Text(_)))) => lobby_ws.send(message).await?,
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            },
            message = lobby_ws.next() => match message {
                Some(Ok(message @ (Message::Binary(_) | Message::Text(_)))) => browser.send(message).await?,
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            },
        }
    }
    let _ = tokio_tungstenite::WebSocketStream::close(&mut browser, None).await;
    let _ = tokio_tungstenite::WebSocketStream::close(&mut lobby_ws, None).await;
    Ok(())
}

/// The revision's applet parameters: the lazarus client's own `jav_config.ws` (public/<REV>, from
/// its dist). The web client reads its `param=` lines from the world's `/jav_config.ws`; the
/// page's query can override them.
#[cfg(has_client)]
const JAV_CONFIG: &str = include_str!(concat!("../../../public/", env!("REV"), "/jav_config.ws"));

/// The splash image the config names (`param=image=`), which the lazarus dist ships beside it in
/// public/<REV>; the page shows it until the client draws. A bare file name only.
#[cfg(has_client)]
fn splash_image() -> Option<&'static str> {
    JAV_CONFIG
        .lines()
        .find_map(|line| line.strip_prefix("param=image="))
        .map(str::trim)
        .filter(|name| {
            !name.is_empty() && *name != "." && *name != ".." && !name.contains(['/', '\\', ':'])
        })
}

/// `worldflags` for a world, as May 2011's world pages gave it: world1, a free world, `0`; the
/// members worlds 66 and 42 `1`; world39, members with LootShare, `9`. Members is bit 1. No world
/// here runs LootShare, so World 2 (members) is `1`: an inference from those four worlds, not a
/// capture of World 2.
#[cfg(since_647)]
fn world_flags(members: bool) -> u8 {
    u8::from(members)
}

/// Where the client thinks it runs (`modewhere`; 742's param 11): 4, local, in debug builds, so
/// the developer console's commands (`tk5`, ...) work for everyone; 0, live, in release builds,
/// where they are for staff level 2 and up.
#[cfg(has_client)]
const MODEWHERE: &str = if cfg!(debug_assertions) { "4" } else { "0" };

/// This world's `jav_config.ws`: the revision's own, with what RuneScape's world pages set per
/// world (its ids, lobby and membership) and `MODEWHERE` in place of the ones it ships with.
#[cfg(has_client)]
pub fn client_config(id: u16, nodeid: &str, lobby: &str, lobby_id: u16, members: bool) -> String {
    let mut config = String::new();
    for line in JAV_CONFIG.lines() {
        let (prefix, value) = match line.split_once('=') {
            _ if line.starts_with("param=nodeid=") => ("param=nodeid=", nodeid.to_owned()),
            _ if line.starts_with("param=free=") => {
                ("param=free=", if members { "0" } else { "1" }.to_owned())
            }
            _ if line.starts_with("param=worldid=") => ("param=worldid=", id.to_string()),
            _ if line.starts_with("param=18=") => ("param=18=", id.to_string()),
            _ if line.starts_with("param=lobbyid=") => ("param=lobbyid=", lobby_id.to_string()),
            _ if line.starts_with("param=8=") => ("param=8=", lobby_id.to_string()),
            _ if line.starts_with("param=lobbyaddress=") => {
                ("param=lobbyaddress=", lobby.to_owned())
            }
            _ if line.starts_with("param=10=") => ("param=10=", lobby.to_owned()),
            _ if line.starts_with("param=modewhere=") => ("param=modewhere=", MODEWHERE.to_owned()),
            #[cfg(rev = "742")]
            _ if line.starts_with("param=11=") => ("param=11=", MODEWHERE.to_owned()),
            #[cfg(since_647)]
            _ if line.starts_with("param=worldflags=") => {
                ("param=worldflags=", world_flags(members).to_string())
            }
            _ => {
                config.push_str(line);
                config.push('\n');
                continue;
            }
        };
        config.push_str(prefix);
        config.push_str(&value);
        config.push('\n');
    }
    config
}

/// Peeks at the request until its head ends or fills `buf`: the bytes read.
/// A peek before more arrives returns the same bytes at once, so it waits.
async fn peek_head(stream: &TcpStream, buf: &mut [u8]) -> io::Result<usize> {
    loop {
        let n = stream.peek(buf).await?;
        if n == 0 || n == buf.len() || head_ends(&buf[..n]) {
            return Ok(n);
        }
        sleep(PEEK_RETRY).await;
    }
}

/// Whether `head` runs to the blank line that ends a request's head.
fn head_ends(head: &[u8]) -> bool {
    head.windows(4).any(|w| w == b"\r\n\r\n")
}

/// The client's address: the `header` field of the request head when it
/// holds a valid IP, otherwise the socket peer. Only lines the peek read in
/// full are searched, so a cut-off value is never parsed.
fn client_addr(head: &str, header: Option<&str>, peer: SocketAddr) -> SocketAddr {
    header
        .and_then(|name| header_value(head, name))
        .and_then(|value| value.rsplit(',').next())
        .and_then(|value| value.trim().parse::<IpAddr>().ok())
        .map_or(peer, |ip| SocketAddr::new(ip, peer.port()))
}

/// Field `name` of the request head, if a line the peek read in full has it.
fn header_value<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    let complete = &head[..head.rfind("\r\n").unwrap_or(0)];
    complete
        .lines()
        .skip(1)
        .take_while(|line| !line.is_empty())
        .find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim()
                .eq_ignore_ascii_case(name)
                .then_some(value.trim())
        })
}

/// What the browser says about the device, from the WebSocket request's
/// head, for staff to see who logged in with what. Browsers can claim
/// anything: it's a description, never proof.
fn login_device(head: &str) -> LoginDevice {
    // Only printable ASCII, and never more than `max` of it.
    let clean = |value: &str, max: usize| {
        let value: String = value
            .chars()
            .filter(|c| c.is_ascii_graphic() || *c == ' ')
            .take(max)
            .collect();
        (!value.is_empty()).then_some(value)
    };
    let measured = device::read(handshake_query(head), header_value(head, "User-Agent"));
    LoginDevice {
        web: true,
        user_agent: header_value(head, "User-Agent").and_then(|ua| clean(ua, 300)),
        platform: header_value(head, "Sec-CH-UA-Platform")
            .and_then(|p| clean(p.trim_matches('"'), 32)),
        language: header_value(head, "Accept-Language")
            .and_then(|l| clean(l.split([',', ';']).next().unwrap_or(""), 35)),
        touch: touch_device(head),
        fingerprint: measured.fingerprint,
        engine: measured.engine,
        js_platform: measured.js_platform,
        gpu: measured.gpu,
        check: Some(measured.check),
        agent_differs: measured.agent_differs,
    }
}

/// The query of a handshake's address: where device.js puts its check.
fn handshake_query(head: &str) -> Option<&str> {
    let target = head.lines().next()?.split(' ').nth(1)?;
    target.split_once('?').map(|(_, query)| query)
}

/// Whether the browser says it's a phone or tablet. The web client plays
/// those by touch, which the anti-cheat checks allow for. Browsers can claim
/// anything, so this only ever excuses what touch explains. iPads and
/// touchscreen laptops pass as desktops.
fn touch_device(head: &str) -> bool {
    if header_value(head, "Sec-CH-UA-Mobile") == Some("?1") {
        return true;
    }
    header_value(head, "User-Agent").is_some_and(|ua| {
        [
            "Android",
            "iPhone",
            "iPad",
            "iPod",
            "Mobile",
            "webOS",
            "BlackBerry",
        ]
        .iter()
        .any(|word| ua.contains(word))
    })
}

/// Sent on every HTTP response: browsers take each file as the type it's
/// served as, and other sites learn no more than this origin from links.
const SECURITY_HEADERS: &str =
    "X-Content-Type-Options: nosniff\r\nReferrer-Policy: strict-origin-when-cross-origin\r\n";

/// Sent on every HTTP response: the page is cross-origin isolated, so the web client can keep its
/// files in OPFS through its disk worker and draw through its render worker (both share memory
/// with the page). Everything the world's pages load comes from the world itself.
const ISOLATION_HEADERS: &str =
    "Cross-Origin-Opener-Policy: same-origin\r\nCross-Origin-Embedder-Policy: require-corp\r\n";

/// Whether a WebSocket handshake comes from a page this host served: its
/// `Origin` names the same host (and port) as its `Host`. The web client
/// always connects back to the world that served it, so this refuses pages on
/// other sites, such as a phishing copy of the client. A handshake with no
/// `Origin` isn't from a browser page, so the check has nothing to stop.
fn same_origin(req: &Request) -> bool {
    let header = |name| req.headers().get(name).and_then(|v| v.to_str().ok());
    let Some(origin) = header("Origin") else {
        return true;
    };
    let authority = origin.split_once("://").map_or(origin, |(_, rest)| rest);
    header("Host").is_some_and(|host| authority.eq_ignore_ascii_case(host))
}

#[allow(clippy::too_many_arguments)]
async fn route(
    path: &str,
    query: &str,
    state: &ServerIO,
    jaggrab_only: bool,
    site_origin: Option<&'static str>,
) -> (&'static str, String, Body) {
    #[cfg(since_530)]
    let _ = jaggrab_only;
    // Test hook: refusing cache downloads over HTTP makes the client
    // toggle its archive loader onto the JAGGRAB fallback.
    #[cfg(before_530)]
    if jaggrab_only && matches_cache(path) {
        return not_found();
    }
    #[cfg(has_client)]
    let Some((cache, config)) = &state.web_client else {
        return not_found();
    };
    #[cfg(rev = "291")]
    let cache = state.cache;
    match path {
        #[cfg(rev = "291")]
        "/"
        | "/replay"
        | "/jav_config.ws"
        | "/client.js"
        | "/291/client.js"
        | "/291/replay-client.js" => (
            "503 Service Unavailable",
            client_headers(query, site_origin, NO_CLIENT.len()),
            Body::Owned(NO_CLIENT.as_bytes().to_vec()),
        ),
        #[cfg(has_client)]
        "/jav_config.ws" => (
            "200 OK",
            format!(
                "Content-Type: text/plain; charset=ISO-8859-1\r\nCache-Control: no-cache\r\nContent-Length: {}\r\n",
                config.len()
            ),
            Body::Owned(config.as_bytes().to_vec()),
        ),
        // The web client (public/<REV>, built by rs-lazarus). The website frames
        // it; the page's query overrides the client's parameters.
        #[cfg(has_client)]
        "/" => {
            let bytes = cache
                .read(|cache| render_client(&cache.static_assets))
                .into_bytes();
            (
                "200 OK",
                client_headers(query, site_origin, bytes.len()),
                Body::Owned(bytes),
            )
        }
        #[cfg(before_530)]
        "/worldmap" => {
            let bytes = render_worldmap(
                cache.read(|cache| asset_version(&cache.static_assets, "/mapview.js")),
            )
            .into_bytes();
            let len = bytes.len();
            (
                "200 OK",
                format!(
                    "Content-Type: text/html; charset=UTF-8\r\nCache-Control: no-cache\r\n{}Content-Length: {len}\r\n",
                    frame_ancestors(site_origin)
                ),
                Body::Owned(bytes),
            )
        }
        #[cfg(before_530)]
        "/uid" => {
            let bytes = render_uid(site_origin).into_bytes();
            let len = bytes.len();
            (
                "200 OK",
                format!(
                    "Content-Type: text/html; charset=UTF-8\r\nCache-Control: no-store\r\n{}Content-Length: {len}\r\n",
                    frame_ancestors(site_origin)
                ),
                Body::Owned(bytes),
            )
        }
        #[cfg(before_530)]
        "/livemap" => {
            let bytes = render_livemap(
                cache.read(|cache| asset_version(&cache.static_assets, "/mapview.js")),
            )
            .into_bytes();
            let len = bytes.len();
            (
                "200 OK",
                format!(
                    "Content-Type: text/html; charset=UTF-8\r\nCache-Control: no-cache\r\nContent-Length: {len}\r\n"
                ),
                Body::Owned(bytes),
            )
        }
        #[cfg(before_530)]
        "/livemap.js" => LIVEMAP_SCRIPT.serve(query),
        "/device.js" => DEVICE_SCRIPT.serve(query),
        #[cfg(all(has_client, before_530))]
        "/replay" => {
            let bytes = cache
                .read(|cache| render_replay(&cache.static_assets))
                .into_bytes();
            let len = bytes.len();
            (
                "200 OK",
                format!(
                    "Content-Type: text/html; charset=UTF-8\r\nCache-Control: no-cache\r\nContent-Length: {len}\r\n"
                ),
                Body::Owned(bytes),
            )
        }
        #[cfg(all(has_client, before_530))]
        "/replay.js" => REPLAY_SCRIPT.serve(query),
        #[cfg(before_530)]
        p if matches_cache(p) => match cache.read(|cache| read_cache(p, cache)) {
            Some(body) => {
                let len = body.len();
                (
                    "200 OK",
                    format!("Content-Type: application/octet-stream\r\nContent-Length: {len}\r\n"),
                    body,
                )
            }
            None => bad_request(),
        },
        p if is_asset(p) => match cache.read(|cache| read_asset(p, cache)) {
            Some((content_type, body)) => {
                let len = body.len();
                (
                    "200 OK",
                    format!("Content-Type: {content_type}\r\nContent-Length: {len}\r\n"),
                    body,
                )
            }
            None => not_found(),
        },
        #[cfg(has_client)]
        p if splash_image().is_some_and(|name| p.strip_prefix('/') == Some(name)) => {
            let name = &p[1..];
            match fs::read(format!("public/{}/{name}", env!("REV"))).await {
                Ok(bytes) => {
                    let content_type = match name
                        .rsplit_once('.')
                        .map(|(_, ext)| ext.to_ascii_lowercase())
                        .as_deref()
                    {
                        Some("png") => "image/png",
                        Some("jpg" | "jpeg") => "image/jpeg",
                        _ => "image/gif",
                    };
                    let len = bytes.len();
                    (
                        "200 OK",
                        format!("Content-Type: {content_type}\r\nContent-Length: {len}\r\n"),
                        Body::Owned(bytes),
                    )
                }
                Err(_) => not_found(),
            }
        }
        _ => bad_request(),
    }
}

#[cfg(before_530)]
fn matches_cache(path: &str) -> bool {
    [
        "/title",
        "/config",
        "/interface",
        "/media",
        "/models",
        "/textures",
        "/wordenc",
        "/sounds",
        "/worldmap.jag",
        "/crc",
        #[cfg(since_244)]
        "/versionlist",
        #[cfg(all(since_244, before_274))]
        "/ondemand.zip",
        #[cfg(all(since_244, before_274))]
        "/build",
    ]
    .iter()
    .any(|p| path.starts_with(p))
}

#[cfg(before_530)]
pub(crate) fn read_cache(path: &str, cache: &CacheStore) -> Option<Body> {
    if path.starts_with("/crc") {
        return Some(Body::Shared(Arc::clone(&cache.crctable_bytes)));
    }

    #[cfg(all(since_244, before_274))]
    if path.starts_with("/ondemand.zip") {
        return Some(Body::Shared(Arc::clone(&cache.ondemand_zip)));
    }

    #[cfg(all(since_244, before_274))]
    if path.starts_with("/build") {
        return Some(Body::Shared(Arc::clone(&cache.build)));
    }

    #[cfg(since_244)]
    if path.starts_with("/versionlist") {
        return cache
            .jags
            .get("versionlist")
            .map(|arc| Body::Shared(Arc::clone(arc)));
    }

    let key = match path {
        p if p.starts_with("/title") => "title",
        p if p.starts_with("/config") => "config",
        p if p.starts_with("/interface") => "interface",
        p if p.starts_with("/media") => "media",
        p if p.starts_with("/models") => "models",
        p if p.starts_with("/textures") => "textures",
        p if p.starts_with("/wordenc") => "wordenc",
        p if p.starts_with("/sounds") => "sounds",
        p if p.starts_with("/worldmap.jag") => "worldmap",
        _ => return None,
    };

    let suffix = &path[1 + key.len()..];
    if let Ok(crc) = suffix.parse::<i32>()
        && cache.crcs.get(key).is_some_and(|&expected| expected != crc)
    {
        return None;
    }

    cache.jags.get(key).map(|arc| Body::Shared(Arc::clone(arc)))
}

fn is_asset(path: &str) -> bool {
    static_asset_content_type(path).is_some() || (cfg!(before_530) && path.ends_with(".mid"))
}

fn read_asset(path: &str, cache: &CacheStore) -> Option<(&'static str, Body)> {
    #[cfg(before_530)]
    if path.ends_with(".mid") {
        let filename = path.split('/').next_back().unwrap_or(path);
        let stem = filename.strip_suffix(".mid").unwrap_or(filename);
        let (prefix, crc_str) = stem.rsplit_once('_')?;
        let crc: i32 = crc_str.parse().ok()?;
        return cache
            .songs
            .get_by_name(prefix)
            .or(cache.jingles.get_by_name(prefix))
            .filter(|midi| crc == 12345678 || midi.crc == crc)
            .map(|midi| ("audio/midi", Body::Shared(Arc::clone(&midi.data))));
    }

    let content_type = static_asset_content_type(path)?;
    let data = match path {
        "/client.js" => cache
            .static_assets
            .get(format!("/{REVISION}/client.js").as_str()),
        _ => cache.static_assets.get(path),
    }?;
    Some((content_type, Body::Shared(Arc::clone(data))))
}

fn client_headers(query: &str, site_origin: Option<&str>, len: usize) -> String {
    let mut headers = frame_ancestors(site_origin);
    if form_urlencoded::parse(query.as_bytes()).any(|(key, _)| key == "stats") {
        headers.push_str("Document-Policy: js-profiling\r\n");
    }
    format!(
        "Content-Type: text/html; charset=UTF-8\r\nCache-Control: no-cache\r\n{headers}Content-Length: {len}\r\n"
    )
}

/// Load device.js before the game opens its first connection.
#[cfg(has_client)]
fn render_client(assets: &StaticAssets) -> String {
    CLIENT_HTML.replacen(
        CLIENT_SCRIPT,
        &format!(
            "<script src=\"/device.js?v={}\"></script>\n    <script type=\"module\" src=\"{}\"></script>",
            DEVICE_SCRIPT.version,
            client_src(assets, "client.js")
        ),
        1,
    )
}

/// The client bundle, named with its CRC when it has one.
#[cfg(has_client)]
fn client_src(assets: &StaticAssets, name: &str) -> String {
    let path = format!("/{REVISION}/{name}");
    match asset_version(assets, &path) {
        Some(v) => format!("{path}?v={v:08x}"),
        None => path,
    }
}

/// A script of the world's own pages, which name it with its CRC: asked for
/// by that, it's kept for good, as it changes only with the world.
struct Script {
    body: Arc<[u8]>,
    version: String,
}

impl Script {
    fn new(source: &str) -> Self {
        let body: Arc<[u8]> = source.as_bytes().into();
        let crc = getcrc(&body, 0, body.len()) as u32;
        Self {
            body,
            version: format!("{crc:08x}"),
        }
    }

    fn serve(&self, query: &str) -> (&'static str, String, Body) {
        let current = query
            .split('&')
            .any(|p| p.strip_prefix("v=") == Some(self.version.as_str()));
        let cache = if current {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        };
        (
            "200 OK",
            format!(
                "Content-Type: application/javascript\r\nCache-Control: {cache}\r\nContent-Length: {}\r\n",
                self.body.len()
            ),
            Body::Shared(Arc::clone(&self.body)),
        )
    }
}

#[cfg(all(has_client, before_530))]
/// Plays a recorded session in this revision's client, for the staff console.
static REPLAY_SCRIPT: LazyLock<Script> = LazyLock::new(|| Script::new(include_str!("replay.js")));

#[cfg(all(has_client, before_530))]
/// The replay page loads the JavaScript build so replay.js can hook the game loop.
fn render_replay(assets: &StaticAssets) -> String {
    CLIENT_HTML
        .replacen(
            "<html lang=\"en\">",
            &format!("<html lang=\"en\" data-rev=\"{REVISION}\">"),
            1,
        )
        .replacen(
            "</head>",
            &format!(
                "    <script src=\"/replay.js?v={}\"></script>\n</head>",
                REPLAY_SCRIPT.version
            ),
            1,
        )
        .replacen(
            CLIENT_SCRIPT,
            &format!(
                "<script type=\"module\" src=\"{}\"></script>",
                client_src(assets, "replay-client.js")
            ),
            1,
        )
}

#[cfg(before_530)]
/// The page the website's account recovery form frames to learn the id this
/// world's web client gave the browser (kept in its localStorage, as the
/// client framed on the website's play page sees it). It tells only the
/// website, trying each of its origins (a browser delivers to the one that
/// framed it), so says nothing without `site_origin`.
fn render_uid(site_origin: Option<&str>) -> String {
    let sites: Vec<&str> = site_origin.map_or_else(Vec::new, |s| s.split_whitespace().collect());
    let sites = serde_json::to_string(&sites)
        .unwrap_or_else(|_| "[]".to_owned())
        .replace('<', "\\u003c");
    format!(
        "<!doctype html><script>(function(){{var sites={sites};if(parent===window)return;\
         try{{var v=localStorage.getItem('rs-uid')|0;if(!v||v===1337)return;\
         sites.forEach(function(site){{try{{parent.postMessage({{rsUid:v}},site)}}catch(e){{}}}})}}catch(e){{}}}})()</script>"
    )
}

#[cfg(before_530)]
/// The world map viewer for this revision's `worldmap.jag`, framed by the
/// website's world map page. `mapview.js` is shared by every revision.
fn render_worldmap(version: Option<u32>) -> String {
    let query = version.map_or_else(String::new, |v| format!("?v={v:08x}"));
    format!(
        r#"<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<title>World Map</title>
<style>html, body {{ margin: 0; background: #000; overflow: hidden; }} #canvas {{ display: block; }}</style>
</head>
<body>
<canvas id="canvas" width="635" height="503"></canvas>
<script type="module">
import {{ MapView }} from '/mapview.js{query}';
new MapView();
</script>
</body>
</html>
"#
    )
}

#[cfg(before_530)]
/// Draws the players the staff console sends over the world map.
static LIVEMAP_SCRIPT: LazyLock<Script> = LazyLock::new(|| Script::new(include_str!("livemap.js")));

/// Measures the device and keeps the browser's id for the client page (see
/// device.js), with this deploy's key and names. Only the game's own page
/// loads it: replays play without it.
static DEVICE_SCRIPT: LazyLock<Script> = LazyLock::new(|| Script::new(&device::setup().source));

#[cfg(before_530)]
/// The world map viewer with livemap.js drawing players over it, for the
/// staff console's live map. Sized to the frame it loads in.
fn render_livemap(version: Option<u32>) -> String {
    let query = version.map_or_else(String::new, |v| format!("?v={v:08x}"));
    let script = &LIVEMAP_SCRIPT.version;
    format!(
        r#"<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<title>Live Map</title>
<style>html, body {{ margin: 0; width: 100%; height: 100%; background: #000; overflow: hidden; }} #map {{ position: relative; width: 100%; height: 100%; }} #canvas {{ display: block; width: 100%; height: 100%; }}</style>
<script src="/livemap.js?v={script}"></script>
</head>
<body>
<div id="map"><canvas id="canvas" width="635" height="503"></canvas></div>
<script>
// The viewer draws at the canvas's size: the frame's, with a width that
// isn't also the height (livemap.js tells the two apart by it).
const c = document.getElementById('canvas');
c.width = Math.max(320, Math.min(2560, innerWidth));
c.height = Math.max(240, Math.min(1600, innerHeight));
if (c.width === c.height) c.width += 1;
</script>
<script type="module">
import {{ MapView }} from '/mapview.js{query}';
window.__livemap.start(new MapView());
</script>
</body>
</html>
"#
    )
}

/// The client page's framing rule: only this host and the website (which
/// frames it on its play page) may show it, so no other site can wrap the
/// game in its own page. Without a website origin, framing is left open (a
/// local setup frames the world from another port).
fn frame_ancestors(site_origin: Option<&str>) -> String {
    site_origin.map_or_else(String::new, |site| {
        format!("Content-Security-Policy: frame-ancestors 'self' {site}\r\n")
    })
}

/// The CRC of a static asset, `None` if this world doesn't have it.
fn asset_version(assets: &StaticAssets, path: &str) -> Option<u32> {
    let data = assets.get(path)?;
    Some(getcrc(data, 0, data.len()) as u32)
}

fn bad_request() -> (&'static str, String, Body) {
    (
        "400 Bad Request",
        "Content-Length: 0\r\n".into(),
        Body::Empty,
    )
}

fn not_found() -> (&'static str, String, Body) {
    ("404 Not Found", "Content-Length: 0\r\n".into(), Body::Empty)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// May 2011's world pages: world1 (free) `worldflags` 0, the members worlds 1; the main
    /// site's `affid` 0 and `sitesettings_member` 0, which the lazarus client's config carries.
    #[cfg(rev = "647")]
    #[test]
    fn each_world_s_config_has_2011_s_flags() {
        let param =
            |config: &str, name: &str| param(config, name).unwrap_or_else(|| panic!("no {name}"));
        let world1 = client_config(1, "10", "world1.example", 1001, false);
        let world2 = client_config(2, "11", "world1.example", 1001, true);
        assert_eq!(param(&world1, "worldflags"), "0", "World 1 is free");
        assert_eq!(param(&world2, "worldflags"), "1", "World 2 is members");
        for config in [&world1, &world2] {
            assert_eq!(param(config, "affid"), "0");
            assert_eq!(param(config, "sitesettings_member"), "0");
        }
        assert_eq!(param(&world2, "worldid"), "2");
        assert_eq!(param(&world1, "modewhere"), MODEWHERE);
    }
    use crate::device::tests::query;
    use rs_db::DeviceCheck;

    #[cfg(all(has_client, before_530))]
    #[test]
    fn scripts_are_kept_only_when_named_by_their_crc() {
        let page = render_replay(&StaticAssets::new());
        let version = &REPLAY_SCRIPT.version;
        assert!(page.contains(&format!("/replay.js?v={version}")));
        let cache = |query: &str| REPLAY_SCRIPT.serve(query).1;
        assert!(cache(&format!("v={version}")).contains("immutable"));
        assert!(cache("").contains("no-cache"));
        assert!(cache("v=00000000").contains("no-cache"));
    }

    #[test]
    fn web_client_enables_shared_memory() {
        assert!(ISOLATION_HEADERS.contains("Cross-Origin-Opener-Policy: same-origin\r\n"));
        assert!(ISOLATION_HEADERS.contains("Cross-Origin-Embedder-Policy: require-corp\r\n"));
    }

    #[test]
    fn client_stats_enable_cpu_profiling() {
        let policy = "Document-Policy: js-profiling\r\n";
        assert!(client_headers("stats=true", None, 0).contains(policy));
        assert!(client_headers("worldid=1&stats", None, 0).contains(policy));
        assert!(!client_headers("other=stats", None, 0).contains(policy));
        assert!(!client_headers("", None, 0).contains(policy));
    }

    #[cfg(all(has_client, before_742))]
    fn param(config: &str, name: &str) -> Option<String> {
        config
            .lines()
            .find_map(|l| l.strip_prefix(&format!("param={name}=")).map(str::to_owned))
    }

    /// The jag-era clients take their node and membership from the world's config; the page's
    /// query (the website's `lowmem`) overrides it in the client.
    #[cfg(all(has_client, before_530))]
    #[test]
    fn config_carries_the_worlds_node_and_membership() {
        let free = client_config(11, "11", "", 0, false);
        let members = client_config(10, "10", "", 0, true);
        assert_eq!(param(&free, "nodeid").as_deref(), Some("11"));
        assert_eq!(param(&free, "free").as_deref(), Some("1"));
        assert_eq!(param(&members, "nodeid").as_deref(), Some("10"));
        assert_eq!(param(&members, "free").as_deref(), Some("0"));
        assert_eq!(param(&members, "lowmem").as_deref(), Some("0"));
        assert_eq!(param(&members, "portoff").as_deref(), Some("0"));
    }

    #[cfg(all(since_530, before_647))]
    #[test]
    fn config_carries_the_world_id() {
        let config = client_config(301, "10", "", 0, true);
        assert_eq!(param(&config, "worldid").as_deref(), Some("301"));
        assert_eq!(param(&config, "modewhere").as_deref(), Some(MODEWHERE));
        assert_eq!(param(&config, "modewhat").as_deref(), Some("0"));
    }

    /// The replay page is the client's own page, with replay.js before the
    /// client and no device.js.
    #[cfg(all(has_client, before_530))]
    #[test]
    fn replay_page_loads_replay_js_before_the_client() {
        let assets = StaticAssets::from([(
            format!("/{REVISION}/replay-client.js").into(),
            Arc::from(b"123456789".as_slice()),
        )]);
        let page = render_replay(&assets);
        let replay = page.find("/replay.js?v=").expect("no replay.js");
        let client = page
            .find(&format!("src=\"/{REVISION}/replay-client.js?v=cbf43926\""))
            .expect("no replay-client.js");
        assert!(replay < client);
        assert!(!page.contains(&format!("/{REVISION}/client.js")));
        assert!(
            render_replay(&StaticAssets::new())
                .contains(&format!("src=\"/{REVISION}/replay-client.js\""))
        );
        assert!(page.contains(&format!("data-rev=\"{REVISION}\"")));
        assert!(!page.contains("device.js"));
        assert!(page.contains("<canvas id=\"canvas\""));
    }

    #[cfg(has_client)]
    #[test]
    fn client_page_measures_the_device_before_the_client_loads() {
        assert!(!device::setup().source.contains("__DEVICE_"));
        let html = render_client(&StaticAssets::new());
        let script = format!("/device.js?v={}", DEVICE_SCRIPT.version);
        let device = html.find(&script).expect("no device.js");
        let client = html
            .find(&format!(
                "<script type=\"module\" src=\"/{REVISION}/client.js\">"
            ))
            .expect("no client.js");
        assert!(device < client);
        assert_eq!(html.matches("device.js").count(), 1);
    }

    #[test]
    fn device_checks_come_from_the_handshake_address() {
        let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/141.0";
        let head =
            |target: &str| format!("GET {target} HTTP/1.1\r\nHost: w1\r\nUser-Agent: {ua}\r\n\r\n");
        let agent = &device::hash64(ua)[..8];
        let query = query(["00000000000000ff", "blink", "Win32", "", agent]);
        let device = login_device(&head(&format!("/?{query}")));
        assert_eq!(device.check, Some(DeviceCheck::Sealed));
        assert_eq!(device.fingerprint, Some(255));
        assert!(device.tampering().is_empty(), "{device:?}");
        let device = login_device(&head("/"));
        assert_eq!(device.check, Some(DeviceCheck::Missing));
        assert_eq!(device.tampering(), ["no_check"]);
    }

    fn ws_request(origin: Option<&str>, host: &str) -> Request {
        let mut req = Request::builder().header("Host", host);
        if let Some(origin) = origin {
            req = req.header("Origin", origin);
        }
        req.body(()).unwrap()
    }

    #[test]
    fn websockets_must_come_from_this_host() {
        let same = |origin, host| same_origin(&ws_request(origin, host));
        assert!(same(Some("https://w1.rustcity.org"), "w1.rustcity.org"));
        assert!(same(Some("http://localhost:8080"), "localhost:8080"));
        assert!(same(Some("https://W1.RustCity.org"), "w1.rustcity.org"));
        assert!(!same(Some("https://evil.example"), "w1.rustcity.org"));
        assert!(!same(Some("https://w2.rustcity.org"), "w1.rustcity.org"));
        assert!(!same(Some("http://localhost:9999"), "localhost:8080"));
        assert!(!same(Some("null"), "w1.rustcity.org"));
        // Not a browser page.
        assert!(same(None, "w1.rustcity.org"));
    }

    #[test]
    fn client_page_framing_names_the_website() {
        assert_eq!(
            frame_ancestors(Some("https://rustcity.org")),
            "Content-Security-Policy: frame-ancestors 'self' https://rustcity.org\r\n"
        );
        assert_eq!(frame_ancestors(None), "");
    }

    #[cfg(has_client)]
    #[test]
    fn client_page_versions_its_client_js() {
        let assets = StaticAssets::from([(
            format!("/{REVISION}/client.js").into(),
            Arc::from(b"123456789".as_slice()),
        )]);
        let html = render_client(&assets);
        assert_eq!(
            html.matches(&format!("/{REVISION}/client.js?v=cbf43926"))
                .count(),
            1
        );
        assert!(!html.contains("\"client.js\""));
        assert!(!render_client(&StaticAssets::new()).contains("client.js?v="));
    }

    #[test]
    fn login_devices_keep_what_the_browser_said() {
        let head = "GET / HTTP/1.1\r\nUser-Agent: Mozilla/5.0 (Windows NT 10.0) Chrome/141.0\r\nSec-CH-UA-Platform: \"Windows\"\r\nAccept-Language: en-GB,en;q=0.9\r\n\r\n";
        let device = login_device(head);
        assert!(device.web && !device.touch);
        assert_eq!(
            device.user_agent.as_deref(),
            Some("Mozilla/5.0 (Windows NT 10.0) Chrome/141.0")
        );
        assert_eq!(device.platform.as_deref(), Some("Windows"));
        assert_eq!(device.language.as_deref(), Some("en-GB"));
        // Nothing past what's printable, or past the cap.
        let long = format!(
            "GET / HTTP/1.1\r\nUser-Agent: \u{7}{}\r\n\r\n",
            "a".repeat(400)
        );
        let ua = login_device(&long).user_agent.unwrap();
        assert_eq!(ua, "a".repeat(300));
        assert_eq!(login_device("GET / HTTP/1.1\r\n\r\n").user_agent, None);
    }

    #[test]
    fn phones_and_tablets_are_touch_devices() {
        let head = |headers: &str| format!("GET / HTTP/1.1\r\nHost: w1\r\n{headers}\r\n");
        let android = "User-Agent: Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 Mobile Safari/537.36\r\n";
        let iphone = "User-Agent: Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15\r\n";
        let desktop =
            "User-Agent: Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/141.0 Safari/537.36\r\n";
        assert!(touch_device(&head(android)));
        assert!(touch_device(&head(iphone)));
        assert!(touch_device(&head(&format!(
            "{desktop}Sec-CH-UA-Mobile: ?1\r\n"
        ))));
        assert!(!touch_device(&head(desktop)));
        assert!(!touch_device(&head(&format!(
            "{desktop}Sec-CH-UA-Mobile: ?0\r\n"
        ))));
        // A head cut off mid-line says nothing.
        assert!(!touch_device(
            "GET / HTTP/1.1\r\nUser-Agent: Mozilla/5.0 (iPh"
        ));
    }

    const PEER: &str = "127.0.0.1:50000";

    fn client(head: &str, header: Option<&str>) -> String {
        client_addr(head, header, PEER.parse().unwrap()).to_string()
    }

    #[test]
    fn real_ip_header_replaces_the_proxy_peer() {
        let head = "GET / HTTP/1.1\r\nHost: w1\r\nX-Real-IP: 203.0.113.7\r\n\r\n";
        assert_eq!(client(head, Some("x-real-ip")), "203.0.113.7:50000");
        assert_eq!(client(head, None), PEER);
    }

    #[test]
    fn forwarded_for_lists_take_the_proxys_entry() {
        let head = "GET / HTTP/1.1\r\nx-forwarded-for: 203.0.113.9, 2001:db8::1\r\n\r\n";
        assert_eq!(client(head, Some("X-Forwarded-For")), "[2001:db8::1]:50000");
    }

    #[test]
    fn bad_missing_or_cut_off_values_keep_the_peer() {
        let bad = "GET / HTTP/1.1\r\nX-Real-IP: not-an-ip\r\n\r\n";
        assert_eq!(client(bad, Some("x-real-ip")), PEER);
        let missing = "GET / HTTP/1.1\r\nHost: w1\r\n\r\n";
        assert_eq!(client(missing, Some("x-real-ip")), PEER);
        let cut_off = "GET / HTTP/1.1\r\nHost: w1\r\nX-Real-IP: 2001:db8::1";
        assert_eq!(client(cut_off, Some("x-real-ip")), PEER);
        // A body or a later request can't smuggle the field in.
        let body = "GET / HTTP/1.1\r\n\r\nX-Real-IP: 203.0.113.7\r\n";
        assert_eq!(client(body, Some("x-real-ip")), PEER);
    }
}
