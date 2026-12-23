#!/usr/bin/env bash
# Installs a release folder made by release/pack.cjs and uses it. Run only on a fresh Actions
# desktop: test/packed-linux.sh /absolute/release-folder
set -euo pipefail
release=$1
export ARIOLOS_RELEASE_URL="file://$release"
cd "${RUNNER_TEMP:?}"
(cd "$release" && sha256sum -c SHA256SUMS)
sh -s < "$release/install.sh" | tee install.txt
# Do what the script tells the user to do on systems that block the sandbox.
{ grep '^  sudo ' install.txt || true; } | sh -ex
export PATH="$HOME/.local/bin:/usr/bin:/bin"
app="$HOME/.local/share/ariolos-studio"
menu="$HOME/.local/share/applications/com.ariolos.studio.desktop"
desktop-file-validate "$menu"

ariolos --version
ariolos new 'Test score' --template example
ariolos check 'Test score' --json | grep -q '"engravable": *true'
for format in pdf musicxml midi wav mp3; do
  file=$(ariolos export 'Test score' --$format)
  test "$(stat -c %s "$file")" -gt 400
  file --brief "$file"
done
test "$(ariolos check 'Missing score' > /dev/null 2>&1; echo $?)" != 0

wait_for_window() {
  for _ in {1..100}; do
    if xdotool search --onlyvisible --name "$1"; then return; fi
    sleep 0.3
  done
  echo "Timed out waiting for $1" >&2
  xwininfo -root -tree >&2 || true
  return 1
}
close_window() {
  local pid
  pid=$(xdotool getwindowpid "$1")
  kill -TERM "$pid"
  for _ in {1..50}; do
    if ! kill -0 "$pid" 2>/dev/null; then return; fi
    sleep 0.2
  done
  return 1
}
ariolos studio 'Test score'
window=$(wait_for_window '^Test score.*Ariolos Studio$')
sleep 5
xwd -silent -root | convert xwd:- "${ARIOLOS_TEST_PICTURES:?}/linux.png"
if sh -s < "$release/install.sh"; then echo 'An open app was replaced' >&2; exit 1; fi
close_window "$window"
gio launch "$menu"
close_window "$(wait_for_window 'Ariolos Studio$')"

sh -s < "$release/install.sh" | grep '^Updating'
sh -s -- --uninstall < "$release/install.sh"
test ! -e "$app" && test ! -e "$menu" && test ! -e "$HOME/.local/bin/ariolos"
test -f 'Test score/score.ly'
