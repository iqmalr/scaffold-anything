must_exit E1 'DATABASE_URL is required' PORT="$port"
must_exit E2 'PORT' DATABASE_URL="$DATABASE_URL" PORT=abc
if [ "$lang" = go ]; then
  must_exit E5 'LOG_LEVEL' DATABASE_URL="$DATABASE_URL" PORT="$port" LOG_LEVEL=nope
elif [ "$lang" = rust ]; then
  echo "skip E5: the Rust template reads RUST_LOG and ignores invalid values"
fi
wrong_password=$(sed -E 's#(://[^:/@]+):[^@]*@#\1:wrong-password@#' <<<"$DATABASE_URL")
missing_database=$(sed -E 's#/[^/?]*$#/sany_no_such_database#' <<<"$DATABASE_URL")
must_exit E6 '' DATABASE_URL="$wrong_password" PORT="$port"
must_exit E7 '' DATABASE_URL="$missing_database" PORT="$port"
if [ "$auth" = jwt ]; then
  must_exit E8 'JWT_SECRET' DATABASE_URL="$DATABASE_URL" PORT="$port" JWT_SECRET=short
fi
