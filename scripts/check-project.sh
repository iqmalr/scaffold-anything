#!/usr/bin/env bash
# Verifies a generated Rust, Go or Java project the way section 9 of docs/prd-mvp.md describes.
# Usage: scripts/check-project.sh <project-dir>
# With DATABASE_URL set, also runs the ignored database tests and an end-to-end HTTP check.
set -euo pipefail

dir=${1:?usage: check-project.sh <project-dir>}
here=$(cd "$(dirname "$0")" && pwd)
cd "$dir"

bindir=$(mktemp -d)

if [ -f Cargo.toml ]; then
  cargo fmt --check
  cargo clippy --locked --all-targets -- -D warnings
  cargo test --locked
  cargo build --locked
  server=("${CARGO_TARGET_DIR:-target}"/debug/"$(sed -n 's/^name = "\(.*\)"/\1/p' Cargo.toml | head -1)")
  database_tests() { cargo test --locked -- --ignored; }
elif [ -f go.mod ]; then
  unformatted=$(gofmt -l .)
  [ -z "$unformatted" ] || { echo "gofmt needed:"; echo "$unformatted"; exit 1; }
  go mod tidy -diff
  go vet ./...
  go test ./...
  if [ -d cmd/server ]; then main=./cmd/server; else main=.; fi
  go build -o "$bindir/server" "$main"
  server=("$bindir/server")
  database_tests() { go test -count=1 -tags integration ./...; }
elif [ -f pom.xml ]; then
  ./mvnw -B -q spotless:check
  ./mvnw -B -q package
  server=(java -jar "target/$(sed -n 's/^project_name: *//p' sany.yaml).jar")
  database_tests() { ./mvnw -B -q -Pintegration test; }
elif [ -f build.gradle.kts ]; then
  ./gradlew --no-daemon -q spotlessCheck
  ./gradlew --no-daemon -q build
  server=(java -jar "build/libs/$(sed -n 's/^project_name: *//p' sany.yaml).jar")
  database_tests() { ./gradlew --no-daemon -q integrationTest; }
else
  echo "no Cargo.toml, go.mod, pom.xml or build.gradle.kts in $dir"
  exit 1
fi

if [ -z "${DATABASE_URL:-}" ]; then
  echo "DATABASE_URL not set: skipped database tests and end-to-end check"
  rm -rf "$bindir"
  exit 0
fi

database_tests

auth=none
example=crud
if [ -f sany.yaml ]; then
  auth=$(sed -n 's/^auth: *//p' sany.yaml)
  auth=${auth:-none}
  example=$(sed -n 's/^example: *//p' sany.yaml)
  example=${example:-minimal}
fi

port=${CHECK_PORT:-3917}
log=$(mktemp)

if [ "$auth" = jwt ]; then
  code=0
  env -u JWT_SECRET PORT=$((port + 1)) timeout 10 "${server[@]}" >"$log" 2>&1 || code=$?
  [ "$code" = 1 ] && grep -q JWT_SECRET "$log" || { cat "$log"; echo "FAIL: the server must refuse to start without JWT_SECRET (exit $code)"; exit 1; }
  export JWT_SECRET=check-secret-0123456789-abcdefghijklmnop
fi

PORT=$port "${server[@]}" >"$log" 2>&1 &
pid=$!
trap 'kill $pid 2>/dev/null || true; rm -rf "$log" "$bindir"' EXIT

for _ in $(seq 1 150); do
  curl -sf "http://127.0.0.1:$port/health" >/dev/null && break
  kill -0 $pid 2>/dev/null || { cat "$log"; echo "server exited early"; exit 1; }
  sleep 0.2
done

"$here/http-check.sh" "http://127.0.0.1:$port" "$PWD"

# graceful shutdown
kill -TERM $pid
code=0
wait $pid || code=$?
[ "$code" = 0 ] || { [ "${server[0]}" = java ] && [ "$code" = 143 ]; } || { cat "$log"; echo "FAIL: exit $code after SIGTERM"; exit 1; }
echo "OK: all checks passed"
