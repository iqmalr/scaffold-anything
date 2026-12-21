email="e2e-$$-$RANDOM@example.com"
credentials="{\"email\":\"$email\",\"password\":\"correct horse\"}"

req GET /api/v1/items; is A1 401 unauthorized
token=nope
req GET /api/v1/items; is A2 401 unauthorized
token=""

req POST /api/v1/auth/register '{"email":"nope","password":"correct horse"}'; is A3 400 validation_failed
req POST /api/v1/auth/register "$credentials"; is A4 201
lacks A4 "$body" 'password'
req POST /api/v1/auth/register "$credentials"; is A5 409 email_taken
req POST /api/v1/auth/login "{\"email\":\"$email\",\"password\":\"wrong horse\"}"; is A6 401 invalid_credentials
req POST /api/v1/auth/login '{"email":"nobody@example.com","password":"correct horse"}'; is A7 401 invalid_credentials

req POST /api/v1/auth/login "$credentials"; is A8 200
token=$(sed -n 's/.*"access_token":"\([^"]*\)".*/\1/p' <<<"$body")
first_refresh=$(sed -n 's/.*"refresh_token":"\([^"]*\)".*/\1/p' <<<"$body")
[ -n "$token" ] && [ -n "$first_refresh" ] || { fail A8 "no tokens in: $body"; exit 1; }
access=$token

token="${access%.*}.AAAA"
req GET /api/v1/items; is A9 401 unauthorized
token=$access

req POST /api/v1/auth/refresh "{\"refresh_token\":\"$first_refresh\"}"; is A10 200
second_refresh=$(sed -n 's/.*"refresh_token":"\([^"]*\)".*/\1/p' <<<"$body")
[ -n "$second_refresh" ] && [ "$second_refresh" != "$first_refresh" ] || fail A10 "refresh token did not rotate: $body"
req POST /api/v1/auth/refresh "{\"refresh_token\":\"$first_refresh\"}"; is A11 401 unauthorized
req POST /api/v1/auth/refresh "{\"refresh_token\":\"$second_refresh\"}"; is A11 401 unauthorized

req POST /api/v1/auth/login "$credentials"
logout_refresh=$(sed -n 's/.*"refresh_token":"\([^"]*\)".*/\1/p' <<<"$body")
req POST /api/v1/auth/logout "{\"refresh_token\":\"$logout_refresh\"}"; is A12 204
req POST /api/v1/auth/refresh "{\"refresh_token\":\"$logout_refresh\"}"; is A13 401 unauthorized

