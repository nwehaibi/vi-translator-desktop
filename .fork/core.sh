# fork: the original's core (see FORK.md, "النواة"): since 1.6.0 the original app keeps its core in a repository of
# its own (vi-translator-client-core), a submodule at core/. This copy keeps it as files in core/ (its own
# additions are there), at the core's commit .fork/base-core names. Sourced by the guard, the sync and the CI.
# CORE_URL: the core's repository (a local path in the sync's dry run).
CORE_URL="${CORE_URL:-https://github.com/vi-translator/vi-translator-client-core.git}"

# The core's commit this copy's core/ is based on.
core_base() { tr -d '[:space:]' < "$(git rev-parse --show-toplevel)/.fork/base-core"; }

# Make the core's commit $1 (default: the base) and its files readable in this clone, fetching it if needed.
core_fetch() {
  local c="${1:-$(core_base)}"
  git cat-file -e "${c}^{commit}" 2>/dev/null || git fetch -q --no-tags "$CORE_URL" "$c"
  git cat-file -e "${c}^{commit}"
}
