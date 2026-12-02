#!/usr/bin/env bash
# fork: what this copy never changes in the original app (see FORK.md), compared with the original it is
# based on — the app at .fork/base-commit, its core (vi-translator-client-core, kept as files in core/) at
# .fork/base-core, both moved on with each merge of the original's updates:
# - the translation memory and its downloads (core/src/memory.rs, core/src/sync.rs): the server, the
#   download keys, the sources' ranks, how a download replaces the player's own lines;
# - the key that checks updates and downloaded scripts (core/src/sign.rs), and where it is used;
# - the app's identifier (its data folder: settings, memory, downloads);
# - the original's files themselves, the app's and its core's: changed only where marked as this copy's
#   (a "fork" in each changed place), and nothing of theirs removed; this copy's own files in the core are
#   named for it. (Cargo.lock aside: it follows the marked hooks in Cargo.toml)
# Run from anywhere in the repository: bash .fork/guard.sh
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
. .fork/core.sh
base="$(tr -d '[:space:]' < .fork/base-commit)"
if ! git cat-file -e "${base}^{commit}" 2>/dev/null; then
  echo "::error::the original version ${base} is not in this clone (a shallow clone? fetch with --unshallow)"
  exit 1
fi
core="$(core_base)"
if ! core_fetch "$core" 2>/dev/null; then
  echo "::error::the original's core ${core} could not be fetched (${CORE_URL})"
  exit 1
fi
fail=0
# (a file of the core as the original has it, and as it is here: the same content — as git keeps it, so
# Windows line ends in a checkout there don't count)
same() { [ "$(git rev-parse "${core}:$1")" = "$(git hash-object "core/$1")" ]; }
# (the changed places — hunks — of a diff that don't say they're this copy's: none, or their headers)
unmarked() { awk '/^@@/{if(h!="" && !m) print h; h=$0; m=0; next} /fork/{m=1} END{if(h!="" && !m) print h}'; }
for f in src/memory.rs src/sync.rs src/sign.rs; do
  if ! same "$f"; then
    echo "::error file=core/${f}::core/${f} differs from the original's core (${core}): this copy must not change it"
    fail=1
  fi
done
# the key's uses: the downloaded scripts' check (the core) and the updates' check (the app)
was="$(git show "${core}:src/pagescript.rs" | grep -c 'sign::PUBLIC_KEY' || true)"
now="$(grep -c 'sign::PUBLIC_KEY' core/src/pagescript.rs || true)"
if [ "$now" -lt "$was" ]; then
  echo "::error file=core/src/pagescript.rs::the downloaded scripts are checked with the original key in fewer places (${now}) than the original (${was})"
  fail=1
fi
was="$(git show "${base}:src-tauri/src/updater.rs" | grep -c 'sign::PUBLIC_KEY' || true)"
now="$(grep -c 'sign::PUBLIC_KEY' src-tauri/src/updater.rs || true)"
if [ "$now" -lt "$was" ]; then
  echo "::error file=src-tauri/src/updater.rs::the updates are checked with the original key in fewer places (${now}) than the original (${was})"
  fail=1
fi
id_was="$(git show "${base}:src-tauri/src/main.rs" | grep -m1 '^const IDENTIFIER' || true)"
id_now="$(grep -m1 '^const IDENTIFIER' src-tauri/src/main.rs || true)"
if [ -z "$id_was" ] || [ "$id_was" != "$id_now" ]; then
  echo "::error file=src-tauri/src/main.rs::the app's identifier changed: '${id_now}' (the original: '${id_was}')"
  fail=1
fi
# (the TV page made for old browsers, web/legacy/: the original's own tool, tools/legacy-tv-page, makes it from
# web/tv.html and web/common.js — this copy's, with their marked hooks — and each of its files names their
# sha256: made from the current ones, it has no marks of its own. The CI makes it again and compares)
legacy_hash="$({ tr -d '\r' < core/web/tv.html; printf '\n--\n'; tr -d '\r' < core/web/common.js; } | sha256sum | cut -d ' ' -f 1)"
legacy=0
# the original's core files: each there, the same or changed only in places marked as this copy's
changed=0
while IFS= read -r f; do
  if [ ! -e "core/$f" ]; then
    echo "::error file=core/${f}::the original's core/${f} is missing"
    fail=1
    continue
  fi
  same "$f" && continue
  case "$f" in
    web/legacy/*)
      if grep -q "sha256 ${legacy_hash}" "core/$f"; then
        legacy=$((legacy + 1))
      else
        echo "::error file=core/${f}::core/${f} was not made from this copy's web/tv.html and web/common.js (cd core/tools/legacy-tv-page && npm ci && npm run build)"
        fail=1
      fi
      continue
      ;;
  esac
  changed=$((changed + 1))
  # (every changed place — a hunk — says it's this copy's)
  bad="$(git diff -U0 "${core}:$f" "$(git hash-object -w "core/$f")" | unmarked || true)"
  if [ -n "$bad" ]; then
    echo "::error file=core/${f}::core/${f}: changed where not marked as this copy's (a 'fork' in the changed place): ${bad//$'\n'/ | }"
    fail=1
  fi
done < <(git ls-tree -r --name-only "$core")
# this copy's own files in the core: named for it (fork…), nothing else added there
while IFS= read -r f; do
  rel="${f#core/}"
  git cat-file -e "${core}:${rel}" 2>/dev/null && continue
  case "$rel" in
    src/fork/* | examples/fork_* | tests/fork_* | pages/*.fork.js | tests/frames/fork_*) ;;
    *) echo "::error file=${f}::${f} is not the original's and not named as this copy's"; fail=1 ;;
  esac
done < <(git ls-files core)
# the original's app files (its core aside: above): each there, the same or changed only in places marked
# as this copy's
while IFS= read -r f; do
  echo "::error file=${f}::the original's ${f} is missing"
  fail=1
done < <(git diff --name-only --diff-filter=D "$base" -- . ':!core')
app=0
while IFS= read -r f; do
  app=$((app + 1))
  bad="$(git diff -U0 "$base" -- "$f" | unmarked || true)"
  if [ -n "$bad" ]; then
    echo "::error file=${f}::${f}: changed where not marked as this copy's (a 'fork' in the changed place): ${bad//$'\n'/ | }"
    fail=1
  fi
done < <(git diff --name-only --diff-filter=MT "$base" -- . ':!core' ':!Cargo.lock')
if [ "$fail" = 0 ]; then
  echo "guard: memory.rs, sync.rs, sign.rs, the key's uses and the identifier are the original's (${base}, core ${core}); this copy's marked hooks in ${changed} of the core's files and ${app} of the app's$([ "$legacy" -gt 0 ] && echo "; the TV page for old browsers made again from them (${legacy} files)")"
fi
exit "$fail"
