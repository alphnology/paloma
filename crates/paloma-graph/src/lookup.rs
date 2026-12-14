//! Reads that other requests depend on (which app, which callback, which template). They
//! execute through a [`Client`], so they live here rather than in the pure [`crate::api`]
//! builders, and run even under `--dry-run` so the printed request is the real one.

use paloma_core::{Error, Result};
use serde_json::Value;

use crate::api::{templates, webhook};
use crate::{Client, paging};

/// Which app a request acts for, and how it was chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppChoice {
    /// The user gave it (`--app-id` or `PALOMA_APP_ID`).
    Given(String),
    /// The first of `subscribed` apps on the WABA. A WABA can have several, and the first
    /// may not be the token's, so callers say which one they picked.
    Discovered { id: String, subscribed: usize },
}

impl AppChoice {
    pub fn id(&self) -> &str {
        match self {
            Self::Given(id) | Self::Discovered { id, .. } => id,
        }
    }
}

/// The app id: the explicit one, else the first app subscribed to the WABA. With neither,
/// it's input the user can supply, so it's a validation error (exit 5).
pub async fn find_app(
    client: &Client,
    explicit: Option<&str>,
    waba_id: Option<&str>,
) -> Result<AppChoice> {
    if let Some(id) = explicit.filter(|s| !s.trim().is_empty()) {
        return Ok(AppChoice::Given(id.to_owned()));
    }
    let Some(waba_id) = waba_id.filter(|s| !s.trim().is_empty()) else {
        return Err(Error::validation(
            "no app id: pass --app-id, set PALOMA_APP_ID, or set a WABA id to look it up",
        ));
    };
    let subscribed = client
        .execute(&webhook::subscribed_apps(waba_id))
        .await?
        .json()?;
    let id = webhook::subscribed_app_id(&subscribed).ok_or_else(|| {
        Error::validation(
            "no app id: pass --app-id, set PALOMA_APP_ID, or subscribe an app to the WABA first",
        )
    })?;
    let count = subscribed["data"].as_array().map_or(0, Vec::len);
    Ok(AppChoice::Discovered {
        id,
        subscribed: count,
    })
}

/// The callback Meta delivers to, with its level, and whether any app is subscribed to the
/// WABA (Meta needs one before a number can have its own callback).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentCallback {
    pub callback: Option<(webhook::CallbackLevel, String)>,
    pub app_subscribed: bool,
}

/// With a phone number that's the number's override, then the WABA's, then the app's, as
/// Meta resolves it; without one, only the WABA override can be read.
pub async fn current_callback(
    client: &Client,
    waba_id: &str,
    phone_number_id: Option<&str>,
) -> Result<CurrentCallback> {
    let subscribed = client
        .execute(&webhook::subscribed_apps(waba_id))
        .await?
        .json()?;
    let app_subscribed = subscribed["data"].as_array().is_some_and(|d| !d.is_empty());
    let waba_override = webhook::override_callback(&subscribed);
    let callback = match phone_number_id {
        None => waba_override.map(|url| (webhook::CallbackLevel::Waba, url)),
        Some(phone) => {
            let cfg = client
                .execute(&webhook::configuration(phone))
                .await?
                .json()?;
            webhook::effective_callback_level(&cfg, waba_override.as_deref())
        }
    };
    Ok(CurrentCallback {
        callback,
        app_subscribed,
    })
}

/// The first lookup page holding `name` exactly (and `language`, if given), following the
/// cursor only as far as needed. Graph's `name` filter also returns other names, so a
/// page can be full without holding the one asked for.
pub async fn find_page(
    client: &Client,
    waba_id: &str,
    name: &str,
    language: Option<&str>,
) -> Result<Option<Value>> {
    paging::find_page(
        client,
        |after| templates::lookup_page(waba_id, name, language, after),
        |page| !templates::exact_matches(page, name, language).is_empty(),
    )
    .await
}

/// Find the single template matching `name` (and `language`, if given) by executing a
/// lookup. With a language, the first match ends the search. Without one, every page is
/// read first, because a translation on a later page makes the name ambiguous. Several
/// languages without `--language` is a validation error, because acting on an arbitrary
/// one would be a surprise.
pub async fn find_one(
    client: &Client,
    waba_id: &str,
    name: &str,
    language: Option<&str>,
) -> Result<Value> {
    let page = match language {
        Some(_) => find_page(client, waba_id, name, language).await?,
        None => Some(
            paging::collect_all(client, None, |after| {
                templates::lookup_page(waba_id, name, None, after)
            })
            .await?,
        ),
    }
    .unwrap_or_default();
    let matches = templates::exact_matches(&page, name, language);
    match matches.as_slice() {
        [] => Err(Error::other(format!(
            "no template named '{name}'{} on this WABA",
            language.map(|l| format!(" ({l})")).unwrap_or_default()
        ))),
        [one] => Ok((*one).clone()),
        _ if language.is_none() => Err(Error::validation(format!(
            "template '{name}' exists in multiple languages; pass --language"
        ))),
        [first, ..] => Ok((*first).clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ClientConfig;
    use paloma_core::Credentials;
    use secrecy::SecretString;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[derive(Debug)]
    struct Token;
    impl Credentials for Token {
        fn access_token(&self) -> Result<SecretString> {
            Ok("EAAtest".to_owned().into())
        }
        fn app_secret(&self) -> Result<SecretString> {
            Ok("s".to_owned().into())
        }
    }

    fn client(server: &MockServer) -> Client {
        Client::new(
            ClientConfig::new(server.uri(), "v26.0"),
            std::sync::Arc::new(Token),
        )
        .unwrap()
    }

    #[tokio::test]
    async fn a_given_app_id_needs_no_read_and_a_missing_one_is_input_the_user_supplies() {
        let server = MockServer::start().await;
        let c = client(&server);
        assert_eq!(
            find_app(&c, Some("7"), Some("w")).await.unwrap(),
            AppChoice::Given("7".into())
        );
        let err = find_app(&c, None, None).await.unwrap_err();
        assert_eq!(err.exit_code().code(), 5);
        assert!(server.received_requests().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_discovered_app_says_how_many_were_subscribed() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/v26.0/w/subscribed_apps"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({ "data": [
                { "whatsapp_business_api_data": { "id": "1" } },
                { "whatsapp_business_api_data": { "id": "2" } },
            ] })),
            )
            .mount(&server)
            .await;
        let choice = find_app(&client(&server), None, Some("w")).await.unwrap();
        assert_eq!(
            choice,
            AppChoice::Discovered {
                id: "1".into(),
                subscribed: 2
            }
        );
        assert_eq!(choice.id(), "1");
    }
}
