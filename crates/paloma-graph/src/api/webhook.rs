//! Webhook callbacks: the per-WABA override (`subscribed_apps`) and the app-level field
//! subscriptions (`/{app-id}/subscriptions`, app-token authorized).

use paloma_core::{Error, Result, limits, validate};
use serde_json::{Value, json};

use crate::Request;

/// What changing the WABA's callback confirms.
pub const SUBSCRIBE_CONFIRM: &str = "change the WABA webhook subscription and callback";
/// What changing the app's subscribed fields confirms.
pub const FIELDS_CONFIRM: &str = "change the app's webhook subscriptions";
/// What changing both confirms.
pub const SUBSCRIBE_AND_FIELDS_CONFIRM: &str =
    "change the WABA webhook callback and the app's webhook subscriptions";
/// What changing the phone number's own callback confirms.
pub const NUMBER_CALLBACK_CONFIRM: &str = "change the phone-number webhook callback";
/// What changing the number's callback and the app's fields confirms.
pub const NUMBER_CALLBACK_AND_FIELDS_CONFIRM: &str =
    "change the phone-number webhook callback and the app's webhook subscriptions";

/// Where a callback URL is set. Meta delivers to the first one set, in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallbackLevel {
    /// The phone number's alternate callback (`webhook_configuration.override_callback_uri`).
    Number,
    /// The WABA's alternate callback (`subscribed_apps` `override_callback_uri`).
    Waba,
    /// The app's default callback.
    App,
}

impl CallbackLevel {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Number => "number",
            Self::Waba => "waba",
            Self::App => "app",
        }
    }
}

/// A callback Meta will accept: an https URL within the length limit. `what` names the
/// input in the error (`--callback-url`, or `callbackUrl` in a manifest).
pub fn check_callback_url(url: &str, what: &str) -> Result<()> {
    validate::not_blank(url, what)?;
    validate::max_chars(url, limits::MAX_WEBHOOK_CALLBACK_URL, what)?;
    if crate::callback::parse_url(url)?.scheme() != "https" {
        return Err(Error::validation(format!(
            "{what} must be an https URL: {}",
            crate::request::redact_url(url)
        )));
    }
    Ok(())
}

/// Every `whatsapp_business_account` webhook field an app can subscribe to.
pub const AVAILABLE_FIELDS: [&str; 28] = [
    "messages",
    "calls",
    "message_template_status_update",
    "message_template_quality_update",
    "template_category_update",
    "account_update",
    "account_alerts",
    "account_review_update",
    "business_capability_update",
    "phone_number_name_update",
    "phone_number_quality_update",
    "security",
    "messaging_handovers",
    "user_preferences",
    "history",
    "smb_message_echoes",
    "flows",
    "group_lifecycle_update",
    "group_participants_update",
    "group_settings_update",
    "group_status_update",
    "business_username_updates",
    "message_template_components_update",
    "account_settings_update",
    "automatic_events",
    "partner_solutions",
    "payment_configuration_update",
    "smb_app_state_sync",
];

pub fn subscribed_apps(waba_id: &str) -> Request {
    Request::get(format!("{waba_id}/subscribed_apps"))
}

/// Subscribe this app to the WABA, overriding its callback URL.
pub fn subscribe(waba_id: &str, callback_url: &str, verify_token: &str) -> Request {
    Request::post(format!("{waba_id}/subscribed_apps"))
        .json(json!({ "override_callback_uri": callback_url, "verify_token": verify_token }))
}

pub fn unsubscribe(waba_id: &str) -> Request {
    Request::delete(format!("{waba_id}/subscribed_apps"))
}

/// The phone number's effective webhook configuration.
pub fn configuration(phone_number_id: &str) -> Request {
    Request::get(phone_number_id).query("fields", "webhook_configuration")
}

/// The app id of the first app subscribed to the WABA, from a `subscribed_apps` response.
pub fn subscribed_app_id(subscribed: &Value) -> Option<String> {
    subscribed
        .pointer("/data/0/whatsapp_business_api_data/id")
        .and_then(|v| {
            v.as_str()
                .map(str::to_owned)
                .or_else(|| v.as_i64().map(|n| n.to_string()))
        })
}

pub fn app_subscriptions(app_id: &str) -> Request {
    Request::get(format!("{app_id}/subscriptions")).app_auth(app_id)
}

