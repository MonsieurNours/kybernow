#!/bin/bash
# Ce que l'app Mac publie dans iCloud (KyberNow/CloudPublisher.swift) : jamais
# le billet de réveil. Les deux types sont pris tels quels dans leurs sources.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
type_of() { awk -v start="struct $1:" 'index($0, start) { on = 1 } on { print } on && /^}/ { exit }' "$2"; }
{
  echo "import Foundation"
  type_of WakeTarget "$HERE/../../KyberKit/ConsoleClientCore.swift"
  type_of CloudHost "$HERE/../../KyberNow/CloudPublisher.swift"
} > "$WORK/types.swift"
swiftc -o "$WORK/cloud" "$HERE/main.swift" "$WORK/types.swift"
"$WORK/cloud"
