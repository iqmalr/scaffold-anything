# my-api

A REST API built with Axum, SQLx and PostgreSQL, organized in Clean Architecture.

## Prerequisites

- Rust 1.94 or newer
- A reachable PostgreSQL server

## Run

```bash
createdb my_api                  # or create the database any way you like
cp .env.example .env             # then edit DATABASE_URL if needed
cargo run
```

Migrations are applied at startup. The server listens on `127.0.0.1:3000` unless `HOST` or `PORT` say otherwise.

## Configuration

| Variable | Required | Default |
|---|---|---|
| `DATABASE_URL` | yes | none |
| `HOST` | no | `127.0.0.1` |
| `PORT` | no | `3000` |
| `RUST_LOG` | no | `info` |

## Test

```bash
cargo test                                   # no database needed
DATABASE_URL=postgres://... cargo test -- --ignored   # tests against PostgreSQL
```

The ignored tests create and drop their own temporary databases, so the user in `DATABASE_URL` needs the right to create databases.

## Endpoints

| Method and path | Result |
|---|---|
| `GET /health` | `200`, the process is up |
| `GET /ready` | `200` if the database answers, otherwise `503` |
| `POST /api/v1/items` | `201` with the new item |
| `GET /api/v1/items?limit=20&offset=0` | list, `limit` 1 to 100 |
| `GET /api/v1/items/{id}` | the item, or `404` |
| `PUT /api/v1/items/{id}` | replaces `name` and `description` |
| `DELETE /api/v1/items/{id}` | `204`, or `404` |

```bash
curl -X POST localhost:3000/api/v1/items \
  -H 'content-type: application/json' \
  -d '{"name":"pen","description":"blue"}'
```

Errors always look like `{"error":{"code":"not_found","message":"item not found"}}`.

## Layout

| Layer | Holds | May depend on |
|---|---|---|
| `src/domain` | entities, rules, the repository trait | nothing in this project |
| `src/application` | use cases | `domain` |
| `src/infrastructure` | SQLx repository | `domain` |
| `src/delivery` | HTTP routes, handlers, error mapping | `application`, `domain` |
| `src/main.rs` | wires the layers together | everything |

`tests/architecture.rs` fails if a layer imports something it must not.

## Add a new resource

1. Add a migration in `migrations/`.
2. Add the entity and a repository trait in `src/domain`.
3. Add a service in `src/application`, tested with a fake repository.
4. Implement the trait in `src/infrastructure`.
5. Add handlers and routes in `src/delivery`.
6. Wire it in `src/main.rs`.