/// Add these fields to the app's `whatsapp_business_account` subscription (and set the
/// callback, if given). Meta's POST amends: fields left out stay subscribed, so removing one
/// needs [`remove_app_subscription_fields`]. Graph takes these as query parameters.
pub fn add_app_subscriptions(
    app_id: &str,
    fields: &[String],
    callback_url: Option<&str>,
    verify_token: Option<&str>,
) -> Request {
    Request::post(format!("{app_id}/subscriptions"))
        .app_auth(app_id)
        .query("object", "whatsapp_business_account")
        .query("fields", fields.join(","))
        .query_opt("callback_url", callback_url)
        .query_opt("verify_token", verify_token)
}

/// Unsubscribe the app from these `whatsapp_business_account` fields. Never called with an
/// empty list: Meta doesn't say what a DELETE without `fields` removes, and one without
/// `object` drops every subscription the app has.
pub fn remove_app_subscription_fields(app_id: &str, fields: &[String]) -> Request {
    debug_assert!(!fields.is_empty(), "an unscoped DELETE removes every field");
    Request::delete(format!("{app_id}/subscriptions"))
        .app_auth(app_id)
        .query("object", "whatsapp_business_account")
        .query("fields", fields.join(","))
}

/// The fields to add and to remove to go from `current` to `wanted`, each sorted.
pub fn fields_diff(current: &[String], wanted: &[String]) -> (Vec<String>, Vec<String>) {
    use std::collections::BTreeSet;
    let current: BTreeSet<&String> = current.iter().collect();
    let wanted: BTreeSet<&String> = wanted.iter().collect();
    (
        wanted.difference(&current).map(|f| (*f).clone()).collect(),
        current.difference(&wanted).map(|f| (*f).clone()).collect(),
    )
}

/// Each `whatsapp_business_account` field and the Graph version Meta delivers it in, from a
/// subscriptions response. Other objects on the same app, such as `page`, are left out.
pub fn field_versions(subscriptions: &Value) -> Vec<(String, Option<String>)> {
    subscriptions
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|s| s.get("object").and_then(Value::as_str) == Some("whatsapp_business_account"))
        .flat_map(|s| {
            s.get("fields")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        })
        .filter_map(|f| {
            let name = f.get("name").and_then(Value::as_str)?.to_owned();
            let version = f.get("version").and_then(Value::as_str).map(str::to_owned);
            Some((name, version))
        })
        .collect()
}

/// The subscribed fields for `whatsapp_business_account` from a subscriptions response.
pub fn subscribed_fields(subscriptions: &Value) -> Vec<String> {
    subscriptions
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|s| s.get("object").and_then(Value::as_str) == Some("whatsapp_business_account"))
        .flat_map(|s| {
            s.get("fields")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        })
        .filter_map(|f| {
            f.get("name")
                .and_then(Value::as_str)
                .or_else(|| f.as_str())
                .map(str::to_owned)
        })
        .collect()
}

