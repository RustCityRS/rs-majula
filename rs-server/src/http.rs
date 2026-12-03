#[cfg(before_647)]
use crate::REVISION;
use crate::device;
use crate::socket::handshake;
use crate::{ConnectionGuard, ServerIO, Socket};
use rs_db::LoginDevice;
#[cfg(before_647)]
use rs_io::crc::getcrc;
#[cfg(before_647)]
use rs_pack::cache::CacheStore;
#[cfg(before_647)]
use rs_pack::static_asset_content_type;
use rs_protocol::network::game::MAX_PACKET_SIZE;
#[cfg(before_530)]
use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
#[cfg(before_647)]
use std::sync::{Arc, LazyLock};
use std::time::Duration;
#[cfg(since_647)]
use tokio::fs;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{sleep, timeout};
use tokio_tungstenite::accept_hdr_async_with_config;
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
    #[cfg(before_647)]
    Shared(Arc<[u8]>),
}

impl Body {
    #[cfg(before_647)]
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
            #[cfg(before_647)]
            Body::Shared(a) => a,
        }
    }
}

/// This revision's web client page. Its one dynamic line is
/// `new Client({{nodeid}}, {{lowmem}}, {{members}});`, filled in by
/// [`render_client`].
#[cfg(rev = "225")]
const CLIENT_HTML: &str = include_str!("../../public/225/client.html");
#[cfg(rev = "244")]
const CLIENT_HTML: &str = include_str!("../../public/244/client.html");
#[cfg(rev = "245.2")]
const CLIENT_HTML: &str = include_str!("../../public/245.2/client.html");
#[cfg(rev = "254")]
const CLIENT_HTML: &str = include_str!("../../public/254/client.html");
#[cfg(rev = "274")]
const CLIENT_HTML: &str = include_str!("../../public/274/client.html");
#[cfg(rev = "289")]
const CLIENT_HTML: &str = include_str!("../../public/289/client.html");
#[cfg(rev = "530")]
const CLIENT_HTML: &str = include_str!("../../public/530/client.html");

