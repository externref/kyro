#!/bin/sh
# Removes Kyro from the current user:
#   curl -fsSL https://raw.githubusercontent.com/externref/kyro/main/uninstall.sh | sh
set -eu

temporary=""

usage() {
    cat <<'EOF'
usage: uninstall.sh [options]
  --directory <path>    where kyro is installed, instead of ~/.kyro
  --no-path             don't change the profile of the shell
EOF
}

fail() {
    echo "error: $1" >&2
    exit 1
}

remove_files() {
    # a clone of the repository also has a lib folder, which must not be lost
    if [ -f "$directory/src/bootstrap.kyro" ]; then
        fail "$directory is the source code of kyro, not an installation."
    fi
    if [ ! -f "$directory/kyro" ] && [ ! -f "$directory/lib/math.kyro" ]; then
        echo "kyro is not installed in $directory."
        return
    fi
    echo "removing kyro from $directory..."
    rm -rf "$directory/lib"
    rm -f "$directory/kyro"
    # other files in the folder don't belong to kyro
    rmdir "$directory" 2>/dev/null || echo "$directory has other files, so it was kept."
}

# removes only the lines that install.sh writes for this directory
clean_profile() {
    [ -f "$1" ] || return 0
    KYRO_DIRECTORY="$directory" awk '
        BEGIN {
            directory = ENVIRON["KYRO_DIRECTORY"]
            homes["export KYRO_HOME=\"" directory "\""]
            homes["set -gx KYRO_HOME \"" directory "\""]
            # the first version of install.sh wrote $HOME instead of the path
            if (directory == ENVIRON["HOME"] "/.kyro") homes["export KYRO_HOME=\"$HOME/.kyro\""]
            paths["export PATH=\"$KYRO_HOME:$PATH\""]
            paths["fish_add_path \"$KYRO_HOME\""]
        }
        $0 in homes { blank = 0; removed = 1; next }
        removed && $0 in paths { removed = 0; next }
        { if (blank) print ""; blank = 0; removed = 0 }
        $0 == "" { blank = 1; next }
        { print }
        END { if (blank) print "" }
    ' "$1" >"$temporary/profile"
    if cmp -s "$1" "$temporary/profile"; then
        return
    fi
    # writes into the file instead of replacing it, because it can be a link
    cat "$temporary/profile" >"$1"
    echo "environment variables removed from $1"
}

clean_path() {
    for profile in "$HOME/.bashrc" "$HOME/.bash_profile" "$HOME/.profile" "${ZDOTDIR:-$HOME}/.zshrc"; do
        clean_profile "$profile"
    done

    profile="${XDG_CONFIG_HOME:-$HOME/.config}/fish/conf.d/kyro.fish"
    clean_profile "$profile"
    if [ -f "$profile" ] && [ ! -s "$profile" ]; then
        rm -f "$profile"
    fi
    # fish_add_path also remembers the folder outside of the profile
    if command -v fish >/dev/null; then
        # shellcheck disable=SC2016
        fish -c 'if set -l i (contains -i -- $argv[1] $fish_user_paths); set -eU fish_user_paths[$i]; end' "$directory" || true
    fi
}

# in a function, so that nothing runs if the download of this script stops halfway
main() {
    directory="$HOME/.kyro"
    path=true
    while [ $# -gt 0 ]; do
        case "$1" in
        --directory)
            [ -n "${2:-}" ] || fail "$1 needs a value."
            directory="$2"
            shift
            ;;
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

    # install.sh writes the full path to the profile
    if [ -d "$directory" ]; then
        directory=$(cd "$directory" && pwd)
    fi
    temporary=$(mktemp -d)
    trap 'rm -rf "$temporary"' EXIT
    trap 'exit 1' INT TERM

    remove_files
    if $path; then
        clean_path
    fi
    echo "done. restart your terminal to forget its environment variables."
}

main "$@"
