//! The 2011 site's Secure Login (`secure.runescape.com/m=weblogin/`) and
//! `www.runescape.com/redirect.ws`, which sent a menu link on to the module
//! that served it. The archived site keeps each 2011 host's pages under a
//! folder of its own (`/services/`, `/secure/`), so this site does too.

use super::sign_in::{SignIn, WRONG, sign_in};
use crate::app::{App, AppError};
use crate::routes::pages::not_found;
use crate::session;
use axum::Form;
use axum::extract::{ConnectInfo, Query, RawQuery, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use minijinja::context;
use serde::Deserialize;
use std::net::SocketAddr;
use std::sync::Arc;
use tracing::info;

/// What the 2011 applet said when a login's details were wrong (loginapplet
/// jar, 2010-11-10 build, used through May 2011); no capture of the web
/// form's own message exists.
const INCORRECT: &str =
    "The information you entered is incorrect. Please try again or contact password support.";

/// Where `mod` and `dest` point, as `/m=<mod>/<dest>` on the host that served
/// that module in 2011 (the site's menu links and `redirect.ws`'s 302s), and
/// `www` pages at the archived site's own path. `None` for a module 2011 had
/// no page for here, or a `dest` that isn't a plain page name.
pub fn module_url(module: &str, dest: &str) -> Option<String> {
    if !is_page(dest) {
        return None;
    }
    let host = match module {
        "www" => return Some(www_url(dest)),
        "forum" | "hiscore" | "adventurers-log" | "bugtracker_v4" | "questhelp" | "itemdb_rs"
        | "clan-hiscores" => "services",
        "weblogin" | "accountappeal" | "offence-appeal" | "recovery_questions"
        | "password_history" | "ticketing" | "billing_core" | "displaynames" | "email-register"
        | "sn-integration" => "secure",
        _ => return None,
    };
    Some(format!("/{host}/m={module}/{dest}"))
}

/// A `www` page: the archived site saved `title.ws` as `title.html`, and
/// `index.ws` is its front page. The login applet's pages are this site's
/// own, so they keep `.ws`.
fn www_url(dest: &str) -> String {
    let (page, query) = dest
        .split_once('?')
        .map_or((dest, None), |(p, q)| (p, Some(q)));
    if page == "index.ws" && query.is_none() {
        return "/".to_owned();
    }
    if page.starts_with("loginapplet/") || query.is_some() {
        return format!("/{dest}");
    }
    match page.strip_suffix(".ws") {
        Some(stem) => format!("/{stem}.html"),
        None => format!("/{page}"),
    }
}

/// A page name and query as 2011 put them in `dest`: no scheme, host or
/// `..`, so a link can only lead to this site's own pages.
fn is_page(dest: &str) -> bool {
    !dest.is_empty()
        && !dest.starts_with('/')
        && !dest.contains("//")
        && !dest.contains("..")
        && !dest.contains(':')
        && !dest.contains('\\')
        && dest
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-./?&=,%+;".contains(&b))
}

#[derive(Deserialize)]
pub struct FormQuery {
    #[serde(rename = "mod")]
    module: Option<String>,
    ssl: Option<String>,
    dest: Option<String>,
}

/// Where a login goes on to, as the login form's hidden fields carry it.
struct Next {
    module: String,
    ssl: String,
    dest: String,
}

impl Next {
    /// The menu's own "Log In" link: `mod=www&ssl=0&dest=index.ws`.
    fn new(module: Option<String>, ssl: Option<String>, dest: Option<String>) -> Self {
        let module = module
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| "www".to_owned());
        let dest = dest
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| "index.ws".to_owned());
        let ssl = if ssl.as_deref() == Some("1") {
            "1"
        } else {
            "0"
        };
        Self {
            module,
            ssl: ssl.to_owned(),
            dest,
        }
    }

    fn url(&self) -> String {
        module_url(&self.module, &self.dest).unwrap_or_else(|| "/".to_owned())
    }
}

/// `loginform.ws`: the Secure Login page. As in 2011 it ends any login the
/// browser had before showing the form.
pub async fn form(
    State(app): State<Arc<App>>,
    Query(q): Query<FormQuery>,
) -> Result<Response, AppError> {
    let next = Next::new(q.module, q.ssl, q.dest);
    let page = render(&app, &next, None)?;
    Ok(([(header::SET_COOKIE, session::clear_cookie(&app))], page).into_response())
}

#[derive(Deserialize)]
pub struct LoginForm {
    #[serde(flatten)]
    sign_in: SignIn,
    rem: Option<String>,
    #[serde(rename = "mod")]
    module: Option<String>,
    ssl: Option<String>,
    dest: Option<String>,
}

/// `login.ws`: checks the username and password, then goes on to the page
/// the form was for, logged in.
pub async fn login(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Form(form): Form<LoginForm>,
) -> Result<Response, AppError> {
    let next = Next::new(form.module, form.ssl, form.dest);
    let ip = app.client_ip(&headers, peer);
    let login = match sign_in(&app, &form.sign_in, ip).await? {
        Ok((_, login)) => login,
        Err(error) => {
            let message = if error == WRONG { INCORRECT } else { error };
            return Ok(render(&app, &next, Some(message))?.into_response());
        }
    };
    info!("{} logged in to the website", login.display_name);
    let remember = form.rem.as_deref() == Some("1");
    let mut response = see_other(&next.url());
    response.headers_mut().insert(
        header::SET_COOKIE,
        session::set_cookie(&app, &login, remember),
    );
    Ok(response)
}

/// A GET of `login.ws` was 2011's "page not found".
pub async fn login_get() -> Response {
    not_found()
}

