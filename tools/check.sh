#!/usr/bin/env bash
# Local mirror of the CI checks for the developer tooling (shell, docs, secrets).
#
#   tools/check.sh                 # everything
#   tools/check.sh --only docs     # one area only
#
# Areas: syntax, format, shellcheck, docs, secrets, tests
# Needs: shellcheck + shfmt + gitleaks (except for the pure Python checks).
# The plugin workspaces themselves are data for `rp`; this script only checks
# the repository tooling and documentation.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$SCRIPT_DIR"

SHFMT_OPTS=(-i 2 -ci)
ONLY=""
FAILED=()

log() { printf '==> %s\n' "$*"; }
ok() { printf '    ok: %s\n' "$*"; }
fail() {
  printf '    FAILED: %s\n' "$*" >&2
  FAILED+=("$1")
}

while [ $# -gt 0 ]; do
  case "$1" in
    --only)
      ONLY="${2:?--only needs an area}"
      shift 2
      ;;
    -h | --help)
      sed -n '2,12p' "$0"
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

shell_files() {
  if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    # tracked + new/untracked, but without ignored files
    git ls-files -z --cached --others --exclude-standard -- '*.sh' | tr '\0' '\n'
  else
    find . -name '*.sh' -not -path './.git/*' | sed 's#^\./##'
  fi
}

case "$ONLY" in
  '' | syntax | format | shellcheck | docs | secrets | tests) ;;
  *)
    echo "--only accepts: syntax format shellcheck docs secrets tests" >&2
    exit 1
    ;;
esac

want() { [ -z "$ONLY" ] || [ "$ONLY" = "$1" ]; }

mapfile -t FILES < <(shell_files)
[ "${#FILES[@]}" -gt 0 ] || {
  echo "no *.sh files found" >&2
  exit 1
}

if want syntax; then
  log "Syntax (bash -n)"
  for f in "${FILES[@]}"; do
    if bash -n "$f"; then ok "$f"; else fail "syntax: $f"; fi
  done
fi

if want format; then
  log "Format (shfmt --check, ${SHFMT_OPTS[*]})"
  command -v shfmt >/dev/null || {
    echo "shfmt is missing; see .github/workflows/ci.yml for the version" >&2
    exit 1
  }
  if shfmt -d "${SHFMT_OPTS[@]}" "${FILES[@]}"; then
    ok "all files formatted"
  else
    fail "format: shfmt (autofix: shfmt -w ${SHFMT_OPTS[*]} <file>)"
  fi
fi

if want shellcheck; then
  log "ShellCheck"
  command -v shellcheck >/dev/null || {
    echo "shellcheck is missing; see .github/workflows/ci.yml for the version" >&2
    exit 1
  }
  if shellcheck -x "${FILES[@]}"; then ok "no findings"; else fail "shellcheck"; fi
fi

if want docs; then
  log "Markdown without credential values"
  if python3 tools/check_docs_secrets.py; then ok "docs"; else fail "docs"; fi
fi

if want tests; then
  log "Self-tests of the check scripts"
  if python3 -m unittest discover -s tools -q; then ok "tests"; else fail "tests"; fi
fi

if want secrets; then
  log "Secrets (gitleaks, worktree + history)"
  command -v gitleaks >/dev/null || {
    echo "gitleaks is missing; see .github/workflows/ci.yml for the version" >&2
    exit 1
  }
  if gitleaks dir . --config .gitleaks.toml --redact --no-banner --exit-code 1; then
    ok "worktree"
  else
    fail "secrets: worktree"
  fi
  if gitleaks git . --config .gitleaks.toml --redact --no-banner --exit-code 1; then
    ok "history"
  else
    fail "secrets: history"
  fi
fi

echo
if [ "${#FAILED[@]}" -gt 0 ]; then
  printf 'Failed: %s\n' "${FAILED[*]}" >&2
  exit 1
fi
echo "All checks passed."
