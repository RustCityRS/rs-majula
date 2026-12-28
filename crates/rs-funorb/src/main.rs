//! Serves only the FunOrb route, on 127.0.0.1 behind a reverse proxy, or for
//! trying a game page locally: `cargo run -p rs-funorb -- <games dir> [port]`,
//! then open the game's page with `?ws=ws://localhost:<port>/funorb/ws`.
//!
//! Account login is on when `RS_FUNORB_KEY` names the RSA private key whose
//! public half the game pages carry; the database comes from `RS_DB_HOST`,
//! `RS_DB_PORT`, `RS_DB_NAME`, `RS_DB_USER` and `RS_DB_PASS`, and the password
//! pepper from `RS_PEPPER`, as for rs-server.

use std::path::PathBuf;
use std::sync::Arc;

use rs_db::{Db, DbConfig, Passwords};

fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_owned())
}

fn login() -> std::io::Result<Option<Arc<rs_funorb::Login>>> {
    let Ok(key_path) = std::env::var("RS_FUNORB_KEY") else {
        return Ok(None);
    };
    let key = rs_crypto::rsa::load_rsa_key(&key_path)?;
    let pepper = std::env::var("RS_PEPPER")
        .map_err(|_| std::io::Error::other("RS_PEPPER must be set for logins"))?;
    let config = DbConfig {
        host: env("RS_DB_HOST", "localhost"),
        port: env("RS_DB_PORT", "5432").parse().expect("RS_DB_PORT"),
        name: env("RS_DB_NAME", "postgres"),
        user: env("RS_DB_USER", "postgres"),
        pass: env("RS_DB_PASS", ""),
    };
    let db = Db::connect_lazy(&config, 4);
    Ok(Some(Arc::new(rs_funorb::Login::new(
        key,
        db,
        Passwords::new(&pepper),
    ))))
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().expect("usage: rs-funorb <games dir> [port]"));
    let port = args.next().map_or(8092, |p| p.parse().expect("port"));
    let games = rs_funorb::Games::load(&dir)?;
    let login = login()?;
    println!(
        "{} game(s) from {}, on :{port}{}, logins {}",
        games.len(),
        dir.display(),
        rs_funorb::PATH,
        if login.is_some() { "on" } else { "off" }
    );
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    axum::serve(listener, rs_funorb::router(Arc::new(games), login)).await
}
