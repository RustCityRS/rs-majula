#[cfg(all(since_530, before_647))]
use crate::SocketType;
use crate::{ConnectionGuard, ConnectionPermit, ServerIO, Socket};
#[cfg(since_530)]
use crate::{Js5Service, REVISION};
use anyhow::bail;
use mpsc::{Sender, UnboundedReceiver, UnboundedSender};
use num_enum::TryFromPrimitive;
#[cfg(before_647)]
use rand::RngExt;
use rs_crypto::isaac::IsaacPair;
#[cfg(before_647)]
use rs_db::is_typeable_password;
use rs_engine::{ClientIO, LoginRequest, MAX_UNSENT, create_io};
use rs_io::Packet;
use rs_protocol::LoginResponse;
#[cfg(since_530)]
use rs_protocol::js5::Js5Cache;
#[cfg(since_244)]
use rs_protocol::js5::{Js5Group, Js5Response};
#[cfg(all(since_592, before_742))]
use rs_protocol::login::ACCOUNT_SERVICE_MAX_PAYLOAD;
#[cfg(all(since_530, before_742))]
use rs_protocol::login::ACCOUNT_SERVICE_OFFLINE;
#[cfg(all(since_530, before_647))]
use rs_protocol::login::world_select_reply;
use rs_protocol::login::{LOGIN_MAX_PAYLOAD, LoginBlock};
#[cfg(all(since_530, before_647))]
use rs_protocol::world_list::{WorldEntry, WorldList};
#[cfg(since_244)]
use std::collections::VecDeque;
#[cfg(since_244)]
use std::future::ready;
use std::mem::take;
#[cfg(since_244)]
use std::net::SocketAddr;
#[cfg(since_530)]
use std::sync::PoisonError;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::time::{sleep, timeout};
use tracing::{debug, warn};

#[repr(u8)]
#[derive(TryFromPrimitive)]
pub enum HandshakeType {
    #[cfg(since_244)]
    InitGameConnection = 14,
    #[cfg(since_244)]
    InitJs5RemoteConnection = 15,
    GameLogin = 16,
    #[cfg(before_742)]
    Reconnect = 18,
    #[cfg(since_647)]
    LobbyLogin = 19,
    #[cfg(all(since_530, before_592))]
    CreateAccount = 36,
    #[cfg(all(since_592, before_742))]
    CreateAccount = 22,
    #[cfg(rev = "592")]
    CheckName = 21,
    #[cfg(rev = "530")]
    CheckName = 186,
    #[cfg(all(since_647, before_742))]
    CheckName = 28,
    #[cfg(rev = "592")]
    CheckDateOfBirth = 20,
    #[cfg(rev = "530")]
    CheckDateOfBirth = 147,
    #[cfg(rev = "592")]
    WorldSelect = 24,
    #[cfg(rev = "530")]
    WorldSelect = 210,
    #[cfg(rev = "592")]
    WorldList = 23,
    #[cfg(rev = "530")]
    WorldList = 255,
}

