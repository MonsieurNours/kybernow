#!/bin/bash
# Manettes au-delà de leurs touches (iPhone, iPad, Apple TV), sans manette ni
# simulateur : pavé tactile annoncé et lu, effets rejoués au premier plan.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
APP="$HERE/../.."
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
swiftc -o "$WORK/pad-extras" "$HERE/main.swift" "$APP/../tvos/KyberKitTV/PadTraits.swift"
"$WORK/pad-extras"
