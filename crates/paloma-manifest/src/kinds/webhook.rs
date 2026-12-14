//! The WABA callback override plus the app-level field subscription.

use paloma_core::{Error, Result};
use paloma_graph::api::webhook;
use serde_json::{Map, Value, json};

use paloma_graph::lookup::{AppChoice, find_app};

use crate::kind::{Cx, KindPlan, read};

/// The app a fields change goes to, named like `webhook fields set` does, since a WABA can
/// have several subscribed apps.
fn describe(app: &AppChoice) -> String {
    match app {
        AppChoice::Given(id) => format!("app {id}"),
        AppChoice::Discovered { id, subscribed } if *subscribed > 1 => format!(
            "app {id}, the first of {subscribed} subscribed to the WABA; pick one with --app-id"
        ),
        AppChoice::Discovered { id, .. } => format!("app {id}, subscribed to the WABA"),
    }
}

pub fn template() -> Value {
    json!({ "callbackUrl": "", "verifyToken": "", "fields": [] })
}

/// The app, its subscriptions response, and how the app was picked; needs an app id and
/// the app secret.
async fn subscriptions(cx: Cx<'_>) -> Result<(AppChoice, Value)> {
    let waba = cx.scope.require_waba_id()?;
    let app = find_app(cx.client, cx.scope.app_id(), Some(waba)).await?;
    let subs = read(cx, &webhook::app_subscriptions(app.id())).await?;
    Ok((app, subs))
}

pub async fn export(cx: Cx<'_>) -> Result<Vec<Value>> {
    let waba = cx.scope.require_waba_id()?;
    let mut spec = Map::new();
    if let Some(url) =
        paloma_graph::lookup::current_callback_url(cx.client, waba, cx.scope.phone_number_id())
            .await?
    {
        spec.insert("callback_url".into(), url.into());
    }
    // Fields need app credentials; omit them rather than fail the export.
    if let Ok((_, subs)) = subscriptions(cx).await {
        let fields = webhook::subscribed_fields(&subs);
        if !fields.is_empty() {
            spec.insert("fields".into(), fields.into());
        }
    }
    Ok(if spec.is_empty() {
        vec![]
    } else {
        vec![Value::Object(spec)]
    })
}

pub async fn plan(cx: Cx<'_>, spec: &Value) -> Result<KindPlan> {
    let waba = cx.scope.require_waba_id()?;
    let text = |k: &str| spec_text(spec, k);
    let verify_token = text("verify_token");
    // Refused before any read: an empty list would unsubscribe the app from every field.
    if let Some(Value::Array(items)) = spec.get("fields")
        && items
            .iter()
            .filter_map(Value::as_str)
            .all(|f| f.trim().is_empty())
    {
        return Err(Error::validation(
            "Webhook 'fields' is empty, which would unsubscribe the app from every field; \
             leave 'fields' out to keep them, or use `paloma webhook unsubscribe`",
        ));
    }
    let mut plan = KindPlan::default();
    let mut preview = Map::new();
    let mut callback_changes = false;

    if let Some(desired) = text("callback_url") {
        // The same checks as `webhook subscribe`, before any read.
        webhook::check_callback_url(desired, "callbackUrl")?;
        let current =
            paloma_graph::lookup::current_callback_url(cx.client, waba, cx.scope.phone_number_id())
                .await?;
        if current.as_deref() != Some(desired) {
            let token = verify_token.ok_or_else(|| {
                Error::validation("Webhook change needs a 'verifyToken' in the spec (a secret), or use `paloma webhook subscribe`")
            })?;
            plan.changes.push(format!(
                "callback_url {} -> {desired}",
                current.as_deref().unwrap_or("(none)")
            ));
            preview.insert(
                "override".into(),
                json!({ "override_callback_uri": desired, "verify_token": "******" }),
            );
            plan.requests.push(webhook::subscribe(waba, desired, token));
            callback_changes = true;
        }
    }

    let fields_change = plan_fields(cx, spec, verify_token, &mut plan, &mut preview).await?;

    if !plan.requests.is_empty() {
        plan.preview = Some(Value::Object(preview));
        // The same guards as `webhook subscribe` and `webhook fields set`: either changes
        // what production receives.
        plan.confirm = Some(match (callback_changes, fields_change) {
            (true, true) => webhook::SUBSCRIBE_AND_FIELDS_CONFIRM,
            (true, false) => webhook::SUBSCRIBE_CONFIRM,
            _ => webhook::FIELDS_CONFIRM,
        });
    }
    Ok(plan)
}

