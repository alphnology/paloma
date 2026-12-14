//! `paloma calling` contract tests.

use crate::common::*;

#[tokio::test]
async fn calling_hours_set_sends_the_whole_schedule_and_confirms() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    Mock::given(method("POST"))
        .and(path(format!("/{V}/111/settings")))
        .and(body_json(
            json!({"messaging_product":"whatsapp","calling":{"call_hours":{
                "status":"ENABLED","timezone_id":"America/Santo_Domingo",
                "weekly_operating_hours":[
                    {"day_of_week":"MONDAY","open_time":"0900","close_time":"1700"},
                    {"day_of_week":"TUESDAY","open_time":"1000","close_time":"1200"},
                ],
                "holiday_schedule":[{"date":"2026-12-25","start_time":"0000","end_time":"2359"}],
            }}}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success":true})))
        .expect(1)
        .mount(&graph)
        .await;
    let args = [
        "calling",
        "hours",
        "set",
        "--timezone",
        "America/Santo_Domingo",
        "--open",
        "tuesday=1000-1200",
        "--open",
        "MONDAY=0900-1700",
        "--holiday",
        "2026-12-25=0000-2359",
    ];
    paloma(Some(&graph), &home)
        .env("PALOMA_PHONE_NUMBER_ID", "111")
        .args(args)
        .assert()
        .code(5)
        .stderr(predicate::str::contains("--yes"));
    paloma(Some(&graph), &home)
        .env("PALOMA_PHONE_NUMBER_ID", "111")
        .args(args)
        .arg("--yes")
        .assert()
        .success();
}

#[tokio::test]
async fn calling_hours_disable_keeps_the_saved_schedule() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    let schedule = json!({"timezone_id":"Asia/Singapore",
        "weekly_operating_hours":[{"day_of_week":"MONDAY","open_time":"0900","close_time":"1700"}],
        "holiday_schedule":[{"date":"2026-12-25","start_time":"0000","end_time":"2359"}]});
    let mut enabled = schedule.clone();
    enabled["status"] = json!("ENABLED");
    let mut disabled = schedule;
    disabled["status"] = json!("DISABLED");
    Mock::given(method("GET"))
        .and(path(format!("/{V}/111/settings")))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"calling":{"call_hours":enabled}})),
        )
        .mount(&graph)
        .await;
    Mock::given(method("POST"))
        .and(path(format!("/{V}/111/settings")))
        .and(body_json(
            json!({"messaging_product":"whatsapp","calling":{"call_hours":disabled}}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success":true})))
        .expect(1)
        .mount(&graph)
        .await;
    paloma(Some(&graph), &home)
        .env("PALOMA_PHONE_NUMBER_ID", "111")
        .args(["calling", "hours", "get", "-q"])
        .assert()
        .success()
        .stdout("ENABLED\n");
    paloma(Some(&graph), &home)
        .env("PALOMA_PHONE_NUMBER_ID", "111")
        .args(["calling", "hours", "disable", "--yes"])
        .assert()
        .success();
}

#[tokio::test]
async fn calling_hours_disable_writes_nothing_without_a_schedule() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    Mock::given(method("GET"))
        .and(path(format!("/{V}/111/settings")))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"calling":{"status":"ENABLED"}})),
        )
        .mount(&graph)
        .await;
    paloma(Some(&graph), &home)
        .env("PALOMA_PHONE_NUMBER_ID", "111")
        .args(["calling", "hours", "disable"])
        .assert()
        .success()
        .stderr(predicate::str::contains("aren't set"));
    assert_eq!(
        subscription_writes(&graph.received_requests().await.unwrap()),
        0
    );
}

#[tokio::test]
async fn calling_permission_addresses_phones_and_bsuids() {
    for (user, param, value) in [
        ("+15551234567", "user_wa_id", "15551234567"),
        ("US.1349", "recipient", "US.1349"),
    ] {
        let graph = MockServer::start().await;
        let home = TempDir::new().unwrap();
        Mock::given(method("GET"))
            .and(path(format!("/{V}/111/call_permissions")))
            .and(query_param(param, value))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "messaging_product":"whatsapp",
                "permission":{"status":"no_permission"},
                "actions":[],
            })))
            .expect(1)
            .mount(&graph)
            .await;
        paloma(Some(&graph), &home)
            .env("PALOMA_PHONE_NUMBER_ID", "111")
            .args(["calling", "permission", user, "-q"])
            .assert()
            .success()
            .stdout("no_permission\n");
    }
}

