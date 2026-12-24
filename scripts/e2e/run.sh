#!/usr/bin/env bash
set -uo pipefail

usage='usage: run.sh <server-binary> <rust|go|java> [minimal|crud] [none|jwt]  (DATABASE_URL must point at a database used only by this run)'
here=$(dirname "$(realpath "$0")")
server=$(realpath "${1:?$usage}")
lang=${2:?$usage}
example=${3:-minimal}
auth=${4:-none}
term_exit=0 int_exit=0
[ "$lang" != java ] || term_exit=143 int_exit=130
: "${DATABASE_URL:?DATABASE_URL is required}"

port=${E2E_PORT:-3931}
other_port=$((port + 1))
base=http://127.0.0.1:$port
work=$(mktemp -d)
cd "$work"
failures=0
pids=()
token=""
jwt_env=()
[ "$auth" != jwt ] || jwt_env=(JWT_SECRET=e2e-secret-0123456789-abcdefghijklmnopqrstuv)
trap '[ ${#pids[@]} -eq 0 ] || kill "${pids[@]}" 2>/dev/null; rm -rf "$work"' EXIT

. "$here/lib.sh"

launch "$work/a.log" "$port"
a=$last
launch "$work/b.log" "$other_port"
b=$last
ready "$a" "$port" || { cat "$work/a.log"; echo "FAIL start: server A did not become ready"; exit 1; }
ready "$b" "$other_port" || { cat "$work/b.log"; echo "FAIL H28: second instance did not become ready"; exit 1; }
echo "pass H28"

req GET /health; is H1 200; has H1 "$body" '"status":"ok"'
req GET /ready; is H2 200

[ "$auth" != jwt ] || . "$here/auth.sh"
. "$here/items.sh"
. "$here/lifecycle.sh"
. "$here/config.sh"

if [ "$failures" -eq 0 ]; then echo "OK: all e2e checks passed"; else echo "$failures check(s) failed"; exit 1; fi
