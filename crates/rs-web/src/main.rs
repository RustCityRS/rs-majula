mod admin;
mod app;
mod cached;
mod date;
#[cfg(since_647)]
mod dev_board;
#[cfg(since_647)]
mod mail;
mod metrics;
mod news_render;
mod rate_limit;
mod routes;
#[cfg(since_647)]
mod session;
mod templates;
mod theme;
mod token;
mod turnstile;
mod worlds;

use crate::app::{App, HASHING_AT_ONCE, SiteConfig};
use crate::cached::Cached;
use crate::rate_limit::RateLimit;
use crate::templates::Templates;
use crate::theme::Theme;
use crate::token::SignInTokens;
use crate::turnstile::Turnstile;
use anyhow::{Context, Result, anyhow};
use axum::http::HeaderName;
use clap::{ArgAction, Parser, Subcommand, ValueEnum};
use rs_db::{Db, DbConfig, Passwords};
use rs_util::os::{raise_open_files, shutdown_signal};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

/// The game website: registration, news, world select and the archived
/// 2004 pages.
#[derive(Parser, Debug)]
#[command(name = "rs-web")]
struct Args {
    #[arg(long, default_value = "0.0.0.0")]
    host: String,
    #[arg(long, default_value = "8000")]
    port: u16,
    #[arg(long, default_value = "crates/rs-web")]
    root: PathBuf,
    #[arg(long, default_value = "localhost")]
    public_host: String,
    #[arg(long, default_value_t = false, action = ArgAction::Set)]
    https: bool,
    #[arg(long)]
    real_ip_header: Option<HeaderName>,
    /// Port of the Prometheus `/metrics` listener; `0` disables it.
    #[arg(long, default_value = "8160")]
    metrics_port: u16,
    #[arg(long, default_value = "127.0.0.1")]
    metrics_host: String,
    #[arg(long, default_value = "8190")]
    admin_port: u16,
    #[arg(long, default_value = "127.0.0.1")]
    admin_host: String,
    #[arg(long, env = "RS_ADMIN_SECRET", hide_env_values = true)]
    admin_secret: Option<String>,
    /// Cloudflare Turnstile's site key, for the check on registration.
    #[arg(long, env = "RS_TURNSTILE_SITE_KEY")]
    turnstile_site_key: Option<String>,
    #[arg(long, env = "RS_TURNSTILE_SECRET", hide_env_values = true)]
    turnstile_secret: Option<String>,
    /// Resend's API key, for the email registration pages' codes. Without
    /// one the site runs and those pages say they can't send.
    #[cfg(since_647)]
    #[arg(long, env = "RS_RESEND_API_KEY", hide_env_values = true)]
    resend_api_key: Option<String>,
    /// Who the site's email comes from.
    #[cfg(since_647)]
    #[arg(long, env = "RS_MAIL_FROM", default_value = "noreply@tylertelis.com")]
    mail_from: String,
    /// Where email is sent: Resend's API, or a stand-in for testing.
    #[cfg(since_647)]
    #[arg(long, env = "RS_MAIL_API_URL", default_value = mail::RESEND_URL, hide = true)]
    mail_api_url: String,
    /// The token agents write on the development board with (`/dev/api`).
    /// Without one that API is off.
    #[cfg(since_647)]
    #[arg(long, env = "RS_DEV_BOARD_TOKEN", hide_env_values = true)]
    dev_board_token: Option<String>,
    /// Whether anyone may read the development board; otherwise only staff.
    #[cfg(since_647)]
    #[arg(long, env = "RS_DEV_BOARD_PUBLIC", default_value_t = false, action = ArgAction::Set)]
    dev_board_public: bool,
    /// The staff who may write on the development board, by display name and
    /// separated by commas, for when agents hold staff accounts too. Unset,
    /// every staff account may.
    #[cfg(since_647)]
    #[arg(long, env = "RS_DEV_BOARD_WRITERS", value_delimiter = ',')]
    dev_board_writers: Vec<String>,
    #[arg(long, env = "RS_WEB_MEDIA_DIR")]
    media_dir: Option<PathBuf>,
    /// The site's look: `auto` is the 2004 winter one from 7 December to
    /// 5 January, as it was up then, and plain the rest of the year.
    #[arg(long, env = "RS_WEB_THEME", value_enum, default_value_t = Theme::Auto)]
    theme: Theme,
    /// FunOrb update-server files, one `<game id>/` folder per game (see
    /// `rs_funorb::Games::load`). Unset, the FunOrb route is off.
    #[arg(long, env = "RS_FUNORB_DIR")]
    funorb_dir: Option<PathBuf>,
    #[arg(long, value_enum, default_value_t = LogFormat::Text)]
    log_format: LogFormat,
    #[arg(long, env = "RS_DB_HOST", default_value = "localhost")]
    db_host: String,
    #[arg(long, env = "RS_DB_PORT", default_value = "5432")]
    db_port: u16,
    #[arg(long, env = "RS_DB_NAME", default_value = "postgres")]
    db_name: String,
    #[arg(long, env = "RS_DB_USER", default_value = "postgres")]
    db_user: String,
    #[arg(long, env = "RS_DB_PASS", hide_env_values = true)]
    db_pass: Option<String>,
    #[arg(long, env = "RS_PEPPER", hide_env_values = true)]
    pepper: Option<String>,
    #[arg(long, default_value_t = cfg!(debug_assertions), action = ArgAction::Set)]
    auto_migrate: bool,
    #[command(subcommand)]
    command: Option<Cmd>,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum LogFormat {
    Text,
    Json,
}

#[derive(Subcommand, Debug)]
enum Cmd {
    /// Apply pending database migrations and exit.
    Migrate,
}

#[tokio::main]
async fn main() -> Result<()> {
    raise_open_files();
    let args = Args::parse();
    let logs = tracing_subscriber::fmt().with_env_filter(
        EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=warn".into()),
    );
    match args.log_format {
        LogFormat::Text => logs.init(),
        LogFormat::Json => logs.json().flatten_event(true).init(),
    }
    let db_config = DbConfig {
        host: args.db_host,
        port: args.db_port,
        name: args.db_name,
        user: args.db_user,
        pass: rs_db::require_secret(args.db_pass, "RS_DB_PASS", "password")
            .map_err(|e| anyhow!(e))?,
    };

    if let Some(Cmd::Migrate) = args.command {
        let db = Db::connect(&db_config, 1)
            .await
            .with_context(|| format!("connecting to {}:{}", db_config.host, db_config.port))?;
        db.migrate().await.context("migrations failed")?;
        info!("Migrations applied");
        return Ok(());
    }
    let pepper =
        rs_db::require_secret(args.pepper, "RS_PEPPER", "localhost").map_err(|e| anyhow!(e))?;

    let worlds_path = args.root.join("worlds.json");
    let worlds =
        worlds::load(&worlds_path).with_context(|| format!("loading {}", worlds_path.display()))?;

    let wordenc = app::load_wordenc();
    if wordenc.is_none() {
        warn!(
            "No word filter found in {}; usernames won't be filtered",
            rs_pack::CONTENT_DIR
        );
    }

    let db = Db::connect_lazy(&db_config, 8);
    // The site still serves its static pages if the database isn't up yet or
    // is behind; only the pages that read it fail.
    if args.auto_migrate {
        if let Err(e) = db.migrate().await {
            warn!(
                "Database migration failed ({e}); database pages will error until it is reachable"
            );
        }
    } else {
        match db.pending_migrations().await {
            Ok(pending) if pending.is_empty() => {}
            Ok(pending) => {
                warn!("Database is missing migrations {pending:?}; run `rs-web migrate`")
            }
            Err(e) => warn!("Database schema check failed ({e}); database pages may error"),
        }
    }

    let media_dir = args
        .media_dir
        .or_else(|| cfg!(debug_assertions).then(|| args.root.join("media")));
    match &media_dir {
        Some(dir) => info!("News media in: {}", dir.display()),
        None => warn!("No --media-dir, so news can't have images or videos uploaded"),
    }
    let turnstile = match (args.turnstile_site_key, args.turnstile_secret) {
        (Some(key), Some(secret)) => Some(Turnstile::new(key, secret)?),
        (None, None) => {
            if !cfg!(debug_assertions) {
                warn!("No Turnstile keys, so registration has no person check");
            }
            None
        }
        _ => {
            return Err(anyhow!(
                "Turnstile needs both RS_TURNSTILE_SITE_KEY and RS_TURNSTILE_SECRET"
            ));
        }
    };
    #[cfg(since_647)]
    let mail = match args.resend_api_key {
        Some(key) => Some(
            mail::Mailer::new(key, args.mail_from, args.mail_api_url)
                .context("RS_RESEND_API_KEY or RS_MAIL_FROM")?,
        ),
        None => {
            warn!(
                "RS_RESEND_API_KEY isn't set, so email registration can't send its codes \
                 (everything else, logins included, works)"
            );
            None
        }
    };
    let site = SiteConfig {
        https: args.https,
        public_host: args.public_host,
        port: args.port,
        real_ip_header: args.real_ip_header,
    };
    let app = Arc::new(App {
        db,
        media_dir,
        passwords: Passwords::new(&pepper),
        hashing: Semaphore::new(HASHING_AT_ONCE),
        templates: Templates::new(
            args.root.join("templates"),
            args.https,
            &site.base_url(),
            args.theme,
        ),
        // Long enough to spare the database in a rush; a post edited by
        // hand in SQL shows within it.
        latest_news: Cached::new(Duration::from_secs(300)),
        tokens: SignInTokens::new(),
        #[cfg(since_647)]
        sessions: session::tokens(&pepper),
        #[cfg(since_647)]
        dev: dev_board::DevBoard::new(
            &pepper,
            args.dev_board_token.as_deref(),
            args.dev_board_public,
            &args.dev_board_writers,
        ),
        turnstile,
        #[cfg(since_647)]
        mail,
        // A registration takes 3; the rest is room for names already taken.
        name_checks: RateLimit::new(30, Duration::from_secs(60)),
        worlds,
        live_worlds: Default::default(),
        wordenc,
        site,
        metrics: Default::default(),
    });

    tokio::spawn(worlds::refresh(app.clone()));
    if args.metrics_port != 0 {
        tokio::spawn(metrics::serve(
            args.metrics_host,
            args.metrics_port,
            app.clone(),
        ));
    }

    if args.admin_port != 0 {
        match args
            .admin_secret
            .or_else(|| cfg!(debug_assertions).then(|| "rs_admin".to_owned()))
        {
            Some(secret) => {
                tokio::spawn(admin::serve(
                    args.admin_host,
                    args.admin_port,
                    secret,
                    app.clone(),
                ));
            }
            None => warn!("RS_ADMIN_SECRET isn't set, so the admin API (news posting) is off"),
        }
    }

    let url = app.base_url();
    let mut router = routes::router(app, &args.root.join("public"));
    if let Some(dir) = &args.funorb_dir {
        let games = rs_funorb::Games::load(dir)
            .with_context(|| format!("loading FunOrb games from {}", dir.display()))?;
        info!(
            games = games.len(),
            "FunOrb update server at {}",
            rs_funorb::PATH
        );
        router = router.merge(rs_funorb::router(Arc::new(games), None));
    }
    let addr: SocketAddr = format!("{}:{}", args.host, args.port)
        .parse()
        .context("parsing --host/--port")?;
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("binding {addr}"))?;
    info!("Accepting HTTP connections on: {}", addr);
    info!("Website available at: {}", url);
    axum::serve(
        listener,
        router.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let signal = shutdown_signal().await;
        info!("{signal} received; finishing open requests");
    })
    .await?;
    info!("Website stopped");
    Ok(())
}