pub async fn serve(
    host: String,
    port: u16,
    nodeid: String,
    members: bool,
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

        let nodeid = nodeid.clone();
        let server_state = server_state.clone();
        let guard = guard.clone();
        let js5_guard = js5_guard.clone();
        let http_guard = http_guard.clone();

        tokio::spawn(async move {
            handle_connection(
                stream,
                nodeid,
                members,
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
    nodeid: String,
    members: bool,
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

        let (status, headers, body) = route(
            path,
            query,
            &nodeid,
            members,
            &server_state,
            jaggrab_only,
            site_origin,
        )
        .await;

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

/// The rev-647 desktop client bootstraps from `/jav_config.ws` and fetches the
/// cache over JS5 — the jag-era cache/CRC endpoints don't exist in that era.
#[cfg(since_647)]
const JAV_CONFIG: &str = include_str!(concat!("../../public/", env!("REV"), "/jav_config.ws"));

/// `worldflags` for a world, as May 2011's world pages gave it: world1, a free world, `0`; the
/// members worlds 66 and 42 `1`; world39, members with LootShare, `9`. Members is bit 1. No world
/// here runs LootShare, so World 2 (members) is `1`: an inference from those four worlds, not a
/// capture of World 2.
#[cfg(since_647)]
fn world_flags(members: bool) -> u8 {
    u8::from(members)
}

#[cfg(since_647)]
pub fn client_config(world: &str, id: u16, lobby: &str, lobby_id: u16, members: bool) -> String {
    let mut config = String::new();
    for line in JAV_CONFIG.lines() {
        let (prefix, value) = match line.split_once('=') {
            Some(("codebase", _)) if world.contains(':') => {
                ("codebase=", format!("http://[{world}]"))
            }
            Some(("codebase", _)) => ("codebase=", format!("http://{world}")),
            _ if line.starts_with("param=worldid=") => ("param=worldid=", id.to_string()),
            _ if line.starts_with("param=18=") => ("param=18=", id.to_string()),
            _ if line.starts_with("param=lobbyid=") => ("param=lobbyid=", lobby_id.to_string()),
            _ if line.starts_with("param=8=") => ("param=8=", lobby_id.to_string()),
            _ if line.starts_with("param=lobbyaddress=") => {
                ("param=lobbyaddress=", lobby.to_owned())
            }
            _ if line.starts_with("param=10=") => ("param=10=", lobby.to_owned()),
            _ if line.starts_with("param=gameaddress=") => ("param=gameaddress=", world.to_owned()),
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

const ISOLATION_HEADERS: &str = if cfg!(rev = "530") {
    "Cross-Origin-Opener-Policy: same-origin\r\nCross-Origin-Embedder-Policy: require-corp\r\n"
} else {
    ""
};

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
    nodeid: &str,
    members: bool,
    state: &ServerIO,
    jaggrab_only: bool,
    site_origin: Option<&'static str>,
) -> (&'static str, String, Body) {
    #[cfg(since_647)]
    let _ = (query, nodeid, members, jaggrab_only, site_origin);
    #[cfg(rev = "530")]
    let _ = jaggrab_only;
    #[cfg(before_647)]
    let cache = state.cache;
    // Test hook: refusing cache downloads over HTTP makes a stock desktop
    // client toggle its archive loader onto the JAGGRAB fallback.
    #[cfg(before_530)]
    if jaggrab_only && matches_cache(path) {
        return not_found();
    }
    #[cfg(before_647)]
    if let Some(response) = route_client(
        path,
        query,
        #[cfg(rev = "530")]
        state.world.id,
        nodeid,
        members,
        || cache.read(client_version),
        site_origin,
    ) {
        return response;
    }
    #[cfg(rev = "647")]
    if let Some(response) = world_host_page(path) {
        return response;
    }
    #[cfg(since_647)]
    let Some(config) = &state.jav_config else {
        return not_found();
    };
    match path {
        #[cfg(since_647)]
        "/jav_config.ws" => (
            "200 OK",
            format!(
                "Content-Type: text/plain; charset=ISO-8859-1\r\nContent-Length: {}\r\n",
                config.len()
            ),
            Body::Owned(config.as_bytes().to_vec()),
        ),
        // The web client, built into public/<REV> by client-ts's `build:majula`.
        // The website frames `/rs2.cgi`; the page passes its query to the client.
        #[cfg(since_647)]
        "/" | "/rs2.cgi" | "/client.js" => {
            let (file, kind) = match path {
                "/client.js" => ("client.js", "application/javascript"),
                _ => ("client.html", "text/html; charset=UTF-8"),
            };
            match fs::read(format!("public/{}/{file}", env!("REV"))).await {
                Ok(bytes) => (
                    "200 OK",
                    format!(
                        "Content-Type: {kind}\r\nCache-Control: no-cache\r\nContent-Length: {}\r\n",
                        bytes.len()
                    ),
                    Body::Owned(bytes),
                ),
                Err(_) => not_found(),
            }
        }
        #[cfg(since_647)]
        "/client.jar" => match fs::read(concat!("public/", env!("REV"), "/client.jar")).await {
            Ok(bytes) => {
                let len = bytes.len();
                (
                    "200 OK",
                    format!("Content-Type: application/java-archive\r\nContent-Length: {len}\r\n"),
                    Body::Owned(bytes),
                )
            }
            Err(_) => not_found(),
        },
        #[cfg(before_530)]
        "/" => (
            "302 Found",
            "Location: /rs2.cgi?lowmem=0&plugin=0\r\nContent-Length: 0\r\n".into(),
            Body::Empty,
        ),
        #[cfg(before_530)]
        "/worldmap" => {
            let bytes = render_worldmap(cache.read(|cache| asset_version(cache, "/mapview.js")))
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
            let bytes = render_livemap(cache.read(|cache| asset_version(cache, "/mapview.js")))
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
        #[cfg(before_647)]
        "/device.js" => DEVICE_SCRIPT.serve(query),
        #[cfg(before_530)]
        "/gpu.js" => GPU_SCRIPT.serve(query),
        #[cfg(before_530)]
        "/replay" => {
            let bytes = render_replay(nodeid, members, cache.read(client_version)).into_bytes();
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
        #[cfg(before_647)]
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

#[cfg(before_647)]
fn is_asset(path: &str) -> bool {
    static_asset_content_type(path).is_some() || (cfg!(before_530) && path.ends_with(".mid"))
}

#[cfg(before_647)]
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
    let data = cache.static_assets.get(path)?;
    Some((content_type, Body::Shared(Arc::clone(data))))
}

#[cfg(before_647)]
fn route_client(
    path: &str,
    query: &str,
    #[cfg(rev = "530")] world_id: u16,
    nodeid: &str,
    members: bool,
    version: impl FnOnce() -> Option<u32>,
    site_origin: Option<&str>,
) -> Option<(&'static str, String, Body)> {
    #[cfg(rev = "530")]
    let lowmem = {
        let page = match path {
            "/" | "/rs2.cgi" => "/rs2.cgi",
            "/worldmap" => "/worldmap",
            _ => return None,
        };
        let mut params =
            form_urlencoded::Serializer::new(format!("worldid={world_id}&modewhere=1&modewhat=0"));
        for (key, value) in form_urlencoded::parse(query.as_bytes()) {
            if !matches!(
                key.as_ref(),
                "worldid" | "modewhere" | "modewhat" | "plugin" | "lowmem" | "world"
            ) {
                params.append_pair(&key, &value);
            }
        }
        let canonical = params.finish();
        if path != page || query != canonical {
            return Some((
                "302 Found",
                format!("Location: {page}?{canonical}\r\nContent-Length: 0\r\n"),
                Body::Empty,
            ));
        }
        false
    };
    #[cfg(before_530)]
    let lowmem = match path {
        "/rs2.cgi" => {
            let params = parse_query(query);
            // Only ever echoed as parsed numbers: they end up in a redirect
            // header and in the page's JavaScript.
            let plugin = query_number(&params, "plugin");
            let lowmem = query_number(&params, "lowmem") != 0;
            // The world's own applet parameters ride along: the web client reads its parameters
            // from the page's address (its node id, and `free=1` on a free-to-play world).
            let free = if members { "0" } else { "1" };
            if !params.contains_key("plugin")
                || !params.contains_key("lowmem")
                || params.get("nodeid").map(String::as_str) != Some(nodeid)
                || params.get("free").map(String::as_str) != Some(free)
            {
                return Some((
                    "302 Found",
                    format!(
                        "Location: /rs2.cgi?lowmem={}&plugin={}&nodeid={nodeid}&free={free}\r\nContent-Length: 0\r\n",
                        u8::from(lowmem),
                        plugin
                    ),
                    Body::Empty,
                ));
            }
            lowmem
        }
        _ => return None,
    };
    let bytes = render_client(nodeid, lowmem, members, version()).into_bytes();
    let len = bytes.len();
    Some((
        "200 OK",
        format!(
            "Content-Type: text/html; charset=UTF-8\r\nCache-Control: no-cache\r\n{}Content-Length: {len}\r\n",
            frame_ancestors(site_origin)
        ),
        Body::Owned(bytes),
    ))
}

#[cfg(before_647)]
/// With `version`, the page imports `client.js?v=<version>`: a client.js that
/// changes (a new release, or `deploy/web/patch.py` patching in a new login key)
/// gets a new URL, so no browser or Cloudflare cache serves the old one.
fn render_client(nodeid: &str, lowmem: bool, members: bool, version: Option<u32>) -> String {
    #[cfg(before_530)]
    let device = format!(
        "<script src=\"/device.js?v={}\"></script>\n    <script src=\"/gpu.js?v={}\"></script>\n    <script type=\"module\">",
        DEVICE_SCRIPT.version, GPU_SCRIPT.version
    );
    #[cfg(rev = "530")]
    let device = format!(
        "<script src=\"/device.js?v={}\"></script>\n    <script type=\"module\">",
        DEVICE_SCRIPT.version
    );
    let html = CLIENT_HTML
        .replacen("<script type=\"module\">", &device, 1)
        .replace("{{nodeid}}", nodeid)
        .replace("{{lowmem}}", if lowmem { "1" } else { "0" })
        .replace("{{members}}", if members { "true" } else { "false" });
    // The web client's page starts "client.js" in a worker, named relative to the page: here it is
    // this revision's static asset.
    let client = match version {
        Some(v) => format!("\"/{REVISION}/client.js?v={v:08x}\""),
        None => format!("\"/{REVISION}/client.js\""),
    };
    let html = html.replace("\"client.js\"", &client);
    match version {
        Some(v) => html.replace("client.js'", &format!("client.js?v={v:08x}'")),
        None => html,
    }
}

#[cfg(before_647)]
/// A script of the world's own pages, which name it with its CRC: asked for
/// by that, it's kept for good, as it changes only with the world.
struct Script {
    body: Arc<[u8]>,
    version: String,
}

#[cfg(before_647)]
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

#[cfg(before_530)]
/// Plays a recorded session in this revision's client, for the staff console.
static REPLAY_SCRIPT: LazyLock<Script> = LazyLock::new(|| Script::new(include_str!("replay.js")));

#[cfg(before_530)]
/// The replay page: this revision's client, with replay.js loaded first to
/// stand in for the world.
fn render_replay(nodeid: &str, members: bool, version: Option<u32>) -> String {
    let (width, height) = if cfg!(rev = "225") {
        (789, 532)
    } else {
        (765, 503)
    };
    let query = version.map_or_else(String::new, |v| format!("?v={v:08x}"));
    let script = &REPLAY_SCRIPT.version;
    format!(
        r#"<!DOCTYPE html>
<html data-rev="{REVISION}">
<head>
<meta charset="utf-8">
<title>Replay</title>
<style>
html, body {{ margin: 0; width: 100%; height: 100%; background: #000; overflow: hidden; }}
#game {{ position: relative; width: 100vw; height: 100vh; }}
#canvas {{ display: block; width: 100%; height: 100%; image-rendering: pixelated; }}
</style>
<script src="/replay.js?v={script}"></script>
</head>
<body>
<div id="game"><canvas id="canvas" width="{width}" height="{height}"></canvas></div>
<script type="module">
import {{ Client }} from './{REVISION}/client.js{query}';
window.__replay.start(new Client({nodeid}, 0, {members}));
</script>
</body>
</html>
"#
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

#[cfg(before_647)]
/// Measures the device and keeps the browser's id for the client page (see
/// device.js), with this deploy's key and names. Only the game's own page
/// loads it: replays play without it.
static DEVICE_SCRIPT: LazyLock<Script> = LazyLock::new(|| Script::new(&device::setup().source));

#[cfg(before_530)]
/// GPU scaling options for the game's page: WebGPU draws the client's frames
/// again, scaled by a shader, over its canvas. Only the game's own page loads
/// it.
static GPU_SCRIPT: LazyLock<Script> = LazyLock::new(|| Script::new(include_str!("gpu.js")));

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

#[cfg(before_647)]
/// The client page's framing rule: only this host and the website (which
/// frames it on its play page) may show it, so no other site can wrap the
/// game in its own page. Without a website origin, framing is left open (a
/// local setup frames the world from another port).
fn frame_ancestors(site_origin: Option<&str>) -> String {
    site_origin.map_or_else(String::new, |site| {
        format!("Content-Security-Policy: frame-ancestors 'self' {site}\r\n")
    })
}

#[cfg(before_647)]
/// The CRC of the client.js this world serves, `None` if it has none.
fn client_version(cache: &CacheStore) -> Option<u32> {
    asset_version(cache, &format!("/{REVISION}/client.js"))
}

#[cfg(before_647)]
/// The CRC of a static asset, `None` if this world doesn't have it.
fn asset_version(cache: &CacheStore, path: &str) -> Option<u32> {
    let data = cache.static_assets.get(path)?;
    Some(getcrc(data, 0, data.len()) as u32)
}

/// A numeric query parameter; missing or non-numeric reads as 0.
#[cfg(before_530)]
fn query_number(params: &HashMap<String, String>, key: &str) -> u8 {
    params.get(key).and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// The pages a May 2011 world host (`world<N>.runescape.com`) served beside the game: `blank.ws`,
/// the black page the world page, the error pages' advert frame and the client open, and the
/// `error_game_<name>.ws` pages the client sends the browser to when it stops (its codebase is
/// the world host, so they are relative to it). Each is in `world_pages/`, from the Wayback
/// Machine: `blank.ws` verbatim (world1, 16 March 2011); the error pages on the 26 May 2011
/// `error_game_crash.ws` (world100), which they all shared, each with its own heading and text
/// from its nearest capture. Changed from the captures: no Google Analytics, and the Jagex hosts
/// are this site's paths. 2011 links put `a=<affiliate>/`, `c=<token>/`, `k=3/` or `l=<lang>/`
/// in front; any such prefix serves the same page. Names never captured (alreadyloaded,
/// invalidhost, js5proxy_*) get `None`, and the old answer.
#[cfg(rev = "647")]
fn world_host_page(path: &str) -> Option<(&'static str, String, Body)> {
    let mut rest = path.strip_prefix('/')?;
    while let Some((segment, tail)) = rest.split_once('/') {
        let bytes = segment.as_bytes();
        if bytes.len() < 2 || !bytes[0].is_ascii_lowercase() || bytes[1] != b'=' {
            return None;
        }
        rest = tail;
    }
    let page: &[u8] = match rest {
        "blank.ws" => include_bytes!("../world_pages/blank.ws"),
        "error_game_crash.ws" => include_bytes!("../world_pages/error_game_crash.ws"),
        "error_game_js5connect.ws" => include_bytes!("../world_pages/error_game_js5connect.ws"),
        "error_game_js5connect_full.ws" => {
            include_bytes!("../world_pages/error_game_js5connect_full.ws")
        }
        "error_game_js5connect_outofdate.ws" => {
            include_bytes!("../world_pages/error_game_js5connect_outofdate.ws")
        }
        "error_game_js5crc.ws" => include_bytes!("../world_pages/error_game_js5crc.ws"),
        "error_game_js5io.ws" => include_bytes!("../world_pages/error_game_js5io.ws"),
        "error_game_wrongjava.ws" => include_bytes!("../world_pages/error_game_wrongjava.ws"),
        _ => return None,
    };
    // The headers the captures show (JAGeX/3.1): never cached.
    Some((
        "200 OK",
        format!(
            "Content-Type: text/html; charset=ISO-8859-1\r\nCache-Control: no-cache\r\nPragma: no-cache\r\nExpires: Thu, 01-Jan-1970 00:00:00 GMT\r\nContent-Length: {}\r\n",
            page.len()
        ),
        Body::Owned(page.to_vec()),
    ))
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

#[cfg(before_530)]
fn parse_query(query: &str) -> HashMap<String, String> {
    query
        .split('&')
        .filter_map(|pair| {
            let mut it = pair.splitn(2, '=');
            let key = it.next()?.to_string();
            let val = it.next().unwrap_or("").to_string();
            if key.is_empty() {
                None
            } else {
                Some((key, val))
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(rev = "647")]
    #[test]
    fn world_hosts_serve_2011_s_blank_and_error_pages() {
        let page = |path: &str| {
            world_host_page(path).map(|(status, headers, body)| {
                assert_eq!(status, "200 OK", "{path}");
                assert!(
                    headers.contains("Content-Type: text/html; charset=ISO-8859-1\r\n"),
                    "{path}: {headers}"
                );
                assert!(headers.contains("Cache-Control: no-cache\r\n"), "{path}");
                String::from_utf8_lossy(body.as_bytes()).into_owned()
            })
        };
        assert_eq!(
            page("/blank.ws").as_deref(),
            Some(
                "<html><head><style>body{background-color:black;}</style></head><body></body></html>"
            )
        );
        for (name, heading) in [
            (
                "crash",
                "Error_game_crash - A problem has occurred while running the game.",
            ),
            (
                "js5connect",
                "Error_game_js5connect - Unable to connect to update server.",
            ),
            ("js5connect_outofdate", "RuneScape has been updated"),
            ("js5connect_full", "World full"),
            ("js5crc", "Error_game_js5crc - CRC error."),
            ("js5io", "Error_game_js5io - I/O error."),
            ("wrongjava", "Error_game_wrongjava - Java is out of date."),
        ] {
            let html = page(&format!("/error_game_{name}.ws")).unwrap_or_else(|| panic!("{name}"));
            assert!(
                html.contains(&format!("<div class=\"subsectionHeader\">{heading}</div>")),
                "{name}"
            );
            assert!(
                html.contains("<h1 class=\"plaque\">\nAn error occurred\n</h1>"),
                "{name}"
            );
            assert!(html.contains("@import url(/css/global-39.css)"), "{name}");
            assert!(!html.contains("google-analytics"), "{name}");
        }
        // 2011's prefixed forms (world1 `c=TfF73zF-H7A/`, May 2011; world2 `k=3/`).
        assert_eq!(page("/c=TfF73zF-H7A/blank.ws"), page("/blank.ws"));
        assert_eq!(
            page("/k=3/error_game_crash.ws"),
            page("/error_game_crash.ws")
        );
        // Never captured, or not a 2011 path: the old answer.
        for path in [
            "/error_game_alreadyloaded.ws",
            "/error_game_.ws",
            "/blank.html",
            "/x/blank.ws",
            "blank.ws",
            "/rs2.cgi",
        ] {
            assert!(page(path).is_none(), "{path}");
        }
    }

    /// May 2011's world pages: world1 (free) `worldflags` 0, the members worlds 1; the main
    /// site's `affid` 0 and `sitesettings_member` 0. 647's jav_config shipped Miniclip's affid 13,
    /// member 1 and LootShare (8) on every world.
    #[cfg(rev = "647")]
    #[test]
    fn each_world_s_config_has_2011_s_flags() {
        let param = |config: &str, name: &str| {
            config
                .lines()
                .find_map(|l| l.strip_prefix(&format!("param={name}=")).map(str::to_owned))
                .unwrap_or_else(|| panic!("no {name}"))
        };
        let world1 = client_config("world1.example", 1, "world1.example", 1001, false);
        let world2 = client_config("world2.example", 2, "world1.example", 1001, true);
        assert_eq!(param(&world1, "worldflags"), "0", "World 1 is free");
        assert_eq!(param(&world2, "worldflags"), "1", "World 2 is members");
        for config in [&world1, &world2] {
            assert_eq!(param(config, "affid"), "0");
            assert_eq!(param(config, "sitesettings_member"), "0");
        }
        assert_eq!(param(&world2, "worldid"), "2");
        assert_eq!(param(&world2, "gameaddress"), "world2.example");
    }
    use crate::device::tests::query;
    use rs_db::DeviceCheck;

    #[cfg(before_530)]
    #[test]
    fn scripts_are_kept_only_when_named_by_their_crc() {
        let page = render_replay("10", true, None);
        let version = &REPLAY_SCRIPT.version;
        assert!(page.contains(&format!("/replay.js?v={version}")));
        let cache = |query: &str| REPLAY_SCRIPT.serve(query).1;
        assert!(cache(&format!("v={version}")).contains("immutable"));
        assert!(cache("").contains("no-cache"));
        assert!(cache("v=00000000").contains("no-cache"));
    }

    #[cfg(rev = "530")]
    #[test]
    fn web_client_enables_shared_memory() {
        assert!(ISOLATION_HEADERS.contains("Cross-Origin-Opener-Policy: same-origin\r\n"));
        assert!(ISOLATION_HEADERS.contains("Cross-Origin-Embedder-Policy: require-corp\r\n"));
    }

    #[cfg(rev = "530")]
    #[test]
    fn worldmap_client_page_loads_the_versioned_bundle_in_the_website_frame() {
        let (status, headers, body) = route_client(
            "/worldmap",
            "worldid=1&modewhere=1&modewhat=0",
            1,
            "10",
            true,
            || Some(0xab12),
            Some("https://rustcity.org"),
        )
        .expect("530 worldmap route");
        assert_eq!(status, "200 OK");
        let html = std::str::from_utf8(body.as_bytes()).unwrap();
        assert!(html.contains("from './530/client.js?v=0000ab12'"));
        assert!(html.contains("new Client()"));
        assert!(headers.contains("Cache-Control: no-cache\r\n"));
        assert!(
            headers.contains(
                "Content-Security-Policy: frame-ancestors 'self' https://rustcity.org\r\n"
            )
        );
        assert!(headers.contains(&format!("Content-Length: {}\r\n", html.len())));
    }

    #[cfg(rev = "530")]
    #[test]
    fn world_supplies_the_launch_parameters() {
        for (path, query, page, extra) in [
            ("/", "", "/rs2.cgi", ""),
            ("/rs2.cgi", "plugin=0&world=1&lowmem=0", "/rs2.cgi", ""),
            ("/worldmap", "", "/worldmap", ""),
            (
                "/rs2.cgi",
                "lang=1&worldid=1&modewhat=2&modewhere=0&settings=a%2Bb",
                "/rs2.cgi",
                "&lang=1&settings=a%2Bb",
            ),
        ] {
            let (status, headers, _) =
                route_client(path, query, 301, "10", true, || None, None).unwrap();
            let canonical = format!("worldid=301&modewhere=1&modewhat=0{extra}");
            assert_eq!(status, "302 Found");
            assert!(headers.contains(&format!("Location: {page}?{canonical}\r\n")));
            assert_eq!(
                route_client(page, &canonical, 301, "10", true, || None, None)
                    .unwrap()
                    .0,
                "200 OK"
            );
        }
    }

    #[cfg(before_530)]
    #[test]
    fn bare_game_url_redirects_to_its_canonical_query() {
        let (status, headers, _) = route_client("/rs2.cgi", "", "10", true, || None, None).unwrap();
        assert_eq!(status, "302 Found");
        assert!(headers.contains("Location: /rs2.cgi?lowmem=0&plugin=0&nodeid=10&free=0\r\n"));
    }

    #[cfg(before_530)]
    #[test]
    fn game_url_carries_the_worlds_node_and_membership() {
        let route = |query, nodeid, members| {
            route_client("/rs2.cgi", query, nodeid, members, || None, None).unwrap()
        };
        assert_eq!(
            route("lowmem=1&plugin=0&nodeid=10&free=0", "10", true).0,
            "200 OK"
        );
        assert_eq!(
            route("lowmem=1&plugin=0&nodeid=11&free=1", "11", false).0,
            "200 OK"
        );
        // The website frames the bare address; another world's or a stale membership is replaced.
        for (query, nodeid, members, location) in [
            (
                "plugin=0&world=1&lowmem=0",
                "10",
                false,
                "/rs2.cgi?lowmem=0&plugin=0&nodeid=10&free=1",
            ),
            (
                "lowmem=1&plugin=0&nodeid=10&free=0",
                "11",
                true,
                "/rs2.cgi?lowmem=1&plugin=0&nodeid=11&free=0",
            ),
            (
                "lowmem=0&plugin=0&nodeid=10&free=0",
                "10",
                false,
                "/rs2.cgi?lowmem=0&plugin=0&nodeid=10&free=1",
            ),
        ] {
            let (status, headers, _) = route(query, nodeid, members);
            assert_eq!(status, "302 Found");
            assert!(
                headers.contains(&format!("Location: {location}\r\n")),
                "{query} -> {headers}"
            );
        }
    }

    #[cfg(before_530)]
    #[test]
    fn client_page_fills_every_marker() {
        let html = render_client("10", true, false, None);
        // A page that takes its parameters from its address (the web client's) has no markers.
        if CLIENT_HTML.contains("{{nodeid}}") {
            assert!(html.contains("new Client(10, 1, false);"));
        }
        assert!(!html.contains("{{"));
    }

    #[cfg(before_647)]
    #[test]
    fn client_page_measures_the_device_before_the_client_loads() {
        assert!(!device::setup().source.contains("__DEVICE_"));
        let html = render_client("10", true, false, None);
        let script = format!("/device.js?v={}", DEVICE_SCRIPT.version);
        let device = html.find(&script).expect("no device.js");
        // The page's script, which imports the client (or starts it in a worker).
        let client = html.find("<script type=\"module\">").unwrap();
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

    #[cfg(before_530)]
    #[test]
    fn client_page_framing_names_the_website() {
        assert_eq!(
            frame_ancestors(Some("https://rustcity.org")),
            "Content-Security-Policy: frame-ancestors 'self' https://rustcity.org\r\n"
        );
        assert_eq!(frame_ancestors(None), "");
    }

    #[cfg(before_647)]
    #[test]
    fn client_page_versions_its_client_js() {
        let html = render_client("10", true, false, Some(0xab12));
        // An imported client.js ('…/client.js') or the web client's worker ("/<rev>/client.js").
        assert_eq!(html.matches("/client.js?v=0000ab12").count(), 1);
        assert!(!html.contains("\"client.js\""));
        assert!(!render_client("10", true, false, None).contains("client.js?v="));
    }

    #[cfg(before_530)]
    #[test]
    fn query_numbers_never_echo_text() {
        let params = parse_query("plugin=3&lowmem=0);alert(document.cookie);(0");
        assert_eq!(query_number(&params, "plugin"), 3);
        assert_eq!(query_number(&params, "lowmem"), 0);
        assert_eq!(query_number(&params, "missing"), 0);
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
