#!/usr/bin/env bash
# HTTP checks of a running generated project: health, readiness, optional JWT flow, items.
# Usage: scripts/http-check.sh <base-url> <project-dir>
# The project directory supplies sany.yaml, which says which example and auth were generated.
set -euo pipefail

base=${1:?usage: http-check.sh <base-url> <project-dir>}
project=${2:?usage: http-check.sh <base-url> <project-dir>}

auth=none
example=crud
if [ -f "$project/sany.yaml" ]; then
  auth=$(sed -n 's/^auth: *//p' "$project/sany.yaml")
  auth=${auth:-none}
  example=$(sed -n 's/^example: *//p' "$project/sany.yaml")
  example=${example:-minimal}
fi
protected=items
[ "$example" = catalog ] && protected=categories
expect() { # expect <status> <curl args...>
  local want=$1; shift
  local got
  got=$(curl -s -o /dev/null -w '%{http_code}' "$@")
  [ "$got" = "$want" ] || { echo "FAIL: expected $want, got $got for: $*"; exit 1; }
}

expect 200 "$base/health"
expect 200 "$base/ready"
auth_header=()
if [ "$auth" = jwt ]; then
  json='content-type: application/json'
  email="check-$$@example.com"
  credentials="{\"email\":\"$email\",\"password\":\"correct horse\"}"
  expect 401 "$base/api/v1/$protected"
  expect 401 -H 'Authorization: Bearer nope' "$base/api/v1/$protected"
  expect 400 -X POST -H "$json" -d '{"email":"nope","password":"correct horse"}' "$base/api/v1/auth/register"
  expect 201 -X POST -H "$json" -d "$credentials" "$base/api/v1/auth/register"
  expect 409 -X POST -H "$json" -d "$credentials" "$base/api/v1/auth/register"
  expect 401 -X POST -H "$json" -d "{\"email\":\"$email\",\"password\":\"wrong horse\"}" "$base/api/v1/auth/login"
  expect 401 -X POST -H "$json" -d '{"email":"nobody@example.com","password":"correct horse"}' "$base/api/v1/auth/login"
  session=$(curl -sf -X POST -H "$json" -d "$credentials" "$base/api/v1/auth/login")
  access=$(echo "$session" | sed -n 's/.*"access_token":"\([^"]*\)".*/\1/p')
  refresh=$(echo "$session" | sed -n 's/.*"refresh_token":"\([^"]*\)".*/\1/p')
  [ -n "$access" ] && [ -n "$refresh" ] || { echo "FAIL: no tokens in $session"; exit 1; }
  expect 401 -H "Authorization: Bearer ${access%.*}.AAAA" "$base/api/v1/$protected"
  auth_header=(-H "Authorization: Bearer $access")
  expect 200 "${auth_header[@]}" "$base/api/v1/$protected"
  expect 200 "$base/health"
  rotated=$(curl -sf -X POST -H "$json" -d "{\"refresh_token\":\"$refresh\"}" "$base/api/v1/auth/refresh")
  second=$(echo "$rotated" | sed -n 's/.*"refresh_token":"\([^"]*\)".*/\1/p')
  [ -n "$second" ] && [ "$second" != "$refresh" ] || { echo "FAIL: refresh did not rotate: $rotated"; exit 1; }
  expect 401 -X POST -H "$json" -d "{\"refresh_token\":\"$refresh\"}" "$base/api/v1/auth/refresh"
  expect 401 -X POST -H "$json" -d "{\"refresh_token\":\"$second\"}" "$base/api/v1/auth/refresh"
  session=$(curl -sf -X POST -H "$json" -d "$credentials" "$base/api/v1/auth/login")
  refresh=$(echo "$session" | sed -n 's/.*"refresh_token":"\([^"]*\)".*/\1/p')
  expect 204 -X POST -H "$json" -d "{\"refresh_token\":\"$refresh\"}" "$base/api/v1/auth/logout"
  expect 401 -X POST -H "$json" -d "{\"refresh_token\":\"$refresh\"}" "$base/api/v1/auth/refresh"
fi

