#!/usr/bin/env bash
# Run only on a fresh Actions desktop, after npm link.
set -euo pipefail
cd "${RUNNER_TEMP:?}"
command -v ariolos
ariolos --version
shortcut="$(xdg-user-dir DESKTOP)/Ariolos Studio.desktop"
menu="${XDG_DATA_HOME:-$HOME/.local/share}/applications/com.ariolos.studio.desktop"
test -x "$shortcut"
desktop-file-validate "$shortcut" "$menu"
cmp "$shortcut" "$menu"

wait_for_window() {
  local id
  for _ in {1..100}; do
    if id=$(xdotool search --onlyvisible --name "$1"); then
      printf '%s\n' "$id"
      return
    fi
    sleep 0.3
  done
  echo "Timed out waiting for $1" >&2
  xwininfo -root -tree >&2 || true
  return 1
}

for entry in command shortcut; do
  export ARIOLOS_STUDIO_PROFILE="$RUNNER_TEMP/profile-$entry"
  project="Piano $entry"
  ariolos new "$project" --template piano
  pushd "$project"
  ariolos check .
  if [[ $entry == command ]]; then
    ariolos studio
  else
    gio launch "$shortcut"
  fi
  window=$(wait_for_window '^Ariolos Studio$')
  pid=$(xdotool getwindowpid "$window")
  ariolos studio .
  test "$(wait_for_window "^$project.*Ariolos Studio$")" = "$window"
  echo "Opened $project in window $window via $entry"
  kill -TERM "$pid"
  for _ in {1..50}; do
    if ! xdotool getwindowname "$window" &>/dev/null; then break; fi
    sleep 0.2
  done
  if xdotool getwindowname "$window" &>/dev/null; then exit 1; fi
  popd
done
