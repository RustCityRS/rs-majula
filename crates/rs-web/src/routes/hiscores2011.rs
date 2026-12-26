//! The May 2011 Hiscores, `services.runescape.com/m=hiscore/`, rebuilt as
//! runescape.com showed them from 12 April 2011 (the "clan hiscores" look):
//! `hiscores.ws` and `overall.ws` (a table, 22 rows a page), `compare.ws` (a
//! player's ranks, or two players side by side) and the friends table.
//!
//! The skill tables are the game's own (rs-db ranks them by 2011's rules:
//! level 30 or more, staff and banned players left off). The activity tables
//! (Duel Tournament, Castle Wars and so on) are listed as in 2011, but no
//! minigame here records a score for them yet, so they are empty.

use crate::app::{App, AppError};
use crate::session;
use axum::Form;
use axum::extract::{Query, RawQuery, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use minijinja::context;
use minijinja::value::Serde;
use rs_db::{HISCORE_CATEGORIES, HiscoreEntry, PlayerHiscores, validate_name};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Rows on a table page (wiki "Hiscores" revid 537137: "the top 22 ranked
/// players"; every May 2011 capture).
pub const ROWS: i64 = 22;

/// A hiscore table as the site lists it.
#[derive(Clone, Copy, Serialize)]
pub struct Table {
    pub name: &'static str,
    /// Its icon's file name under `/img/hiscores2010/icons/`.
    pub icon: &'static str,
}

const fn t(name: &'static str, icon: &'static str) -> Table {
    Table { name, icon }
}

/// The skill tables (`category_type=0`) by number, as May 2011 named them.
/// Table N is rs-db's hiscore category N.
pub const SKILLS: [Table; 26] = [
    t("Overall", "skill_icon_overall1"),
    t("Attack", "skill_icon_attack1"),
    t("Defence", "skill_icon_defence1"),
    t("Strength", "skill_icon_strength1"),
    t("Constitution", "skill_icon_hitpoints1"),
    t("Ranged", "skill_icon_ranged1"),
    t("Prayer", "skill_icon_prayer1"),
    t("Magic", "skill_icon_magic1"),
    t("Cooking", "skill_icon_cooking1"),
    t("Woodcutting", "skill_icon_woodcutting1"),
    t("Fletching", "skill_icon_fletching1"),
    t("Fishing", "skill_icon_fishing1"),
    t("Firemaking", "skill_icon_firemaking1"),
    t("Crafting", "skill_icon_crafting1"),
    t("Smithing", "skill_icon_smithing1"),
    t("Mining", "skill_icon_mining1"),
    t("Herblore", "skill_icon_herblore1"),
    t("Agility", "skill_icon_agility1"),
    t("Thieving", "skill_icon_thieving1"),
    t("Slayer", "skill_icon_slayer1"),
    t("Farming", "skill_icon_farming1"),
    t("Runecrafting", "skill_icon_runecraft1"),
    t("Hunter", "skill_icon_hunter1"),
    t("Construction", "skill_icon_construction1"),
    t("Summoning", "skill_icon_summoning1"),
    t("Dungeoneering", "skill_icon_dungeoneering1"),
];

/// The activity tables (`category_type=1`) by number, as May 2011 named them.
pub const ACTIVITIES: [Table; 11] = [
    t("Duel Tournament", "game_icon_dueltournament1"),
    t("Bounty Hunters", "game_icon_bountyhunters1"),
    t("Bounty Hunter Rogues", "game_icon_bountyhunterrogues1"),
    t("Fist of Guthix", "game_icon_fistofguthix1"),
    t("Mobilising Armies", "game_icon_mobilisingarmies1"),
    t("B.A Attackers", "game_icon_baattackers1"),
    t("B.A Defenders", "game_icon_badefenders1"),
    t("B.A Collectors", "game_icon_bacollectors1"),
    t("B.A Healers", "game_icon_bahealers1"),
    t("Castle Wars Games", "game_icon_castlewarsgames1"),
    t("Conquest", "game_icon_conquest1"),
];

/// Every parameter `overall.ws` took in May 2011, from its links and its two
/// search forms (which POST some of them).
#[derive(Default, Deserialize)]
pub struct OverallParams {
    table: Option<String>,
    category_type: Option<String>,
    page: Option<String>,
    rank: Option<String>,
    user: Option<String>,
    errorcode: Option<String>,
}

impl OverallParams {
    /// These, with any `other` gives filled in over them (a form's fields
    /// over its action's query).
    fn or(self, other: Self) -> Self {
        Self {
            table: other.table.or(self.table),
            category_type: other.category_type.or(self.category_type),
            page: other.page.or(self.page),
            rank: other.rank.or(self.rank),
            user: other.user.or(self.user),
            errorcode: other.errorcode.or(self.errorcode),
        }
    }
}

/// A row as a table page shows it.
#[derive(Serialize)]
struct Row {
    rank: String,
    name: String,
    /// The name for a `compare.ws?user1=` link.
    link: String,
    level: String,
    xp: String,
    selected: bool,
}

/// `hiscores.ws`: the same as `overall.ws` with nothing chosen.
pub async fn front(State(app): State<Arc<App>>, headers: HeaderMap) -> Result<Response, AppError> {
    overall(&app, &headers, OverallParams::default(), false).await
}

pub async fn overall_get(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(q): Query<OverallParams>,
) -> Result<Response, AppError> {
    overall(&app, &headers, q, false).await
}

/// The rank search and page box POST to `overall.ws`.
pub async fn overall_post(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(q): Query<OverallParams>,
    Form(form): Form<OverallParams>,
) -> Result<Response, AppError> {
    overall(&app, &headers, q.or(form), false).await
}

/// A table page. With `rank` or `user` it is the page of 22 holding that
/// rank or player, the row marked; `errorcode` 1 or 2 is a failed name
/// search, which 2011 showed only as the name box's placeholder.
async fn overall(
    app: &App,
    headers: &HeaderMap,
    q: OverallParams,
    friends_only: bool,
) -> Result<Response, AppError> {
    let activities = q.category_type.as_deref().map(str::trim) == Some("1");
    let tables: &[Table] = if activities { &ACTIVITIES } else { &SKILLS };
    let table = number(q.table.as_deref())
        .filter(|&n| n >= 0 && (n as usize) < tables.len())
        .unwrap_or(0) as usize;
    let login = session::logged_in(app, headers).await?;
    let user = q.user.as_deref().map(name_param).filter(|u| !u.is_empty());
    let category = (!activities).then(|| HISCORE_CATEGORIES[table]);

    let (rows, selected, pages, page) = match (category, &login, friends_only) {
        (Some(category), _, false) => {
            let pages = pages(app.db.hiscores_count(category).await?);
            let selected = match (&user, number(q.rank.as_deref())) {
                (Some(user), _) => player(app, user)
                    .await?
                    .and_then(|p| p.rank(category).map(|r| r.rank)),
                (None, Some(rank)) if rank >= 1 => Some(rank),
                _ => None,
            };
            let page = match selected {
                Some(rank) => (rank - 1) / ROWS + 1,
                None => number(q.page.as_deref()).unwrap_or(1),
            }
            .clamp(1, pages);
            let entries = app
                .db
                .hiscores_page(category, (page - 1) * ROWS, ROWS)
                .await?;
            (rows(entries, selected), selected, pages, page)
        }
        // Everyone on one page: a friends list is short.
        (Some(category), Some(login), true) => {
            let entries = friends(app, &login.display_name, category).await?;
            (rows(entries, None), None, 1, 1)
        }
        _ => (Vec::new(), None, 1, 1),
    };

    // 2011's quirk: a page opened at a rank or a player carries `rank=` one
    // less than that rank on every table link (20110506145414, 20110617031521).
    let navi_suffix = match (selected, &user) {
        (Some(rank), Some(user)) => format!("&user={}&rank={}", link_name(user), rank - 1),
        (Some(rank), None) => format!("&rank={}", rank - 1),
        _ => String::new(),
    };
    let placeholder = match q.errorcode.as_deref() {
        Some("1") => "No player found",
        Some("2") => "No name given",
        _ => "",
    };
    let html = app.templates.render(
        "views/hiscores2011/overall.html",
        context! {
            activities,
            category_type => u8::from(activities),
            table,
            tables => Serde(tables),
            current => Serde(tables[table]),
            rows => Serde(rows),
            page,
            pages,
            friends => friends_only,
            navi_suffix,
            placeholder,
            user => login.map(|l| l.display_name),
        },
    )?;
    Ok(html.into_response())
}

#[derive(Default, Deserialize)]
pub struct CompareParams {
    user1: Option<String>,
    user2: Option<String>,
}

pub async fn compare_get(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(q): Query<CompareParams>,
) -> Result<Response, AppError> {
    compare(&app, &headers, q).await
}

/// The name search POSTs to `compare.ws`.
pub async fn compare_post(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(q): Query<CompareParams>,
    Form(form): Form<CompareParams>,
) -> Result<Response, AppError> {
    let q = CompareParams {
        user1: form.user1.or(q.user1),
        user2: form.user2.or(q.user2),
    };
    compare(&app, &headers, q).await
}

/// One table's line on the personal page: a player's rank, level and XP
/// (or score), or `None` for "Not Ranked".
#[derive(Serialize)]
struct Standing {
    rank: String,
    level: String,
    xp: String,
}

#[derive(Serialize)]
struct CompareRow {
    table: usize,
    name: &'static str,
    icon: &'static str,
    left: Option<Standing>,
    right: Option<Standing>,
}

/// `compare.ws?user1=NAME`: every skill and activity table's rank for a
/// player. 2011 sent an empty name to `overall.ws?errorcode=2` and an unknown
/// one to `?errorcode=1`. With `user2` the second player's ranks fill the
/// right-hand column (no 2011 capture shows two players).
async fn compare(app: &App, headers: &HeaderMap, q: CompareParams) -> Result<Response, AppError> {
    let user1 = q.user1.as_deref().map(name_param).unwrap_or_default();
    if user1.is_empty() {
        return Ok(found("/services/m=hiscore/overall.ws?errorcode=2"));
    }
    let Some(left) = player(app, &user1).await? else {
        return Ok(found("/services/m=hiscore/overall.ws?errorcode=1"));
    };
    let user2 = q.user2.as_deref().map(name_param).filter(|u| !u.is_empty());
    let right = match &user2 {
        Some(user2) => player(app, user2).await?,
        None => None,
    };
    let standing = |p: &PlayerHiscores, category: i16| {
        p.rank(category).map(|r| Standing {
            rank: commas(r.rank),
            level: commas(i64::from(r.level)),
            xp: commas(r.xp),
        })
    };
    let skills: Vec<CompareRow> = SKILLS
        .iter()
        .enumerate()
        .map(|(table, t)| {
            let category = HISCORE_CATEGORIES[table];
            CompareRow {
                table,
                name: t.name,
                icon: t.icon,
                left: standing(&left, category),
                right: right.as_ref().and_then(|r| standing(r, category)),
            }
        })
        .collect();
    let activities: Vec<CompareRow> = ACTIVITIES
        .iter()
        .enumerate()
        .map(|(table, t)| CompareRow {
            table,
            name: t.name,
            icon: t.icon,
            left: None,
            right: None,
        })
        .collect();
    let login = session::logged_in(app, headers).await?;
    let html = app.templates.render(
        "views/hiscores2011/compare.html",
        context! {
            // As typed, which is how 2011 showed it (20110529132841 "bedman").
            name1 => &user1,
            link1 => link_name(&user1),
            name2 => right.as_ref().map(|_| user2.clone().unwrap_or_default()),
            link2 => user2.as_deref().map(link_name),
            missing2 => user2.is_some() && right.is_none(),
            skills => Serde(skills),
            activities => Serde(activities),
            user => login.map(|l| l.display_name),
        },
    )?;
    Ok(html.into_response())
}

/// `hiscorefriends_all.ws` and `hiscorefriends_user.ws`: logged out, 2011
/// sent these to the login form (20110518231352, 20110531012003). Logged in,
/// the table lists the player and their friends with their overall ranks; no
/// capture shows that page, so it is the table page's own layout.
pub async fn friends_page(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(q): Query<OverallParams>,
    RawQuery(raw): RawQuery,
) -> Result<Response, AppError> {
    if session::logged_in(&app, &headers).await?.is_none() {
        let dest = format!("hiscorefriends_all.ws?{}", raw.unwrap_or_default());
        return Ok(found(&format!(
            "/secure/m=weblogin/loginform.ws?mod=hiscore&ssl=0&expired=0&dest={}",
            dest.replace('%', "%25").replace('&', "%26")
        )));
    }
    overall(&app, &headers, q, true).await
}

/// `hiscorepersonal.ws` was gone by May 2011: Jagex's 404 page
/// (20110513060657).
pub async fn personal_gone() -> Response {
    (
        StatusCode::NOT_FOUND,
        Html(
            "<html><head><title>404 - Page not found</title></head><body style=\"color: black; \
             background: white; font-family: Arial, Verdana, Helvetica;\"><div style=\"font-weight: \
             bold; color: #666666; font-size: large\">404 - Page not found</div><hr width=\"300\" \
             align=\"left\" /><p>Sorry, the page you were looking for was not found.</p></body></html>",
        ),
    )
        .into_response()
}

#[derive(Deserialize)]
pub struct LiteQuery {
    player: Option<String>,
}

/// `index_lite.ws?player=NAME` as 2011's hiscore.runescape.com answered it
/// (20110602221135): 26 skill lines `rank,level,xp` in table order, then 11
/// activity lines `rank,score`, each ending in `\n`. An unranked skill is
/// `-1,-1,-1`, an unranked activity `-1,-1`; no `player` is a 404. A name
/// with no hiscores at all is a 404 too (no 2011 capture shows one).
pub async fn lite(
    State(app): State<Arc<App>>,
    Query(q): Query<LiteQuery>,
) -> Result<Response, AppError> {
    let Some(name) = q
        .player
        .as_deref()
        .map(name_param)
        .filter(|n| !n.is_empty())
    else {
        return Ok(personal_gone().await);
    };
    let Some(player) = player(&app, &name).await? else {
        return Ok(personal_gone().await);
    };
    let mut body: String = HISCORE_CATEGORIES
        .iter()
        .map(|&c| match player.rank(c) {
            Some(r) => format!("{},{},{}\n", r.rank, r.level, r.xp),
            None => "-1,-1,-1\n".to_owned(),
        })
        .collect();
    body.extend(ACTIVITIES.iter().map(|_| "-1,-1\n"));
    Ok((
        [
            (header::CONTENT_TYPE, "text/html; charset=ISO-8859-1"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        body,
    )
        .into_response())
}

/// A player's ranks by any name the site would take for theirs, or `None`
/// if there's no such player or they've no hiscores at all.
async fn player(app: &App, name: &str) -> Result<Option<PlayerHiscores>, AppError> {
    match validate_name(name) {
        Ok(name) => Ok(app.db.player_hiscores(name.hash).await?),
        Err(_) => Ok(None),
    }
}

/// The player and their friends who are on table `category`, best first,
/// with their ranks on the full table.
async fn friends(app: &App, me: &str, category: i16) -> Result<Vec<HiscoreEntry>, AppError> {
    let Ok(me) = validate_name(me) else {
        return Ok(Vec::new());
    };
    let mut hashes = app.db.friend_hashes(me.hash).await?;
    hashes.insert(0, me.hash);
    let mut entries = Vec::new();
    for hash in hashes {
        if let Some(p) = app.db.player_hiscores(hash).await?
            && let Some(r) = p.rank(category)
        {
            entries.push(HiscoreEntry {
                rank: r.rank,
                name: p.name.clone(),
                level: r.level,
                xp: r.xp,
            });
        }
    }
    entries.sort_by_key(|e| e.rank);
    Ok(entries)
}

fn rows(entries: Vec<HiscoreEntry>, selected: Option<i64>) -> Vec<Row> {
    entries
        .into_iter()
        .map(|e| Row {
            rank: commas(e.rank),
            link: link_name(&e.name),
            level: commas(i64::from(e.level)),
            xp: commas(e.xp),
            selected: Some(e.rank) == selected,
            // A space that doesn't break, as 2011's table pages wrote it.
            name: e.name.replace(' ', "\u{a0}"),
        })
        .collect()
}

/// Pages of [`ROWS`] for `count` ranked players; an empty table is one page.
fn pages(count: i64) -> i64 {
    ((count + ROWS - 1) / ROWS).max(1)
}

/// A whole number from a form or link, as typed (`1,234` too).
fn number(s: Option<&str>) -> Option<i64> {
    s.map(|s| s.trim().replace(',', ""))
        .and_then(|s| s.parse().ok())
}

/// A name from a link or form: 2011's table pages wrote a space as `%A0`
/// (a non-breaking space), its personal page as `+` or a space.
fn name_param(s: &str) -> String {
    s.replace(['\u{a0}', '\u{fffd}', '_'], " ")
        .trim()
        .to_owned()
}

/// A name for a link's query: spaces as `+`, as 2011's personal page wrote
/// them.
fn link_name(name: &str) -> String {
    name.replace(' ', "+")
}

/// `2612343308` as `2,612,343,308`.
fn commas(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// A 302, as 2011's redirects were.
fn found(url: &str) -> Response {
    let mut response = StatusCode::FOUND.into_response();
    response.headers_mut().insert(
        header::LOCATION,
        HeaderValue::from_str(url).unwrap_or_else(|_| HeaderValue::from_static("/")),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_match_the_game_and_2011() {
        assert_eq!(SKILLS.len(), HISCORE_CATEGORIES.len());
        assert_eq!(SKILLS[4].name, "Constitution");
        assert_eq!(SKILLS[25].name, "Dungeoneering");
        assert_eq!(ACTIVITIES[10].name, "Conquest");
    }

    #[test]
    fn numbers_and_names_read_as_2011_wrote_them() {
        assert_eq!(commas(2_612_343_308), "2,612,343,308");
        assert_eq!(commas(22), "22");
        assert_eq!(commas(1000), "1,000");
        assert_eq!(number(Some(" 1,234 ")), Some(1234));
        assert_eq!(number(Some("x")), None);
        assert_eq!(name_param("Nintendo\u{a0}Swe"), "Nintendo Swe");
        assert_eq!(name_param("5th Density"), "5th Density");
        assert_eq!(link_name("5th Density"), "5th+Density");
        assert_eq!(pages(0), 1);
        assert_eq!(pages(22), 1);
        assert_eq!(pages(23), 2);
    }
}
