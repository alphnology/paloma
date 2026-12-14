//! The callback Meta delivers to plus the app-level field subscription. With a phone number
//! in scope, `callbackUrl` is that number's own override, the level Meta delivers to first;
//! without one it's the WABA override.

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
    if let Some((_, url)) =
        paloma_graph::lookup::current_callback(cx.client, waba, cx.scope.phone_number_id())
            .await?
            .callback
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
        callback_changes =
            plan_callback(cx, waba, desired, verify_token, &mut plan, &mut preview).await?;
    }

    let fields_change = plan_fields(cx, spec, &mut plan, &mut preview).await?;

    if !plan.requests.is_empty() {
        plan.preview = Some(Value::Object(preview));
        // The same guards as `webhook subscribe` and `webhook fields set`: either changes
        // what production receives.
        let number = cx.scope.phone_number_id().is_some();
        plan.confirm = Some(match (callback_changes, fields_change, number) {
            (true, true, true) => webhook::NUMBER_CALLBACK_AND_FIELDS_CONFIRM,
            (true, false, true) => webhook::NUMBER_CALLBACK_CONFIRM,
            (true, true, false) => webhook::SUBSCRIBE_AND_FIELDS_CONFIRM,
            (true, false, false) => webhook::SUBSCRIBE_CONFIRM,
            _ => webhook::FIELDS_CONFIRM,
        });
    }
    Ok(plan)
}

/// The app-level fields part of a plan; whether it changes anything.
async fn plan_fields(
    cx: Cx<'_>,
    spec: &Value,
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
            let verify_token = spec_text(spec, "verify_token");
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

/// The callback part of a plan; whether it changes anything.
async fn plan_callback(
    cx: Cx<'_>,
    waba: &str,
    desired: &str,
    verify_token: Option<&str>,
    plan: &mut KindPlan,
    preview: &mut Map<String, Value>,
) -> Result<bool> {
    // The same checks as `webhook subscribe`, before any read.
    webhook::check_callback_url(desired, "callbackUrl")?;
    let phone = cx.scope.phone_number_id();
    let live = paloma_graph::lookup::current_callback(cx.client, waba, phone).await?;
    let current = live.callback;
    if current.as_ref().map(|(_, url)| url.as_str()) != Some(desired) {
        let token = verify_token.ok_or_else(|| {
                Error::validation("Webhook change needs a 'verifyToken' in the spec (a secret), or use `paloma webhook subscribe`")
            })?;
        if phone.is_some() && !live.app_subscribed {
            return Err(Error::validation(format!(
                "no app is subscribed to WABA {waba}, and Meta needs one before a number can \
                 have its own callback; run `paloma webhook subscribe` first"
            )));
        }
        // Write the level Meta delivers to first: the number's own override when there's
        // a number, or a WABA override it would still shadow. The line names the target,
        // and the level the current URL comes from.
        let target = phone.map_or_else(|| format!("waba {waba}"), |p| format!("number {p}"));
        let from = current.as_ref().map_or_else(
            || "(none)".to_owned(),
            |(at, url)| format!("{url} ({})", at.as_str()),
        );
        plan.changes
            .push(format!("{target} callback_url {from} -> {desired}"));
        let hidden = json!({ "override_callback_uri": desired, "verify_token": "******" });
        if let Some(phone) = phone {
            preview.insert("number_override".into(), hidden);
            plan.requests
                .push(webhook::number_callback(phone, desired, Some(token)));
        } else {
            preview.insert("override".into(), hidden);
            plan.requests.push(webhook::subscribe(waba, desired, token));
        }
        return Ok(true);
    }
    Ok(false)
}
