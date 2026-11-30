#!/usr/bin/env bash
# fork: the upstream sync's merge (see FORK.md), run by .github/workflows/upstream-sync.yml (job "merge")
# and by its test, .fork/tests/sync-dry-run.sh: the original's latest commit merged into SYNC_BRANCH, made
# again from the branch checked out; the base moved on (.fork/base-commit) and the guard run. Says what
# happened in GITHUB_OUTPUT: status=none | merged | conflict | guard | workflows (and files=…), and
# settings=yes when the original changes its timing defaults or moves saved settings.
# The original's core is a submodule there (vi-translator-client-core), files here (core/, at the core's
# commit .fork/base-core): when the original moves its core on, the core's own changes between the two
# commits are merged into core/ (three-way, against this copy's hooks there) and .fork/base-core moved on.
# Environment: UPSTREAM, UPSTREAM_BRANCH, SYNC_BRANCH, HAS_SYNC_TOKEN (true/false), GITHUB_OUTPUT;
# CORE_URL (the core's repository; .fork/core.sh's default).
set -euo pipefail
. "$(git rev-parse --show-toplevel)/.fork/core.sh"
git config user.name "github-actions[bot]"
git config user.email "41898282+github-actions[bot]@users.noreply.github.com"
git fetch --no-tags "$UPSTREAM" "$UPSTREAM_BRANCH"
up="$(git rev-parse FETCH_HEAD)"
echo "upstream=$up" >> "$GITHUB_OUTPUT"
if git merge-base --is-ancestor "$up" HEAD; then
  echo "Nothing new from the original (${up})"
  echo "status=none" >> "$GITHUB_OUTPUT"
  exit 0
fi
before="$(git rev-parse HEAD)"
git checkout -B "$SYNC_BRANCH"
conflict() {
  git merge --abort 2>/dev/null || git reset -q --hard "$before"
  echo "status=conflict" >> "$GITHUB_OUTPUT"
  echo "files=$1" >> "$GITHUB_OUTPUT"
  exit 0
}
core_was="$(core_base)"
# (the original's core in its new commit: the submodule's commit; none when it has none)
core_up="$(git ls-tree "$up" core | awk '$2 == "commit" {print $3}')"
git merge --no-ff --no-commit "$up" > /dev/null 2>&1 || true
# the submodule's entry: never this copy's (its core is files). When the original moved it on, git keeps
# it as a conflict, moved aside where the core/ folder is in the way (core~<the original's commit>)
while IFS= read -r p; do
  git update-index --force-remove -- "$p"
  [ "$p" = core ] || rmdir -- "$p" 2> /dev/null || true
done < <(git ls-files -s | awk -F '\t' '{split($1, e, " ")} e[1] == "160000" && ($2 == "core" || $2 ~ /^core~/) {print $2}' | sort -u)
files="$(git diff --name-only --diff-filter=U | tr '\n' ' ')"
[ -z "$files" ] || conflict "$files"
# the original's core moved on: its own changes merged into core/
if [ -n "$core_up" ] && [ "$core_up" != "$core_was" ]; then
  core_fetch "$core_was"
  core_fetch "$core_up"
  # (its TV page for old browsers, web/legacy/, aside: the original's tool makes it from web/tv.html and
  # web/common.js, and this copy's is made from its own, with their hooks — made again below)
  if ! git diff --binary "$core_was" "$core_up" -- . ':(exclude)web/legacy' | git apply --3way --index --directory=core > /dev/null 2>&1; then
    files="$(git diff --name-only --diff-filter=U | tr '\n' ' ')"
    conflict "${files:-core/}"
  fi
  if [ -f core/tools/legacy-tv-page/build.mjs ] && ! git diff --quiet "$core_was" "$core_up" -- web/legacy web/tv.html web/common.js tools/legacy-tv-page; then
    if ! (cd core/tools/legacy-tv-page && npm ci --no-audit --no-fund --silent && npm run -s build) > /dev/null 2>&1; then
      conflict "core/web/legacy/"
    fi
    git add core/web/legacy
  fi
  printf '%s\n' "$core_up" > .fork/base-core
  git add .fork/base-core
  echo "core=${core_up}" >> "$GITHUB_OUTPUT"
fi
git commit -q --no-edit -m "دمج تحديثات التطبيق الأصلي (${up:0:7})"
# (the original changing its timing defaults or moving saved settings to new ones — as v1.4.0 did
# for everyone's timing — can undo the calibrated timing: said in the pull request)
if git diff "$before" HEAD -- core/src/config.rs | grep -qE '^[+-].*(DEFAULTS_VERSION|DEFAULT_TIMING|defaults_version|capture_fps|preview_fps|interval_ms|stable_ms|clear_after_ms|timing_custom)'; then
  echo "settings=yes" >> "$GITHUB_OUTPUT"
fi
printf '%s\n' "$up" > .fork/base-commit
git add .fork/base-commit
# (and the original's latest release in the new base's history: its sources keep the version before a
# release — its release workflow sets it from the tag — so this copy's build sets it from
# .fork/base-version; no release tag found: the version stays)
tags="$(git ls-remote --tags "$UPSTREAM" 'v*' 2>/dev/null || true)"
version="$(printf '%s\n' "$tags" | while read -r sha ref; do
  tag="${ref#refs/tags/}"
  tag="${tag%"^{}"}"
  [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || continue
  if git merge-base --is-ancestor "$sha" "$up" 2>/dev/null; then echo "${tag#v}"; fi
done | sort -V | tail -1)"
if [ -n "$version" ]; then
  printf '%s\n' "$version" > .fork/base-version
  git add .fork/base-version
  echo "version=${version}" >> "$GITHUB_OUTPUT"
fi
git commit -m "fork: الأساس الآن ${up:0:7} من الأصل"
if ! bash .fork/guard.sh; then
  echo "status=guard" >> "$GITHUB_OUTPUT"
  exit 0
fi
workflows="$(git diff --name-only "$before" HEAD -- .github/workflows | tr '\n' ' ')"
if [ -n "$workflows" ] && [ "$HAS_SYNC_TOKEN" != "true" ]; then
  echo "status=workflows" >> "$GITHUB_OUTPUT"
  echo "files=${workflows}" >> "$GITHUB_OUTPUT"
  exit 0
fi
git push --force origin "$SYNC_BRANCH"
echo "status=merged" >> "$GITHUB_OUTPUT"
