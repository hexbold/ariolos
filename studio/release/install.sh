#!/bin/sh
# Installs Ariolos Studio and the ariolos command on a Mac or on Linux, for the current user.
#
#   curl -fsSL https://github.com/hexbold/ariolos/releases/latest/download/install.sh | sh
#   curl -fsSL https://github.com/hexbold/ariolos/releases/latest/download/install.sh | sh -s -- --uninstall
#
# It downloads the released app, compares it with the SHA-256 checksum of the same release
# and puts it into the Applications folder, on Linux into ~/.local/share. Run it again to
# update. It never asks for an administrator password, starts nothing and changes no
# security setting of the system.
#
# Options:
#   --dir FOLDER   put the app into FOLDER
#   --no-path      do not add ~/.local/bin to PATH in the shell profile
#   --uninstall    remove the app and the command; scores and settings stay
set -eu

app_id=com.ariolos.studio
mark='# Added by the Ariolos installer'
path_line="export PATH=\"\$HOME/.local/bin:\$PATH\" $mark"

say() { printf '%s\n' "$*"; }
die() { printf 'Ariolos: %s\n' "$*" >&2; exit 1; }

# What differs between the two systems. $1 is the app.

system_mac() {
    app_name='Ariolos Studio.app'
    launcher=Contents/Resources/ariolos
    archive_end=macOS-arm64.zip
    settings='~/Library/Application Support/Ariolos Studio'
    profiles='.zprofile .bash_profile .profile'
    # plutil writes its errors to standard output.
    plist() {
        if value=$(/usr/bin/plutil -extract "$2" raw -o - "$1/Contents/Info.plist" 2>/dev/null); then say "$value"; fi
    }
    app_version() { plist "$1" CFBundleShortVersionString; }
    is_ours() { [ -d "$1" ] && [ ! -L "$1" ] && [ "$(plist "$1" CFBundleIdentifier)" = "$app_id" ]; }
    is_running() { /bin/ps -axo comm= | /usr/bin/grep -qF "$1/Contents/MacOS/"; }
    checksum() { /usr/bin/shasum -a 256 -c "$1" >/dev/null 2>&1; }
    unpack() { /usr/bin/ditto -x -k "$1" "$2"; }
    check_app() { /usr/bin/codesign --verify --deep --strict "$1" 2>/dev/null; }
    default_folder() { if [ -w /Applications ]; then say /Applications; else say "$HOME/Applications"; fi; }
    usual_folders() { say /Applications; say "$HOME/Applications"; }
    profile() {
        case "${SHELL:-/bin/zsh}" in
            */zsh) say "${ZDOTDIR:-$HOME}/.zprofile" ;;
            */bash) if [ -f "$HOME/.bash_profile" ]; then say "$HOME/.bash_profile"; else say "$HOME/.profile"; fi ;;
            *) say '' ;;
        esac
    }
    check_folder() { :; }
    menu_add() { :; }
    menu_remove() { :; }
    after_install() { say "Open Ariolos Studio from $folder, or run: ariolos studio"; }
    requirements() {
        # A shell under Rosetta reports x86_64 on Apple silicon.
        [ "$(/usr/sbin/sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ] ||
            die 'the finished app needs a Mac with Apple silicon.'
        [ "$(/usr/bin/sw_vers -productVersion | cut -d. -f1)" -ge 13 ] || die 'Ariolos Studio needs macOS 13 or later.'
    }
}

