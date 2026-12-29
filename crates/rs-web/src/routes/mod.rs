mod account;
mod appeal;
mod create;
#[cfg(since_647)]
mod dev;
#[cfg(since_647)]
mod email_register;
#[cfg(before_647)]
mod hiscores;
#[cfg(since_647)]
mod hiscores2011;
pub(crate) mod messages;
mod news;
mod pages;
mod play;
mod recover;
mod recovery;
#[cfg(since_647)]
mod recovery_questions;
#[cfg(since_289)]
mod screenshots;
mod sign_in;
#[cfg(since_647)]
pub(crate) mod weblogin;

use crate::app::{App, AppError};
use crate::metrics;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Response, header};
use axum::response::Redirect;
use axum::routing::{get, post};
use axum::{Router, middleware};
pub use play::Headline;
use std::path::Path;
use std::sync::Arc;
use tower_http::services::ServeDir;
use tower_http::set_header::{SetResponseHeader, SetResponseHeaderLayer};

/// Explicit routes for the dynamic pages; anything else is a file under
/// `public/` or, failing that, a template under `templates/pages/`.
pub fn router(app: Arc<App>, public: &Path) -> Router {
    let pages = get(pages::page).with_state(app.clone());
    let mut router = Router::new();
    if let Some(dir) = &app.media_dir {
        // Named by their content, so never stale. ServeDir answers range
        // requests, which video seeking needs.
        router = router.nest_service(
            "/news/media",
            SetResponseHeader::overriding(
                ServeDir::new(dir),
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            ),
        );
    }
    // The site's own pictures change only when one is fixed, so a month
    // is long enough to cache them and short enough to see a fix. Only
    // what's found: a missing one shouldn't stay missing once it's added.
    router = router.nest_service(
        "/img",
        SetResponseHeader::overriding(
            ServeDir::new(public.join("img")),
            header::CACHE_CONTROL,
            |res: &Response<_>| {
                res.status()
                    .is_success()
                    .then(|| HeaderValue::from_static("public, max-age=2592000"))
            },
        ),
    );
    // The 2005 title screen's game screenshots; the 2004 one didn't link any.
    #[cfg(since_289)]
    {
        router = router
            .route("/screenshots", get(screenshots::index))
            .route("/screenshots/{name}", get(screenshots::shot));
    }
    // The 2011 site's Secure Login, at the archived site's path for
    // secure.runescape.com, and www.runescape.com's redirect.ws.
    #[cfg(since_647)]
    {
        router = router
            .route("/secure/m=weblogin/loginform.ws", get(weblogin::form))
            .route(
                "/secure/m=weblogin/login.ws",
                get(weblogin::login_get)
                    .post(weblogin::login)
                    .layer(no_store()),
            )
            .route("/secure/m=weblogin/logout.ws", get(weblogin::logout))
            .route("/redirect.ws", get(weblogin::redirect));
    }
    // The May 2011 Hiscores at the archived site's path for
    // services.runescape.com, and hiscore.runescape.com's index_lite.ws.
    // The 2004 site's hiscore URLs lead there.
    #[cfg(since_647)]
    {
        const HISCORES: &str = "/services/m=hiscore/hiscores.ws";
        router = router
            .route(HISCORES, get(hiscores2011::front))
            .route(
                "/services/m=hiscore/",
                get(|| async { Redirect::to(HISCORES) }),
            )
            .route(
                "/services/m=hiscore/overall.ws",
                get(hiscores2011::overall_get).post(hiscores2011::overall_post),
            )
            .route(
                "/services/m=hiscore/compare.ws",
                get(hiscores2011::compare_get).post(hiscores2011::compare_post),
            )
            .route(
                "/services/m=hiscore/hiscorefriends_all.ws",
                get(hiscores2011::friends_page),
            )
            .route(
                "/services/m=hiscore/hiscorefriends_user.ws",
                get(hiscores2011::friends_page),
            )
            .route(
                "/services/m=hiscore/hiscorepersonal.ws",
                get(hiscores2011::personal_gone),
            )
            .route("/index_lite.ws", get(hiscores2011::lite))
            .route("/hiscores", get(|| async { Redirect::to(HISCORES) }))
            .route("/hiscorerank", get(|| async { Redirect::to(HISCORES) }))
            .route("/hiscorepersonal", get(|| async { Redirect::to(HISCORES) }));
        // The May 2011 email registration pages (m=email-register), which
        // the 647 lobby links by the status it shows.
        const EMAIL: &str = "/secure/m=email-register/";
        router = router
            .route(
                &format!("{EMAIL}set_address.ws"),
                get(email_register::set_address_form)
                    .post(email_register::set_address)
                    .layer(no_store()),
            )
            .route(
                &format!("{EMAIL}enter_code.ws"),
                get(email_register::enter_code_form).layer(no_store()),
            )
            .route(
                &format!("{EMAIL}submit_code.ws"),
                post(email_register::submit_code).layer(no_store()),
            )
            .route(
                &format!("{EMAIL}resend_codes.ws"),
                get(email_register::resend_codes).layer(no_store()),
            )
            .route(
                &format!("{EMAIL}change_settings.ws"),
                get(email_register::change_settings_form).layer(no_store()),
            );
    }
    // The May 2011 recovery questions pages (m=recovery_questions), which the
    // 647 lobby links from its Player Info tab.
    #[cfg(since_647)]
    {
        const QUESTIONS: &str = "/secure/m=recovery_questions/";
        router = router
            .route(
                &format!("{QUESTIONS}add_recoveries.ws"),
                get(recovery_questions::set_form)
                    .post(recovery_questions::set)
                    .layer(no_store()),
            )
            .route(
                &format!("{QUESTIONS}cancel_recoveries.ws"),
                get(recovery_questions::cancel_form)
                    .post(recovery_questions::cancel)
                    .layer(no_store()),
            );
    }
    // The development board: this site's own, not a 2011 page.
    #[cfg(since_647)]
    {
        router = router.merge(dev::router(&app).layer(no_store()));
    }
    #[cfg(before_647)]
    {
        router = router
            .route("/hiscores", get(hiscores::index))
            .route("/hiscorerank", get(hiscores::index))
            .route("/hiscorepersonal", get(hiscores::index))
            .route("/index_lite.ws", get(hiscores::lite));
    }
    router
        .route("/title", get(play::title))
        .route("/play", get(|| async { Redirect::to("/detail") }))
        .route("/serverlist", get(play::serverlist))
        .route("/client", get(play::client))
        .route("/api/v1/worldlist", get(play::worldlist))
        .route("/create", get(create::form).post(create::submit))
        .route(
            "/account",
            get(account::form).post(account::show).layer(no_store()),
        )
        .route(
            "/account/password",
            post(account::password).layer(no_store()),
        )
        .route("/account/data", post(account::data).layer(no_store()))
        .route("/account/delete", post(account::delete).layer(no_store()))
        .route(
            "/messages",
            get(messages::form).post(messages::list).layer(no_store()),
        )
        .route("/messages/view", post(messages::view).layer(no_store()))
        .route("/appeal", get(appeal::form).post(appeal::submit))
        .route("/recover", get(recover::form).post(recover::submit))
        .route(
            "/recover/request",
            get(recovery::form).post(recovery::submit),
        )
        .route(
            "/recover/request/status",
            get(recovery::status_form).post(recovery::status),
        )
        .route(
            "/appeal/status",
            get(appeal::status_form).post(appeal::status),
        )
        .route("/news", get(news::index))
        .route("/news/{id}", get(news::post))
        .route("/results", get(pages::poll_results))
        .route("/worldmap", get(pages::worldmap))
        .route("/support", get(pages::support))
        .route("/manifest.webmanifest", get(pages::manifest))
        .fallback_service(ServeDir::new(public).fallback(pages))
        .layer(middleware::from_fn_with_state(app.clone(), metrics::track))
        .layer(header(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(header(
            header::REFERRER_POLICY,
            "strict-origin-when-cross-origin",
        ))
        .layer(header(
            header::CONTENT_SECURITY_POLICY,
            "frame-ancestors 'self'",
        ))
        .layer(header(header::X_FRAME_OPTIONS, "SAMEORIGIN"))
        .with_state(app)
}

/// The player the 2011 site's login cookie says is logged in, by name, for
/// the menu's "Log Out". The sites before 2011 have no such login.
#[cfg(since_647)]
pub(crate) async fn web_user(app: &App, headers: &HeaderMap) -> Result<Option<String>, AppError> {
    Ok(crate::session::logged_in(app, headers)
        .await?
        .map(|login| login.display_name))
}

#[cfg(before_647)]
pub(crate) async fn web_user(_: &App, _: &HeaderMap) -> Result<Option<String>, AppError> {
    Ok(None)
}

/// Whether the menu links the development board: for staff who are logged in.
#[cfg(since_647)]
pub(crate) async fn shows_board(app: &App, headers: &HeaderMap) -> Result<bool, AppError> {
    Ok(dev::viewer(app, headers).await?.staff)
}

#[cfg(before_647)]
pub(crate) async fn shows_board(_: &App, _: &HeaderMap) -> Result<bool, AppError> {
    Ok(false)
}

/// Keeps a page out of the browser's cache and history snapshots: a
/// signed-in page (an account, its messages) shouldn't come back on the
/// back button after it's left.
fn no_store() -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, HeaderValue::from_static("no-store"))
}

/// Sets `name` on every response that hasn't set it itself.
fn header(name: HeaderName, value: &'static str) -> SetResponseHeaderLayer<HeaderValue> {
    SetResponseHeaderLayer::if_not_present(name, HeaderValue::from_static(value))
}
