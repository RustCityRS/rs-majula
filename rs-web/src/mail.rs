//! Sending email, through Resend's HTTP API: the codes the 2011 email
//! registration pages send. The key comes from the environment
//! (`RS_RESEND_API_KEY`, kept in the server's secrets file) and is never
//! logged. Without one the site still runs, logins included; only the pages
//! that send mail say they can't.

use anyhow::{Result, bail};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Resend's endpoint for sending one email.
pub const RESEND_URL: &str = "https://api.resend.com/emails";

pub struct Mailer {
    api_key: String,
    from: String,
    url: String,
    http: Client,
}

#[derive(Serialize)]
struct Email<'a> {
    from: &'a str,
    to: [&'a str; 1],
    subject: &'a str,
    text: &'a str,
}

/// What Resend says when it refuses a message.
#[derive(Deserialize)]
struct Refusal {
    #[serde(default)]
    name: String,
    #[serde(default)]
    message: String,
}

impl Mailer {
    /// Sends from `from` (`noreply@example.com`, or `Name <noreply@...>`)
    /// through the API at `url`.
    pub fn new(api_key: String, from: String, url: String) -> Result<Self> {
        if api_key.trim().is_empty() {
            bail!("RS_RESEND_API_KEY is empty");
        }
        if !from.contains('@') {
            bail!("RS_MAIL_FROM {from:?} isn't an email address");
        }
        let http = Client::builder().timeout(Duration::from_secs(15)).build()?;
        Ok(Self {
            api_key,
            from,
            url,
            http,
        })
    }

    /// Sends a plain-text email to `to`. `Err` says why it wasn't accepted,
    /// without the key.
    pub async fn send(&self, to: &str, subject: &str, text: &str) -> Result<()> {
        let response = self
            .http
            .post(&self.url)
            .bearer_auth(&self.api_key)
            .json(&Email {
                from: &self.from,
                to: [to],
                subject,
                text,
            })
            .send()
            .await?;
        let status = response.status();
        if status.is_success() {
            return Ok(());
        }
        let refusal: Refusal = response.json().await.unwrap_or(Refusal {
            name: String::new(),
            message: String::new(),
        });
        bail!(
            "the mail service refused the email ({status} {}: {})",
            refusal.name,
            refusal.message
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_a_key_and_an_address() {
        let url = RESEND_URL.to_owned();
        assert!(Mailer::new(" ".into(), "noreply@tylertelis.com".into(), url.clone()).is_err());
        assert!(Mailer::new("re_x".into(), "noreply".into(), url.clone()).is_err());
        assert!(
            Mailer::new(
                "re_x".into(),
                "RuneScape <noreply@tylertelis.com>".into(),
                url
            )
            .is_ok()
        );
    }

    #[test]
    fn the_request_is_resends_shape() {
        let email = Email {
            from: "noreply@tylertelis.com",
            to: ["player@example.com"],
            subject: "Subject",
            text: "Body",
        };
        assert_eq!(
            serde_json::to_string(&email).unwrap(),
            r#"{"from":"noreply@tylertelis.com","to":["player@example.com"],"subject":"Subject","text":"Body"}"#
        );
    }
}