system_linux() {
    app_name=ariolos-studio
    launcher=resources/ariolos
    archive_end=Linux-x64.tar.gz
    settings='~/.config/Ariolos Studio'
    profiles='.zshrc .bashrc'
    data=$HOME/.local/share
    case "${XDG_DATA_HOME:-}" in /*) data=$XDG_DATA_HOME ;; esac
    menu=$data/applications/$app_id.desktop
    app_version() {
        sed -n 's/.*"productName":"Ariolos Studio","version":"\([^"]*\)".*/\1/p' "$1/resources/app/package.json" 2>/dev/null || true
    }
    is_ours() { [ -d "$1" ] && [ ! -L "$1" ] && [ -x "$1/ariolos-studio" ] && [ -n "$(app_version "$1")" ]; }
    is_running() {
        for process in /proc/[0-9]*/exe; do
            if [ "$(readlink "$process" 2>/dev/null)" = "$1/ariolos-studio" ]; then return 0; fi
        done
        return 1
    }
    checksum() { sha256sum -c "$1" >/dev/null 2>&1; }
    unpack() { tar -xzf "$1" -C "$2" --no-same-owner; }
    check_app() { [ -x "$1/ariolos-studio" ] && [ -x "$1/$launcher" ]; }
    default_folder() { say "$data"; }
    usual_folders() { say "$data"; }
    profile() {
        case "${SHELL:-/bin/bash}" in
            */zsh) say "${ZDOTDIR:-$HOME}/.zshrc" ;;
            */bash) say "$HOME/.bashrc" ;;
            *) say '' ;;
        esac
    }
    # The folder is written into the menu entry, where these characters mean something.
    check_folder() {
        case "$1" in *[\"\\\`\$%]*|*"
"*) die "the folder $1 has a character that cannot be used here. Choose another folder with --dir." ;; esac
    }
    menu_is_ours() { [ -f "$menu" ] && grep -qxF "$mark" "$menu"; }
    menu_add() {
        if [ -e "$menu" ] && ! menu_is_ours; then
            say "Kept $menu, which belongs to another installation."
            return
        fi
        mkdir -p "${menu%/*}"
        printf '%s\n' "$mark" '[Desktop Entry]' Type=Application 'Name=Ariolos Studio' "Exec=\"$app/ariolos-studio\"" \
            "Icon=$app/resources/app/studio/assets/brand/favicon-192.png" Terminal=false \
            'Categories=AudioVideo;Music;' > "$menu"
        say 'Added Ariolos Studio to the applications menu'
    }
    menu_remove() {
        if menu_is_ours && { [ -z "$dir" ] || grep -qxF "Exec=\"$app/ariolos-studio\"" "$menu"; }; then
            rm -f "$menu"
            say "Removed $menu"
        fi
    }
    after_install() {
        say 'Open Ariolos Studio from the applications menu, or run: ariolos studio'
        missing=$(LC_ALL=C ldd "$app/ariolos-studio" 2>/dev/null | sed -n 's/^[[:space:]]*\([^ ]*\) => not found.*/\1/p' | sort -u | tr '\n' ' ')
        if [ -n "$missing" ]; then
            say ''
            say "This system lacks libraries that the app needs: $missing"
            say 'Install them with the package manager of your system, then run this script again.'
            return
        fi
        help=$(ELECTRON_RUN_AS_NODE=1 "$app/ariolos-studio" "$app/resources/app/studio/linux-sandbox.cjs" "$app/ariolos-studio" 2>/dev/null || true)
        if [ -n "$help" ]; then say ''; say "$help"; fi
    }
    requirements() {
        case "$(uname -m)" in x86_64|amd64) ;; *) die 'the finished app needs an x86_64 processor.' ;; esac
        libc=$(getconf GNU_LIBC_VERSION 2>/dev/null || true)
        minor=${libc#glibc 2.}
        minor=${minor%%.*}
        case "$minor" in ''|*[!0-9]*) die 'the finished app needs a Linux system with glibc, such as Ubuntu, Debian or Fedora.' ;; esac
        [ "$minor" -ge 35 ] || die "the finished app needs glibc 2.35 or later (Ubuntu 22.04, Debian 12, Fedora 36). This system has $libc."
        for tool in curl tar gzip sha256sum; do
            command -v "$tool" >/dev/null || die "$tool is missing. Install it and run this again."
        done
        case "$(command -v curl)" in
            /snap/*) die 'curl from snap cannot write to the folder of the app. Run: sudo snap remove curl; sudo apt install curl' ;;
        esac
    }
}

# The command is a link into the app. Another program's file of that name is left alone.
is_our_link() {
    [ -L "$1" ] || return 1
    case "$(readlink "$1")" in */"$app_name/$launcher") return 0 ;; esac
    return 1
}