/// The app-level fields part of a plan; whether it changes anything.
async fn plan_fields(
    cx: Cx<'_>,
    spec: &Value,
    verify_token: Option<&str>,
    plan: &mut KindPlan,
    preview: &mut Map<String, Value>,
) -> Result<bool> {
    let Some(Value::Array(items)) = spec.get("fields") else {
        return Ok(false);
    };
    {
        let mut desired: Vec<String> = Vec::new();
        for f in items
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|f| !f.is_empty())
        {
            if !desired.iter().any(|d| d == f) {
                desired.push(f.to_owned());
            }
        }
        let (app, subs) = subscriptions(cx).await?;
        let app_id = app.id().to_owned();
        let (added, removed) = webhook::fields_diff(&webhook::subscribed_fields(&subs), &desired);
        if !added.is_empty() || !removed.is_empty() {
            // Only new names: a field the app already has, which `export` wrote out, may be
            // one Meta added after this list was made, and must not break a re-apply.
            let unknown: Vec<&str> = added
                .iter()
                .map(String::as_str)
                .filter(|f| !webhook::AVAILABLE_FIELDS.contains(f))
                .collect();
            if !unknown.is_empty() {
                return Err(Error::validation(format!(
                    "unknown webhook field: {}; `paloma webhook fields list` lists them",
                    unknown.join(", ")
                )));
            }
            // Only the app's own default callback: `callbackUrl` is a WABA or number override,
            // and sending it here would make it every WABA's default.
            let callback = webhook::app_callback_url(&subs);
            if !added.is_empty() {
                check_app_callback(&app_id, callback.as_deref(), verify_token)?;
            }
            plan.changes.push(format!(
                "fields +[{}] -[{}] on {}",
                added.join(", "),
                removed.join(", "),
                describe(&app)
            ));
            // Meta's POST only adds, so a removal is its own DELETE.
            if !added.is_empty() {
                let mut body = json!({ "object": "whatsapp_business_account", "fields": desired });
                if let Some(c) = &callback {
                    body["callback_url"] = c.clone().into();
                }
                preview.insert("subscription".into(), body);
                // The app's own callback goes back unchanged, with the spec's token: Meta
                // verifies that endpoint with it, so it must be the token the app expects.
                plan.requests.push(webhook::add_app_subscriptions(
                    &app_id,
                    &desired,
                    callback.as_deref(),
                    verify_token,
                ));
            }
            if !removed.is_empty() {
                preview.insert(
                    "unsubscribe".into(),
                    json!({ "object": "whatsapp_business_account", "fields": removed }),
                );
                plan.requests
                    .push(webhook::remove_app_subscription_fields(&app_id, &removed));
            }
            return Ok(true);
        }
    }
    Ok(false)
}

fn spec_text<'a>(spec: &'a Value, key: &str) -> Option<&'a str> {
    spec.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Adding fields resends the app's own callback, so it needs one, and Graph takes
/// `callback_url` and `verify_token` together or not at all (#194), checking the app's
/// endpoint with the token. Refused before any write.
fn check_app_callback(app_id: &str, callback: Option<&str>, token: Option<&str>) -> Result<()> {
    match (callback, token) {
        (None, _) => Err(no_app_default(app_id)),
        (Some(_), None) => Err(no_app_token(app_id)),
        (Some(_), Some(_)) => Ok(()),
    }
}

fn no_app_token(app_id: &str) -> Error {
    Error::validation(format!(
        "adding fields resends app {app_id}'s default callback, which Graph accepts only with \
         its verify token; add 'verifyToken' to the spec, or use `paloma webhook fields set \
         --callback-url <URL> --verify-token-stdin --app-id {app_id}`"
    ))
}

/// Adding fields needs the app's default callback, which this kind never sets.
fn no_app_default(app_id: &str) -> Error {
    Error::validation(format!(
        "app {app_id} has no default webhook callback URL, and adding fields would need one; \
         set it with `paloma webhook fields set --callback-url <URL> --app-id {app_id}` first"
    ))
}