#[tokio::test]
async fn calling_analytics_builds_the_field_expansion() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    Mock::given(method("GET"))
        .and(path(format!("/{V}/222")))
        .and(query_param(
            "fields",
            r#"call_analytics.start(1759276800).end(1761955200).granularity(MONTHLY).country_codes(["DO"]).directions(["USER_INITIATED"]).dimensions(["country"]).metric_types(["COUNT","AVERAGE_DURATION"])"#,
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "call_analytics":{"granularity":"MONTHLY","data_points":[
                {"start":1,"end":2,"count":35,"cost":0.47,"average_duration":106}]},
            "id":"222",
        })))
        .expect(1)
        .mount(&graph)
        .await;
    paloma(Some(&graph), &home)
        .args([
            "calling",
            "analytics",
            "--start",
            "2025-10-01",
            "--end",
            "2025-11-01",
            "--granularity",
            "month",
            "--country",
            "DO",
            "--direction",
            "user-initiated",
            "--dimension",
            "country",
            "--metric",
            "count,average-duration",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("AVERAGE DURATION").and(predicate::str::contains("106")));
}

#[tokio::test]
async fn calling_reads_and_hours_reject_bad_input_before_context_or_network() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    for args in [
        vec!["calling", "permission", "not-a-number"],
        vec!["calling", "analytics", "--start", "nope", "--end", "2"],
        vec!["calling", "analytics", "--start", "5", "--end", "2"],
        vec![
            "calling",
            "analytics",
            "--start",
            "1",
            "--end",
            "2",
            "--country",
            "do",
        ],
        vec![
            "calling",
            "hours",
            "set",
            "--timezone",
            " ",
            "--open",
            "MONDAY=0900-1700",
            "--yes",
        ],
        vec![
            "calling",
            "hours",
            "set",
            "--timezone",
            "UTC",
            "--open",
            "MONDAY=1700-0900",
            "--yes",
        ],
        vec![
            "calling",
            "hours",
            "set",
            "--timezone",
            "UTC",
            "--open",
            "MONDAY=0900-1700",
            "--holiday",
            "2026-13-01=0000-2359",
            "--yes",
        ],
    ] {
        paloma(Some(&graph), &home)
            .env_remove("PALOMA_PHONE_NUMBER_ID")
            .env_remove("PALOMA_WABA_ID")
            .args(&args)
            .assert()
            .code(5)
            .stdout("");
    }
    assert!(graph.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn calling_set_restricts_icons_and_sets_srtp() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    for calling in [
        json!({"call_icons":{"restrict_to_user_countries":["DO","US"]},"srtp_key_exchange_protocol":"SDES"}),
        json!({"call_icons":{"restrict_to_user_countries":[]}}),
    ] {
        Mock::given(method("POST"))
            .and(path(format!("/{V}/{PHONE}/settings")))
            .and(body_json(
                json!({"messaging_product":"whatsapp","calling":calling}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success":true})))
            .expect(1)
            .mount(&graph)
            .await;
    }
    paloma(Some(&graph), &home)
        .args([
            "calling",
            "set",
            "--icon-country",
            "do, US",
            "--srtp",
            "sdes",
        ])
        .assert()
        .success();
    paloma(Some(&graph), &home)
        .args(["calling", "set", "--icon-everywhere"])
        .assert()
        .success();
}

#[tokio::test]
async fn calling_permission_mode_on_set_and_enable() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    for calling in [
        json!({"call_permission_mode":"ALLOW_UNLESS_PERMISSION_REVOKED"}),
        json!({"status":"ENABLED","call_permission_mode":"ALLOW_UNLESS_PERMISSION_REVOKED"}),
        json!({"status":"ENABLED"}),
        json!({"call_permission_mode":"ALLOW_APPROVED_PERMISSION_ONLY"}),
    ] {
        Mock::given(method("POST"))
            .and(path(format!("/{V}/{PHONE}/settings")))
            .and(body_json(
                json!({"messaging_product":"whatsapp","calling":calling}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success":true})))
            .expect(1)
            .mount(&graph)
            .await;
    }
    // Short names and Meta's own values both work.
    paloma(Some(&graph), &home)
        .args(["calling", "set", "--permission-mode", "unless-revoked"])
        .assert()
        .success();
    paloma(Some(&graph), &home)
        .args([
            "calling",
            "enable",
            "--permission-mode",
            "allow_unless_permission_revoked",
        ])
        .assert()
        .success();
    paloma(Some(&graph), &home)
        .args(["calling", "enable"])
        .assert()
        .success();
    paloma(Some(&graph), &home)
        .args(["calling", "set", "--permission-mode", "approved-only"])
        .assert()
        .success();
    // Dry-run prints the one combined body and sends nothing (every mock expects exactly 1).
    paloma(Some(&graph), &home)
        .args([
            "calling",
            "enable",
            "--permission-mode",
            "unless-revoked",
            "--dry-run",
            "-o",
            "json",
        ])
        .assert()
        .success()
        .stdout(
            predicate::str::contains(
                r#""call_permission_mode": "ALLOW_UNLESS_PERMISSION_REVOKED""#,
            )
            .and(predicate::str::contains(r#""status": "ENABLED""#)),
        );
    // Bad values and --file are usage errors that spend no request.
    paloma(Some(&graph), &home)
        .args(["calling", "set", "--permission-mode", "always"])
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains("approved-only, unless-revoked"));
    paloma(Some(&graph), &home)
        .args([
            "calling",
            "set",
            "--permission-mode",
            "approved-only",
            "-f",
            "x.json",
        ])
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains("--file"));
}

#[tokio::test]
async fn calling_ineligible_permission_mode_explains_138039() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    Mock::given(method("POST"))
        .and(path(format!("/{V}/{PHONE}/settings")))
        .and(body_json(json!({"messaging_product":"whatsapp",
            "calling":{"call_permission_mode":"ALLOW_UNLESS_PERMISSION_REVOKED"}})))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({"error":{
            "message":"Calling not available",
            "code":138_039,
            "error_data":{"details":"Number not eligible for quality-based calling"},
        }})))
        .expect(1)
        .mount(&graph)
        .await;
    paloma(Some(&graph), &home)
        .args(["calling", "set", "--permission-mode", "unless-revoked"])
        .assert()
        .code(1)
        .stdout("")
        .stderr(
            predicate::str::contains("not eligible").and(predicate::str::contains("approved-only")),
        );
}

#[tokio::test]
async fn calling_set_pairs_callback_permission_and_leaves_status_to_enable() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    for (flag, value) in [
        ("--callback-permission", "ENABLED"),
        ("--no-callback-permission", "DISABLED"),
    ] {
        Mock::given(method("POST"))
            .and(path(format!("/{V}/{PHONE}/settings")))
            .and(body_json(json!({
                "messaging_product":"whatsapp",
                "calling":{"callback_permission_status":value},
            })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success":true})))
            .expect(1)
            .mount(&graph)
            .await;
        paloma(Some(&graph), &home)
            .args(["calling", "set", flag])
            .assert()
            .success();
    }
    for args in [
        &["calling", "set", "--status", "ENABLED"][..],
        &["calling", "set", "--callback-permission", "ENABLED"],
    ] {
        paloma(Some(&graph), &home)
            .args(args)
            .assert()
            .code(2)
            .stdout("");
    }
}

#[tokio::test]
async fn calling_sip_set_splits_servers_on_commas() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    Mock::given(method("POST"))
        .and(path(format!("/{V}/{PHONE}/settings")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success":true})))
        .expect(1)
        .mount(&graph)
        .await;
    paloma(Some(&graph), &home)
        .args([
            "calling",
            "sip",
            "set",
            "--server",
            "a.example.com,b.example.com:5060",
        ])
        .assert()
        .success();
    let body: Value =
        serde_json::from_slice(&graph.received_requests().await.unwrap()[0].body).unwrap();
    assert!(
        body["calling"]["sip"].get("webhook_delivery").is_none(),
        "no flag, no webhook_delivery"
    );
    let hosts: Vec<_> = body["calling"]["sip"]["servers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["hostname"].clone(), s["port"].clone()))
        .collect();
    assert_eq!(
        hosts,
        [
            (json!("a.example.com"), json!(5061)),
            (json!("b.example.com"), json!(5060)),
        ]
    );
}

#[tokio::test]
async fn calling_sip_set_webhooks_pair_confirms_turning_off() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    for delivery in ["ENABLED", "DISABLED"] {
        Mock::given(method("POST"))
            .and(path(format!("/{V}/{PHONE}/settings")))
            .and(body_json(
                json!({"messaging_product":"whatsapp","calling":{"sip":{
                    "status":"ENABLED",
                    "servers":[{"hostname":"h","port":5061}],
                    "webhook_delivery":delivery,
                }}}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success":true})))
            .expect(1)
            .mount(&graph)
            .await;
    }
    let sip_set = ["calling", "sip", "set", "--server", "h"];
    paloma(Some(&graph), &home)
        .args(sip_set)
        .arg("--webhooks")
        .assert()
        .success();
    // Turning delivery off confirms: refused without a TTY (exit 5), sent under --yes.
    paloma(Some(&graph), &home)
        .args(sip_set)
        .arg("--no-webhooks")
        .assert()
        .code(5)
        .stdout("")
        .stderr(predicate::str::contains("--yes"));
    paloma(Some(&graph), &home)
        .args(sip_set)
        .args(["--no-webhooks", "--yes"])
        .assert()
        .success();
}

#[test]
fn calling_settings_refuse_bad_input_before_context() {
    let home = TempDir::new().unwrap();
    let cases: [&[&str]; 5] = [
        &["set", "--icon-country", "USA"],
        &[
            "voicemail",
            "set",
            "--trigger",
            "timeout",
            "--announcement",
            "1",
        ],
        &[
            "voicemail",
            "set",
            "--trigger",
            "reject",
            "--ring-seconds",
            "5",
            "--announcement",
            "1",
        ],
        &[
            "voicemail",
            "set",
            "--trigger",
            "timeout",
            "--ring-seconds",
            "31",
            "--announcement",
            "1",
        ],
        &[
            "voicemail",
            "set",
            "--trigger",
            "reject",
            "--announcement",
            "media-1",
        ],
    ];
    for args in cases {
        paloma(None, &home)
            .env_remove("PALOMA_PHONE_NUMBER_ID")
            .env_remove("PALOMA_TOKEN")
            .arg("calling")
            .args(args)
            .assert()
            .code(5);
    }
}

#[tokio::test]
async fn calling_voicemail_set_and_disable() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    for voicemail in [
        json!({"status":"ENABLED","triggers":["REJECT","TIMEOUT"],
               "audio":{"default":{"announcement_media_id":938_884_519_013_664_u64,"timeout_seconds":20}}}),
        json!({"status":"DISABLED"}),
    ] {
        Mock::given(method("POST"))
            .and(path(format!("/{V}/{PHONE}/settings")))
            .and(body_json(
                json!({"messaging_product":"whatsapp","calling":{"voicemail":voicemail}}),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success":true})))
            .expect(1)
            .mount(&graph)
            .await;
    }
    paloma(Some(&graph), &home)
        .args([
            "calling",
            "voicemail",
            "set",
            "--trigger",
            "reject,timeout",
            "--trigger",
            "REJECT",
            "--ring-seconds",
            "20",
            "--announcement",
            "938884519013664",
        ])
        .assert()
        .success()
        .stderr(predicate::str::contains("call hours"));
    paloma(Some(&graph), &home)
        .args(["calling", "voicemail", "disable", "--yes"])
        .assert()
        .success();
}

async fn mount_call_action(graph: &MockServer, body: Value) {
    Mock::given(method("POST"))
        .and(path(format!("/{V}/{PHONE}/calls")))
        .and(body_json(body))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"messaging_product":"whatsapp","success":true})),
        )
        .expect(1)
        .mount(graph)
        .await;
}

#[tokio::test]
async fn calling_call_reject_and_terminate_post_the_action() {
    for action in ["reject", "terminate"] {
        let graph = MockServer::start().await;
        let home = TempDir::new().unwrap();
        mount_call_action(
            &graph,
            json!({"messaging_product":"whatsapp","call_id":"wacid.X","action":action}),
        )
        .await;
        paloma(Some(&graph), &home)
            .args(["calling", "call", action, "wacid.X", "--yes"])
            .assert()
            .success();
    }
}

#[tokio::test]
async fn calling_call_carries_the_messaging_account() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    mount_call_action(
        &graph,
        json!({"messaging_product":"whatsapp","call_id":"wacid.X","action":"terminate",
            "messaging_account_id":"777"}),
    )
    .await;
    paloma(Some(&graph), &home)
        .args(["calling", "call", "terminate", "wacid.X", "--yes"])
        .args(["--messaging-account-id", "777"])
        .assert()
        .success();
}

#[tokio::test]
async fn calling_call_quiet_prints_the_call_id() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    mount_call_action(
        &graph,
        json!({"messaging_product":"whatsapp","call_id":"wacid.X","action":"reject"}),
    )
    .await;
    paloma(Some(&graph), &home)
        .args(["calling", "call", "reject", "wacid.X", "--yes", "-q"])
        .assert()
        .success()
        .stdout("wacid.X\n");
}

#[tokio::test]
async fn calling_call_confirms_and_validates_before_sending() {
    let graph = MockServer::start().await;
    let home = TempDir::new().unwrap();
    // No TTY and no --yes: refused, nothing on stdout.
    paloma(Some(&graph), &home)
        .args(["calling", "call", "terminate", "wacid.X"])
        .assert()
        .code(5)
        .stdout("")
        .stderr(predicate::str::contains("--yes"));
    // Not a call id: exit 5 before any request.
    paloma(Some(&graph), &home)
        .args(["calling", "call", "reject", "not-a-call", "--yes"])
        .assert()
        .code(5)
        .stdout("")
        .stderr(predicate::str::contains("wacid."));
    // --dry-run prints the request and sends nothing.
    paloma(Some(&graph), &home)
        .args([
            "calling",
            "call",
            "reject",
            "wacid.X",
            "--dry-run",
            "-o",
            "json",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(r#""action": "reject""#));
    assert!(graph.received_requests().await.unwrap().is_empty());
}
