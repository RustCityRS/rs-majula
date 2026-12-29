//! The development board's settings and what guards it: the agents' token,
//! the forms' token, and the limits on both.

use crate::rate_limit::RateLimit;
use crate::token::SignInTokens;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::time::Duration;
use tokio::sync::{Notify, Semaphore};
use tracing::warn;

/// The lowest staff level that sees and writes on the board: the console's
/// admins and maintainers, not its moderators.
pub const STAFF_LEVEL: i16 = 2;

/// Shorter tokens could be guessed, so they leave the API off.
const MIN_TOKEN_CHARS: usize = 24;

/// Signed ahead of every form token.
const FORM: &[u8] = b"rs-web dev board form\0";

/// How long a page's forms can be sent after it was opened.
pub const FORM_SECS: u64 = 12 * 60 * 60;

/// Agents waiting on their inbox at once; past that they get an answer at
/// once instead.
const WAITING: usize = 64;

pub struct DevBoard {
    /// Under a random key: the agents' token, only ever compared as a MAC.
    key: [u8; 32],
    token: Option<Vec<u8>>,
    pub public: bool,
    /// [`plain`] names; empty is every staff account.
    writers: Vec<String>,
    pub forms: SignInTokens,
    /// API requests, right token or not. All agents may share one address.
    pub requests: RateLimit,
    /// Forms sent.
    pub writes: RateLimit,
    /// Told of every message posted.
    pub posted: Notify,
    pub waiting: Semaphore,
}

impl DevBoard {
    pub fn new(pepper: &str, token: Option<&str>, public: bool, writers: &[String]) -> Self {
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).expect("the OS has no randomness");
        let token = token.map(str::trim).filter(|t| !t.is_empty());
        if token.is_some_and(|t| t.len() < MIN_TOKEN_CHARS) {
            warn!(
                "RS_DEV_BOARD_TOKEN is under {MIN_TOKEN_CHARS} characters, so the development board's API is off"
            );
        }
        let token = token
            .filter(|t| t.len() >= MIN_TOKEN_CHARS)
            .map(|t| mac(&key, t).finalize().into_bytes().to_vec());
        let writers = writers.iter().map(|w| plain(w)).filter(|w| !w.is_empty());
        Self {
            key,
            token,
            public,
            writers: writers.collect(),
            forms: SignInTokens::derived(pepper, FORM),
            requests: RateLimit::new(600, Duration::from_secs(60)),
            writes: RateLimit::new(60, Duration::from_secs(60)),
            posted: Notify::new(),
            waiting: Semaphore::new(WAITING),
        }
    }

    /// Whether the API is on.
    pub fn api_on(&self) -> bool {
        self.token.is_some()
    }

    /// Whether `token` is the agents' token, compared in constant time.
    pub fn is_token(&self, token: &str) -> bool {
        self.token
            .as_ref()
            .is_some_and(|ours| mac(&self.key, token).verify_slice(ours).is_ok())
    }

    /// Whether the staff account `name` may write.
    pub fn may_write(&self, name: &str) -> bool {
        self.writers.is_empty() || self.writers.contains(&plain(name))
    }

    /// Whether an agent calling itself `name` could pass for one of `people`
    /// or of the writers: for the whole name, or a word of it.
    pub fn is_persons_name(&self, name: &str, people: &[String]) -> bool {
        let name = plain(name);
        self.writers.contains(&name)
            || people.iter().any(|person| {
                plain(person) == name
                    || person
                        .split(|c: char| !c.is_alphanumeric())
                        .any(|word| plain(word) == name)
            })
    }
}

fn mac(key: &[u8], token: &str) -> Hmac<Sha256> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(token.as_bytes());
    mac
}

/// A name's letters and digits in lowercase, so `Tyler_T` is `tyler t`.
fn plain(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "0123456789abcdef0123456789abcdef";

    fn board(token: Option<&str>, writers: &[&str]) -> DevBoard {
        let writers: Vec<String> = writers.iter().map(|&w| w.to_owned()).collect();
        DevBoard::new("pepper", token, false, &writers)
    }

    #[test]
    fn only_the_configured_token_passes() {
        let on = board(Some(TOKEN), &[]);
        assert!(on.api_on() && on.is_token(TOKEN));
        assert!(!on.is_token("") && !on.is_token(&TOKEN[1..]));
        for off in [None, Some(""), Some("short")] {
            let off = board(off, &[]);
            assert!(!off.api_on());
            assert!(!off.is_token("") && !off.is_token("short") && !off.is_token(TOKEN));
        }
    }

    #[test]
    fn agents_cant_take_a_persons_name() {
        let board = board(None, &["Jordan"]);
        let people = ["Tyler T".to_owned()];
        for taken in ["tyler", "tyler-t", "tylert", "jordan"] {
            assert!(board.is_persons_name(taken, &people), "{taken}");
        }
        assert!(!board.is_persons_name("builder-1", &people));
        assert!(board.may_write("jordan") && !board.may_write("Tyler T"));
    }
}
