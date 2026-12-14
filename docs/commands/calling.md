# `paloma calling`

Read and update the WhatsApp Business Calling configuration on the sender number,
via the Cloud API `/{phone-number-id}/settings` node (the `calling` object).

```
paloma calling <verb> [flags]
```

This covers the calling **configuration**, plus the two call actions that need no media
stack: rejecting and ending a live call (`paloma calling call`). Placing and answering calls
needs an SDP offer or answer from a live WebRTC stack, so it is not implemented.

## `paloma calling get`

Show the current calling config (status, call-icon visibility, callback
permission, call permission mode, call hours, SIP, audio codecs, voicemail). To hear about
changes to these settings, including the permission mode, subscribe to the
`account_settings_update` webhook field.

```bash
paloma calling get
paloma calling get -o json | jq '.calling'
paloma calling get --sip-credentials   # include SIP passwords in the output
```

## `paloma calling enable` / `disable`

Turn calling on or off for the active number.

```bash
paloma calling enable
paloma calling enable --permission-mode unless-revoked   # and opt in, in one request
paloma calling disable              # confirms; --yes to skip
```

`--permission-mode` is the same setting as on `calling set`. Without it, `enable` keeps the
current mode. When no mode was ever set, Meta picks `unless-revoked` for numbers eligible for
quality-based calling, and `approved-only` for the rest unless the number was already set up to
call without prior approval.

## `paloma calling set`

Update part of the config. Turn calling itself on or off with `calling enable` and
`calling disable`. For settings without a flag, such as `video`, use the `--file` escape
hatch with a full `calling` object. Enum values are case-insensitive. Like the matching
commands, a `--file` that turns calling, SIP, SIP call webhooks or voicemail off or empties
the codecs confirms first.

