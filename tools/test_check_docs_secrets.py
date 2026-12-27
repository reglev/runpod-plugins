#!/usr/bin/env python3
"""Selbsttest für tools/check_docs_secrets.py (stdlib, kein pytest nötig)."""

import unittest

from check_docs_secrets import check_line


class PlaceholderAllowed(unittest.TestCase):
    def test_placeholders_pass(self) -> None:
        lines = [
            'HF_TOKEN="..."',
            "API_KEY=<dein-key>",
            "TOKEN=$HF_TOKEN",
            'export GITHUB_TOKEN="${GITHUB_TOKEN:-}"',
            "PASSWORD=xxx",
            "apikey: not-needed",
            "SECRET=***",
            "HF_TOKEN=hf_...",
            "access key = Runpod **user id** (`user_...`)",
        ]
        for line in lines:
            with self.subTest(line=line):
                self.assertEqual(check_line(line), [])

    def test_non_credentials_pass(self) -> None:
        lines = [
            "max_tokens=512",
            "| Prompt-Token | 134 |",
            "tok.pad_token=tok.eos_token",
            "Output-Tokens = 128",
            "HF_TOKEN (siehe README) wird aus der Umgebung gelesen",
        ]
        for line in lines:
            with self.subTest(line=line):
                self.assertEqual(check_line(line), [])


class RealSecretsDetected(unittest.TestCase):
    def test_known_token_formats(self) -> None:
        lines = [
            "HF_TOKEN=hf_" + "a" * 34,
            "GITHUB_TOKEN=ghp_" + "b" * 36,
            "AWS_ACCESS_KEY_ID=AKIA" + "C" * 16,
            "OPENAI_API_KEY=sk-" + "d" * 32,
            "url = https://user:SuperGeheim123@example.com/repo.git",
        ]
        for line in lines:
            with self.subTest(line=line):
                self.assertNotEqual(check_line(line), [])

    def test_assignment_with_value(self) -> None:
        self.assertNotEqual(check_line('PASSWORD="Sup3rGeheim123"'), [])


if __name__ == "__main__":
    unittest.main(verbosity=2)