# The folder of the installed app: the one its command points to, else a usual place.
find_app() {
    if is_our_link "$link"; then
        linked=$(readlink "$link")
        linked=${linked%/"$app_name/$launcher"}
        if is_ours "$linked/$app_name"; then say "$linked"; return; fi
    fi
    usual_folders | while IFS= read -r folder; do
        if is_ours "$folder/$app_name"; then say "$folder"; break; fi
    done
}

uninstall() {
    folder=${dir:-$(find_app)}
    if [ -d "$folder" ]; then folder=$(cd "$folder" && pwd -P); fi
    app=$folder/$app_name
    if [ -n "$folder" ] && is_ours "$app"; then
        if is_running "$app"; then die 'Ariolos Studio is open. Quit it and run this again.'; fi
        rm -rf "$app" || die "cannot remove $app"
        say "Removed $app"
    else
        say "Ariolos Studio is not installed${dir:+ in $dir}."
        if [ -n "$dir" ]; then return; fi
    fi
    menu_remove
    if is_our_link "$link"; then
        # The command of a copy in another folder stays.
        if [ -n "$dir" ] && [ "$(readlink "$link")" != "$app/$launcher" ]; then return; fi
        rm -f "$link"
        say "Removed $link"
    fi
    for name in $profiles; do
        file=$HOME/$name
        case $name in .z*) file=${ZDOTDIR:-$HOME}/$name ;; esac
        if [ -f "$file" ] && grep -qxF "$path_line" "$file"; then
            rest=$(grep -vxF "$path_line" "$file" || true; printf x)
            printf '%s' "${rest%x}" > "$file"
            say "Removed the PATH line from $file"
        fi
    done
    say "Your scores are untouched. Studio's settings stay in $settings."
}

download() {
    curl --proto "$protocols" --proto-redir "$protocols" --fail --location --show-error \
        --connect-timeout 30 --retry 2 "$3" --output "$2" "$base/$1" ||
        die "cannot download $base/$1"
}

cleanup() {
    status=$?
    trap - EXIT
    # An interrupted update: the previous app goes back to its place.
    if [ -n "${stage:-}" ]; then
        if [ -d "$stage/previous" ] && [ ! -e "$app" ]; then mv "$stage/previous" "$app"; fi
        rm -rf "$stage"
    fi
    exit "$status"
}

