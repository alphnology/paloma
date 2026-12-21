# Release distribution

Stable `vX.Y.Z` tags run the **Release** workflow. All six macOS, Linux and Windows
binary targets must upload their archives and SHA-256 checksums successfully before
the **Publish Homebrew formula** workflow runs.

## Homebrew tap updates

The workflow downloads the four macOS/Linux archives from that release, verifies
all four checksums, and generates `paloma.rb`. The formula installs the binary,
man pages and Bash, Zsh and Fish completions without building Rust. It is installed
and tested on the macOS runner before an update PR is opened in
[alphnology/homebrew-tap](https://github.com/alphnology/homebrew-tap).
The generated formula is also retained as a workflow artifact.

Each release uses a `feat/paloma-vX.Y.Z` branch in the tap. The workflow opens or
updates the PR; a maintainer merges it to make the version available:

```bash
brew install alphnology/tap/paloma
paloma --version
```

For existing installations, use `brew update && brew upgrade paloma`. When rerunning
an older release, review the version before merging its tap PR to avoid a downgrade.
All four archives are verified; automated installation testing covers the macOS
runner's architecture, not every target.

## Configuration

The tap must have a `main` branch and a `Formula/` directory. In the Paloma
repository, set the Actions secret **`GH_TOKEN`** to a personal access token with
**Contents: read/write** and **Pull requests: read/write** access to
`alphnology/homebrew-tap`. Organization approval may be needed for a fine-grained
token. No GitHub App ID or private key is required.

The workflow's normal `GITHUB_TOKEN` reads this repository's release assets. The
separate `GH_TOKEN` checks out the tap and opens its update PR. A missing tap token
fails explicitly after the formula has been retained and tested. Automated tap
commits are signed off; the PAT workflow does not add a cryptographic signature.

## Validation and retries

Run the offline generator contract tests and workflow lint locally:

```bash
python3 scripts/test-homebrew-formula.py
go run github.com/rhysd/actionlint/cmd/actionlint@v1.7.7
```

The Homebrew workflow also accepts a manual run with an existing stable release
tag. Manual runs verify the assets, install/test the formula and retain it as an
artifact, without checking out the tap or opening a PR. They do not need the tap
secret. To preview a formula locally:

```bash
mkdir -p target/homebrew-preview
gh release download vX.Y.Z --repo alphnology/paloma \
  --pattern '*.tar.gz' --pattern '*.sha256' --dir target/homebrew-preview
python3 scripts/homebrew-formula.py --tag vX.Y.Z \
  --assets target/homebrew-preview --output target/homebrew-preview/paloma.rb
ruby -c target/homebrew-preview/paloma.rb
```

A publishing failure does not remove the binary release. Fix the reported cause
and rerun the failed release job. The release workflow creates the tap PR only
after every build has completed; it never merges the tap PR automatically.