/// `data[0].override_callback_uri` of a `subscribed_apps` response.
pub fn override_callback(subscribed: &Value) -> Option<String> {
    subscribed
        .pointer("/data/0/override_callback_uri")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// `webhook_configuration.application` of a phone-number response.
pub fn application_callback(config: &Value) -> Option<String> {
    config
        .pointer("/webhook_configuration/application")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// The app-level callback URL for `whatsapp_business_account`, from a subscriptions response.
pub fn app_callback_url(subscriptions: &Value) -> Option<String> {
    subscriptions
        .get("data")?
        .as_array()?
        .iter()
        .find(|s| s.get("object").and_then(Value::as_str) == Some("whatsapp_business_account"))?
        .get("callback_url")?
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Subscribe using the app-level callback, removing a WABA alternate callback.
pub fn subscribe_default(waba_id: &str) -> Request {
    Request::post(format!("{waba_id}/subscribed_apps"))
}

/// A blank URL removes the number's alternate callback without unsubscribing the app.
pub fn number_callback(phone: &str, url: &str, token: Option<&str>) -> Request {
    let mut config = json!({"override_callback_uri":url});
    if let Some(token) = token {
        config["verify_token"] = json!(token);
    }
    Request::post(phone).json(json!({"webhook_configuration":config}))
}

/// The active phone number's alternate callback, when configured.
pub fn number_override_callback(config: &Value) -> Option<String> {
    config
        .pointer("/webhook_configuration/phone_number")
        .and_then(Value::as_str)
        .filter(|url| !url.is_empty())
        .map(str::to_owned)
}

/// Effective delivery prefers a number override, then the WABA override, then the app.
pub fn effective_callback(config: &Value, waba_override: Option<&str>) -> Option<String> {
    effective_callback_level(config, waba_override).map(|(_, url)| url)
}

/// [`effective_callback`], with the level the URL is set at.
pub fn effective_callback_level(
    config: &Value,
    waba_override: Option<&str>,
) -> Option<(CallbackLevel, String)> {
    let at = |pointer: &str| config.pointer(pointer).and_then(Value::as_str);
    [
        (
            CallbackLevel::Number,
            at("/webhook_configuration/phone_number"),
        ),
        (
            CallbackLevel::Waba,
            at("/webhook_configuration/whatsapp_business_account"),
        ),
        (CallbackLevel::Waba, waba_override),
        (CallbackLevel::App, at("/webhook_configuration/application")),
    ]
    .into_iter()
    .find_map(|(level, url)| url.filter(|u| !u.is_empty()).map(|u| (level, u.to_owned())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn callbacks_must_be_https_within_the_limit_and_errors_hide_the_query() {
        assert!(check_callback_url("https://example.com/hook", "--callback-url").is_ok());
        let err = check_callback_url("http://example.com/hook?verify_token=SECRET", "x")
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("must be an https URL") && !err.contains("SECRET"),
            "{err}"
        );
        assert!(check_callback_url(" ", "x").is_err());
        let long = format!("https://example.com/{}", "a".repeat(300));
        assert!(check_callback_url(&long, "x").is_err());
    }

    #[test]
    fn the_first_subscribed_app_is_read_as_a_string_or_a_number() {
        let as_number = json!({ "data": [{ "whatsapp_business_api_data": { "id": 42 } }] });
        assert_eq!(subscribed_app_id(&as_number).as_deref(), Some("42"));
        assert_eq!(subscribed_app_id(&json!({ "data": [] })), None);
        let with_override = json!({ "data": [{ "override_callback_uri": "https://o" }] });
        assert_eq!(
            override_callback(&with_override).as_deref(),
            Some("https://o")
        );
        assert_eq!(
            override_callback(&json!({ "data": [{ "override_callback_uri": "" }] })),
            None
        );
    }

    #[test]
    fn only_whatsapp_business_account_fields_count() {
        let subs = json!({ "data": [
            { "object": "page", "fields": [{ "name": "feed", "version": "v1.0" }] },
            { "object": "whatsapp_business_account", "callback_url": "https://cb",
              "fields": [{ "name": "messages", "version": "v26.0" }, "calls"] },
        ] });
        assert_eq!(subscribed_fields(&subs), ["messages", "calls"]);
        assert_eq!(
            field_versions(&subs),
            [("messages".to_owned(), Some("v26.0".to_owned()))]
        );
        assert_eq!(app_callback_url(&subs).as_deref(), Some("https://cb"));
    }

    #[test]
    fn removing_fields_is_a_scoped_delete() {
        let strings = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let (added, removed) = fields_diff(
            &strings(&["messages", "calls", "flows"]),
            &strings(&["flows", "messages", "account_update"]),
        );
        assert_eq!(added, ["account_update"]);
        assert_eq!(removed, ["calls"]);
        let req = remove_app_subscription_fields("9", &removed);
        assert_eq!(req.method, crate::Method::Delete);
        let query: Vec<_> = req
            .query
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        assert_eq!(
            query,
            [("object", "whatsapp_business_account"), ("fields", "calls")]
        );
    }

    #[test]
    fn the_effective_callback_prefers_the_number_then_the_waba_then_the_app() {
        let config = |pairs: Value| json!({ "webhook_configuration": pairs });
        let all = config(
            json!({ "phone_number": "n", "whatsapp_business_account": "w", "application": "a" }),
        );
        assert_eq!(effective_callback(&all, Some("o")).as_deref(), Some("n"));
        let app_only = config(json!({ "application": "a" }));
        assert_eq!(
            effective_callback(&app_only, Some("o")).as_deref(),
            Some("o")
        );
        assert_eq!(effective_callback(&app_only, None).as_deref(), Some("a"));
        assert_eq!(
            effective_callback_level(&all, None),
            Some((CallbackLevel::Number, "n".into()))
        );
        assert_eq!(
            effective_callback_level(&app_only, Some("o")),
            Some((CallbackLevel::Waba, "o".into()))
        );
        assert_eq!(
            effective_callback_level(&app_only, None),
            Some((CallbackLevel::App, "a".into()))
        );
    }
}
