//! Serves only the FunOrb route, on 127.0.0.1 behind a reverse proxy, or for
//! trying a game page locally: `cargo run -p rs-funorb -- <games dir> [port]`,
//! then open the game's page with `?ws=ws://localhost:<port>/funorb/ws`.

use std::path::PathBuf;
use std::sync::Arc;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().expect("usage: rs-funorb <games dir> [port]"));
    let port = args.next().map_or(8092, |p| p.parse().expect("port"));
    let games = rs_funorb::Games::load(&dir)?;
    println!(
        "{} game(s) from {}, on :{port}{}",
        games.len(),
        dir.display(),
        rs_funorb::PATH
    );
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    axum::serve(listener, rs_funorb::router(Arc::new(games))).await
}
