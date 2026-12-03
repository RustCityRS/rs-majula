use crate::app::AppError;
use crate::theme::Theme;
use axum::response::Html;
use minijinja::{Environment, Error, ErrorKind, TemplateSource, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Every overlay, oldest first: a folder under `templates/` of the templates
/// that change from that revision on, laid over the ones before it.
pub const OVERLAYS: &[&str] = &["since_289", "since_647"];

/// The overlays this build's revision uses, oldest first.
pub const ACTIVE_OVERLAYS: &[&str] = &[
    #[cfg(since_289)]
    "since_289",
    #[cfg(since_647)]
    "since_647",
];

/// The site's minijinja templates, loaded from disk.
///
/// - `layout/`: shared partials (header, footer, boxes)
/// - `pages/`: pages served straight from their URL (`/faq/billing` ->
///   `pages/faq/billing.html`)
/// - `views/`: pages rendered by a handler with data
/// - an [`OVERLAYS`] folder: the same tree, holding only the templates that
///   revision changes or adds; a name is looked up in the newest active
///   overlay first
///
/// Debug builds pick up template edits without a restart.
pub struct Templates {
    env: Environment<'static>,
}

impl Templates {
    /// `site_url` is the site's base URL, for the links a page gives of
    /// itself to other sites (its preview's image).
    pub fn new(dir: PathBuf, https: bool, site_url: &str, theme: Theme) -> Self {
        Self::with_overlays(dir, ACTIVE_OVERLAYS, https, site_url, theme)
    }

    /// [`Templates::new`] with `overlays` (oldest first) instead of this
    /// build's.
    fn with_overlays(
        dir: PathBuf,
        overlays: &[&str],
        https: bool,
        site_url: &str,
        theme: Theme,
    ) -> Self {
        let mut env = Environment::new();
        let mut roots: Vec<PathBuf> = overlays.iter().rev().map(|o| dir.join(o)).collect();
        roots.push(dir);
        env.set_loader(move |name| load(&roots, name));
        env.set_auto_reload(cfg!(debug_assertions));
        env.add_global("https_enabled", https);
        env.add_global("site_url", site_url.to_owned());
        // The year the game (and the site it recreates) is from.
        let year = if overlays.contains(&"since_647") {
            "2011"
        } else if overlays.contains(&"since_289") {
            "2005"
        } else {
            "2004"
        };
        env.add_global("game_year", year);
        env.add_filter("commas", commas);
        // Asked at each render, so the look changes on the day without a
        // restart: `{% if christmas() %}`, `src={{ img("edge_a.jpg") }}`.
        env.add_function("christmas", move || theme.christmas());
        env.add_function("img", move |path: &str| {
            Value::from_safe_string(theme.img(path))
        });
        Self { env }
    }

    pub fn render(&self, name: &str, ctx: Value) -> Result<Html<String>, AppError> {
        Ok(Html(self.render_text(name, ctx)?))
    }

    /// [`Templates::render`] for a template that isn't a page.
    pub fn render_text(&self, name: &str, ctx: Value) -> Result<String, AppError> {
        Ok(self.env.get_template(name)?.render(ctx)?)
    }

    /// Renders `name` if it exists; `None` if there is no such template.
    pub fn render_if_exists(&self, name: &str) -> Result<Option<Html<String>>, AppError> {
        match self.env.get_template(name) {
            Ok(t) => Ok(Some(Html(t.render(())?))),
            Err(e) if e.kind() == ErrorKind::TemplateNotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

/// `name` from the first of `roots` that has it. It's up to date while that
/// file is unchanged and no root before it has gained one of the same name,
/// so debug builds pick up edits and new overlay templates alike.
fn load(roots: &[PathBuf], name: &str) -> Result<Option<TemplateSource>, Error> {
    // Names come from includes and the page router, which only builds
    // plain segments; refuse anything else, as minijinja's own loader does,
    // and an overlay's folder named as if it were a template of the base.
    let bad = |seg: &str| seg.is_empty() || seg.starts_with('.') || seg.contains('\\');
    let overlay = name
        .split('/')
        .next()
        .is_some_and(|s| OVERLAYS.contains(&s));
    if overlay || name.split('/').any(bad) {
        return Ok(None);
    }
    let paths: Vec<PathBuf> = roots.iter().map(|root| root.join(name)).collect();
    for (i, path) in paths.iter().enumerate() {
        // Stamped before reading, so a change racing the read shows as stale.
        let Some(stamp) = file_stamp(path) else {
            continue;
        };
        let source = fs::read_to_string(path).map_err(|e| {
            Error::new(ErrorKind::InvalidOperation, "could not read template").with_source(e)
        })?;
        let path = path.clone();
        let shadows = paths[..i].to_vec();
        return Ok(Some(TemplateSource::new(source).with_uptodate_check(
            move || file_stamp(&path) == Some(stamp) && shadows.iter().all(|p| !p.is_file()),
        )));
    }
    Ok(None)
}

/// When a file was last changed and its size, if it's a file.
fn file_stamp(path: &Path) -> Option<(SystemTime, u64)> {
    let meta = fs::metadata(path).ok().filter(|m| m.is_file())?;
    Some((meta.modified().ok()?, meta.len()))
}

/// `1234567|commas` -> `1,234,567`.
fn commas(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if n < 0 {
        out.push('-');
    }
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn commas_group_thousands() {
        assert_eq!(commas(0), "0");
        assert_eq!(commas(999), "999");
        assert_eq!(commas(1000), "1,000");
        assert_eq!(commas(13_034_431), "13,034,431");
        assert_eq!(commas(-1234), "-1,234");
    }

    /// Every template under `dir`, as loader names (`pages/faq/billing.html`),
    /// leaving out the overlay folders.
    fn template_names(root: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if dir == root && OVERLAYS.iter().any(|o| path.ends_with(o)) {
                    continue;
                }
                template_names(root, &path, out);
            } else if path.extension().is_some_and(|e| e == "html") {
                let name = path.strip_prefix(root).unwrap().to_string_lossy();
                out.push(name.replace('\\', "/"));
            }
        }
    }

    /// Pages are served with no context, so each must render as-is: this
    /// catches syntax errors, missing includes and filters misapplied to
    /// undefined values. Views and partials need a handler's data, so they
    /// are only compiled. Checked for the base site and for each revision's
    /// stack of overlays, whichever revision this is built for, plain and
    /// at Christmas.
    #[test]
    fn every_template_compiles_and_every_page_renders() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        let mut failures = Vec::new();
        let sites = (0..=OVERLAYS.len()).flat_map(|n| [(n, Theme::Plain), (n, Theme::Christmas)]);
        for (active, theme) in sites {
            let overlays = &OVERLAYS[..active];
            let templates = Templates::with_overlays(
                root.clone(),
                overlays,
                false,
                "http://localhost:8000",
                theme,
            );
            let mut names = Vec::new();
            template_names(&root, &root, &mut names);
            for overlay in overlays {
                let dir = root.join(overlay);
                template_names(&dir, &dir, &mut names);
            }
            names.sort();
            names.dedup();
            assert!(names.iter().any(|n| n == "pages/index.html"));

            let site = format!("{} {theme:?}", overlays.last().copied().unwrap_or("base"));
            failures.extend(names.iter().filter_map(|name| {
                let template = match templates.env.get_template(name) {
                    Ok(t) => t,
                    Err(e) => return Some(format!("{site}: {name}: {e:#}")),
                };
                if !name.starts_with("pages/") {
                    return None;
                }
                template
                    .render(())
                    .err()
                    .map(|e| format!("{site}: {name}: {e:#}"))
            }));
        }
        assert!(
            failures.is_empty(),
            "{}",
            failures.join(
                "
"
            )
        );
    }

    /// The 2011 title page and news pages render with what their handlers
    /// give them, dates written as 2011 wrote them.
    #[test]
    fn news_renders_as_in_2011() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        let templates = Templates::with_overlays(
            root,
            &["since_289", "since_647"],
            false,
            "http://localhost:8000",
            Theme::Plain,
        );
        let categories = Value::from(minijinja::value::Serde(serde_json::json!([
            {"id": 1, "name": "Game Updates", "style": "red"},
            {"id": 5, "name": "Community", "style": "green"},
        ])));
        let news = Value::from(minijinja::value::Serde(serde_json::json!([
            {"id": 3, "title": "Wolves <b>return</b>", "category_name": "Game Updates",
             "category_style": "red", "short_date": "7-Jan-2011",
             "excerpt": "The wolves are back.", "image": "/news/media/ab.png"},
            {"id": 2, "title": "Hello", "category_name": "Community",
             "category_style": "green", "short_date": "25-Dec-2010",
             "excerpt": "", "image": null},
        ])));
        let render = |name: &str, ctx: Value| {
            let template = templates.env.get_template(name).unwrap();
            template
                .render(ctx)
                .unwrap_or_else(|e| panic!("{name}: {e:#}"))
        };

        let title = render(
            "views/title.html",
            minijinja::context! { news => news.clone(), player_count => 1234 },
        );
        assert!(title.contains("Posted 07-Jan-2011"), "{title}");
        assert!(title.contains("Wolves &lt;b&gt;return&lt;&#x2f;b&gt;"));
        // minijinja writes `/` in a value as `&#x2f;`.
        assert!(
            title.contains("<img class=\"newsImage\" src=\"&#x2f;news&#x2f;media&#x2f;ab.png\"")
        );
        assert!(title.contains("&#x2f;img&#x2f;news&#x2f;icons&#x2f;speech-1.jpg"));
        assert!(title.contains("Jan\n                <br>7\n"), "{title}");
        assert!(title.contains("1,234 people currently online"));
        assert!(!title.contains("m=forum"));

        let list = render(
            "views/news/index.html",
            minijinja::context! {
                heading => "Latest News", page => 2, category_id => (),
                categories => categories.clone(), news => news.clone(),
                prev_href => "/news", next_href => (),
            },
        );
        assert!(list.contains("25-Dec-2010"));
        assert!(list.contains("href=\"/news?cat=5\""));
        assert!(list.contains("mini_game_updates.gif"));
        assert!(list.contains("Page 2"));
        assert!(list.contains("<a href=\"&#x2f;news\"><img class=\"arrowBack\""));

        let post = render(
            "views/news/post.html",
            minijinja::context! {
                post => Value::from(minijinja::value::Serde(serde_json::json!({
                    "id": 3, "category_id": 1, "category_name": "Game Updates",
                    "title": "Wolves", "content": "<p>Hi <b>there</b></p>",
                    "long_date": "7th January 2011", "short_date": "7-Jan-2011",
                    "prev_id": null, "next_id": 4,
                }))),
                excerpt => "Hi there", image => (), heading => "Latest Game Updates News",
                prev_href => (), next_href => "/news/4", categories => categories,
            },
        );
        assert!(post.contains("<b>07-Jan-2011 - </b>"));
        assert!(post.contains("<p>Hi <b>there</b></p>"));
        assert!(post.contains("href=\"&#x2f;news&#x2f;4\""));
    }

    /// The 2011 Secure Login page keeps the module, SSL flag and page it was
    /// opened for, and shows a failed login's message; the menu ends with
    /// "Log In", or "Log Out" on a page that knows who is logged in.
    #[test]
    fn weblogin_renders_as_in_2011() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        let templates = Templates::with_overlays(
            root,
            &["since_289", "since_647"],
            false,
            "http://localhost:8000",
            Theme::Plain,
        );
        let render = |name: &str, ctx: Value| {
            let template = templates.env.get_template(name).unwrap();
            template
                .render(ctx)
                .unwrap_or_else(|e| panic!("{name}: {e:#}"))
        };
        let form = render(
            "views/weblogin/loginform.html",
            minijinja::context! {
                module => "forum", ssl => "0", dest => "login.ws",
                message => "The information you entered is incorrect.",
            },
        );
        assert!(
            form.contains("<h1 class=\"plaque\"> Secure Login </h1>"),
            "{form}"
        );
        assert!(form.contains("action=\"/secure/m=weblogin/login.ws\" method=\"post\""));
        assert!(form.contains("<input type=\"hidden\" name=\"mod\" value=\"forum\"/>"));
        assert!(form.contains("<input type=\"hidden\" name=\"dest\" value=\"login.ws\"/>"));
        assert!(
            form.contains("<div id=\"message\">The information you entered is incorrect.</div>")
        );
        assert!(form.contains("@import url(/css/weblogin-9.css)"));
        assert!(form.contains("<body id=\"navlogin\""));
        assert!(form.contains(">Log In</span>"));
        assert!(!form.contains(">Log Out</span>"));

        let quiet = render(
            "views/weblogin/loginform.html",
            minijinja::context! { module => "www", ssl => "0", dest => "index.ws", message => () },
        );
        assert!(quiet.contains("<div id=\"message\"></div>"));

        let logged_in = render(
            "views/news/index.html",
            minijinja::context! {
                heading => "Latest News", page => 1, category_id => (),
                categories => Vec::<Value>::new(), news => Vec::<Value>::new(),
                prev_href => (), next_href => (), user => "Tyler",
            },
        );
        assert!(
            logged_in.contains("href=\"/secure/m=weblogin/logout.ws\""),
            "{logged_in}"
        );
        assert!(logged_in.contains(">Log Out</span>"));
    }

    /// The May 2011 hiscores: a table page keeps 2011's markup and classes,
    /// carries its stylesheet unescaped, marks the picked row and pages as
    /// 2011 did; the personal page writes "Not Ranked" for a table the player
    /// isn't on.
    #[test]
    fn hiscores_render_as_in_may_2011() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        let templates = Templates::with_overlays(
            root,
            &["since_289", "since_647"],
            false,
            "http://localhost:8000",
            Theme::Plain,
        );
        let render = |name: &str, ctx: Value| {
            let template = templates.env.get_template(name).unwrap();
            template
                .render(ctx)
                .unwrap_or_else(|e| panic!("{name}: {e:#}"))
        };
        let tables = Value::from(minijinja::value::Serde(serde_json::json!([
            {"name": "Overall", "icon": "skill_icon_overall1"},
            {"name": "Attack", "icon": "skill_icon_attack1"},
        ])));
        let rows = Value::from(minijinja::value::Serde(serde_json::json!([
            {"rank": "1", "name": "Telmo\u{a0}Marques", "link": "Telmo+Marques",
             "level": "2,496", "xp": "2,612,343,308", "selected": false},
            {"rank": "23", "name": "Second", "link": "Second",
             "level": "99", "xp": "13,034,431", "selected": true},
        ])));
        let table = render(
            "views/hiscores2011/overall.html",
            minijinja::context! {
                activities => false, category_type => 0, table => 1, tables,
                current => Value::from(minijinja::value::Serde(
                    serde_json::json!({"name": "Attack", "icon": "skill_icon_attack1"}))),
                rows, page => 2, pages => 3, friends => false,
                navi_suffix => "&rank=22", placeholder => "No player found", user => (),
            },
        );
        assert!(
            table.contains("<h3 class=\"PageHeading \">RuneScape Hiscores</h3>"),
            "{table}"
        );
        assert!(table.contains("<h4 class=\"PageHeading \">Attack</h4>"));
        assert!(table.contains("url(/img/clan/hiscores/rankings/columnSpacer_bg.png)"));
        assert!(table.contains("$(this).parents('form').find('.submit').click();"));
        assert!(table.contains("<span>Telmo\u{a0}Marques</span>"));
        assert!(table.contains("compare.ws?user1=Telmo+Marques\" class=\"tableRow\">"));
        assert!(table.contains("class=\"tableRow tableRowSelected\""));
        assert!(table.contains("placeholder=\"No player found\""));
        assert!(table.contains("class=\"first\""));
        assert!(table.contains("class=\"last\""));
        assert!(table.contains("<span class=\"numpages\">of 3</span>"));
        assert!(
            table.contains("class=\"BoxNaviCategory BoxNaviCategoryLast BoxNaviCategorySelected\"")
        );
        assert!(table.contains("class=\"BoxNaviCategory Cat0 \""));
        assert!(table.contains("table=0&amp;category_type=0&amp;rank=22\""));
        assert!(table.contains(">Log In</span>"));

        let standing =
            |rank: &str| serde_json::json!({"rank": rank, "level": "99", "xp": "13,034,431"});
        let personal = render(
            "views/hiscores2011/compare.html",
            minijinja::context! {
                name1 => "5th Density", link1 => "5th+Density", name2 => (), link2 => (),
                missing2 => false,
                skills => Value::from(minijinja::value::Serde(serde_json::json!([
                    {"table": 0, "name": "Overall", "icon": "skill_icon_overall1",
                     "left": standing("245,378"), "right": null},
                    {"table": 1, "name": "Attack", "icon": "skill_icon_attack1",
                     "left": null, "right": null},
                ]))),
                activities => Value::from(minijinja::value::Serde(serde_json::json!([
                    {"table": 0, "name": "Duel Tournament", "icon": "game_icon_dueltournament1",
                     "left": null, "right": null},
                ]))),
                user => "Tyler",
            },
        );
        assert!(
            personal.contains("<span class=\"Olde\">5th Density</span>"),
            "{personal}"
        );
        assert!(personal.contains(
            "href=\"/services/m=hiscore/overall.ws?table=0&amp;user=5th+Density&amp;category_type=0\""
        ));
        assert!(personal.contains("<span>245,378</span>"));
        assert_eq!(personal.matches("<span>Not Ranked</span>").count(), 2);
        assert!(personal.contains("placeholder=\"No name given\""));
        assert!(personal.contains(">Log Out</span>"));
    }

    /// The 2011 email registration pages: the Email Help page's frame, the
    /// lobby's words for each status, and the sign-up's email rows at 647.
    #[test]
    fn email_pages_render_as_in_2011() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        let templates = Templates::with_overlays(
            root,
            &["since_289", "since_647"],
            false,
            "https://runescape.example",
            Theme::Plain,
        );
        let render = |name: &str, ctx: Value| {
            let template = templates.env.get_template(name).unwrap();
            template
                .render(ctx)
                .unwrap_or_else(|e| panic!("{name}: {e:#}"))
        };
        let reg = |status: i16, email: Option<&str>, pending: Option<&str>, waiting: bool| {
            minijinja::context! {
                status, email, pending, registered => status == 3, waiting,
            }
        };
        let set = render(
            "views/email_register/set_address.html",
            minijinja::context! {
                user => "Zezima", reg => reg(0, None, None, false), message => (),
                error => "Please ensure both Email addresses match.", code_hours => 48,
            },
        );
        assert!(
            set.contains("<h1 class=\"plaque\"> Email Registration </h1>"),
            "{set}"
        );
        assert!(set.contains("You do not currently have an email address registered."));
        assert!(set.contains("<p class=\"error\">Please ensure both Email addresses match.</p>"));
        assert!(set.contains("action=\"/secure/m=email-register/set_address.ws\""));
        assert!(set.contains("name=\"email2\""));
        assert!(set.contains("/img/main/account_management/icon_register2.gif"));
        assert!(set.contains(">Log Out</span>"));

        // enter_code.ws is the plain "Jagex Ltd." page, open to anyone.
        let code = render(
            "views/email_register/enter_code.html",
            minijinja::context! { address => "z@example.com", message => (), error => "Wrong." },
        );
        assert!(code.contains("<title>Jagex Ltd.</title>"), "{code}");
        assert!(code.contains("@import url(\"/css/jagex/global-43.css\");"));
        assert!(code.contains("<body id='register_address'>"));
        assert!(code.contains("Email Verification"));
        assert!(code.contains("<form action=\"./submit_code.ws\" method=\"post\""));
        assert!(code.contains("value=\"z@example.com\" size=\"40\" name=\"address\""));
        assert!(code.contains("value=\"\" size=\"40\" name=\"code\""));
        assert!(code.contains("<span class=\"err_msg\">Wrong.</span>"));
        assert!(code.contains("href=\"./resend_codes.ws?type=address\""));
        assert!(!code.contains("runescape.com"), "links stay on this site");
        let done = render(
            "views/email_register/submit_code.html",
            minijinja::context! { address => "z@example.com", message => "Thank you.", error => () },
        );
        assert!(
            done.contains("<span class=\"address\">z@example.com</span>"),
            "{done}"
        );
        let resent = render(
            "views/email_register/resend_codes.html",
            minijinja::context! { address => (), message => "None waiting.", error => () },
        );
        assert!(resent.contains("None waiting.") && resent.contains("./set_address.ws"));

        let settings = render(
            "views/email_register/change_settings.html",
            minijinja::context! {
                user => "Zezima", reg => reg(3, Some("z@example.com"), None, false),
                message => (), error => (), code_hours => 48,
            },
        );
        assert!(
            settings.contains("Your email address is now registered."),
            "{settings}"
        );
        assert!(settings.contains("The address we use to contact you is <b>z@example.com</b>."));
        let gone = render(
            "views/email_register/change_settings.html",
            minijinja::context! {
                user => "Zezima", reg => reg(4, None, None, false),
                message => (), error => (), code_hours => 48,
            },
        );
        assert!(gone.contains("Your account no longer has a registered email address."));

        let mail = render(
            "views/email_register/code_email.txt",
            minijinja::context! {
                name => "Zezima", address => "z@example.com", code => "ABCD-EFGH-JKLM",
                expires => "3 December 2026 at 14:05 UTC",
            },
        );
        assert!(mail.contains("Hello Zezima,"), "{mail}");
        assert!(mail.contains("this email address, z@example.com,"));
        assert!(mail.contains("\nABCD-EFGH-JKLM\n"));
        assert!(mail.contains(
            "https://runescape.example/secure/m=email-register/enter_code.ws before 3 December 2026 at 14:05 UTC."
        ));

        let signup = render(
            "views/create/password.html",
            minijinja::context! {
                username => "Zezima", error => (), turnstile => (), ask_email => true,
                email => "z@example.com",
            },
        );
        assert!(
            signup.contains("name=\"email\" value=\"z@example.com\""),
            "{signup}"
        );
        assert!(signup.contains("name=\"email2\" value=\"\""));
        let old = render(
            "views/create/password.html",
            minijinja::context! { username => "Zezima", error => (), turnstile => (), ask_email => false },
        );
        assert!(!old.contains("name=\"email\""));
        let finish = render(
            "views/create/finish.html",
            minijinja::context! { email => "z@example.com", email_sent => true },
        );
        assert!(
            finish.contains("We have sent a code to z@example.com."),
            "{finish}"
        );
    }

    /// The 2011 recovery questions pages: the lobby's words for each state,
    /// the form's labels and button, and the cancel page.
    #[test]
    fn recovery_questions_pages_render_as_in_2011() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        let templates = Templates::with_overlays(
            root,
            &["since_289", "since_647"],
            false,
            "https://runescape.example",
            Theme::Plain,
        );
        let render = |name: &str, ctx: Value| {
            let template = templates.env.get_template(name).unwrap();
            template
                .render(ctx)
                .unwrap_or_else(|e| panic!("{name}: {e:#}"))
        };
        let state = |set_on: Option<&str>, pending_on: Option<&str>| {
            minijinja::context! { set_on, pending_on }
        };
        let set = |state: Value, typed: Value, error: Option<&str>| {
            render(
                "views/recovery_questions/add_recoveries.html",
                minijinja::context! {
                    user => "Zezima", state, questions => 5, days => 14, max_chars => 100,
                    typed, message => (), error,
                },
            )
        };
        let fresh = set(state(None, None), Value::from(()), None);
        assert!(
            fresh.contains("<h1 class=\"plaque\"> Set Recovery Questions </h1>"),
            "{fresh}"
        );
        assert!(fresh.contains("You do not have any recovery questions set."));
        assert!(fresh.contains("action=\"/secure/m=recovery_questions/add_recoveries.ws\""));
        assert!(fresh.contains("value=\"Submit Questions &amp; Answers\""));
        for n in 1..=5 {
            assert!(fresh.contains(&format!("name=\"q{n}\"")), "{fresh}");
            assert!(fresh.contains(&format!("name=\"a{n}\" ")));
        }
        assert!(fresh.contains("name=\"password\""));
        assert!(!fresh.contains("become active after"));
        assert!(fresh.contains(">Log Out</span>"));

        // After a mistake the questions stay filled in, the answers never.
        let again = set(
            state(Some("3 December 2026"), None),
            Value::from(minijinja::value::Serde(serde_json::json!({
                "questions": ["First pet?", "", "", "", ""]
            }))),
            Some("You cannot set the same answer for all of the questions."),
        );
        assert!(again.contains("Recovery questions last set: 3 December 2026."));
        assert!(again.contains("name=\"q1\" size=\"50\" maxlength=\"100\" value=\"First pet?\""));
        assert!(again.contains("<p class=\"error\">You cannot set the same answer"));
        assert!(again.contains("become active after 14 days"));
        assert!(!again.contains("name=\"a1\" size=\"30\" maxlength=\"100\" value"));

        let cancel = |state: Value, message: Option<&str>, error: Option<&str>| {
            render(
                "views/recovery_questions/cancel_recoveries.html",
                minijinja::context! {
                    user => "Zezima", state, days => 14, message, error, typed => (),
                },
            )
        };
        let waiting = cancel(
            state(Some("1 November 2026"), Some("17 December 2026")),
            None,
            None,
        );
        assert!(
            waiting.contains("Your new recovery questions will become active on 17 December 2026. If you didn't request this, cancel it and change your password immediately."),
            "{waiting}"
        );
        assert!(waiting.contains("within 14 days (and then change your password)"));
        assert!(waiting.contains("value=\"Cancel Questions\""));
        let none = cancel(
            state(Some("1 November 2026"), None),
            None,
            Some("You have no pending recovery questions to cancel."),
        );
        assert!(!none.contains("value=\"Cancel Questions\""), "{none}");
        assert!(none.contains("Set Recovery Questions</a>"));
    }

    /// An overlay replaces the base template of the same name, and only for
    /// the revisions it's active in.
    #[test]
    fn overlays_win_over_the_base() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates");
        for overlay in OVERLAYS {
            let mut names = Vec::new();
            let dir = root.join(overlay);
            template_names(&dir, &dir, &mut names);
            let with = Templates::with_overlays(root.clone(), &[overlay], false, "", Theme::Plain);
            for name in names {
                let source = fs::read_to_string(dir.join(&name)).unwrap();
                assert_eq!(
                    with.env.get_template(&name).unwrap().source(),
                    source,
                    "{overlay}/{name}"
                );
            }
        }
        let base = Templates::with_overlays(root.clone(), &[], false, "", Theme::Plain);
        assert!(base.env.get_template("since_289/pages/index.html").is_err());
        assert!(base.env.get_template("since_647/views/title.html").is_err());
        assert!(base.env.get_template("../Cargo.toml").is_err());
    }
}
