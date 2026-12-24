#!/bin/sh
# Execute Intel CLI contracts on Apple Silicon without a second macOS runner.
set -eu
cd "$(dirname "$0")/.."
if [ "$(uname -s)" != Darwin ] || [ "$(uname -m)" != arm64 ]; then
    echo 'Rosetta validation requires a native Apple Silicon macOS shell.' >&2
    exit 1
fi
if ! arch -x86_64 /usr/bin/true; then
    echo 'Rosetta is required; install it before running this validation.' >&2
    exit 1
fi
# Targets are installed per toolchain; the repository override wins over rustup's default.
if ! rustup target list --installed | awk '$0 == "x86_64-apple-darwin" {found=1} END {exit !found}'; then
    echo 'The active Rust toolchain is missing x86_64-apple-darwin.' >&2
    echo 'From this checkout, run: rustup target add x86_64-apple-darwin' >&2
    exit 1
fi
export CARGO_BUILD_TARGET=x86_64-apple-darwin
export CARGO_TARGET_X86_64_APPLE_DARWIN_RUNNER='arch -x86_64'
export CARGO_PROFILE_DEV_DEBUG=${CARGO_PROFILE_DEV_DEBUG:-0}
export CARGO_PROFILE_TEST_DEBUG=${CARGO_PROFILE_TEST_DEBUG:-0}
cargo test --workspace --locked
cargo build --package paloma-cli --bin paloma --profile dist --locked
binary="${CARGO_TARGET_DIR:-target}/x86_64-apple-darwin/dist/paloma"
lipo "$binary" -verify_arch x86_64
arch -x86_64 "$binary" --version
