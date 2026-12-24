fail() { echo "FAIL $1: $2"; failures=$((failures + 1)); }
ok() { if [ "$2" = "$3" ]; then echo "pass $1"; else fail "$1" "got '$2', want '$3'"; fi; }
has() { if echo "$2" | grep -q -- "$3"; then echo "pass $1"; else fail "$1" "'$3' not in: $2"; fi; }
lacks() { if echo "$2" | grep -q -- "$3"; then fail "$1" "'$3' found in: $2"; else echo "pass $1"; fi; }

req() {
  local extra=()
  [ $# -ge 3 ] && extra=(--data "$3")
  [ -z "$token" ] || extra+=(-H "Authorization: Bearer $token")
  local out
  out=$(curl -s -w '\n%{http_code}' -X "$1" -H 'content-type: application/json' ${extra[@]+"${extra[@]}"} "$base$2")
  status=${out##*$'\n'}
  body=${out%$'\n'*}
}

is() {
  local why=""
  [ "$status" = "$2" ] || why="status $status, want $2"
  [ -z "${3:-}" ] || echo "$body" | grep -q "\"code\":\"$3\"" || why="$why code is not $3"
  if [ -z "$why" ]; then echo "pass $1"; else fail "$1" "$why: $body"; fi
}

launch() {
  local log=$1 listen=$2
  shift 2
  set -m
  env -i PATH="$PATH" DATABASE_URL="$DATABASE_URL" PORT="$listen" ${jwt_env[@]+"${jwt_env[@]}"} "$@" "$server" >"$log" 2>&1 &
  last=$!
  set +m
  pids+=("$last")
}

ready() {
  for _ in $(seq 300); do
    curl -sf "http://127.0.0.1:$2/health" >/dev/null && return 0
    kill -0 "$1" 2>/dev/null || return 1
    sleep 0.1
  done
  return 1
}

stop() {
  kill -"$2" "$1"
  for _ in $(seq 50); do
    kill -0 "$1" 2>/dev/null || break
    sleep 0.1
  done
  if kill -0 "$1" 2>/dev/null; then
    kill -9 "$1"
    wait "$1" 2>/dev/null
    exit_code=timeout
  else
    wait "$1"
    exit_code=$?
  fi
}

must_exit() {
  local id=$1 pattern=$2 out code
  shift 2
  out=$(env -i PATH="$PATH" ${jwt_env[@]+"${jwt_env[@]}"} "$@" timeout 10 "$server" 2>&1)
  code=$?
  if [ "$code" -eq 0 ] || [ "$code" -eq 124 ]; then fail "$id" "exit code $code, want non-zero"; return; fi
  echo "$out" | grep -qE 'panicked|goroutine [0-9]+ \[' && { fail "$id" "panic trace: $out"; return; }
  has "$id" "$out" "$pattern"
}
