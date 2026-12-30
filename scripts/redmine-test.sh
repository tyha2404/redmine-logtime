#!/usr/bin/env bash
# Starts the Docker Redmine for the integration tests, seeds it and writes dev1's API key to
# docker/.data/api_key. Safe to run again.
set -euo pipefail
cd "$(dirname "$0")/.."

compose() { docker compose -f docker/docker-compose.yml "$@"; }

compose up -d
echo "Đợi Redmine ở http://localhost:3000 (lần đầu có thể vài phút)..."
ready=0
for _ in $(seq 1 120); do
  if curl -fsS -o /dev/null http://localhost:3000/login; then
    ready=1
    break
  fi
  sleep 5
done
[ "$ready" = 1 ] || { echo "Redmine không trả lời. Xem: docker compose -f docker/docker-compose.yml logs redmine" >&2; exit 1; }

output="$(compose exec -T redmine bin/rails runner /seed.rb)"
key="$(printf '%s\n' "$output" | sed -n 's/.*dev1 API key: \([0-9a-f]\{40\}\).*/\1/p' | tail -1)"
[ -n "$key" ] || { echo "Seed không in ra API key:" >&2; printf '%s\n' "$output" >&2; exit 1; }
mkdir -p docker/.data
printf '%s\n' "$key" > docker/.data/api_key
echo "Xong. Key của dev1 nằm trong docker/.data/api_key."
