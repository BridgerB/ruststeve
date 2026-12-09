#!/usr/bin/env bash
# Refuse any file that looks like it holds a token or key. Run before every commit on this branch.
# This branch is public (it lives in the public ruststeve repo).
set -u
pat='gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|sk-ant-[A-Za-z0-9_-]{10,}|CLAUDE_CODE_OAUTH_TOKEN=[^ ]|CC_CLOUD_KEY=[^ ]|CHAT_KEY=[^ ]|-----BEGIN [A-Z ]*PRIVATE KEY'
files=("$@"); [ ${#files[@]} -eq 0 ] && mapfile -t files < <(git ls-files; git diff --cached --name-only)
files=("${files[@]/check-secrets.sh}"); if grep -nE "$pat" "${files[@]}" 2>/dev/null; then echo "check-secrets: refused, a secret-like string is above" >&2; exit 1; fi
