#!/usr/bin/env bash
set -euo pipefail

# Verify a TEAL file compiles via algod (/v2/teal/compile).
# Defaults to AlgoKit LocalNet (http://localhost:4001) with standard dev token,
# or override ALGOD_URL (e.g. https://testnet-api.algonode.cloud) and ALGOD_TOKEN.

if [ $# -lt 1 ]; then
    echo "Usage: $0 <path/to/program.teal>" >&2
    exit 1
fi

TEAL_FILE="$1"
ALGOD_URL="${ALGOD_URL:-http://localhost:4001}"
ALGOD_TOKEN="${ALGOD_TOKEN:-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa}"

RESPONSE=$(curl -sS -w "\n%{http_code}" \
    -X POST "${ALGOD_URL}/v2/teal/compile" \
    -H "X-Algo-API-Token: ${ALGOD_TOKEN}" \
    --data-binary "@${TEAL_FILE}")

HTTP_CODE=$(printf '%s\n' "$RESPONSE" | tail -n1)
BODY=$(printf '%s\n' "$RESPONSE" | sed '$d')

if [ "$HTTP_CODE" -ne 200 ]; then
    echo "algod compile failed (HTTP ${HTTP_CODE}): ${BODY}" >&2
    exit 1
fi

echo "algod compile OK: ${BODY}"
