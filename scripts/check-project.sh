#!/usr/bin/env bash
# Verifies a generated Rust or Go project the way section 9 of docs/prd-mvp.md describes.
# Usage: scripts/check-project.sh <project-dir>
# With DATABASE_URL set, also runs the ignored database tests and an end-to-end HTTP check.
set -euo pipefail

dir=${1:?usage: check-project.sh <project-dir>}
cd "$dir"

bindir=$(mktemp -d)

if [ -f Cargo.toml ]; then
  cargo fmt --check
  cargo clippy --locked --all-targets -- -D warnings
  cargo test --locked
  cargo build --locked
  server="${CARGO_TARGET_DIR:-target}"/debug/"$(sed -n 's/^name = "\(.*\)"/\1/p' Cargo.toml | head -1)"
  database_tests() { cargo test --locked -- --ignored; }
elif [ -f go.mod ]; then
  unformatted=$(gofmt -l .)
  [ -z "$unformatted" ] || { echo "gofmt needed:"; echo "$unformatted"; exit 1; }
  go mod tidy -diff
  go vet ./...
  go test ./...
  go build -o "$bindir/server" ./cmd/server
  server="$bindir/server"
  database_tests() { go test -count=1 -tags integration ./...; }
else
  echo "no Cargo.toml or go.mod in $dir"
  exit 1
fi

if [ -z "${DATABASE_URL:-}" ]; then
  echo "DATABASE_URL not set: skipped database tests and end-to-end check"
  rm -rf "$bindir"
  exit 0
fi

database_tests

port=${CHECK_PORT:-3917}
log=$(mktemp)
PORT=$port "$server" >"$log" 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null || true; rm -rf "$log" "$bindir"' EXIT

for _ in $(seq 1 50); do
  curl -sf "http://127.0.0.1:$port/health" >/dev/null && break
  kill -0 $pid 2>/dev/null || { cat "$log"; echo "server exited early"; exit 1; }
  sleep 0.2
done

base="http://127.0.0.1:$port"
expect() { # expect <status> <curl args...>
  local want=$1; shift
  local got
  got=$(curl -s -o /dev/null -w '%{http_code}' "$@")
  [ "$got" = "$want" ] || { echo "FAIL: expected $want, got $got for: $*"; exit 1; }
}

expect 200 "$base/health"
expect 200 "$base/ready"
created=$(curl -sf -X POST -H 'content-type: application/json' -d '{"name":"pen"}' "$base/api/v1/items")
id=$(echo "$created" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
[ -n "$id" ] || { echo "FAIL: no id in $created"; exit 1; }
expect 200 "$base/api/v1/items/$id"
expect 200 -X PUT -H 'content-type: application/json' -d '{"name":"ink"}' "$base/api/v1/items/$id"
expect 200 "$base/api/v1/items"
expect 400 -X POST -H 'content-type: application/json' -d '{"name":""}' "$base/api/v1/items"
expect 204 -X DELETE "$base/api/v1/items/$id"
expect 404 "$base/api/v1/items/$id"

# graceful shutdown
kill -TERM $pid
wait $pid
echo "OK: all checks passed"
