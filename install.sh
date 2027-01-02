#!/bin/sh
# Builds Kyro with Rust and installs it for the current user:
#   curl -fsSL https://raw.githubusercontent.com/externref/kyro/main/install.sh | sh
set -eu

repository="https://github.com/externref/kyro"
releases="$repository/releases"
temporary=""

usage() {
    cat <<'EOF'
usage: install.sh [options]
  --source              build kyro with Rust, which is the default
  --version <version>   download this release instead of building kyro, such as 2.0.0 or latest
  --archive <file>      use the archive of a release that is already on this computer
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
    fi || fail "couldn't download $1."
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
    url="$releases/download/v${version#v}"
    if [ "$version" = latest ]; then
        url="$releases/latest/download"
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

build() {
    command -v cargo >/dev/null || fail "kyro is built with Rust. install it from https://rust-lang.org/tools/install/, restart your terminal and try again."

    # without a path to this script, such as when it is piped into sh, there is no repository around it
    folder=""
    if [ -f "$0" ]; then
        folder=$(cd "$(dirname "$0")" && pwd)
    fi
    if [ -z "$folder" ] || [ ! -f "$folder/src/bootstrap.kyro" ]; then
        echo "downloading the source code of kyro..."
        download "$repository/archive/refs/heads/main.tar.gz" "$temporary/source.tar.gz"
        tar -xzf "$temporary/source.tar.gz" -C "$temporary"
        folder="$temporary/kyro-main"
    fi

    echo "building the kyro binary in release mode, which can take a few minutes..."
    if ! (cd "$folder" && cargo build --release --locked --target-dir target); then
        if [ "$(uname -s)" = Linux ]; then
            fail "the build failed. it needs a C compiler, pkg-config and the ALSA headers, such as from 'sudo apt install build-essential pkg-config libasound2-dev libwayland-dev libxkbcommon-dev'."
        fi
        fail "the build failed."
    fi
    binary="$folder/target/release/kyro"
    library="$folder/lib"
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

    if $source || [ -z "$version$archive" ]; then
        build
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
