#!/usr/bin/env bash
# Lokale Spiegelung der CI-Prüfungen.
#
#   tools/check.sh                 # alles
#   tools/check.sh --only docs     # nur ein Bereich
#
# Bereiche: syntax, format, shellcheck, docs, secrets, tests
# Benötigt: shellcheck + shfmt + gitleaks (außer bei den reinen Python-Checks).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$SCRIPT_DIR"

SHFMT_OPTS=(-i 2 -ci)
ONLY=""
FAILED=()

log() { printf '==> %s\n' "$*"; }
ok() { printf '    ok: %s\n' "$*"; }
fail() {
  printf '    FEHLER: %s\n' "$*" >&2
  FAILED+=("$1")
}

while [ $# -gt 0 ]; do
  case "$1" in
    --only)
      ONLY="${2:?--only braucht einen Bereich}"
      shift 2
      ;;
    -h | --help)
      sed -n '2,12p' "$0"
      exit 0
      ;;
    *)
      echo "Unbekanntes Argument: $1" >&2
      exit 1
      ;;
  esac
done

shell_files() {
  if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    # versioniert + neu/untracked, aber ohne ignorierte Dateien
    git ls-files -z --cached --others --exclude-standard -- '*.sh' | tr '\0' '\n'
  else
    find . -name '*.sh' -not -path './.git/*' | sed 's#^\./##'
  fi
}

case "$ONLY" in
  '' | syntax | format | shellcheck | docs | secrets | tests) ;;
  *)
    echo "--only kennt nur: syntax format shellcheck docs secrets tests" >&2
    exit 1
    ;;
esac

want() { [ -z "$ONLY" ] || [ "$ONLY" = "$1" ]; }

mapfile -t FILES < <(shell_files)
[ "${#FILES[@]}" -gt 0 ] || {
  echo "keine *.sh gefunden" >&2
  exit 1
}

if want syntax; then
  log "Syntax (bash -n)"
  for f in "${FILES[@]}"; do
    if bash -n "$f"; then ok "$f"; else fail "syntax: $f"; fi
  done
fi

if want format; then
  log "Formatierung (shfmt --check, ${SHFMT_OPTS[*]})"
  command -v shfmt >/dev/null || {
    echo "shfmt fehlt — siehe .github/workflows/ci.yml für die Version" >&2
    exit 1
  }
  if shfmt -d "${SHFMT_OPTS[@]}" "${FILES[@]}"; then
    ok "alle Dateien formatiert"
  else
    fail "format: shfmt (Autofix: shfmt -w ${SHFMT_OPTS[*]} <datei>)"
  fi
fi

if want shellcheck; then
  log "ShellCheck"
  command -v shellcheck >/dev/null || {
    echo "shellcheck fehlt — siehe .github/workflows/ci.yml für die Version" >&2
    exit 1
  }
  if shellcheck -x "${FILES[@]}"; then ok "keine Befunde"; else fail "shellcheck"; fi
fi

if want docs; then
  log "Markdown ohne Credential-Werte"
  if python3 tools/check_docs_secrets.py; then ok "docs"; else fail "docs"; fi
fi

if want tests; then
  log "Selbsttests der Prüfskripte"
  if python3 -m unittest discover -s tools -q; then ok "tests"; else fail "tests"; fi
fi

if want secrets; then
  log "Secrets (gitleaks, Arbeitsbaum + Historie)"
  command -v gitleaks >/dev/null || {
    echo "gitleaks fehlt — siehe .github/workflows/ci.yml für die Version" >&2
    exit 1
  }
  if gitleaks dir . --config .gitleaks.toml --redact --no-banner --exit-code 1; then
    ok "Arbeitsbaum"
  else
    fail "secrets: Arbeitsbaum"
  fi
  if gitleaks git . --config .gitleaks.toml --redact --no-banner --exit-code 1; then
    ok "Historie"
  else
    fail "secrets: Historie"
  fi
fi

echo
if [ "${#FAILED[@]}" -gt 0 ]; then
  printf 'Fehlgeschlagen: %s\n' "${FAILED[*]}" >&2
  exit 1
fi
echo "Alle Prüfungen bestanden."
