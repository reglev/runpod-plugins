#!/usr/bin/env python3
"""Blockiert echte Credentials in Markdown-Dokumenten.

Regel des Repos: in *.md dürfen keine Credential-Werte stehen. Platzhalter sind
erlaubt — z. B. ``HF_TOKEN="..."``, ``API_KEY=<dein-key>``, ``TOKEN=$HF_TOKEN``,
``PASSWORD=xxx`` oder ``apikey: not-needed``.

Geprüft werden alle von git verwalteten ``*.md``-Dateien (Fallback ohne git:
rekursiv im aktuellen Verzeichnis). Exit 1 bei Fund, 0 wenn sauber.
Eine Zeile lässt sich bewusst freigeben mit ``<!-- docsecret-ok: Begründung -->``.
"""

from __future__ import annotations

import os
import re
import subprocess
import sys

# Bekannte Token-Formate. Absichtlich konservativ: erst ab einer Länge, die bei
# echten Schlüsseln üblich ist, damit Wörter wie "task-" nicht anschlagen.
TOKEN_PATTERNS = [
    ("GitHub-Token", re.compile(r"\b(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,})\b")),
    ("HuggingFace-Token", re.compile(r"\bhf_[A-Za-z0-9]{20,}\b")),
    ("OpenAI/Anthropic-Key", re.compile(r"\bsk-[A-Za-z0-9_-]{20,}\b")),
    ("AWS-Access-Key", re.compile(r"\b(?:AKIA|ASIA|AIDA)[0-9A-Z]{16}\b")),
    ("Google-API-Key", re.compile(r"\bAIza[0-9A-Za-z_-]{35}\b")),
    ("Slack-Token", re.compile(r"\bxox[baprs]-[A-Za-z0-9-]{10,}\b")),
    ("GitLab-Token", re.compile(r"\bglpat-[A-Za-z0-9_-]{20,}\b")),
    ("Stripe-Live-Key", re.compile(r"\b[rs]k_live_[A-Za-z0-9]{20,}\b")),
    ("JWT", re.compile(r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\b")),
    ("Private Key", re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----")),
]

# KEY=value / "key": "value" für credential-verdächtige Schlüsselnamen.
# Nur Singular-Endungen: `completion_tokens=…` oder `max_tokens=…` sind Zahlen,
# keine Credentials. Punkte im Schlüssel (`tok.pad_token=…`) sind Attributzugriff.
ASSIGNMENT = re.compile(
    r"""(?ix)
    \b([A-Za-z0-9_-]*(?:token|secret|passw(?:or)?d|api[_-]?key|access[_-]?key|
        private[_-]?key|credential))
    \s*[:=]\s*
    (?:"([^"\n]+)"|'([^'\n]+)'|([^\s"'`#]+))
    """
)

# Credentials in URLs: https://user:secret@host
URL_CREDS = re.compile(r"\b[a-z][a-z0-9+.-]*://[^/\s:@]+:([^/\s@]{4,})@", re.IGNORECASE)

TOKENIZER_KEYS = {
    "pad_token",
    "eos_token",
    "bos_token",
    "unk_token",
    "sep_token",
    "cls_token",
    "mask_token",
    "additional_special_tokens",
}

PLACEHOLDER_HINTS = (
    "not-needed",
    "not_needed",
    "no-key",
    "changeme",
    "change-me",
    "change_me",
    "placeholder",
    "example",
    "beispiel",
    "dummy",
    "sample",
    "redacted",
    "dein",
    "deine",
    "deinen",
    "your",
    "einfuegen",
    "einfügen",
    "eintragen",
    "ersetzen",
    "secret",
    "password",
    "username",
    "hier",
)


def is_placeholder(value: str) -> bool:
    """True, wenn der Wert offensichtlich kein echtes Credential ist."""
    v = value.strip().strip("\"'")
    if not v:
        return True
    # $VAR, ${VAR}, <dein-token>, {{ var }}, $(command)
    if v[0] in "$<{(":
        return True
    if v.endswith(">"):
        return True
    # nur Punkte/Sterne/x/X/Unterstriche/Bindestriche: "...", "***", "xxx", "<...>"
    if re.fullmatch(r"[.…*xX_\-]+", v):
        return True
    # abgeschnittene Beispiele: hf_..., rps_..., user_...
    if "..." in v or "…" in v:
        return True
    # Shell-Ausdruck: $HF_TOKEN, ${VAR:-fallback}, $(grep ...)
    if re.search(r"\$[({]?", v):
        return True
    # reine ENV-Variable: HF_TOKEN, GITHUB_TOKEN, OPENAI_API_KEY
    if re.fullmatch(r"[A-Z][A-Z0-9_]{2,}", v):
        return True
    # Prosa statt Wert: `access key = Runpod`, `secret = see above`
    if re.fullmatch(r"[A-Za-z]+", v):
        return True
    low = v.lower()
    if low in {"none", "null", "true", "false", "yes", "no", "empty", "tbd", "todo"}:
        return True
    return any(hint in low for hint in PLACEHOLDER_HINTS)


def markdown_files() -> list[str]:
    try:
        out = subprocess.run(
            ["git", "ls-files", "-z", "--", "*.md"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout
        files = [p for p in out.split("\0") if p]
        if files:
            return files
    except (OSError, subprocess.CalledProcessError):
        pass

    found: list[str] = []
    for root, dirs, names in os.walk("."):
        dirs[:] = [d for d in dirs if d not in {".git", "node_modules", ".venv"}]
        for name in names:
            if name.endswith(".md"):
                found.append(os.path.normpath(os.path.join(root, name)))
    return sorted(found)


def redact(value: str) -> str:
    v = value.strip().strip("\"'")
    if len(v) <= 6:
        return "***"
    return f"{v[:4]}…{v[-2:]} ({len(v)} Zeichen)"


def check_line(text: str) -> list[str]:
    findings: list[str] = []
    for label, pattern in TOKEN_PATTERNS:
        for match in pattern.finditer(text):
            findings.append(f"{label}: {redact(match.group(0))}")

    for match in URL_CREDS.finditer(text):
        if not is_placeholder(match.group(1)):
            findings.append(f"URL-Credential: {redact(match.group(1))}")

    for match in ASSIGNMENT.finditer(text):
        key = match.group(1)
        value = next(g for g in match.groups()[1:] if g is not None)
        # Tokenizer-Felder (pad_token=…, eos_token=…) sind keine Credentials.
        if key.lower().lstrip("_") in TOKENIZER_KEYS:
            continue
        # Kürzere Werte sind Prosa/Code-Fragmente (`secret = S3`), keine Keys.
        if len(value.strip()) < 6:
            continue
        if not is_placeholder(value):
            findings.append(f"{key}={redact(value)}")
    return findings


def main() -> int:
    files = markdown_files()
    if not files:
        print("check_docs_secrets: keine Markdown-Dateien gefunden")
        return 0

    problems = 0
    for path in files:
        try:
            with open(path, encoding="utf-8", errors="replace") as fh:
                lines = fh.readlines()
        except OSError as exc:
            print(f"{path}: nicht lesbar ({exc})", file=sys.stderr)
            problems += 1
            continue
        for lineno, line in enumerate(lines, 1):
            if "docsecret-ok" in line:
                continue
            for finding in check_line(line):
                print(f"{path}:{lineno}: mögliches Credential — {finding}")
                problems += 1

    if problems:
        print(
            f"\n{problems} Fund(e). Erlaubt sind nur Platzhalter, z. B. "
            'TOKEN="...", API_KEY=<dein-key> oder TOKEN=$HF_TOKEN.',
            file=sys.stderr,
        )
        return 1
    print(f"check_docs_secrets: {len(files)} Markdown-Datei(en) ohne Credential-Werte")
    return 0


if __name__ == "__main__":
    sys.exit(main())
