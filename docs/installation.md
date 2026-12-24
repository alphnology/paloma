# Installation

`paloma` is a single static binary: no Node, Python or JVM at runtime.

## Homebrew (macOS and Linux)

```bash
brew install alphnology/tap/paloma
paloma --version
```

The tap selects the prebuilt ARM64 or x86-64 release for your system. It also installs
`man paloma` and Bash, Zsh and Fish completions; no Rust toolchain is needed.

To update an existing installation:

```bash
brew update
brew upgrade paloma
```

New versions become available after their update PR is merged in
[alphnology/homebrew-tap](https://github.com/alphnology/homebrew-tap).
See [release distribution](distribution.md) for the publishing workflow.

## Release archives

Each [GitHub release](https://github.com/alphnology/paloma/releases/latest) provides
archives for macOS, Linux and Windows on x86_64 and arm64
(`paloma-vX.Y.Z-<target>.tar.gz` / `.zip`) plus SHA-256 checksums. Linux builds are
static (musl). Substitute the release tag and your target in the filename below,
then put `paloma` on your `PATH`:

```bash
tar xzf paloma-vX.Y.Z-aarch64-apple-darwin.tar.gz
mkdir -p ~/.local/bin
install -m 0755 paloma ~/.local/bin/
paloma version
```

Archives also carry man pages and shell completions under `dist-assets/`.

## From source

Needs a Rust toolchain (stable; `rust-toolchain.toml` pins the version used in CI).

```bash
cargo install --path crates/paloma-cli          # installs `paloma` to ~/.cargo/bin
# or
cargo build --release && cp target/release/paloma ~/.local/bin/
```

A binary built from a git checkout names its commit, with `-dirty` when tracked files
had changes, so a build of `main` is not mistaken for the release it follows:
`paloma --version` prints `paloma 0.1.1 (bdcb000)` and `paloma version -o json` adds a
`commit` key. `paloma version -q` prints only the crate version. The commit and `-dirty`
are refreshed when you commit, check out, or stage (`git add`), not on every edit. Without
a checkout the commit is left out; packagers can set it with `PALOMA_COMMIT` at build time.

| Command | Produces |
|---------|----------|
| `cargo build` | Debug binary at `target/debug/paloma` (fast to compile) |
| `cargo build --release` | Optimized binary at `target/release/paloma` (LTO, stripped) |
| `cargo build --profile dist` | Size-optimized binary (`opt-level = "s"`) |
| `cargo xtask dist-assets` | Man pages and completions in `target/dist-assets/` |

TLS is rustls with the ring provider, so there is no OpenSSL dependency and
cross-compiling (e.g. with `cross`) needs no system libraries.

## Shell completion

```bash
paloma completion zsh > "${fpath[1]}/_paloma"
```

See [completion](commands/completion.md) for other shells.

## Install scripts

The scripts download the latest stable release from `alphnology/paloma`. They detect
Intel/AMD x86-64 or ARM64, verify the archive against its published SHA-256 checksum,
and install only the executable. Rerun to upgrade; pass a version to pin or downgrade.
Verification or download errors leave an existing installation unchanged. Neither
script starts Paloma or changes your configuration, user PATH or shell profiles.

### macOS and Linux

Requires `curl`, `tar`, and `sha256sum` (Linux) or `shasum` (macOS). The default
installation directory is `$HOME/.local/bin`; no `sudo` is needed.

Download and review the script, then run it:

```sh
curl -fsSL https://raw.githubusercontent.com/alphnology/paloma/main/scripts/install.sh -o install-paloma.sh
less install-paloma.sh
sh install-paloma.sh
export PATH="$HOME/.local/bin:$PATH"
paloma --version
```

Pin a release and change the destination:

```sh
sh install-paloma.sh --version X.Y.Z --install-dir "$HOME/bin"
```

`--arch x86_64` or `--arch aarch64` overrides detection, for example when preparing
an installation for another machine. The script never executes the downloaded
binary. `sh install-paloma.sh --help` shows all options.

### Windows

Use Windows PowerShell 5.1 or PowerShell 7. The default destination is
`$env:LOCALAPPDATA\paloma\bin`; administrator access is not needed.

```powershell
Invoke-WebRequest -UseBasicParsing https://raw.githubusercontent.com/alphnology/paloma/main/scripts/install.ps1 -OutFile install-paloma.ps1
Get-Content .\install-paloma.ps1
& .\install-paloma.ps1
$env:Path = "$env:LOCALAPPDATA\paloma\bin;$env:Path"
paloma --version
```

Your execution policy must permit the reviewed script to run. The README also
shows a direct in-memory invocation. To pin a release or change the destination:

```powershell
& .\install-paloma.ps1 -Version X.Y.Z -InstallDir "$env:USERPROFILE\bin"
```

`-Architecture x86_64` or `-Architecture aarch64` overrides native OS detection.
Close a running executable before replacing it if Windows reports it is in use.

### PATH, upgrades and removal

The printed PATH command applies to the current session. Add the directory to your
shell profile on macOS/Linux, or your **user Path** in Windows Environment Variables,
for future terminals. When changing the destination, use that directory in PATH.
Avoid installing a second copy ahead of an existing Homebrew installation; use
`brew upgrade paloma` to update a copy managed by Homebrew.

Remove the installed executable to uninstall, and remove the PATH entry if added.
Scripts install only the binary; release archives retain any extra documentation
and completions. Latest-version discovery needs GitHub access (the Windows script
uses the public GitHub API and may encounter its rate limit; specify `-Version` to
skip discovery). Checksums detect corruption; they are published by the same release
source as the archives.

New tagged releases also attach `install.sh` and `install.ps1`, so you can download
an installer from a specific release instead of the moving `main` branch. Older
releases are not backfilled automatically.
