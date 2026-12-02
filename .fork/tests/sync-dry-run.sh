#!/usr/bin/env bash
# fork: the upstream sync's merge (.fork/sync-merge.sh, as .github/workflows/upstream-sync.yml runs it)
# against made-up updates of the original, on local copies only (it pushes to a local bare copy, never to
# GitHub). Each update is a new commit on the original version this copy is based on (.fork/base-commit);
# the original's core is a submodule there (vi-translator-client-core), so an update of the core is a
# commit on the core this copy's core/ is (.fork/base-core, in a local copy of its repository) and the
# original's commit moving its submodule to it:
# - plain (a line added to README.md): merged, .fork/base-commit moved to it, the guard passing;
# - core (a line added to the core's engine.rs, away from this copy's hooks): merged into core/ with this
#   copy's hooks kept, .fork/base-core moved to it, no submodule left, the guard passing;
# - conflict (in the core: the line right before a hook of this copy's changed): reported, nothing merged
#   or pushed;
# - conflict-app (in the app: the line a hook of this copy's is on changed): reported, nothing pushed;
# - workflows (a workflow file of the original's changed), without SYNC_TOKEN: reported, nothing pushed;
# - settings (in the core: a timing default changed): merged, and flagged for the calibrated timing;
# - tvpage (in the core: its TV page changed, and its page for old browsers made again by its own tool):
#   merged, this copy's page for old browsers made again from its own page (with its hooks), the guard
#   passing;
# and every merge keeps .fork/base-version (the release version the build sets) a version.
# Run from anywhere in the repository: bash .fork/tests/sync-dry-run.sh
set -euo pipefail
repo="$(git rev-parse --show-toplevel)"
base="$(tr -d '[:space:]' < "$repo/.fork/base-commit")"
head="$(git -C "$repo" rev-parse HEAD)"
work="$(mktemp -d)"
[ -n "${KEEP:-}" ] && echo "work folder kept: $work" || trap 'rm -rf "$work"' EXIT
. "$repo/.fork/core.sh"

# this copy as it is now, the default branch of a local "origin"
git clone -q --bare --no-local "$repo" "$work/origin.git"
git -C "$work/origin.git" update-ref refs/heads/fork "$head"
git -C "$work/origin.git" symbolic-ref HEAD refs/heads/fork

# the original's core as this copy's core/ is, the branch main of a local copy of its repository (the
# sync and the guard fetch the core from it)
core="$(cd "$repo" && core_base)"
(cd "$repo" && core_fetch "$core")
git init -q --bare "$work/core.git"
git -C "$work/core.git" symbolic-ref HEAD refs/heads/main
git -C "$repo" push -q "$work/core.git" "$core:refs/heads/main" 2> "$work/core-push.log" || { cat "$work/core-push.log"; exit 1; }
export CORE_URL="$work/core.git"

# a made-up update of the original's core: $1 its name, $2 the change (run in a copy of that core); the
# commit made, the tip of the branch $1 there
core_update() {
  git clone -q "$work/core.git" "$work/core-$1"
  (
    cd "$work/core-$1"
    git checkout -q -B "$1" "$core"
    eval "$2"
    git -c user.name=original -c user.email=original@example.invalid commit -qam "core: $1"
    git push -q origin "$1"
  )
}
# (in the original's commit: its submodule moved to the core's update $1)
core_to() { git update-index --cacheinfo "160000,$(git -C "$work/core-$1" rev-parse HEAD),core"; }

# a made-up update of the original: $1 its name, $2 the change (run in a copy of the original version)
original() {
  git clone -q --no-local "$repo" "$work/up-$1"
  (
    cd "$work/up-$1"
    git checkout -q -B main "$base"
    eval "$2"
    git -c user.name=original -c user.email=original@example.invalid commit -qam "original: $1"
  )
}
original plain 'echo "A line the original added." >> README.md'
core_update core 'echo "// a line the core'"'"'s update added" >> src/engine.rs'
original core 'core_to core'
core_update conflict 'python3 - <<PY
p = "src/engine.rs"
s = open(p).read()
a = "        ctx.memory.lock().unwrap().use_shared(c.shared_translations);\n"
assert s.count(a) == 1, "the line before the timing hook (1.6.1)"
open(p, "w").write(s.replace(a, a.replace("shared_translations);", "shared_translations); // changed by the original")))
PY'
original conflict 'core_to conflict'
original conflict-app 'python3 - <<PY
p = "src-tauri/src/main.rs"
s = open(p).read()
a = "        .invoke_handler(tauri::generate_handler![app_version, "
assert s.count(a) == 1, "the line of the commands hook (1.6.1)"
open(p, "w").write(s.replace(a, a.replace("app_version, ", "app_version, a_new_command, ")))
PY'
original workflows 'echo "# changed by the original" >> .github/workflows/release.yml'
core_update settings 'python3 - <<PY
import re
p = "src/config.rs"
s = open(p).read()
# (the desktop default Clear after, whatever it is now: 100 in 1.4.4, 300 in 1.5.0 and 1.6.1)
s, n = re.subn(r"(pub const DEFAULT_TIMING: DefaultTiming = DefaultTiming \{[^}]*clear_after_ms: )\d+", r"\g<1>123", s)
assert n == 1, "the desktop default timing"
open(p, "w").write(s)
PY'
original settings 'core_to settings'
core_update tvpage 'python3 - <<PY
p = "web/tv.html"
s = open(p).read()
a = "</body>"
assert s.count(a) == 1, "the TV page'"'"'s end"
open(p, "w").write(s.replace(a, "<!-- a line the original added -->\n" + a))
PY
(cd tools/legacy-tv-page && npm ci --no-audit --no-fund --silent && npm run -s build > /dev/null)'
original tvpage 'core_to tvpage'

