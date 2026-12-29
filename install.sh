#!/bin/sh
# Installs Kyro for the current user:
#   curl -fsSL https://github.com/externref/kyro/releases/latest/download/install.sh | sh
set -eu

releases="https://github.com/externref/kyro/releases"
temporary=""

usage() {
    cat <<'EOF'
usage: install.sh [options]
  --version <version>   download this version instead of the latest one, such as 2.0.0
  --archive <file>      use an archive that is already on this computer
  --source              build this repository with Rust instead of downloading kyro
  --directory <path>    where to install kyro, instead of ~/.kyro
  --no-path             don't change the profile of the shell
EOF
}

fail() {
    echo "error: $1" >&2
    exit 1
}

download() {
    if command -v curl >/dev/null; then
        curl -fsSL -o "$2" "$1"
    elif command -v wget >/dev/null; then
        wget -qO "$2" "$1"
    else
        fail "curl or wget is needed to download kyro."
    fi || fail "couldn't download $1. see $releases for the available versions."
}

checksum() {
    if command -v sha256sum >/dev/null; then
        sha256sum "$1"
    else
        shasum -a 256 "$1"
    fi | cut -d " " -f 1
}

platform() {
    case "$(uname -s)" in
    Linux) system=linux ;;
    Darwin) system=macos ;;
    *) fail "there is no kyro for $(uname -s) yet. on windows, use install.ps1 in powershell." ;;
    esac
    case "$(uname -m)" in
    x86_64 | amd64) echo "$system-x64" ;;
    arm64 | aarch64) echo "$system-arm64" ;;
    *) fail "there is no kyro for $(uname -m) processors yet. build it with --source instead." ;;
    esac
}

fetch() {
    name="kyro-$(platform).tar.gz"
    url="$releases/latest/download"
    if [ -n "$version" ]; then
        url="$releases/download/v${version#v}"
    fi
    echo "downloading $url/$name..."
    archive="$temporary/$name"
    download "$url/$name" "$archive"
    download "$url/SHA256SUMS" "$temporary/SHA256SUMS"
    expected=$(grep "[ *]$name\$" "$temporary/SHA256SUMS" | cut -d " " -f 1)
    if [ -z "$expected" ] || [ "$(checksum "$archive")" != "$expected" ]; then
        fail "the downloaded file is damaged, because its checksum is wrong. try again."
    fi
}

check() {
    if message=$("$1" --version 2>&1); then
        return
    fi
    echo "$message" >&2
    case "$message" in
    *libasound*)
        fail "kyro needs the ALSA library. install it, such as with 'sudo apt install libasound2' or 'sudo dnf install alsa-lib', and try again."
        ;;
    *)
        fail "this version of kyro doesn't run on this computer. build it with --source instead."
        ;;
    esac
}

add_to_path() {
    case "${SHELL:-}" in
    */zsh) profile="${ZDOTDIR:-$HOME}/.zshrc" ;;
    */fish) profile="${XDG_CONFIG_HOME:-$HOME/.config}/fish/conf.d/kyro.fish" ;;
    */bash)
        profile="$HOME/.bashrc"
        # terminals on macos start login shells, which don't read .bashrc
        if [ "$(uname -s)" = Darwin ]; then
            profile="$HOME/.bash_profile"
        fi
        ;;
    *) profile="$HOME/.profile" ;;
    esac

    if grep -qs KYRO_HOME "$profile"; then
        echo "kyro variables are already configured in $profile"
        return
    fi
    mkdir -p "$(dirname "$profile")"
    case "$profile" in
    *.fish) printf 'set -gx KYRO_HOME "%s"\nfish_add_path "$KYRO_HOME"\n' "$directory" >>"$profile" ;;
    *) printf '\nexport KYRO_HOME="%s"\nexport PATH="$KYRO_HOME:$PATH"\n' "$directory" >>"$profile" ;;
    esac
    echo "environment variables written to $profile"
    echo "restart your terminal to use kyro."
}

# in a function, so that nothing runs if the download of this script stops halfway
main() {
    version="${KYRO_VERSION:-}"
    archive=""
    source=false
    directory="$HOME/.kyro"
    path=true
    while [ $# -gt 0 ]; do
        case "$1" in
        --version | --archive | --directory)
            [ $# -gt 1 ] || fail "$1 needs a value."
            case "$1" in
            --version) version="$2" ;;
            --archive) archive="$2" ;;
            --directory) directory="$2" ;;
            esac
            shift
            ;;
        --source) source=true ;;
        --no-path) path=false ;;
        --help | -h)
            usage
            exit
            ;;
        *)
            usage >&2
            fail "unknown option '$1'."
            ;;
        esac
        shift
    done

    temporary=$(mktemp -d)
    trap 'rm -rf "$temporary"' EXIT
    trap 'exit 1' INT TERM

    if $source; then
        folder=$(cd "$(dirname "$0")" && pwd)
        [ -f "$folder/Cargo.toml" ] || fail "--source only works in the repository of kyro."
        echo "building the kyro binary in release mode..."
        (cd "$folder" && cargo build --release)
        binary="$folder/target/release/kyro"
        library="$folder/lib"
    else
        if [ -z "$archive" ]; then
            fetch
        fi
        tar -xzf "$archive" -C "$temporary"
        set -- "$temporary"/kyro-*/kyro
        binary="$1"
        library="$(dirname "$1")/lib"
    fi

    # nothing is replaced if the new version doesn't work on this computer
    check "$binary"

    mkdir -p "$directory/lib"
    directory=$(cd "$directory" && pwd)
    echo "installing kyro in $directory..."
    # a running file, such as the language server of an editor, can be removed but not overwritten
    rm -f "$directory/kyro" "$directory/lib/http.kyro"
    cp "$binary" "$directory/kyro"
    chmod +x "$directory/kyro"
    cp -r "$library"/* "$directory/lib/"

    if $path; then
        add_to_path
    fi
    echo "installation completed successfully."
}

main "$@"
