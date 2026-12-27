#!/usr/bin/env bash
# Aktiviert die versionierten Git-Hooks aus .githooks/ (idempotent).
set -euo pipefail

ROOT="$(git rev-parse --show-toplevel)"
cd "$ROOT"

chmod +x .githooks/pre-push
git config --local core.hooksPath .githooks

echo "Git-Hooks aktiv: core.hooksPath=$(git config --local core.hooksPath)"
echo "Der pre-push-Hook prüft Syntax, Doku, Selbsttests sowie — falls installiert —"
echo "shfmt, ShellCheck und gitleaks. Umgehen mit: git push --no-verify"