failures=0
# $1 the update, $2 the status expected, $3 settings flagged (yes/no), $4 the core moved on to the core's
# update of that name (none: the core stays)
expect() {
  local out="$work/out-$1" dir="$work/fork-$1"
  : > "$out"
  git clone -q "$work/origin.git" "$dir"
  if ! (cd "$dir" && UPSTREAM="$work/up-$1" UPSTREAM_BRANCH=main SYNC_BRANCH="sync/$1" HAS_SYNC_TOKEN=false GITHUB_OUTPUT="$out" \
    bash "$repo/.fork/sync-merge.sh" > "$work/log-$1" 2>&1); then
    echo "FAIL $1: the merge script failed"; sed 's/^/     /' "$work/log-$1"; failures=$((failures + 1)); return
  fi
  local status settings pushed
  status="$(sed -n 's/^status=//p' "$out")"
  settings="$(sed -n 's/^settings=//p' "$out")"; settings="${settings:-no}"
  pushed="$(git -C "$work/origin.git" rev-parse -q --verify "refs/heads/sync/$1" > /dev/null && echo yes || echo no)"
  local ok=1
  [ "$status" = "$2" ] || ok=0
  [ "$settings" = "$3" ] || ok=0
  if [ "$2" = merged ] && [ "$pushed" != yes ]; then
    ok=0
  elif [ "$2" = merged ]; then
    # merged: pushed, its base the original's update, and the guard passed on it
    [ "$(git -C "$work/origin.git" show "refs/heads/sync/$1:.fork/base-commit" | tr -d '[:space:]')" = "$(git -C "$work/up-$1" rev-parse HEAD)" ] || ok=0
    grep -q "^guard: " "$work/log-$1" || ok=0
    # (and the original's release version for the build: the latest release tag in the new base's
    # history, or the one before when there's none)
    [[ "$(git -C "$work/origin.git" show "refs/heads/sync/$1:.fork/base-version" | tr -d '[:space:]')" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || ok=0
    # (the core: files, never the original's submodule; its base the core's update, or as it was)
    [ "$(git -C "$work/origin.git" ls-tree "refs/heads/sync/$1" core | awk '{print $2}')" = tree ] || ok=0
    local want="$core"
    [ "${4:-none}" = none ] || want="$(git -C "$work/core-$4" rev-parse HEAD)"
    [ "$(git -C "$work/origin.git" show "refs/heads/sync/$1:.fork/base-core" | tr -d '[:space:]')" = "$want" ] || ok=0
    if [ "${4:-none}" != none ]; then
      # (the core's update in core/: every line it adds there, and this copy's hooks kept)
      local f l
      # (the page for old browsers aside: this copy makes its own, below)
      for f in $(git -C "$work/core-$4" diff --name-only "$core" HEAD -- . ':(exclude)web/legacy'); do
        git -C "$work/core-$4" diff "$core" HEAD -- "$f" | sed -n 's/^+\([^+].*\)$/\1/p' > "$work/added"
        git -C "$work/origin.git" show "refs/heads/sync/$1:core/$f" > "$work/merged" 2> /dev/null || { ok=0; continue; }
        while IFS= read -r l; do grep -qxF -- "$l" "$work/merged" || ok=0; done < "$work/added"
      done
      [ "$(git -C "$work/origin.git" show "refs/heads/sync/$1:core/src/engine.rs" | grep -c '// fork:')" = "$(grep -c '// fork:' "$repo/core/src/engine.rs")" ] || ok=0
      # (the page for old browsers: made from this copy's TV page, its hooks in it)
      [ "$(git -C "$work/origin.git" show "refs/heads/sync/$1:core/web/legacy/tv.html" | grep -c 'tv/drawn')" = "$(grep -c 'tv/drawn' "$repo/core/web/legacy/tv.html")" ] || ok=0
    fi
  else
    [ "$pushed" = no ] || ok=0
  fi
  if [ "$ok" = 1 ]; then
    echo "ok   $1: status $status, settings flagged $settings, pushed $pushed"
  else
    echo "FAIL $1: status $status (expected $2), settings flagged $settings (expected $3), pushed $pushed"
    sed 's/^/     /' "$work/log-$1" "$out"
    failures=$((failures + 1))
  fi
}
expect plain merged no
expect core merged no core
expect conflict conflict no
expect conflict-app conflict no
expect workflows workflows no
expect settings merged yes settings
expect tvpage merged no tvpage

if [ "$failures" = 0 ]; then echo "sync dry run: all passed"; else echo "sync dry run: $failures failed"; exit 1; fi
