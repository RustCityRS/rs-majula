//! The links the lobby's screens offer. The client sends each `openurl` as a
//! `UrlRequest` (module, page, whether it is a signed-in page) and opens
//! the address the server answers with (`URL_OPEN`), as on a world
//! (rs-engine's `url_request`). Links opened with `openurl_nologin` never
//! reach the server: the client builds those itself.

/// 647's lobby (cache 786, May 2011), from its scripts:
/// - the player info pane (proc clientscript_2999): the email link by status
///   (0 and 4 set_address.ws, 1 and 2 enter_code.ws, 3 change_settings.ws),
///   the recovery questions link (add_recoveries.ws, cancel_recoveries.ws),
///   and the membership circle (billing_core userdetails.ws, or
///   dob set_members_dob.ws);
/// - the lobby's message pop-ups (proc clientscript_3095): ticketing inbox.ws,
///   password_history password.ws, displaynames name.ws and
///   dob set_members_dob.ws, and the pane's Messages text
///   (lobbyscreen_pane_playerinfo com_16, ticketing inbox.ws);
/// - a Report Abuse for bug abuse (rule 5, proc
///   lobbyscreen_report_abuse_submit), which then opens the bug tracker
///   (proc lobbyscreen_input_ok: bugtracker_v4 index.html).
#[cfg(before_742)]
pub const LINKS: &[(&str, &str, bool)] = &[
    ("email-register", "set_address.ws", true),
    ("email-register", "enter_code.ws", true),
    ("email-register", "change_settings.ws", true),
    ("recovery_questions", "add_recoveries.ws", true),
    ("recovery_questions", "cancel_recoveries.ws", true),
    ("billing_core", "userdetails.ws", true),
    ("dob", "set_members_dob.ws", true),
    ("ticketing", "inbox.ws", true),
    ("password_history", "password.ws", true),
    ("displaynames", "name.ws", true),
    ("bugtracker_v4", "index.html", false),
];

/// 742's lobby, from its scripts: the account pages had moved to
/// www.runescape.com's account_settings.ws (proc clientscript_2999's email,
/// recovery and Passport links; proc clientscript_3095's messages, security and
/// character name), the membership circle and date of birth as in 647, the
/// bug report, and the world list's themed worlds help
/// (lobbyscreen_pane_worldselect, proc clientscript_5338).
#[cfg(since_742)]
pub const LINKS: &[(&str, &str, bool)] = &[
    ("www", "account_settings.ws?mod=emailNew", true),
    ("www", "account_settings.ws?mod=email", true),
    ("www", "account_settings.ws?mod=recoveries", true),
    ("www", "account_settings.ws?mod=uidPassport", true),
    ("www", "account_settings.ws?mod=messages", true),
    ("www", "account_settings.ws?mod=security", true),
    ("www", "account_settings.ws?mod=charname", true),
    ("billing_core", "userdetails.ws", true),
    ("dob", "set_members_dob.ws", true),
    ("bugtracker_v4", "index.html", false),
    ("rswiki", "en/Themed_Worlds", false),
];

/// Where on the website a lobby link goes (rs-engine's `link_path`), or
/// `None` for a link no lobby screen offers (from a modified client).
pub fn path(module: &str, page: &str, secure: u8) -> Option<String> {
    let secure = match secure {
        0 => false,
        1 => true,
        _ => return None,
    };
    LINKS
        .contains(&(module, page, secure))
        .then(|| rs_engine::link_path(module, page))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each link opens as offered and only so, and fits in one URL_OPEN
    /// (255 bytes) after the longest origin `--site-origin` takes (200).
    #[test]
    fn only_the_lobbys_own_links_open() {
        for &(module, page, secure) in LINKS {
            let opened = path(module, page, secure.into()).unwrap();
            assert!(200 + 1 + opened.len() <= 255, "{opened}");
            assert_eq!(path(module, page, (!secure).into()), None);
            assert_eq!(path(module, page, 2), None);
        }
        // A world's link isn't the lobby's.
        assert_eq!(path("forum", "forums.ws", 0), None);
        assert_eq!(path("email-register", "../admin", 1), None);
    }
}