| Flag | Values |
|------|--------|
| `--call-icon` | `DEFAULT` \| `DISABLE_ALL` |
| `--callback-permission`, `--no-callback-permission` | Let people grant callback permission by calling you, or stop it |
| `--icon-country <CC,...>` | Show the call button only to people whose phone numbers are from these countries |
| `--icon-everywhere` | Show the call button in every country again |
| `--srtp` | `DTLS` (Meta's default) \| `SDES`, the SRTP key exchange for SIP calls |
| `--permission-mode` | `approved-only` \| `unless-revoked` (or Meta's `ALLOW_APPROVED_PERMISSION_ONLY` \| `ALLOW_UNLESS_PERMISSION_REVOKED`): call only people who approved it, or opt in to quality-based calling |
| `--file <json>` | A full `calling` object (mutually exclusive with the flags above) |

```bash
paloma calling set --call-icon DISABLE_ALL
paloma calling set --callback-permission
paloma calling set --icon-country DO,US
paloma calling set --srtp SDES
paloma calling set --permission-mode approved-only     # opt out of quality-based calling

# other settings through the escape hatch
paloma calling set --file calling.json
```

`--icon-country` takes two-letter codes, repeated or comma-separated, and a bad code exits `5`
before any request. It goes by the country of the person's phone number, not where they are.
Meta doesn't return `srtp_key_exchange_protocol` in `calling get` until it's been set.

`unless-revoked` opts in to quality-based business-initiated calling. The number must be eligible,
have calling enabled and have business-initiated calling available, so to switch calling on and
opt in together use `calling enable --permission-mode unless-revoked`. Meta refuses a number
that isn't eligible, or was recently restricted for calling quality, with error 138039 (exit `1`,
with Meta's reason). Meta's other calling availability errors apply when calling or
business-initiated calling isn't available. `approved-only` works on any number. It doesn't turn
calling off or revoke the permissions people already gave.

All writes support `--dry-run`, which prints the exact POST body without sending.
Partial updates are merged server-side, so you only send the fields you change.

## `paloma calling sip`

Configure the SIP server(s) calls are routed to. `set` does a full replace of the
server list; `--server` takes `host` or `host:port` (port defaults to 5061), and you can
repeat it or use commas. `--enable-calling` flips `calling.status` to ENABLED in the same request.

`--webhooks` turns on SIP call webhooks (`sip.webhook_delivery`, off by default), and
`--no-webhooks` turns them off and confirms. Meta's settings read doesn't report
`webhook_delivery`, and its docs don't say whether a `sip` write without it keeps the old
value, so pass `--webhooks` every time you run `set` on a number that uses them.

```bash
paloma calling sip set --server pbx.acme.com:5061 --enable-calling
paloma calling sip set --server pbx.acme.com --tgrp sales --context support
paloma calling sip set --server pbx.acme.com --webhooks
paloma calling sip disable          # confirms
```

> Enabling SIP routes calls as SIP INVITEs to your server, so Graph call signalling
> (`connect` with SDP, pre-accept, accept) stops working on the number. With `--webhooks`, and
> a subscription to the `calls` webhook field, Meta still sends `call_created` and `terminate`
> for SIP calls. These carry no SDP, so they let your messaging system log calls but not
> answer them. Match them to SIP sessions with the `x-wa-meta-wacid` header. The Meta-generated SIP
> password is read with `paloma calling get --sip-credentials`; `app_id` and the
> password are managed by Meta and are never sent on a write.

## `paloma calling codecs`

Set the additional audio codecs (a full replace). Valid values are `PCMA` and
`PCMU`; OPUS is the default codec and is always present, so it is not listed.

```bash
paloma calling codecs set PCMA PCMU
paloma calling codecs clear          # additional_codecs -> [], confirms
```

## `paloma calling voicemail`

```bash
GREETING=$(paloma media upload ./greeting.ogg --voicemail-announcement -q)
paloma calling voicemail set --trigger reject,timeout --ring-seconds 20 --announcement "$GREETING"
paloma calling voicemail disable    # confirms
```

When voicemail is on, Meta answers missed or rejected calls, plays the greeting, records a
message, and delivers it as an audio message on the `messages` webhook. That message's id is the
call's id (`wacid.…`), not a `wamid`. The triggers are:

- `reject`: you reject the call.
- `timeout`: nobody accepts or rejects it within `--ring-seconds` (0 to 30).

`--trigger timeout` needs `--ring-seconds`, because Meta ignores the trigger without it, and
`--ring-seconds` without that trigger exits `5` too. The greeting comes from
[`media upload --voicemail-announcement`](media.md#voicemail-announcements). Calling must be
enabled, and Meta advises turning [call hours](#paloma-calling-hours) off, because people can't
call outside them; `set` notes this on stderr.

## `paloma calling hours`

```bash
paloma calling hours get
paloma calling hours set --timezone America/Santo_Domingo \
  --open monday=0900-1200 --open monday=1300-1700 --open tuesday=0900-1700 \
  --holiday 2026-12-25=0000-2359 --yes
paloma calling hours disable --yes
```

`set` replaces the whole schedule and confirms first. People can't call outside these hours, and
any holiday you leave out is deleted, because that's how Meta applies the setting. Each `--open`
is `DAY=HHMM-HHMM` in 24-hour time (repeat it or use commas), with at most 2 non-overlapping periods per day. Each `--holiday`
is `YYYY-MM-DD=HHMM-HHMM`, at most 20 in total. Bad schedules exit `5` before any request.

`disable` accepts calls at any time. It reads the current schedule first and sends it back, even
under `--dry-run`, because Meta requires it and would otherwise delete your holidays. `get -q`
prints the status.

## `paloma calling permission`

```bash
paloma calling permission 15551234567 -o json
paloma calling permission US.13491208655302741918 -q     # just the status
```

Shows whether you can call this person, and how much of each limit is used for sending permission
requests and starting calls. A successful read exits `0` even when the status is `no_permission`.
On a number using quality-based calling, Meta also reports `permanent` when nothing is stored,
so there `permanent` means callable and doesn't by itself show that the person approved.

## `paloma calling call`

```bash
paloma calling call reject wacid.ABGGFjFVU2AfAgo6V-Hc5eCgK5Gh --yes
paloma calling call terminate wacid.ABGGFjFVU2AfAgo6V-Hc5eCgK5Gh --yes -q   # prints the call id
```

`reject` refuses an incoming call that hasn't been accepted; `terminate` ends an active one. Both
`POST /{phone-number-id}/calls` and work only on a number that uses Graph call signalling (SIP
off); with SIP on, your SIP server controls the call.

- The call id (`wacid.…`) comes from the `calls` webhook; watch for it with
  `paloma webhook listen`. An id that doesn't start with `wacid.` exits `5` before any request.
- Reject within about 30 to 60 seconds of the connect webhook. After that, WhatsApp ends the call
  as "Not Answered" on its own and sends a terminate webhook.
- Send `terminate` even after an RTCP BYE in the media path, so the call is priced accurately.
  You don't need it when the caller hangs up.
- When your token reaches more than one Messaging account on the number, pass the global
  `--messaging-account-id` (or `PALOMA_MESSAGING_ACCOUNT_ID`), and use the same account on every
  request for the call.

Both cut off the caller, so they confirm: pass `--yes` in scripts, or they exit `5` without a
TTY. `-q` prints the call id.

## `paloma calling analytics`

```bash
paloma calling analytics --start 2026-10-01 --end 2026-11-01
paloma calling analytics --start 2026-10-01 --end 2026-11-01 --granularity month \
  --direction user-initiated --dimension country --metric count,cost -o json
```

Reads the WABA's call counts, costs and average durations. `--start` and `--end` take UNIX seconds
or `YYYY-MM-DD`, and `--granularity` is `half-hour`, `day` (default) or `month`. Filter with
`--phone`, `--country` and `--direction` (`user-initiated`, `business-initiated`), break
results down with `--dimension` (`phone`, `direction`, `country`), and choose `--metric` (`count`,
`cost`, `average-duration`). Each repeats or takes a comma-separated list. Tables show only the
time range and metrics, so use `-o json` to see a breakdown.
