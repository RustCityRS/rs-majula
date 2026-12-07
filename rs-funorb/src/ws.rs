use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use axum::routing::get;

use crate::login::Login;
use crate::session::{Event, Session};
use crate::store::Games;

/// The path a page points the client's `Socket.urlResolver` at.
pub const PATH: &str = "/funorb/ws";

/// `GET /funorb/ws`: one game connection per WebSocket, binary frames both ways.
/// Lazarus' `java.net.Socket` asks for the `binary` subprotocol.
/// With `login`, account logins are checked against the database; without
/// it, a login attempt closes the connection.
pub fn router(games: Arc<Games>, login: Option<Arc<Login>>) -> Router {
    Router::new()
        .route(PATH, get(upgrade))
        .with_state((games, login))
}

type Shared = (Arc<Games>, Option<Arc<Login>>);

async fn upgrade(ws: WebSocketUpgrade, State((games, login)): State<Shared>) -> Response {
    ws.protocols(["binary"])
        .on_upgrade(move |socket| serve(socket, games, login))
}

async fn serve(mut socket: WebSocket, games: Arc<Games>, login: Option<Arc<Login>>) {
    let mut session = match &login {
        Some(login) => Session::with_login(login.clone()),
        None => Session::new(),
    };
    while let Some(Ok(msg)) = socket.recv().await {
        let bytes = match msg {
            Message::Binary(b) => b,
            Message::Close(_) => break,
            _ => continue,
        };
        let mut events = session.feed(&games, &bytes);
        while !events.is_empty() {
            let mut next = Vec::new();
            for event in events {
                match event {
                    Event::Send(out) => {
                        if socket.send(Message::Binary(out.into())).await.is_err() {
                            return;
                        }
                    }
                    Event::Close(why) => {
                        tracing::debug!(game = ?session.game(), why, "funorb: closing");
                        return;
                    }
                    Event::Login(request) => {
                        let Some(login) = &login else { return };
                        let result = login.check(&request.credentials).await;
                        next = session.login_checked(&request, result);
                        // Bytes that came in with the login packet.
                        next.extend(session.feed(&games, &[]));
                        break;
                    }
                }
            }
            events = next;
        }
    }
}