if [ "$example" = catalog ]; then
  type='content-type: application/json'
  field() { sed -n "s/.*\"$1\":\([0-9]*\).*/\1/p"; }
  authed() { curl -sf ${auth_header[@]+"${auth_header[@]}"} "$@"; }
  category=$(authed -X POST -H "$type" -d '{"name":"tools"}' "$base/api/v1/categories" | field id)
  [ -n "$category" ] || { echo "FAIL: no category id"; exit 1; }
  expect 409 -X POST ${auth_header[@]+"${auth_header[@]}"} -H "$type" -d '{"name":"tools"}' "$base/api/v1/categories"
  expect 400 -X POST ${auth_header[@]+"${auth_header[@]}"} -H "$type" -d '{"name":""}' "$base/api/v1/categories"
  expect 200 ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/categories/$category"
  expect 200 -X PUT ${auth_header[@]+"${auth_header[@]}"} -H "$type" -d '{"name":"hardware"}' "$base/api/v1/categories/$category"
  product=$(authed -X POST -H "$type" -d "{\"category_id\":$category,\"name\":\"pen\",\"price_cents\":250}" "$base/api/v1/products" | field id)
  [ -n "$product" ] || { echo "FAIL: no product id"; exit 1; }
  expect 400 -X POST ${auth_header[@]+"${auth_header[@]}"} -H "$type" -d '{"category_id":999999999,"name":"pen","price_cents":1}' "$base/api/v1/products"
  expect 400 -X POST ${auth_header[@]+"${auth_header[@]}"} -H "$type" -d "{\"category_id\":$category,\"name\":\"pen\",\"price_cents\":-1}" "$base/api/v1/products"
  expect 200 ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/products/$product"
  expect 200 -X PUT ${auth_header[@]+"${auth_header[@]}"} -H "$type" -d "{\"category_id\":$category,\"name\":\"ink\",\"price_cents\":300}" "$base/api/v1/products/$product"
  listed=$(authed "$base/api/v1/products?category_id=$category")
  echo "$listed" | grep -q "\"id\":$product" || { echo "FAIL: product $product is not in the list: $listed"; exit 1; }
  none=$(authed "$base/api/v1/products?category_id=999999999")
  [ "$none" = "[]" ] || { echo "FAIL: a category with no products must list []: $none"; exit 1; }
  expect 409 -X DELETE ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/categories/$category"
  expect 204 -X DELETE ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/products/$product"
  expect 404 ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/products/$product"
  expect 204 -X DELETE ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/categories/$category"
  expect 404 ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/categories/$category"
  echo "OK: http checks passed"
  exit 0
fi

created=$(curl -sf -X POST ${auth_header[@]+"${auth_header[@]}"} -H 'content-type: application/json' -d '{"name":"pen"}' "$base/api/v1/items")
id=$(echo "$created" | sed -n 's/.*"id":\([0-9]*\).*/\1/p')
[ -n "$id" ] || { echo "FAIL: no id in $created"; exit 1; }
if [ "$example" = crud ]; then
  expect 200 ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/items/$id"
  expect 200 -X PUT ${auth_header[@]+"${auth_header[@]}"} -H 'content-type: application/json' -d '{"name":"ink"}' "$base/api/v1/items/$id"
  expect 200 ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/items"
  expect 400 -X POST ${auth_header[@]+"${auth_header[@]}"} -H 'content-type: application/json' -d '{"name":""}' "$base/api/v1/items"
  expect 204 -X DELETE ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/items/$id"
  expect 404 ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/items/$id"
else
  listed=$(curl -sf ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/items")
  echo "$listed" | grep -q "\"id\":$id" || { echo "FAIL: item $id is not in the list: $listed"; exit 1; }
  expect 400 -X POST ${auth_header[@]+"${auth_header[@]}"} -H 'content-type: application/json' -d '{"name":""}' "$base/api/v1/items"
  expect 200 ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/items?limit=abc"
  expect 404 ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/items/$id"
  expect 404 -X PUT ${auth_header[@]+"${auth_header[@]}"} -H 'content-type: application/json' -d '{"name":"ink"}' "$base/api/v1/items/$id"
  expect 404 -X DELETE ${auth_header[@]+"${auth_header[@]}"} "$base/api/v1/items/$id"
fi
echo "OK: http checks passed"
