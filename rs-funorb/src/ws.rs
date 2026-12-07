use std::sync::Arc;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use axum::routing::get;

use crate::session::{Event, Session};
use crate::store::Games;

/// The path a page points the client's `Socket.urlResolver` at.
pub const PATH: &str = "/funorb/ws";

/// `GET /funorb/ws`: one game connection per WebSocket, binary frames both ways.
/// Lazarus' `java.net.Socket` asks for the `binary` subprotocol.
pub fn router(games: Arc<Games>) -> Router {
    Router::new().route(PATH, get(upgrade)).with_state(games)
}

async fn upgrade(ws: WebSocketUpgrade, State(games): State<Arc<Games>>) -> Response {
    ws.protocols(["binary"])
        .on_upgrade(move |socket| serve(socket, games))
}

async fn serve(mut socket: WebSocket, games: Arc<Games>) {
    let mut session = Session::new();
    while let Some(Ok(msg)) = socket.recv().await {
        let bytes = match msg {
            Message::Binary(b) => b,
            Message::Close(_) => break,
            _ => continue,
        };
        for event in session.feed(&games, &bytes) {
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
            }
        }
    }
}
