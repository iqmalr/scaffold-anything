stop "$a" TERM
ok H26 "$exit_code" "$term_exit"
launch "$work/a.log" "$port"
a=$last
ready "$a" "$port" || { cat "$work/a.log"; fail H25 "server did not restart"; exit 1; }
req GET /api/v1/items; ok H25 "$(grep -o '"id"' <<<"$body" | wc -l | tr -d ' ')" "$survivors"
lacks H25 "$(cat "$work/a.log")" 'ERROR\|panicked'

stop "$a" INT
ok H27 "$exit_code" "$int_exit"
stop "$b" TERM
ok H28 "$exit_code" "$term_exit"

launch "$work/a.log" "$port" HOST=0.0.0.0
a=$last
ready "$a" "$port" || { cat "$work/a.log"; fail E4 "server did not start with HOST=0.0.0.0"; exit 1; }
address=$(hostname -I 2>/dev/null | awk '{print $1}')
if [ -n "$address" ]; then
  ok "E4" "$(curl -s -o /dev/null -w '%{http_code}' "http://$address:$port/health")" 200
else
  echo "skip E4: no non-loopback address"
fi
stop "$a" TERM

launch "$work/a.log" "$port"
a=$last
ready "$a" "$port" || { cat "$work/a.log"; fail E4 "server did not restart"; exit 1; }
if [ -n "$address" ]; then
  ok "E4 default host" "$(curl -s -o /dev/null -m 2 -w '%{http_code}' "http://$address:$port/health")" 000
fi
stop "$a" TERM
