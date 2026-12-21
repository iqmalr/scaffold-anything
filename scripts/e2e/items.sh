req POST /api/v1/items '{"name":"a","description":"b"}'; is H4 201
for key in id name description; do has H4 "$body" "\"$key\":"; done
id=$(sed -n 's/.*"id":\([0-9]*\).*/\1/p' <<<"$body")
req POST /api/v1/items '{"name":"a"}'; is H5 201; has H5 "$body" '"description":null'

req POST /api/v1/items '{"name":""}'; is H6 400 validation_failed
req POST /api/v1/items '{"name":"   "}'; is H6 400 validation_failed
req POST /api/v1/items "{\"name\":\"$(printf 'a%.0s' $(seq 121))\"}"; is H7 400 validation_failed
req POST /api/v1/items "{\"name\":\"$(printf 'a%.0s' $(seq 120))\"}"; is H7 201
req POST /api/v1/items "{\"name\":\"a\",\"description\":\"$(printf 'd%.0s' $(seq 1001))\"}"; is H8 400 validation_failed
req POST /api/v1/items "{\"name\":\"a\",\"description\":\"$(printf 'd%.0s' $(seq 1000))\"}"; is H8 201
req POST /api/v1/items '{"name":"a","extra":1}'; is H9 400 invalid_request
req POST /api/v1/items 'not json'; is H10 400 invalid_request
req POST /api/v1/items ''; is H10 400 invalid_request

req GET /api/v1/items; is H11 200; has H11 "$body" '^\['; has H11 "$body" "\"id\":$id"
if [ "$example" = crud ]; then
req GET '/api/v1/items?limit=1&offset=1'; is H12 200
ok H12 "$(grep -o '"id"' <<<"$body" | wc -l | tr -d ' ')" 1
for query in limit=0 limit=101 offset=-1; do
  req GET "/api/v1/items?$query"; is "H13 $query" 400 validation_failed
done
req GET '/api/v1/items?limit=abc'; is H14 400 invalid_request; has H14 "$body" integer

req GET "/api/v1/items/$id"; is H15 200; has H15 "$body" "\"id\":$id"
req GET /api/v1/items/999999; is H16 404 not_found
req GET /api/v1/items/abc
case $status in 400 | 404) has H17 "$body" '"error":{"code":"' ;; *) fail H17 "status $status: $body" ;; esac
echo "record H17: GET /api/v1/items/abc gave $status"

req PUT "/api/v1/items/$id" '{"name":"new","description":null}'; is H18 200
req GET "/api/v1/items/$id"; has H18 "$body" '"name":"new"'; has H18 "$body" '"description":null'
req PUT /api/v1/items/999999 '{"name":"x"}'; is H19 404 not_found
req PUT "/api/v1/items/$id" '{"name":""}'; is H20 400 validation_failed
req PUT "/api/v1/items/$id" '{"name":"a","extra":1}'; is H20 400 invalid_request

req DELETE "/api/v1/items/$id"; is H21 204; ok H21 "$body" ""
req DELETE "/api/v1/items/$id"; is H21 404 not_found
else
req GET '/api/v1/items?limit=abc&offset=-1'; is M1 200
for method in GET PUT DELETE; do
  req "$method" "/api/v1/items/$id" '{"name":"x"}'; is "M2 $method" 404 not_found
done
req GET /api/v1/items/abc; is M3 404 not_found
fi

req GET /nope; is H22 404 not_found
req PATCH /api/v1/items '{}'; is H23 405 method_not_allowed

req POST /api/v1/items '{"name":"名前😀"}'; is H24 201; has H24 "$body" '名前😀'
req POST /api/v1/items "{\"name\":\"$(printf '名%.0s' $(seq 120))\"}"; is H24 201
req POST /api/v1/items "{\"name\":\"$(printf '名%.0s' $(seq 121))\"}"; is H24 400 validation_failed

req GET /api/v1/items; survivors=$(grep -o '"id"' <<<"$body" | wc -l | tr -d ' ')
