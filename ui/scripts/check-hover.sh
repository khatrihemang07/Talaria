#!/usr/bin/env bash
# Fails on a :hover rule that does not ask for a mouse: on a touch screen it sticks after a tap.
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 1

hits=$(find src -type f \( -name '*.css' -o -name '*.svelte' \) -exec awk '
  FNR == 1 { depth = 0; guard = 0; comment = 0; head = "" }
  {
    line = $0; code = ""
    while (line != "") {
      at = index(line, comment ? "*/" : "/*")
      if (!at) { if (!comment) code = code line; break }
      if (!comment) code = code substr(line, 1, at - 1)
      line = substr(line, at + 2); comment = !comment
    }
    for (i = 1; i <= length(code); i++) {
      c = substr(code, i, 1)
      if (!guard && substr(code, i, 6) == ":hover") print FILENAME ":" FNR
      if (c == "{") {
        depth++
        if (!guard && head ~ /@media +\(hover: hover\) and \(pointer: fine\)/) guard = depth
        head = ""
      } else if (c == "}") {
        if (guard == depth) guard = 0
        depth--; head = ""
      } else if (c == ";") head = ""
      else head = head c
    }
    head = head " "
  }
' {} +)

if [ -n "$hits" ]; then
  echo "Unguarded :hover (put it inside @media (hover: hover) and (pointer: fine)):" >&2
  echo "$hits" >&2
  exit 1
fi
echo "check-hover: ok"
