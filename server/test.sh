#!/bin/sh
# All the tests, with a Postgres of their own that lives as long as they do.
set -eu
cd "$(dirname "$0")"
name="c41-test-$$"
docker run -d --rm --name "$name" -e POSTGRES_PASSWORD=test -p 127.0.0.1::5432 --tmpfs /var/lib/postgresql/data postgres:17.6-alpine >/dev/null
trap 'docker stop "$name" >/dev/null' EXIT
port=$(docker port "$name" 5432/tcp | head -1 | sed 's/.*://')
i=0
until docker exec "$name" psql -h 127.0.0.1 -U postgres -c 'select 1' >/dev/null 2>&1; do i=$((i + 1)); [ $i -lt 60 ] || exit 1; sleep 0.5; done
TEST_DATABASE_URL="postgres://postgres:test@127.0.0.1:$port/postgres" cargo test "$@"
