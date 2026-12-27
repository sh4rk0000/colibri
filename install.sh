#!/bin/sh
# Installs Colibri, or updates it, on Mac and Linux:
#   curl -fsSL https://raw.githubusercontent.com/sh4rk0000/colibri/main/install.sh | sh
# To remove everything: coli uninstall
#
# It all goes in ~/.colibri, plus one line in the file that your shell reads when it starts.
# ~/.colibri/bin/coli is a link to the version in use. A new version is unpacked and tried next
# to the old one, and the link changes at the very end: until then, the old one works.

if [ -n "${ZSH_VERSION-}" ]; then emulate sh; fi
set -u

page=https://raw.githubusercontent.com/sh4rk0000/colibri/main
github=https://github.com/sh4rk0000/colibri/releases/latest/download
from=${COLIBRI_DOWNLOAD:-$github} # for the tests of Colibri itself
# shellcheck disable=SC2016 # the shell that reads it later replaces $HOME
line='export PATH="$HOME/.colibri/bin:$PATH" # Colibri'

stop() {
    printf '\nError: %s\n' "$1" >&2
    shift
    for l in "$@"; do if [ -n "$l" ]; then printf '%s\n' "$l" >&2; fi; done
    exit 1
}
# How to call a file: ~/.zshrc
short() {
    case $1 in "$HOME"/*) printf '~%s' "${1#"$HOME"}" ;; *) printf '%s' "$1" ;; esac
}
need() {
    command -v "$1" > /dev/null 2>&1 || stop "I need the program \`$1\` and it is missing." \
        "Install it, then try again. For example: sudo apt install $2   (or dnf, pacman, zypper, apk)"
}

# Which download is for this computer?
find_system() {
    system=$(uname -s)
    chip=$(uname -m)
    case $system-$chip in
        Darwin-arm64) name=mac ;;
        Darwin-x86_64)
            name=mac-intel
            # an Apple chip can hide behind a terminal in Intel mode
            if [ "$(sysctl -n hw.optional.arm64 2> /dev/null)" = 1 ]; then name=mac; fi
            ;;
        Linux-x86_64 | Linux-amd64) name=linux ;;
        Linux-aarch64 | Linux-arm64) name=linux-arm ;;
        MINGW* | MSYS* | CYGWIN*) stop "on Windows, open PowerShell and type this:" "  irm $page/install.ps1 | iex" ;;
        Darwin-* | Linux-*) stop "there is no Colibri for this processor ($chip)." "It needs a 64-bit Intel, AMD or ARM one." ;;
        *) stop "there is no Colibri for $system." "It works on Windows, Linux and Mac." ;;
    esac
    if [ "$system" = Linux ] && [ "$(getconf LONG_BIT 2> /dev/null)" = 32 ]; then
        stop "this Linux is a 32-bit one, and Colibri needs a 64-bit one."
    fi
}

# get file: from the newest release, to $new
get() {
    if [ "$from" = "$github" ]; then only='=https'; else only='=http'; fi
    set -- "$1" -fL --proto "$only" --retry 3 --connect-timeout 20 --speed-limit 1000 --speed-time 60 -o "$new/$1" "$from/$1"
    file=$1
    shift
    if [ -t 2 ] && [ "$file" != SHA256SUMS ]; then curl -q --progress-bar "$@"; else curl -q -sS "$@" 2> /dev/null; fi
    code=$?
    case $code in
        0) ;;
        22) stop "the newest version of Colibri has no file $file." \
            "It may be on its way: try again in half an hour. If it stays so: https://github.com/sh4rk0000/colibri/issues" ;;
        23) stop "can't write in $(short "$home")." "Is the disk full? Colibri needs about 600 MB." ;;
        *) stop "the download stopped (curl says $code)." "Is this computer online? Try again: nothing was changed." ;;
    esac
}

sum() {
    if command -v sha256sum > /dev/null 2>&1; then sha256sum "$1"
    elif command -v shasum > /dev/null 2>&1; then shasum -a 256 "$1"
    else openssl dgst -sha256 -r "$1"; fi | cut -d ' ' -f 1
}

install() {
    find_system
    need curl curl
    need tar tar
    if [ "$system" = Linux ]; then need xz xz-utils; fi
    mkdir -p "$home/bin" || stop "can't make the folder $(short "$home")."
    rm -rf "$home"/new-* # from an install that was interrupted
    new=$home/new-$$
    trap 'rm -rf "$new"' EXIT
    trap 'exit 1' HUP INT TERM
    mkdir "$new" || stop "can't write in $(short "$home")." "Is the disk full? Colibri needs about 600 MB."

    pack=colibri-$name.tar.xz
    get SHA256SUMS
    want=$(sed -n "s/^\([0-9a-f]\{64\}\) [ *]$pack\$/\1/p" "$new/SHA256SUMS")
    [ -n "$want" ] || stop "the newest version of Colibri has no download for this computer ($name)."
    app=app-$(printf %.12s "$want")
    if [ "$(readlink "$home/bin/coli")" = "../$app/coli" ] && "$home/bin/coli" version > /dev/null 2>&1; then
        news="$("$home/bin/coli" version) is already the newest version."
        return
    fi

    printf 'Getting Colibri...\n'
    get "$pack"
    [ "$(sum "$new/$pack")" = "$want" ] || stop "the download is damaged: its SHA-256 sum is not the right one." "Try again: nothing was changed."
    printf 'Unpacking...\n'
    why=$(tar -xJf "$new/$pack" -C "$new" 2>&1) || stop "can't unpack the download." "$(printf %.300s "$why")" "Is the disk full? Colibri needs about 600 MB."
    why=$("$new/colibri/coli" version 2>&1) || stop "Colibri doesn't start on this computer." "$(printf %.300s "$why")" \
        "It should: please tell us, with the name of your system. https://github.com/sh4rk0000/colibri/issues"
    rm -rf "${home:?}/$app"
    mv "$new/colibri" "$home/$app" && ln -s "../$app/coli" "$new/coli" && mv -f "$new/coli" "$home/bin/coli" ||
        stop "can't write in $(short "$home")."
    ln -sfn "$app/examples" "$home/examples"
    for old in "$home"/app-*; do
        if [ "$old" != "$home/$app" ]; then rm -rf "$old"; fi
    done
    news="$("$home/bin/coli" version) is ready, in $(short "$home")"
}

# Makes `coli` known in every new terminal.
add_to_path() {
    known='.colibri/bin'
    text=$line
    case ${SHELL##*/} in
        zsh) rc=${ZDOTDIR:-$HOME}/.zshrc ;;
        bash)
            rc=$HOME/.bashrc
            if [ "$system" = Darwin ]; then # its terminals read only the first of these
                for rc in "$HOME/.bash_profile" "$HOME/.bash_login" "$HOME/.profile" "$HOME/.bash_profile"; do
                    if [ -e "$rc" ]; then break; fi
                done
            fi
            ;;
        fish)
            rc=$fish
            # shellcheck disable=SC2016
            text='contains "$HOME/.colibri/bin" $PATH; or set -gx PATH "$HOME/.colibri/bin" $PATH # Colibri'
            ;;
        *) rc=$HOME/.profile ;;
    esac
    if grep -qsF "$known" "$rc"; then return; fi
    mkdir -p "$(dirname "$rc")" 2> /dev/null
    before=
    if [ -s "$rc" ] && [ -n "$(tail -c 1 "$rc" 2> /dev/null)" ]; then before='
