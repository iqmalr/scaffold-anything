# Checks with PostgreSQL and HTTP

Offer these after `checks.md`. Need Docker (`docker info` works). Without Docker, skip and say so in the report.

Docker here is only for the checks. It never changes the configuration: do not add `--delivery` to generate a project because Docker is available.

## Permission

Ask once before you start any container or bind a port. Say which containers and which ports. No answer, no start. Stop and remove everything you started, also when a step fails.

## Database and tests

1. Read `database_name` from `sany.yaml`.
2. Start PostgreSQL: `docker run -d --name sany-check-pg -e POSTGRES_PASSWORD=check -e POSTGRES_DB=<database_name> -p 127.0.0.1:55432:5432 postgres:17`. Wait until `docker exec sany-check-pg pg_isready` succeeds.
3. Set `DATABASE_URL=postgres://postgres:check@127.0.0.1:55432/<database_name>` for the commands below only.
4. Run the integration tests the generated README lists.
5. With JWT, set `JWT_SECRET=$(openssl rand -hex 32)` for these commands only. Never write it to a file, never print it.

## Running project

1. Start the project with the command from the README, with a free `PORT` if the README names one, in the background.
2. Wait for `GET /health` to return 200 (at most 60 seconds). If the process exits early, report its last lines.
3. `GET /ready` returns 200.
4. With JWT, in this order, and report each step:
   1. `GET /api/v1/items` without a token returns 401.
   2. `POST /api/v1/auth/register` with `{"email":"check@example.com","password":"correct horse"}` returns 201.
   3. The same request again returns 409.
   4. `POST /api/v1/auth/login` with the same body returns 200 with `access_token` and `refresh_token`.
   5. `GET /api/v1/items` with `Authorization: Bearer <access_token>` returns 200.
   6. `POST /api/v1/auth/refresh` with `{"refresh_token":"<refresh_token>"}` returns new tokens, and the old refresh token then gives 401.
5. Without JWT: `POST /api/v1/items` with `{"name":"pen"}` returns 201, then `GET /api/v1/items` lists it. With `crud`, also `GET`, `PUT` and `DELETE` on `/api/v1/items/<id>`, and `GET` after the delete returns 404.
6. Stop the project process.

## Compose

Only when `sany.yaml` has `compose` in `delivery`, and the user allowed it.

1. `POSTGRES_PASSWORD=check PORT=3927 docker compose up --build -d`. With JWT, also pass `JWT_SECRET` in the environment of that command.
2. Repeat the `/health` wait and the HTTP steps above against `http://127.0.0.1:3927`.
3. `docker compose down -v --remove-orphans`.

## Clean up

`docker rm -f sany-check-pg`. Check that no container of the check is left (`docker ps -a --filter name=sany-check`).
