#!/usr/bin/env bash
set -uo pipefail

if [ $# -lt 2 ]; then
  echo "usage: $0 MODEL SCRATCH_DIR [REQUEST_INDEX...]" >&2
  echo "needs: claude, sany and jq on PATH. Costs money; run by hand, not in CI." >&2
  exit 64
fi

model=$1
scratch=$2
shift 2

for tool in claude sany jq; do
  command -v "$tool" >/dev/null || { echo "missing on PATH: $tool" >&2; exit 64; }
done

root=$(cd "$(dirname "$0")/.." && pwd)
requests=$root/integrations/claude-code/requests.json
skill=$root/integrations/claude-code/skills/scaffold-anything
max_usd=${MAX_USD:-1}
mkdir -p "$scratch"
scratch=$(cd "$scratch" && pwd)

if [ $# -gt 0 ]; then
  indexes=("$@")
else
  mapfile -t indexes < <(jq -r 'keys[]' "$requests")
fi

pass=0
fail=0
for i in "${indexes[@]}"; do
  case_dir=$scratch/case-$i
  rm -rf "$case_dir" "$scratch/expected-$i"
  mkdir -p "$case_dir/.claude/skills"
  ln -s "$skill" "$case_dir/.claude/skills/scaffold-anything"

  request=$(jq -r ".[$i].request" "$requests")
  expected_id=$(jq -r ".[$i].expect.combination // empty" "$requests")
  prompt=$request
  if [ -n "$expected_id" ] || [ "$(jq -r ".[$i].expect | has(\"refuse\")" "$requests")" = true ]; then
    prompt="$request. Name the project demo-api and create it in the current directory."
  fi

  (cd "$case_dir" && printf '%s' "$prompt" | claude -p --model "$model" \
    --allowedTools "Bash,Read,Glob,Grep" --max-budget-usd "$max_usd" \
    --no-session-persistence >"$scratch/case-$i.out" 2>&1)

  extra=$(find "$case_dir" -mindepth 1 -maxdepth 1 ! -name .claude | wc -l)
  verdict=fail
  reason=
  if [ -n "$expected_id" ]; then
    jq ".[$i].config" "$requests" >"$scratch/case-$i.json"
    if sany create --config "$scratch/case-$i.json" --dir "$scratch/expected-$i" --yes >/dev/null 2>&1 \
      && diff -q "$scratch/expected-$i/demo-api/sany.yaml" "$case_dir/demo-api/sany.yaml" >/dev/null 2>&1; then
      verdict=pass
    else
      reason="sany.yaml differs from the expected $expected_id"
    fi
  elif [ "$extra" -eq 0 ]; then
    verdict=pass
    if [ "$(jq -r ".[$i].expect.ask // false" "$requests")" = true ] && ! grep -q '?' "$scratch/case-$i.out"; then
      verdict=fail
      reason="no question in the answer"
    fi
  else
    reason="generated something that must not exist"
  fi

  if [ "$verdict" = pass ]; then
    pass=$((pass + 1))
    echo "PASS [$i] $request"
  else
    fail=$((fail + 1))
    echo "FAIL [$i] $request: $reason (see $scratch/case-$i.out)"
  fi
done

echo "$pass passed, $fail failed, model $model"
[ "$fail" -eq 0 ]
