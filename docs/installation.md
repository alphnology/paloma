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
