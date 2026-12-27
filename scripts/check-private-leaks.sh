#!/usr/bin/env bash
# Fails when a committed (or about to be committed) file holds an identifier from the private real
# statements.
#   usage: TALARIA_PRIVATE_STATEMENTS=<folder> scripts/check-private-leaks.sh [--commits A..B]
# The folder holds denylist.txt. Unset, as on any machine without the private files: a notice only.
set -euo pipefail
exec python3 "$(dirname "$0")/check_private_leaks.py" "$@"
