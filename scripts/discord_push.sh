#!/usr/bin/env bash
# ZeroClaw/Discord push helper for VPS night-runner.
# Usage: discord_push.sh "message" [json-file]
set -euo pipefail
: "${DISCORD_WEBHOOK_URL:?DISCORD_WEBHOOK_URL unset}"
MSG="${1:?message required}"
JSON="${2:-}"

payload=$(jq -n --arg msg "$MSG" '{content: $msg}')
if [ -n "$JSON" ] && [ -f "$JSON" ]; then
  # Send as file attachment (multipart)
  curl -sS -X POST "$DISCORD_WEBHOOK_URL" \
    -F "payload_json=$payload" \
    -F "files[0]=@$JSON" > /dev/null
else
  curl -sS -X POST "$DISCORD_WEBHOOK_URL" \
    -H "Content-Type: application/json" \
    -d "$payload" > /dev/null
fi
echo "pushed: $(date -u +%FT%TZ)"