/// `logout.ws`: ends the login and goes back to the front page.
pub async fn logout(State(app): State<Arc<App>>) -> Response {
    let mut response = see_other("/");
    response
        .headers_mut()
        .insert(header::SET_COOKIE, session::clear_cookie(&app));
    response
}

/// `redirect.ws?mod=X&dest=Y`: a 302 to module X's page Y. `dest` runs to
/// the end of the query, as in 2011's own menu links, whose `dest` holds a
/// query of its own (`dest=loginapplet/loginapplet.ws?mod=accountappeal&dest=lockchoice.ws`).
pub async fn redirect(RawQuery(query): RawQuery) -> Response {
    let query = query.unwrap_or_default();
    let (head, dest) = match query.split_once("&dest=") {
        Some((head, dest)) => (head, dest),
        None => match query.strip_prefix("dest=") {
            Some(dest) => ("", dest),
            None => (query.as_str(), ""),
        },
    };
    let module = head
        .split('&')
        .find_map(|pair| pair.strip_prefix("mod="))
        .unwrap_or("www");
    match module_url(module, dest) {
        Some(url) => found(&url),
        None => not_found(),
    }
}

fn render(app: &App, next: &Next, message: Option<&str>) -> Result<Response, AppError> {
    Ok(app
        .templates
        .render(
            "views/weblogin/loginform.html",
            context! {
                module => &next.module,
                ssl => &next.ssl,
                dest => &next.dest,
                message,
            },
        )?
        .into_response())
}

/// A 302, as 2011's redirects were.
fn found(url: &str) -> Response {
    redirect_with(StatusCode::FOUND, url)
}

/// A 303, so the browser fetches the next page with a GET after a POST.
fn see_other(url: &str) -> Response {
    redirect_with(StatusCode::SEE_OTHER, url)
}

fn redirect_with(status: StatusCode, url: &str) -> Response {
    let mut response = status.into_response();
    response.headers_mut().insert(
        header::LOCATION,
        HeaderValue::from_str(url).expect("module_url only builds plain URLs"),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modules_go_to_the_host_that_served_them_in_2011() {
        assert_eq!(
            module_url("forum", "login.ws").as_deref(),
            Some("/services/m=forum/login.ws")
        );
        assert_eq!(
            module_url("adventurers-log", "display_player_profile.ws").as_deref(),
            Some("/services/m=adventurers-log/display_player_profile.ws")
        );
        assert_eq!(
            module_url("offence-appeal", "index.ws").as_deref(),
            Some("/secure/m=offence-appeal/index.ws")
        );
        assert_eq!(
            module_url("accountappeal", "trackinginput.ws").as_deref(),
            Some("/secure/m=accountappeal/trackinginput.ws")
        );
        assert_eq!(module_url("nonsense", "index.ws"), None);
    }

    #[test]
    fn www_pages_are_the_archived_sites_own() {
        assert_eq!(module_url("www", "index.ws").as_deref(), Some("/"));
        assert_eq!(
            module_url("www", "title.ws").as_deref(),
            Some("/title.html")
        );
        assert_eq!(
            module_url(
                "www",
                "loginapplet/loginapplet.ws?mod=accountappeal&dest=lockchoice.ws"
            )
            .as_deref(),
            Some("/loginapplet/loginapplet.ws?mod=accountappeal&dest=lockchoice.ws")
        );
    }

    #[test]
    fn dest_cant_lead_off_the_site() {
        for dest in [
            "",
            "/index.ws",
            "//evil.example/x",
            "http://evil.example/",
            "../secret",
            "a\\b",
            "a b",
            "x\"y",
        ] {
            assert_eq!(module_url("forum", dest), None, "{dest:?}");
            assert_eq!(module_url("www", dest), None, "{dest:?}");
        }
    }

    #[tokio::test]
    async fn the_login_forms_post_reaches_sign_in() {
        use axum::extract::FromRequest;
        let body = "username=qa647c&password=Pass%20word1&rem=1&mod=hiscore&ssl=0&dest=hiscorefriends_all.ws";
        let request = axum::http::Request::post("/secure/m=weblogin/login.ws")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(axum::body::Body::from(body))
            .unwrap();
        let Form(form) = Form::<LoginForm>::from_request(request, &()).await.unwrap();
        assert_eq!(form.sign_in.username, "qa647c");
        assert_eq!(form.sign_in.password, "Pass word1");
        assert_eq!(form.rem.as_deref(), Some("1"));
        assert_eq!(form.module.as_deref(), Some("hiscore"));
        assert_eq!(form.dest.as_deref(), Some("hiscorefriends_all.ws"));
    }

    #[tokio::test]
    async fn redirect_ws_keeps_a_dest_with_its_own_query() {
        let to = |q: &str| {
            let q = q.to_owned();
            async move {
                let r = redirect(RawQuery(Some(q))).await;
                (
                    r.status(),
                    r.headers()
                        .get(header::LOCATION)
                        .map(|v| v.to_str().unwrap().to_owned()),
                )
            }
        };
        assert_eq!(
            to("mod=www&dest=loginapplet/loginapplet.ws?mod=accountappeal&dest=passwordchoice.ws")
                .await,
            (
                StatusCode::FOUND,
                Some(
                    "/loginapplet/loginapplet.ws?mod=accountappeal&dest=passwordchoice.ws"
                        .to_owned()
                )
            )
        );
        assert_eq!(
            to("mod=offence-appeal&dest=index.ws").await,
            (
                StatusCode::FOUND,
                Some("/secure/m=offence-appeal/index.ws".to_owned())
            )
        );
        assert_eq!(to("mod=offence-appeal").await.0, StatusCode::NOT_FOUND);
        assert_eq!(to("mod=evil&dest=x.ws").await.0, StatusCode::NOT_FOUND);
    }
}
