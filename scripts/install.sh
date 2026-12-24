#!/bin/sh
# Download release archives only from this project's GitHub repository.
# Keep the complete installer in a function so piped input is parsed before it runs.
set -eu
main() {
    app=paloma
    repo=alphnology/paloma
    version=latest
    install_dir=${HOME:?HOME is required}/.local/bin
    arch=
    while [ "$#" -gt 0 ]; do
        case "$1" in
            --version|--install-dir|--arch)
                [ "$#" -ge 2 ] && [ -n "$2" ] || { echo "Missing value for $1" >&2; exit 1; }
                case "$1" in
                    --version) version=$2 ;;
                    --install-dir) install_dir=$2 ;;
                    --arch) arch=$2 ;;
                esac
                shift 2 ;;
            --help|-h)
                echo "Usage: sh install.sh [--version X.Y.Z] [--install-dir DIR] [--arch x86_64|aarch64]"
                echo "Defaults: latest stable release, \$HOME/.local/bin, current architecture."
                return ;;
            *) echo "Unknown option: $1 (see --help)" >&2; exit 1 ;;
        esac
    done
    for tool in curl tar awk mktemp; do
        command -v "$tool" >/dev/null 2>&1 || { echo "Required command missing: $tool" >&2; exit 1; }
    done
    if command -v sha256sum >/dev/null 2>&1; then
        hash_tool=sha256sum
    elif command -v shasum >/dev/null 2>&1; then
        hash_tool=shasum
    else
        echo 'Install sha256sum or shasum to verify the download.' >&2; exit 1
    fi
    case "$(uname -s)" in
        Darwin) platform=apple-darwin ;;
        Linux) platform=unknown-linux-musl ;;
        *) echo 'Only macOS and Linux are supported; use install.ps1 on Windows.' >&2; exit 1 ;;
    esac
    if [ -z "$arch" ]; then arch=$(uname -m); fi
    case "$arch" in
        x86_64|amd64) arch=x86_64 ;;
        aarch64|arm64) arch=aarch64 ;;
        *) echo "Unsupported architecture: $arch" >&2; exit 1 ;;
    esac
    if [ "$version" = latest ]; then
        release_url=$(curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
            --tlsv1.2 --retry 3 --connect-timeout 15 --max-time 120 --output /dev/null \
            --write-out '%{url_effective}' "https://github.com/$repo/releases/latest")
        case "$release_url" in
            "https://github.com/$repo/releases/tag/"*) version=${release_url##*/} ;;
            *) echo 'Could not resolve the latest release; use --version X.Y.Z.' >&2; exit 1 ;;
        esac
    fi
    version=${version#v}
    printf '%s\n' "$version" | awk 'NR == 1 && /^[0-9]+\.[0-9]+\.[0-9]+$/ {ok=1} END {exit !(ok && NR == 1)}' || {
        echo 'Version must be a stable X.Y.Z or vX.Y.Z release.' >&2; exit 1;
    }
    archive="$app-v$version-$arch-$platform.tar.gz"
    checksum_file="${archive%.tar.gz}.sha256"
    base="https://github.com/$repo/releases/download/v$version"
    tmp=$(mktemp -d)
    staged=
    trap 'rm -rf "$tmp"; if [ -n "$staged" ]; then rm -f "$staged"; fi' EXIT
    trap 'exit 1' HUP INT TERM
    echo "Downloading $app v$version ($arch-$platform)..."
    for file in "$archive" "$checksum_file"; do
        curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
            --tlsv1.2 --retry 3 --connect-timeout 15 --max-time 300 \
            --output "$tmp/$file" "$base/$file"
    done
    expected=$(awk -v archive="$archive" '
        NR != 1 {bad=1}
        NR == 1 {
            if (length($1) != 64 || $1 ~ /[^0-9a-fA-F]/ || NF < 1 || NF > 2) bad=1
            if (NF == 2) {sub(/^\*/, "", $2); if ($2 != archive) bad=1}
            digest=tolower($1)
        }
        END {if (NR != 1 || bad) exit 1; print digest}
    ' "$tmp/$checksum_file") || { echo 'Invalid checksum file.' >&2; exit 1; }
    if [ "$hash_tool" = sha256sum ]; then
        actual=$(sha256sum "$tmp/$archive")
    else
        actual=$(shasum -a 256 "$tmp/$archive")
    fi
    actual=${actual%% *}
    [ "$actual" = "$expected" ] || { echo 'SHA-256 checksum mismatch; existing installation unchanged.' >&2; exit 1; }
    # Extract only the executable's contents, never archive paths or links to disk.
    tar -xzOf "$tmp/$archive" "$app" > "$tmp/$app"
    [ -s "$tmp/$app" ] || { echo 'Archive contains no executable.' >&2; exit 1; }
    mkdir -p "$install_dir"
    install_dir=$(cd "$install_dir" && pwd -P)
    destination="$install_dir/$app"
    [ ! -d "$destination" ] && [ ! -L "$destination" ] || {
        echo "Refusing to replace a directory or symlink: $destination" >&2; exit 1;
    }
    staged=$(mktemp "$install_dir/.$app.XXXXXXXX")
    cat "$tmp/$app" > "$staged"
    chmod 0755 "$staged"
    mv -f "$staged" "$destination"
    staged=
    echo "Installed $app v$version to $destination"
    case ":${PATH:-}:" in
        *":$install_dir:"*) ;;
        *) printf 'Add this directory to PATH in your shell profile: %s\n' "$install_dir"
           printf 'For this session: export PATH="%s:$PATH"\n' "$install_dir" ;;
    esac
    echo "Run: $app --version"
}
main "$@"