'; fi
    if { printf '%s%s\n' "$before" "$text" >> "$rc"; } 2> /dev/null; then
        printf 'One line was added to %s, so that new terminals know `coli`.\n' "$(short "$rc")"
    else
        printf 'I can'\''t write in %s. Add this line to it yourself:\n  %s\n' "$(short "$rc")" "$text"
    fi
}

# Takes our line out of a file.
forget() {
    grep -qsxF "$line" "$1" || return 0
    grep -vxF "$line" "$1" > "$home/left"
    if [ $? -gt 1 ] || { [ -s "$home/left" ] && ! cat "$home/left" > "$1"; }; then
        printf 'I can'\''t write in %s. Take this line out yourself:\n  %s\n' "$(short "$1")" "$line"
    elif [ ! -s "$home/left" ]; then
        rm -f "$1" # there was only our line
    fi
}
uninstall() {
    [ -d "$home" ] || stop "there is no Colibri in $(short "$home")."
    for rc in "${ZDOTDIR:-$HOME}/.zshrc" "$HOME/.zshrc" "$HOME/.bashrc" "$HOME/.bash_profile" "$HOME/.bash_login" "$HOME/.profile"; do
        forget "$rc"
    done
    rm -f "$fish"
    # what `coli` keeps to go faster
    case $(uname -s) in Darwin) cache=$HOME/Library/Caches ;; *) cache=${XDG_CACHE_HOME:-$HOME/.cache} ;; esac
    rm -rf "${cache:?}/colibri" "$home"/new-* "$home"/app-* "$home/examples" "$home/bin/coli" "$home/left"
    rmdir "$home/bin" "$home" 2> /dev/null
    if [ -d "$home" ]; then printf 'Your own files are still in %s\n' "$(short "$home")"; fi
    printf 'Colibri is removed. Goodbye!\n'
}

main() {
    [ -d "${HOME-}" ] || stop "I don't know your folder: \$HOME is not set."
    if [ -n "${SUDO_USER-}" ] && [ "$(id -u)" = 0 ]; then
        stop "no need for sudo: Colibri goes in your own folder." "Try again without it."
    fi
    SHELL=${SHELL:-sh}
    home=$HOME/.colibri
    fish=${XDG_CONFIG_HOME:-$HOME/.config}/fish/conf.d/colibri.fish
    case ${1:-install} in
        install | update) install ;;
        uninstall) uninstall && return ;;
        *) stop "I don't know \`$1\`." "I can: install, update, uninstall" ;;
    esac
    printf '\n%s\n' "$news"
    add_to_path
    if [ "${1:-install}" = update ]; then return; fi
    case :$PATH: in
        *":$home/bin:"*) printf '\nMake your first program:\n' ;;
        *) printf '\nOpen a new terminal, and make your first program:\n' ;;
    esac
    printf '  coli new hello\n\nOr play:\n  coli run %s\n\nLater: coli update, coli uninstall\n' "$(short "$home")/examples/guess.coli"
}

main "$@" # at the very end: half a script does nothing