pub async fn serve(
    host: String,
    port: u16,
    server_state: ServerIO,
    guard: ConnectionGuard,
    js5_guard: ConnectionGuard,
) -> anyhow::Result<()> {
    let listener = TcpListener::bind((host.as_str(), port)).await?;

    loop {
        let (stream, addr) = match listener.accept().await {
            Ok(conn) => conn,
            Err(e) => {
                warn!("TCP accept error: {e}");
                sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        if stream.set_nodelay(true).is_err() {
            continue; // peer already gone
        }
        debug!("TCP connection from {}", addr);
        let server_state = server_state.clone();
        let guard = guard.clone();
        let js5_guard = js5_guard.clone();
        tokio::spawn(async move {
            let connection = Socket::from_tcp(stream, addr, server_state, guard, js5_guard);
            if let Err(e) = handshake(connection).await {
                debug!("TCP connection {} closed: {}", addr, e);
            }
        });
    }
}

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const WRITE_STALL_TIMEOUT: Duration = Duration::from_secs(60);
#[cfg(before_647)]
fn make_seed() -> ([i32; 2], Packet) {
    let mut rng = rand::rng();
    let seed = [rng.random_range(0..0x1000000), rng.random()];
    let mut buf = Packet::new(8);
    buf.p4(seed[0]);
    buf.p4(seed[1]);
    (seed, buf)
}

/// Holds a place for this connection under its address's limit, logins and
/// cache downloads (`js5`) apart, or sends `refusal` and closes it.
async fn acquire_permit(
    client: &mut Socket,
    js5: bool,
    refusal: &[u8],
) -> anyhow::Result<ConnectionPermit> {
    let guard = if js5 {
        &client.js5_guard
    } else {
        &client.guard
    };
    if let Some(permit) = guard.try_acquire(client.addr.ip()) {
        return Ok(permit);
    }
    if !refusal.is_empty() {
        let _ = client.write(refusal).await;
    }
    bail!("{} connection limit reached", client.addr);
}

/// The reply to a session-key exchange: 8 bytes the client skips, then
/// `status`, 0 to go on with the login or a [`LoginResponse`] code. A code
/// sent any sooner is skipped, and the client shows "Unexpected server
/// response".
#[cfg(all(since_244, before_530))]
const fn key_exchange_reply(status: u8) -> [u8; 9] {
    let mut reply = [0; 9];
    reply[8] = status;
    reply
}

/// Go on with the login.
#[cfg(all(since_244, before_647))]
const PROCEED: u8 = 0;

/// A login turned away for its address's limit.
#[cfg(all(since_244, before_530))]
const LIMIT_REACHED: [u8; 9] = key_exchange_reply(LoginResponse::IpLimit as u8);

#[cfg(rev = "225")]
pub async fn handshake(mut client: Socket) -> anyhow::Result<()> {
    let (seed, buf) = make_seed();
    client.write(&buf.data).await?;
    let permit = acquire_permit(&mut client, false, &[LoginResponse::IpLimit as u8]).await?;
    let bytes = timeout(HANDSHAKE_TIMEOUT, client.read_exact(1)).await??;
    let result = process_login(client, HandshakeType::try_from(bytes[0])?, seed).await;
    drop(permit);
    result
}

#[cfg(since_244)]
pub async fn handshake(mut client: Socket) -> anyhow::Result<()> {
    #[cfg(since_647)]
    let mut permit = if matches!(client.server_io.content, Js5Service::Lobby(_)) {
        Some(acquire_permit(&mut client, false, &[LoginResponse::IpLimit as u8]).await?)
    } else {
        None
    };
    #[cfg(before_647)]
    let mut permit = None;
    #[cfg(before_647)]
    let mut login_seed = None;
    let mut key_exchanges = 0;

    let result = loop {
        let bytes = timeout(HANDSHAKE_TIMEOUT, client.read_exact(1)).await??;
        let kind = HandshakeType::try_from(bytes[0])?;
        #[cfg(rev = "291")]
        if !matches!(kind, HandshakeType::InitJs5RemoteConnection) {
            bail!("revision 291 only supports cache downloads");
        }
        if permit.is_none() {
            let refusal: &[u8] = match kind {
                HandshakeType::InitJs5RemoteConnection => &[],
                #[cfg(before_530)]
                HandshakeType::InitGameConnection => &LIMIT_REACHED,
                _ => &[LoginResponse::IpLimit as u8],
            };
            permit = Some(
                acquire_permit(
                    &mut client,
                    matches!(kind, HandshakeType::InitJs5RemoteConnection),
                    refusal,
                )
                .await?,
            );
        }
        match kind {
            HandshakeType::InitGameConnection => {
                key_exchanges += 1;
                if key_exchanges > 3 {
                    bail!("{}: repeated session-key exchanges", client.addr);
                }
                #[cfg(before_647)]
                {
                    timeout(HANDSHAKE_TIMEOUT, client.read_exact(1)).await??;
                    #[cfg(before_530)]
                    let mut reply = key_exchange_reply(PROCEED).to_vec();
                    #[cfg(since_530)]
                    let mut reply = vec![PROCEED];
                    let (seed, buf) = make_seed();
                    login_seed = Some(seed);
                    reply.extend_from_slice(&buf.data);
                    client.write(&reply).await?;
                }
                #[cfg(since_647)]
                client.write(&[0]).await?;
            }
            HandshakeType::InitJs5RemoteConnection => {
                if key_exchanges > 0 {
                    bail!(
                        "{}: cache request after a session-key exchange",
                        client.addr
                    );
                }
                #[cfg(before_530)]
                client.write(&[0; 8]).await?;
                #[cfg(since_530)]
                let js5 = {
                    #[cfg(before_742)]
                    let current = {
                        let bytes = timeout(HANDSHAKE_TIMEOUT, client.read_exact(4)).await??;
                        u32::from_be_bytes(bytes.try_into().unwrap()).to_string() == REVISION
                    };
                    #[cfg(since_742)]
                    let current = {
                        let len = timeout(HANDSHAKE_TIMEOUT, client.read_exact(1)).await??[0];
                        let bytes =
                            timeout(HANDSHAKE_TIMEOUT, client.read_exact(len.into())).await??;
                        let mut buf = Packet::from(bytes);
                        buf.len() >= 8 && buf.g4s().to_string() == REVISION && buf.g4s() == 1
                    };
                    if !current {
                        client
                            .write(&[LoginResponse::OutOfDateClientVersion as u8])
                            .await?;
                        bail!("{}: js5 wrong revision", client.addr);
                    }
                    let js5 = match &client.server_io.content {
                        Js5Service::World(latest) => latest
                            .read()
                            .unwrap_or_else(PoisonError::into_inner)
                            .clone(),
                        #[cfg(since_647)]
                        Js5Service::Lobby(_) => {
                            bail!("{}: JS5 requires a content endpoint", client.addr)
                        }
                    };
                    #[cfg(before_647)]
                    client.write(&[0]).await?;
                    #[cfg(since_647)]
                    {
                        let prefetches = js5.prefetches();
                        let mut reply = Packet::new(1 + size_of_val(&prefetches));
                        reply.p1(0);
                        for size in prefetches {
                            reply.p4(size);
                        }
                        client.write(&reply.data).await?;
                    }
                    js5
                };
                break js5_loop(
                    client,
                    #[cfg(since_530)]
                    js5,
                )
                .await;
            }
            #[cfg(all(since_530, before_647))]
            HandshakeType::CreateAccount
            | HandshakeType::CheckName
            | HandshakeType::CheckDateOfBirth => {
                break refuse_account_service(&mut client, kind).await;
            }
            #[cfg(all(since_647, before_742))]
            HandshakeType::CreateAccount | HandshakeType::CheckName => {
                break refuse_account_service(&mut client).await;
            }
            #[cfg(all(since_530, before_647))]
            HandshakeType::WorldSelect => break world_select(&mut client).await,
            #[cfg(all(since_530, before_647))]
            HandshakeType::WorldList => break world_list(&mut client).await,
            kind => {
                #[cfg(before_647)]
                let Some(seed) = login_seed else {
                    client.write(&[LoginResponse::Rejected as u8]).await?;
                    bail!("{}: login before session-key exchange", client.addr);
                };
                #[cfg(since_647)]
                if key_exchanges == 0 {
                    bail!("{}: login before service handshake", client.addr);
                }
                break process_login(
                    client,
                    kind,
                    #[cfg(before_647)]
                    seed,
                )
                .await;
            }
        }
    };
    drop(permit);
    result
}

async fn read_login_block(client: &mut Socket, max: usize) -> anyhow::Result<Packet> {
    timeout(HANDSHAKE_TIMEOUT, async {
        #[cfg(before_530)]
        let len = client.read_exact(1).await?[0] as usize;
        #[cfg(since_530)]
        let len = {
            let bytes = client.read_exact(2).await?;
            u16::from_be_bytes([bytes[0], bytes[1]]) as usize
        };
        if len > max {
            bail!("{}: oversized login payload: {len}", client.addr);
        }
        Ok(Packet::from(client.read_exact(len).await?))
    })
    .await?
}

async fn process_login(
    mut client: Socket,
    kind: HandshakeType,
    #[cfg(before_647)] seed: [i32; 2],
) -> anyhow::Result<()> {
    #[cfg(since_647)]
    if matches!(kind, HandshakeType::LobbyLogin)
        != matches!(client.server_io.content, Js5Service::Lobby(_))
    {
        // A lobby login on a world's browser socket: the client picked its lobby by address and
        // port, which the browser can't tell from the world's in live mode, so the lobby takes it.
        if matches!(kind, HandshakeType::LobbyLogin)
            && let Some(lobby) = crate::http::LOBBY_HTTP.get()
            && let Some(head) = client.request_head.take()
        {
            match client.into_websocket() {
                Ok((ws, rest)) => {
                    let mut sent = vec![HandshakeType::LobbyLogin as u8];
                    sent.extend(rest);
                    // the lobby wants the key exchange (answered `[0]` from 647) before a login
                    let exchange = [HandshakeType::InitGameConnection as u8];
                    return crate::http::relay_to_lobby(ws, &exchange, &[0], sent, &head, lobby)
                        .await;
                }
                Err(socket) => client = *socket,
            }
        }
        client.write(&[LoginResponse::BadSession as u8]).await?;
        return Ok(());
    }
    let buf = read_login_block(&mut client, LOGIN_MAX_PAYLOAD).await?;
    let login = LoginBlock::decode(
        buf,
        client.server_io.rsa,
        #[cfg(before_530)]
        client.server_io.cache.read(|cache| cache.crc_buffer32),
        #[cfg(since_647)]
        matches!(kind, HandshakeType::LobbyLogin),
    );
    #[cfg(since_647)]
    let login = login.map_err(|_| LoginResponse::BadCredentials);
    #[cfg(before_647)]
    let login = login.and_then(|login| {
        if login.seed[2..] == seed {
            Ok(login)
        } else {
            Err(LoginResponse::OutOfDateClientVersion)
        }
    });
    #[cfg(since_530)]
    let login = login.and_then(|login| {
        let current = match &client.server_io.content {
            Js5Service::World(latest) => login.archive_crcs_match(
                latest
                    .read()
                    .unwrap_or_else(PoisonError::into_inner)
                    .archive_crcs(),
            ),
            #[cfg(since_647)]
            Js5Service::Lobby(crcs) => login.archive_crcs_match(crcs),
        };
        if current {
            Ok(login)
        } else {
            Err(LoginResponse::OutOfDateClientVersion)
        }
    });
    let login = match login {
        Ok(login) => login,
        Err(response) => {
            client.write(&[response as u8]).await?;
            bail!("{}: invalid login block", client.addr);
        }
    };
    #[cfg(before_647)]
    if !is_typeable_password(&login.password) {
        client.write(&[LoginResponse::BadCredentials as u8]).await?;
        bail!("{}: invalid password", client.addr);
    }

    let isaac = IsaacPair::from_client_seeds(&login.seed);
    let ClientIO {
        handle,
        packet_tx,
        bytes_rx,
        recycle_tx,
        disconnect_tx,
        unsent,
    } = create_io(isaac);
    if client
        .server_io
        .new_player_tx
        .send(LoginRequest {
            handle,
            username: login.username.into(),
            password: login.password.into(),
            low_memory: login.low_memory,
            remote_addr: client.addr,
            uid: login.uid,
            #[cfg(before_742)]
            reconnect: matches!(kind, HandshakeType::Reconnect),
            #[cfg(since_742)]
            reconnect: login.reconnect,
            device: take(&mut client.device),
            #[cfg(since_530)]
            display_mode: login.settings.window_mode,
            #[cfg(since_647)]
            client_session: login.client_session,
        })
        .is_err()
    {
        bail!("{}: engine channel closed", client.addr);
    }
    network_loop(
        client,
        packet_tx,
        bytes_rx,
        recycle_tx,
        &disconnect_tx,
        &unsent,
    )
    .await
}

#[cfg(all(since_530, before_647))]
async fn skip_service_block(client: &mut Socket) -> anyhow::Result<()> {
    timeout(HANDSHAKE_TIMEOUT, async {
        let len = client.read_exact(1).await?[0] as usize;
        client.read_exact(len).await
    })
    .await??;
    Ok(())
}

/// Accounts are made on the website, so every account service (530's 147
/// is the date of birth and country check) is refused. The request is read
/// first: closing over unread bytes resets the connection, and the client
/// loses the reply.
#[cfg(all(since_530, before_742))]
async fn refuse_account_service(
    client: &mut Socket,
    #[cfg(before_647)] kind: HandshakeType,
) -> anyhow::Result<()> {
    #[cfg(before_647)]
    match kind {
        HandshakeType::CheckName => {
            timeout(HANDSHAKE_TIMEOUT, client.read_exact(8)).await??;
        }
        HandshakeType::CheckDateOfBirth => {
            timeout(HANDSHAKE_TIMEOUT, client.read_exact(6)).await??;
        }
        #[cfg(rev = "592")]
        HandshakeType::CreateAccount => {
            read_login_block(client, ACCOUNT_SERVICE_MAX_PAYLOAD).await?;
        }
        _ => skip_service_block(client).await?,
    }
    #[cfg(since_647)]
    read_login_block(client, ACCOUNT_SERVICE_MAX_PAYLOAD).await?;
    client.write(&[ACCOUNT_SERVICE_OFFLINE]).await
}

/// Sends the client to this world. The login that follows checks its
/// credentials.
#[cfg(all(since_530, before_647))]
async fn world_select(client: &mut Socket) -> anyhow::Result<()> {
    skip_service_block(client).await?;
    client
        .write(&world_select_reply(client.server_io.world.id))
        .await
}

/// This world alone, at the address the client reached it on: the client
/// logs in to the host and world the list gives.
#[cfg(all(since_530, before_647))]
async fn world_list(client: &mut Socket) -> anyhow::Result<()> {
    let checksum = timeout(HANDSHAKE_TIMEOUT, client.read_exact(4)).await??;
    let stream = match &client.socket_type {
        SocketType::Tcp(stream) => stream,
        SocketType::WebSocket(ws) => ws.get_ref(),
    };
    let list = WorldList::new(&[WorldEntry {
        address: stream.local_addr()?.ip().to_canonical().to_string(),
        players: client.server_io.tick_stats.borrow().player_count as u16,
        ..client.server_io.world.clone()
    }]);
    client
        .write(&list.service_reply(Packet::from(checksum).g4s()))
        .await
}

#[cfg(since_244)]
const MAX_QUEUED_REQUESTS: usize = 8192;
#[cfg(since_244)]
const JS5_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
#[cfg(since_244)]
const JS5_SEND_TIMEOUT: Duration = Duration::from_secs(60);
#[cfg(all(since_244, before_742))]
const REQUEST_LEN: usize = 4;
#[cfg(since_742)]
const REQUEST_LEN: usize = 6;

#[cfg(since_244)]
async fn js5_loop(mut client: Socket, #[cfg(since_530)] js5: Js5Cache) -> anyhow::Result<()> {
    let mut queues: [VecDeque<(u8, Js5Group)>; 3] = Default::default();
    let mut partial = Vec::new();
    #[cfg(since_530)]
    let mut xor = 0;
    loop {
        let bytes = if queues.iter().all(|q| q.is_empty()) {
            let Ok(result) = timeout(JS5_IDLE_TIMEOUT, client.read()).await else {
                return Ok(());
            };
            Some(result?)
        } else {
            tokio::select! {
                biased;
                result = client.read() => Some(result?),
                _ = ready(()) => None,
            }
        };
        if let Some(bytes) = bytes {
            let Some(bytes) = bytes else {
                return Ok(());
            };
            if !enqueue_requests(
                client.addr,
                &mut queues,
                &mut partial,
                &bytes,
                #[cfg(since_530)]
                &mut xor,
            )? {
                return Ok(());
            }
            continue;
        }
        if let Some(priority) = queues.iter().position(|q| !q.is_empty()) {
            let (archive, file) = queues[priority].pop_front().unwrap();
            #[cfg(since_530)]
            let urgent = priority == 0;
            let send = send_js5_file(
                &mut client,
                #[cfg(since_530)]
                &js5,
                archive,
                file,
                #[cfg(since_530)]
                urgent,
                #[cfg(since_530)]
                xor,
            );
            match timeout(JS5_SEND_TIMEOUT, send).await {
                Ok(result) => result?,
                Err(_) => bail!("{}: ondemand send stalled", client.addr),
            }
        }
    }
}

#[cfg(since_244)]
fn enqueue_requests(
    addr: SocketAddr,
    queues: &mut [VecDeque<(u8, Js5Group)>; 3],
    partial: &mut Vec<u8>,
    bytes: &[u8],
    #[cfg(since_530)] xor: &mut u8,
) -> anyhow::Result<bool> {
    partial.extend_from_slice(bytes);
    let complete = partial.len() - partial.len() % REQUEST_LEN;
    for request in partial[..complete].as_chunks::<REQUEST_LEN>().0 {
        let (a, b) = (request[0], request[1]);
        #[cfg(before_530)]
        let (archive, file, priority) = {
            let (c, d) = (request[2], request[3]);
            let priority = match d {
                2 => 0,
                1 => 1,
                0 => 2,
                10 => continue,
                _ => bail!("{addr}: invalid ondemand priority {d}"),
            };
            if a > 3 {
                bail!("{addr}: invalid ondemand archive {a}");
            }
            (a, u16::from_be_bytes([b, c]), priority)
        };
        #[cfg(since_530)]
        let (archive, file, priority) = match a {
            0 | 1 => (
                b,
                Js5Group::from_be_bytes(request[2..].try_into().unwrap()),
                usize::from(a == 0),
            ),
            2 | 3 | 6 => continue,
            4 => {
                *xor = b;
                continue;
            }
            7 => return Ok(false),
            _ => bail!("{addr}: invalid js5 opcode {a}"),
        };
        queues[priority].push_back((archive, file));
    }
    partial.drain(..complete);
    if queues.iter().map(|q| q.len()).sum::<usize>() > MAX_QUEUED_REQUESTS {
        bail!("{addr}: ondemand request queue overflow");
    }
    Ok(true)
}

#[cfg(since_530)]
async fn send_js5_file(
    client: &mut Socket,
    js5: &Js5Cache,
    archive: u8,
    file: Js5Group,
    urgent: bool,
    xor: u8,
) -> anyhow::Result<()> {
    let data = js5.get(archive, file)?.unwrap_or_else(|| {
        if !js5.is_absent(archive, file) {
            warn!("JS5 missing: archive={archive} group={file}");
        }
        vec![0; 5]
    });
    let reply = Js5Response {
        archive,
        group: file,
        data: &data,
    };
    let mut buf = Packet::new(reply.encoded_size());
    reply.encode(&mut buf, urgent);
    if xor != 0 {
        for byte in &mut buf.data[..buf.pos] {
            *byte ^= xor;
        }
    }
    client.write(&buf.data[..buf.pos]).await
}

#[cfg(all(since_244, before_530))]
async fn send_js5_file(client: &mut Socket, archive: u8, file: u16) -> anyhow::Result<()> {
    let buf = client.server_io.cache.read(|cache| {
        let data = cache
            .ondemand
            .get(archive as usize)
            .and_then(|files| files.get(file as usize))
            .map_or(&[][..], |data| data.as_ref());
        let reply = Js5Response {
            archive,
            group: file,
            data,
        };
        let mut buf = Packet::new(reply.encoded_size());
        reply.encode(&mut buf);
        buf
    });
    client.write(&buf.data).await
}

#[allow(clippy::collapsible_match)]
pub async fn network_loop(
    mut client: Socket,
    packet_tx: Sender<(Instant, Vec<u8>)>,
    mut bytes_rx: UnboundedReceiver<Vec<u8>>,
    recycle_tx: UnboundedSender<Vec<u8>>,
    disconnect_tx: &Sender<()>,
    unsent: &AtomicUsize,
) -> anyhow::Result<()> {
    let addr = client.addr;
    loop {
        tokio::select! {
            result = client.read() => match result {
                Ok(Some(bytes)) if !bytes.is_empty() => {
                    if packet_tx.try_send((Instant::now(), bytes)).is_err() {
                        disconnect_tx.send(()).await?;
                        bail!("{addr} inbox full or closed");
                    }
                }
                Ok(None) | Err(_) => {
                    disconnect_tx.send(()).await?;
                    bail!("{addr} disconnected");
                }
                _ => {}
            },
            msg = bytes_rx.recv() => match msg {
                Some(bytes) => {
                    if unsent.load(Ordering::Relaxed) > MAX_UNSENT {
                        disconnect_tx.send(()).await?;
                        bail!("{addr} over {MAX_UNSENT} bytes behind writing");
                    }
                    let len = bytes.len();
                    match timeout(WRITE_STALL_TIMEOUT, client.write_owned(bytes)).await {
                        Ok(result) => {
                            unsent.fetch_sub(len, Ordering::Relaxed);
                            if let Some(returned) = result? {
                                let _ = recycle_tx.send(returned);
                            }
                        }
                        Err(_) => {
                            disconnect_tx.send(()).await?;
                            bail!("{addr} write stalled");
                        }
                    }
                }
                None => {
                    bail!("{addr} engine closed write channel");
                }
            },
        }
    }
}

#[cfg(all(test, since_244))]
mod tests {
    use super::*;

    #[test]
    fn cache_requests_keep_priority_and_partial_frames() {
        let addr = "127.0.0.1:1".parse().unwrap();
        #[cfg(before_530)]
        let bytes = [
            0, 0, 11, 0, 1, 0, 12, 2, 0, 0, 0, 10, 2, 0, 13, 1, 3, 0, 14, 2,
        ];
        #[cfg(all(since_530, before_742))]
        let bytes = [
            0, 0, 0, 11, 1, 1, 0, 12, 2, 0, 0, 0, 4, 42, 0, 0, 1, 3, 0, 14,
        ];
        #[cfg(since_742)]
        let bytes = [
            0, 0, 0, 0, 0, 11, 1, 1, 0, 0, 0, 12, 2, 0, 0, 0, 0, 0, 4, 42, 0, 0, 0, 0, 1, 3, 0, 0,
            0, 14,
        ];
        for size in 1..=bytes.len() {
            let mut queues = Default::default();
            let mut partial = Vec::new();
            #[cfg(since_530)]
            let mut xor = 0;
            for chunk in bytes.chunks(size) {
                assert!(
                    enqueue_requests(
                        addr,
                        &mut queues,
                        &mut partial,
                        chunk,
                        #[cfg(since_530)]
                        &mut xor,
                    )
                    .unwrap()
                );
            }
            assert!(partial.is_empty());
            assert_eq!(queues[0], [(1, 12), (3, 14)]);
            #[cfg(before_530)]
            {
                assert_eq!(queues[1], [(2, 13)]);
                assert_eq!(queues[2], [(0, 11)]);
            }
            #[cfg(since_530)]
            {
                assert_eq!(queues[1], [(0, 11)]);
                assert!(queues[2].is_empty());
                assert_eq!(xor, 42);
                assert!(
                    !enqueue_requests(addr, &mut queues, &mut partial, &[7; REQUEST_LEN], &mut xor)
                        .unwrap()
                );
            }
        }
    }

    #[test]
    fn cache_requests_keep_the_queue_limit_and_reject_invalid_frames() {
        let addr = "127.0.0.1:1".parse().unwrap();
        for bytes in [
            vec![0; (MAX_QUEUED_REQUESTS + 1) * REQUEST_LEN],
            vec![255; REQUEST_LEN],
        ] {
            let mut queues = Default::default();
            let mut partial = Vec::new();
            #[cfg(since_530)]
            let mut xor = 0;
            assert!(
                enqueue_requests(
                    addr,
                    &mut queues,
                    &mut partial,
                    &bytes,
                    #[cfg(since_530)]
                    &mut xor,
                )
                .is_err()
            );
        }
    }
}
