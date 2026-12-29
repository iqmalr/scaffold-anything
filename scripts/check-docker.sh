#!/usr/bin/env bash
# Verifies the Docker delivery of a generated project: builds the image, starts it with compose, runs the HTTP checks, stops it.
# Usage: scripts/check-docker.sh <project-dir>
# Needs a Docker daemon and a project generated with --delivery docker,compose.
set -euo pipefail

dir=${1:?usage: check-docker.sh <project-dir>}
here=$(cd "$(dirname "$0")" && pwd)
cd "$dir"

[ -f compose.yaml ] || { echo "no compose.yaml in $dir"; exit 1; }
auth=$(sed -n 's/^auth: *//p' sany.yaml)
export PORT=${CHECK_PORT:-3927}
export POSTGRES_PASSWORD=check-password

if [ "${auth:-none}" = jwt ]; then
  unset JWT_SECRET
  if docker compose config >/dev/null 2>&1; then
    echo "FAIL: compose must refuse to start without JWT_SECRET"
    exit 1
  fi
  export JWT_SECRET=check-secret-0123456789-abcdefghijklmnop
fi

trap 'docker compose logs --no-color app | tail -n 40; docker compose down -v --remove-orphans >/dev/null 2>&1 || true' EXIT

docker compose up --build -d

for _ in $(seq 1 150); do
  curl -sf "http://127.0.0.1:$PORT/health" >/dev/null && break
  [ -n "$(docker compose ps -q --status running app)" ] || { echo "app container exited early"; exit 1; }
  sleep 0.4
done

"$here/http-check.sh" "http://127.0.0.1:$PORT" "$PWD"

docker compose stop app
container=$(docker compose ps -a -q app)
code=$(docker inspect -f '{{.State.ExitCode}}' "$container")
language=$(sed -n 's/^  language: *//p' sany.yaml)
[ "$code" = 0 ] || { [ "$language" = java ] && [ "$code" = 143 ]; } || { echo "FAIL: exit $code after SIGTERM"; exit 1; }
echo "OK: docker checks passed"