install() {
    folder=${dir:-$(find_app)}
    if [ -z "$folder" ]; then folder=$(default_folder); fi
    check_folder "$folder"
    mkdir -p "$folder" || die "cannot create $folder"
    folder=$(cd "$folder" && pwd -P)
    check_folder "$folder"
    [ -w "$folder" ] || die "cannot write to $folder. Choose another folder with --dir."
    app=$folder/$app_name
    if { [ -e "$app" ] || [ -L "$app" ]; } && ! is_ours "$app"; then
        die "$app is another program. Move it away or choose another folder with --dir."
    fi
    if is_running "$app"; then die 'Ariolos Studio is open. Quit it and run this again.'; fi

    stage=
    trap cleanup EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM HUP
    # In the same folder as the app, so that the last step is a rename.
    stage=$(mktemp -d "$folder/.ariolos-install.XXXXXX")

    download SHA256SUMS "$stage/SHA256SUMS" --silent
    pattern=$(say "$archive_end" | sed 's/\./\\./g')
    archive=$(sed -nE "s/^[0-9a-f]{64}  (Ariolos-Studio-[0-9][0-9A-Za-z.-]*-$pattern)\$/\1/p" "$stage/SHA256SUMS")
    [ "$(printf '%s\n' "$archive" | grep -c .)" = 1 ] || die 'this release has no app for your system.'
    version=${archive#Ariolos-Studio-}
    version=${version%-"$archive_end"}
    installed=$(app_version "$app")
    if [ -n "$installed" ]; then say "Updating Ariolos Studio $installed to $version"
    else say "Downloading Ariolos Studio $version"; fi

    download "$archive" "$stage/$archive" --progress-bar
    grep -F "  $archive" "$stage/SHA256SUMS" > "$stage/expected"
    (cd "$stage" && checksum expected) ||
        die 'the download does not match its checksum. Nothing was installed. Try again.'
    mkdir "$stage/new"
    unpack "$stage/$archive" "$stage/new" || die 'cannot unpack the download.'
    new=$stage/new/$app_name
    is_ours "$new" || die 'the download does not contain Ariolos Studio.'
    [ "$(app_version "$new")" = "$version" ] || die 'the app has another version than its release.'
    check_app "$new" || die 'the app is damaged. Nothing was installed.'

    if is_running "$app"; then die 'Ariolos Studio was opened in the meantime. Quit it and run this again.'; fi
    if [ -e "$app" ]; then mv "$app" "$stage/previous"; fi
    mv "$new" "$app"
    rm -rf "$stage"
    stage=
    say "Installed $app"

    menu_add
    command_path
    say ''
    after_install
}

command_path() {
    mkdir -p "$bin"
    if { [ -e "$link" ] || [ -L "$link" ]; } && ! is_our_link "$link"; then
        say "Kept $link, which belongs to another installation. The new command is $app/$launcher"
        return
    fi
    ln -sfn "$app/$launcher" "$link"
    say "Installed the command $link"
    case ":$PATH:" in
        *":$bin:"*)
            first=$(command -v ariolos || true)
            if [ "$first" != "$link" ]; then say "Your terminal finds another ariolos first: $first"; fi
            return ;;
    esac
    file=$(profile)
    writable=$file
    if [ ! -e "$file" ]; then writable=${file%/*}; fi
    if [ "$add_path" = 0 ] || [ -z "$file" ] || [ ! -w "$writable" ]; then
        say "Add $bin to your PATH to run ariolos from any folder."
        return
    fi
    if ! { [ -f "$file" ] && grep -qxF "$path_line" "$file"; }; then
        # Start on a line of its own when the file does not end with a line break.
        if [ -s "$file" ] && [ -n "$(tail -c 1 "$file")" ]; then printf '\n' >> "$file"; fi
        printf '%s\n' "$path_line" >> "$file"
        say "Added $bin to your PATH in $file"
    fi
    say 'Open a new terminal window to use the ariolos command.'
}

main() {
    dir='' add_path=1 action=install
    while [ $# -gt 0 ]; do
        case $1 in
            --dir)
                [ $# -gt 1 ] || die '--dir needs a folder.'
                case $2 in /*) dir=${2%/} ;; *) die '--dir needs an absolute path.' ;; esac
                shift ;;
            --no-path) add_path=0 ;;
            --uninstall) action=uninstall ;;
            *) die "unknown option $1. Options: --dir FOLDER, --no-path, --uninstall." ;;
        esac
        shift
    done
    [ "$(id -u)" != 0 ] || die 'run this as yourself, without sudo.'
    [ -n "${HOME:-}" ] && [ -d "$HOME" ] || die 'HOME is not set.'
    case "$(uname -s)" in
        Darwin) system_mac ;;
        Linux) system_linux ;;
        *) die 'this script installs the app for macOS and Linux. For Windows see https://github.com/hexbold/ariolos#install' ;;
    esac
    bin=$HOME/.local/bin
    link=$bin/ariolos
    if [ "$action" = uninstall ]; then uninstall; return; fi

    requirements
    protocols='=https'
    base=https://github.com/hexbold/ariolos/releases/latest/download
    # A release folder that is not on GitHub, for testing.
    if [ -n "${ARIOLOS_RELEASE_URL:-}" ]; then base=${ARIOLOS_RELEASE_URL%/} protocols='=https,file'; fi
    install
}

# Everything runs from here, so a download of this script that breaks off does nothing.
main "$@"
