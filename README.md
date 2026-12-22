<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/paloma-wordmark-dark.svg">
  <img alt="Paloma" src="assets/paloma-wordmark-light.svg" width="340">
</picture>

**Carry your message.**

### WhatsApp Cloud API CLI & Infrastructure as Code

Send messages and templates, configure calling and webhooks, and manage your whole
WhatsApp Business setup as version-controlled YAML, from your terminal.

[![CI](https://github.com/alphnology/paloma/actions/workflows/ci.yml/badge.svg)](https://github.com/alphnology/paloma/actions/workflows/ci.yml)
[![GitHub release](https://img.shields.io/github/v/release/alphnology/paloma)](https://github.com/alphnology/paloma/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-orange)](https://www.rust-lang.org/)

[**Quick start**](#quick-start) · [**Setup as code**](#your-whatsapp-setup-as-code) · [**Use cases**](#what-can-you-build) · [**Commands**](#everything-it-covers) · [**AI agents**](#use-it-from-an-ai-agent) · [**Docs**](#documentation)

*One 5 MB binary · tokens in your OS keyring · `apply` it twice, nothing changes*

</div>

---

```console
$ paloma send text 15551234567 "Your order is ready 🎉" -q
wamid.HBgLMTU1NTEyMzQ1NjcVAgARGBI5QTNDQTVCM0I2RjI0RTg4AA==
```

Talking to WhatsApp through the Graph API by hand means building nested JSON, copying
phone-number IDs between browser tabs, pasting tokens into `curl`, and clicking
through Meta's dashboard to set up calling or webhooks. Then doing it all again for
staging. Paloma turns each of those jobs into one command, and your account settings
into a file you can review in a pull request.

> Paloma talks to the **real** WhatsApp Cloud API (`graph.facebook.com`). It's not an
> emulator, it doesn't use the WhatsApp Web protocol, and it isn't a SIP server. Meta's
> permissions, policies and charges still apply. To run your code against a local
> emulator instead, with no Meta account, see its companion,
> [Palomar](https://github.com/alphnology/palomar).

## Quick start

**1. Install.** Choose the method for your platform.

**Homebrew (macOS and Linux)**

```bash
brew install alphnology/tap/paloma
paloma --version
```

Homebrew installs the release binary, man pages and Bash, Zsh and Fish completions.
To update later, run `brew update && brew upgrade paloma`.

**Install script (macOS and Linux)**

```sh
curl -fsSL https://raw.githubusercontent.com/alphnology/paloma/main/scripts/install.sh | sh
```

**Install script (Windows PowerShell)**

```powershell
& ([scriptblock]::Create((Invoke-RestMethod https://raw.githubusercontent.com/alphnology/paloma/main/scripts/install.ps1)))
```

The scripts verify release checksums and install for your user. Add the printed
installation directory to `PATH`, then run `paloma --version`. For a pinned version,
custom directory, or downloading the script for review, see
[Installation](docs/installation.md#install-scripts).

**Binary download (macOS, Linux and Windows)**

Download and unpack the archive matching your operating system and architecture from
[GitHub Releases](https://github.com/alphnology/paloma/releases/latest). Put `paloma`
(`paloma.exe` on Windows) on your `PATH`; man pages and completions are included.
See [Installation](docs/installation.md) for platform details.

<details>
<summary>Build from source</summary>

With a Rust toolchain installed:

```bash
git clone https://github.com/alphnology/paloma.git
cd paloma
cargo install --path crates/paloma-cli
paloma --version
```

For manually installed binaries, generate optional shell completions with
`paloma completion zsh` (see [shell completion](docs/commands/completion.md)).

</details>

**2. Configure.** You need a Cloud API access token, your WhatsApp Business Account ID
and a phone-number ID:

```bash
paloma configure            # prompts for the token (hidden) and your IDs
```

The token goes into your OS keyring; the config file keeps only IDs. In CI, skip this
and set `PALOMA_TOKEN` plus the `PALOMA_*` IDs instead.

**3. Send your first message.**

```bash
paloma send text 15551234567 "Hello from Paloma!"
paloma send template 15551234567 order_ready --language en_US --body-var Alex --body-var "#4821"
```

Free-form messages only reach people inside the 24-hour customer-service window;
outside it, send an approved template. Full walkthrough:
[Getting started](docs/getting-started.md) · [Installation](docs/installation.md).

## A 30-second tour

```bash
# Send anything: text, templates, media, locations, contacts, buttons, lists, reactions
paloma send text 15551234567 "On it!" --reply-to wamid.HBgL...
paloma send template 15551234567 order_ready --language en_US --body-var Hector --body-var "#4821"
paloma send image 15551234567 --file ./flyer.jpg --caption "This week's specials"   # uploads it for you

# Templates, end to end: create it, wait for Meta's approval, then send it
paloma template create --name order_ready --category UTILITY --language en_US \
      --body "Hi {{1}}, order {{2}} is ready" --example "Hector,#4821"
paloma template watch order_ready      # exits 0 on APPROVED, non-zero on REJECTED

# Your WhatsApp setup, as code
paloma export calling > calling.yaml   # snapshot what's live
paloma diff  -f calling.yaml           # what would change? (exit 1 on drift)
paloma apply -f calling.yaml           # change only that

# Webhooks, locally: listen, then fire a signed test event at it
paloma webhook listen --port 9000
paloma webhook simulate http://127.0.0.1:9000/webhook --event text-username

# Look before you leap: every write can print its exact request instead of sending it
paloma send text 15551234567 "test" --dry-run
```

## What can you build?

| Use case | What paloma gives you |
|----------|-----------------------|
| **WhatsApp DevOps** | Export live config, review YAML in pull requests, catch drift in CI, apply approved changes |
| **Messaging automation** | Text, media, interactive messages and approved templates from scripts, cron jobs and pipelines |
| **Template release workflows** | Create templates, `watch` for Meta's approval, keep them in sync as a managed set |
| **Calling + SIP operations** | Calling status, SIP servers, codecs, SRTP, voicemail, business hours and call permissions |
| **Webhook development** | Subscriptions and fields, a local listener, callback-URL verification, signed test events |
| **Multiple environments** | Separate staging and production profiles, one manifest parameterized per environment |

## Why paloma

- **One small binary, nothing to install around it.** No Node, Python, or JVM. A ~5 MB
  executable that starts in ~7 ms and runs as-is in CI or a Docker image, on macOS,
  Linux and Windows (x86_64 and arm64).
- **Your WhatsApp setup becomes a reviewable file.** Calling, SIP, the business
  profile, templates, webhooks: export them to YAML, commit them, and `apply`
  them idempotently. [Details below](#your-whatsapp-setup-as-code).
- **Secrets stay in the OS keyring.** Tokens go into the macOS Keychain, Windows
  Credential Manager, or Linux Secret Service. The config file holds only a reference.
- **Templates without hand-built JSON.** Fill `{{1}} {{2}}` with `--body-var`,
  create from a one-line body, and `watch` until Meta approves it.
- **Nothing is a surprise.** `--dry-run` on every write shows the method, URL and
  exact body. Commands that delete things ask first. `-v` logs each request.
- **Script-friendly.** Data goes to stdout and messages to stderr. `-q` prints just
  the ID, `-o json` pipes into `jq`, and each kind of failure has its own
  [exit code](#built-for-scripts).

## Your WhatsApp setup, as code

Setting up calling with a SIP server takes several API calls, which most people
make by clicking through a dashboard and nobody writes down. With paloma you describe
the state you want in a manifest, and paloma works out what has to change.

**1. Export what's live.** You get a manifest you can commit. Fields this kind supports
but that you haven't set appear as comments, so the file also shows what else you could configure:

```console
$ paloma export calling > calling.yaml
$ cat calling.yaml
apiVersion: paloma/v1
kind: Calling
metadata:
  phoneNumberId: '1556677889900'
spec:
  status: ENABLED
  callIconVisibility: DEFAULT
  callbackPermissionStatus: DISABLED
  sip:
    status: DISABLED
    servers: []
  # callIcons:
  #   restrictToUserCountries: []
  # srtpKeyExchangeProtocol:
  # audio:
  #   additionalCodecs: []
  # voicemail:
  #   status:
  #   triggers: []
  #   audio:
  #     default:
  #       announcementMediaId:
  #       timeoutSeconds:
```

**2. Edit it** to turn on SIP and callback permission, **then ask what would change.**
`diff` writes nothing and exits `1` when the live config differs from the file:

```console
$ paloma diff -f calling.yaml
Calling/1556677889900 drift:
  callback_permission_status: "DISABLED" -> "ENABLED"
  sip.status: "DISABLED" -> "ENABLED"
  sip.servers: [] -> [{"hostname":"pbx.example.com","port":5061}]
```

**3. Apply it.** Add `--dry-run` first if you want to see the exact request body:

```console
$ paloma apply -f calling.yaml
Calling/1556677889900 configured:
  callback_permission_status: "DISABLED" -> "ENABLED"
  sip.status: "DISABLED" -> "ENABLED"
  sip.servers: [] -> [{"hostname":"pbx.example.com","port":5061}]
```

**4. Run it again. Nothing happens.** That's the point:

```console
$ paloma apply -f calling.yaml
Calling/1556677889900 unchanged
```

### How paloma decides what to change

- It **reads the live config first** and compares only the fields your manifest sets.
  Anything you leave out stays as it is.
- It **sends a request only for kinds that actually differ.** Read-only and
  Meta-managed fields, like the app ID or the generated SIP password, don't count,
  so an exported file re-applies as `unchanged`.
- It **never deletes.** Templates missing from a manifest stay in your account. Deleting
  is always an explicit command (`paloma template delete`).

### What you can manage

One file can hold several manifests separated by `---`, so a whole number's setup can
live in one `whatsapp.yaml`.

| Kind | Manages |
|------|---------|
| `PhoneSettings` | Local storage and customer identity-key checks |
| `Account` | WABA name and timezone (excludes irreversible enrollment and billing) |
| `QrCode` | Prefilled messages for existing QR codes |
| `Calling` | Voice calling: status, call icon and the countries it shows in, callback permission, SIP servers, SRTP, codecs, voicemail |
| `Profile` | Business profile: about, address, description, email, websites, vertical |
| `Template` | Message templates as a managed set. Missing ones are created; changed ones are edited and go back to Meta for approval |
| `Webhook` | Callback URL override and the event fields your app subscribes to |
| `ConversationalAutomation` | Ice breakers and slash commands |
| `Commerce` | Cart and catalog visibility |
| `Number` | Phone snapshot plus PIN, pending display-name submissions and search visibility |

### Keep secrets and environments out of the file

`apply` and `diff` fill in `${...}` placeholders from environment variables or the OS
keyring, so one manifest serves every environment and no secret gets committed:

```yaml
apiVersion: paloma/v1
kind: Webhook
spec:
  callbackUrl: https://${API_HOST}/whatsapp/webhook
  verifyToken: ${keyring:acme-verify}        # write-only, pulled from the keyring
  fields: [messages, calls]
```

`${VAR:-default}` supplies a fallback value, and `$${...}` writes a literal `${...}`.
A placeholder that resolves to nothing fails with exit code `5` and names the field.

### Catch drift in CI

Because `diff` exits `1` on drift, it works as a CI check. Someone changed a setting in
the dashboard? The build tells you:

```yaml
- name: WhatsApp config has not drifted
  env:
    PALOMA_TOKEN: ${{ secrets.WHATSAPP_TOKEN }}
    PALOMA_PHONE_NUMBER_ID: ${{ vars.PHONE_NUMBER_ID }}
  run: paloma diff -f whatsapp.yaml
```

More in [Your WhatsApp setup, as code](docs/commands/manifests.md).

## Paloma vs. manual Graph API calls

| Job | By hand | With paloma |
|-----|---------|-------------|
| Send a message | Build, authenticate and `curl` a JSON request | `paloma send text` |
| Send a template | Assemble nested components and parameters | `paloma send template --body-var …` |
| Wait for template approval | Poll the API or watch the dashboard | `paloma template watch` (exit code tells you) |
| Set up calling and SIP | Several API calls or dashboard clicks per number | `paloma calling …` or a `Calling` manifest |
| Spot config drift | Write your own comparison scripts | `paloma diff` (exit `1` on drift) |
| Apply the desired state | Maintain one-off scripts per environment | `paloma apply`, idempotent |
| Test webhooks locally | Stand up a server and hand-sign payloads | `paloma webhook listen` / `simulate` |

Paloma is a convenience and automation layer over Meta's API. It doesn't replace
Meta's account setup, business verification or template review.

## Configuration

Most people set it up once and never think about it again:

```bash
paloma configure            # interactive: prompts for the token (hidden) and your IDs
```

That writes a **profile** to `~/.config/paloma/config.toml` (`%APPDATA%\paloma` on
Windows) and puts the token in your OS keyring. The file holds IDs and keyring
references, never secrets:

```toml
# Production sender for Acme
default_profile = "acme"

[profiles.acme]
token_ref       = "keyring:paloma/acme"     # just a handle into the keyring
waba_id         = "1029384756"
phone_number_id = "1556677889900"

[profiles.staging]
token_ref       = "keyring:paloma/staging"
waba_id         = "5647382910"
phone_number_id = "1998877665544"
api_version     = "v25.0"                      # pin a Graph version per profile
```

**One CLI, many businesses.** Switch for a single command with `--profile staging`, or
change the default with `paloma config use staging`.

**Where each value comes from.** For every setting, the first source that has a value
wins. Everything is optional except where a command needs it, and paloma tells you
which value is missing and how to set it.

```
--flag   →   PALOMA_* environment variable   →   active profile   →   OS keyring
```

So `PALOMA_PHONE_NUMBER_ID=… paloma send …` overrides the profile for one run, and a CI
job needs no config file at all: just set `PALOMA_TOKEN` plus the IDs.

**Built-in safeguards:**

- The keyring is read when a request is sent or a listener starts. `--help`
  and offline commands never touch it; `--dry-run` reads secrets only for a command
  that [reads live state](docs/global-flags.md#what---dry-run-means) to build its request.
- `--token` is hidden from `--help`. The scripting paths are `PALOMA_TOKEN` and
  `echo "$T" | paloma auth login --with-token`, so tokens stay out of shell history.
- `paloma config list` hides secret values, and a plaintext token in the file triggers
  a warning.
- `paloma config set` edits the file in place, **keeping your comments and key order**.

See [Configuration](docs/configuration.md) and [Authentication](docs/authentication.md).

## Built for scripts

```bash
MID=$(paloma send text 15551234567 "hi" -q)                  # just the wamid
paloma template list --all -o json | jq -r '.data[].name'     # json/raw pass Graph's body through
paloma media delete 123 --yes                                 # skip the confirmation in automation
```

Exit codes are part of the contract, so scripts can tell one failure from another:

| Code | Meaning |
|-----:|---------|
| `0` | success |
| `1` | generic error, or `diff` found drift |
| `2` | usage error (bad flag or value, with suggestions) |
| `3` | auth: missing, invalid or expired token |
| `4` | rate-limited by Meta |
| `5` | validation, caught locally **before** any API call |
| `6` | policy, e.g. outside the 24-hour customer-service window |

Checks like recipient format, the 4096-character text limit, caption length, and
button and row counts run before paloma resolves your token. A bad message fails fast
and costs you no API call:

```console
$ paloma send text 15551234567 "$(cat novel.txt)"
error: text body is 5000 chars; max is 4096        # exit 5
```

## Everything it covers

| Group | Commands |
|-------|----------|
| `send` | text · template (category routing) · image · document · audio · video · sticker · location · contact · interactive (button, list, cta-url, location-request, address, carousel, call, request-contact) · flow · call-permission · product · product-list · catalog · reaction · raw |
| `template` | list · get · create · watch · update · delete · namespace · archive · unarchive · unpause · library · compare · migrate · preview · upsert · group · analytics |
| `media` | upload · get · download · delete |
| `message` | read · typing · history |
| `calling` | get · enable · disable · set · sip · codecs · voicemail · hours · permission · analytics · call |
| `flow` | list · get · create · update · publish · deprecate · delete · assets · migrate · key |
| `webhook` | get · subscribe · unsubscribe · fields · version · listen · verify-url · simulate |
| `number` | list · get · quality · health · add · register · deregister · verification · name · visibility · pin · username · contacts · settings · oba · compliance |
| `profile` | get · set · photo set |
| `account` | get · set · limits · health · activity · apps · users · billing-currency · analytics · reach · welcome-sequence |
| `block` | add · remove · list |
| `group` | create · list · get · update · delete · invite · members · requests · pin |
| `qr` | create · list · get · update · delete |
| `automation` | get · set · bot get |
| `commerce` | get · set |
| `export` · `apply` · `diff` | your setup as code: declarative YAML for the ten kinds above |
| `auth` | login · status · logout |
| `config` · `configure` | profiles and settings |
| `link` | `wa.me` click-to-chat links, offline, no token needed |
| `completion` | bash · zsh · fish · powershell · elvish |
| `version` | the installed version and build commit |

Template sends look up the latest category and route marketing templates through the
Marketing Messages API. Use `send template --via cloud|marketing` for an explicit
endpoint, or keep the default `--via auto`. See [template sends](docs/commands/send.md#category-aware-routing)
for permissions, offline dry-runs and handling a category change.

Develop receive-side integrations with `webhook listen`, check the verification
handshake with `webhook verify-url`, and send signed test payloads with
`webhook simulate`. See [webhook tools](docs/commands/webhook.md).

## Use it from an AI agent

Paloma ships an [agent skill](skills/paloma/SKILL.md) that teaches coding agents such as
Claude Code how to drive it safely. The skill tells the agent to dry-run before every
write, never touch the token, read exit codes, and prefer `export`/`diff`/`apply` for
config changes. Install it for your user:

```bash
mkdir -p ~/.claude/skills/paloma
curl -fsSL https://raw.githubusercontent.com/alphnology/paloma/main/skills/paloma/SKILL.md \
  -o ~/.claude/skills/paloma/SKILL.md
```

To share it with everyone working in one project, put it in that repo's
`.claude/skills/paloma/` instead. Agents that read `.agents/skills/` (such as Codex)
take the same file at `.agents/skills/paloma/SKILL.md`. Then ask something like
*"send the order_ready template to 15551234567"* and the agent picks the skill up.

## Documentation

- **Guides:** [Installation](docs/installation.md) · [Getting started](docs/getting-started.md) · [Configuration](docs/configuration.md) · [Authentication](docs/authentication.md) · [Global flags](docs/global-flags.md) · [Scripting](docs/scripting.md) · [Billing currency](docs/billing-currency.md)
- **Commands:** [send](docs/commands/send.md) · [template](docs/commands/template.md) · [media](docs/commands/media.md) · [message](docs/commands/message.md) · [calling](docs/commands/calling.md) · [flow](docs/commands/flow.md) · [webhook](docs/commands/webhook.md) · [number](docs/commands/number.md) · [account](docs/commands/account.md) · [profile](docs/commands/profile.md) · [block](docs/commands/block.md) · [group](docs/commands/group.md) · [commerce](docs/commands/commerce.md) · [qr](docs/commands/qr.md) · [automation](docs/commands/automation.md) · [auth](docs/commands/auth.md) · [config](docs/commands/config.md) · [link](docs/commands/link.md) · [completion](docs/commands/completion.md)
- **Setup as code:** [export / apply / diff](docs/commands/manifests.md)
- **Project:** [Architecture](docs/architecture.md) · [Contributing](CONTRIBUTING.md)

## Contributing

Paloma is written in Rust: [clap](https://docs.rs/clap) for the command tree,
[reqwest](https://docs.rs/reqwest) and rustls on a single-threaded
[tokio](https://tokio.rs) runtime, and [keyring-core](https://docs.rs/keyring-core) for
secrets. There's no OpenSSL dependency, so it cross-compiles cleanly.

```bash
cargo test --workspace         # unit tests, plus contract tests against a mocked Graph API
cargo clippy --workspace --all-targets
cargo build --release          # → target/release/paloma
```

Start with [Architecture](docs/architecture.md). [AGENTS.md](AGENTS.md) has the
step-by-step for adding a command or a manifest kind. Commits follow
[Conventional Commits](https://www.conventionalcommits.org), and
[release-plz](https://release-plz.dev) turns them into versions, a changelog and
GitHub Releases.

Bug reports, docs fixes and real-world use cases are welcome. If paloma saves you time,
[a star](https://github.com/alphnology/paloma) helps others find it.

## License

[MIT](LICENSE)

---

<p align="center"><sub>Paloma is an independent open-source project and is <b>not affiliated with, endorsed by, or sponsored by</b> WhatsApp LLC or Meta Platforms, Inc. WhatsApp is a trademark of WhatsApp LLC.</sub></p>
