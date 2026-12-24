# scaffold-anything

`sany` generates a backend project from a short configuration. The generated project builds, passes its tests and runs. Generation is offline and deterministic: the same configuration gives byte-identical files.

## Install

```bash
cargo install --git https://github.com/iqmalr/scaffold-anything sany
```

Needs a Rust toolchain to install `sany`. A generated Rust project needs Rust 1.94 or newer, and a generated Go project needs Go 1.25 or newer. Both need a PostgreSQL server.

## Use

```bash
sany create my-api
cd my-api
createdb my_api
cp .env.example .env
cargo run                      # Go: sany create my-api --language go, then go run ./cmd/server
```

In a terminal, `sany create` asks one question per option and prints the equivalent command at the end. Pass `--yes` to accept every default, or run without a terminal (a script, CI) and it never prompts. Only `NAME` is required.

| Command | What it does |
|---|---|
| `sany create [NAME]` | Writes the project to `./NAME`. It refuses an existing non-empty directory. |
| `sany validate [NAME]` | Checks a configuration and writes nothing. Exit 0 valid, 2 invalid. |
| `sany list` | Prints the supported combinations. |

Useful flags for `create` and `validate`:

- `--config FILE`: read a YAML or JSON configuration. Flags override it.
- `--language go`: generate the Go and Gin project. The default is `rust`. Choosing Go selects Gin and pgx.
- `--language-version 1.94`: for Rust, pin the toolchain in `rust-toolchain.toml`. For Go, set the `go` directive in `go.mod` (for example `1.26`). The default is `latest`, which writes no toolchain file for Rust and uses the minimum, Go 1.25, as the `go` directive.
- `--example crud`: write the full items resource (create, list with paging, get, replace, delete). The default, `minimal`, writes the connector and a thin example: `POST /api/v1/items` and `GET /api/v1/items`.
- `--auth jwt`: add register, login, refresh and logout routes, and protect the item routes with a bearer token. Go only for now; `--auth jwt` alone selects Go. The generated README lists what is not included (rate limiting, roles, item ownership).
- `--dir PATH`: parent directory of the project. Missing directories are created. If writing fails, the project directory is cleaned up and those parent directories stay.
- `--dry-run`: list the files without writing.
- `--json`: print one JSON object, `{"ok":true,"files":[...]}` or `{"ok":false,"issues":[...]}`. Besides the validation codes, the CLI uses `io` for file system errors and a cancelled prompt, with an empty `field`.

Exit codes: 0 success, 1 I/O failure, 2 invalid usage or configuration. Every issue names the field and the allowed values.

The generated project also holds a `sany.yaml` with the resolved configuration. `sany validate --config my-api/sany.yaml` accepts it.

## Supported today

Six combinations, all PostgreSQL, REST, Clean Architecture, single service. Each language comes with the `minimal` and `crud` examples, and Go also comes with JWT auth:

| Id | Language | Framework | Data access | Example | Auth |
|---|---|---|---|---|---|
| `rust-axum-postgres-sqlx-clean-minimal` | Rust 1.94+ | Axum | SQLx | minimal | none |
| `rust-axum-postgres-sqlx-clean-crud` | Rust 1.94+ | Axum | SQLx | crud | none |
| `go-gin-postgres-pgx-clean-minimal` | Go 1.25+ | Gin | pgx | minimal | none |
| `go-gin-postgres-pgx-clean-crud` | Go 1.25+ | Gin | pgx | crud | none |
| `go-gin-postgres-pgx-clean-minimal-jwt` | Go 1.25+ | Gin | pgx | minimal | jwt |
| `go-gin-postgres-pgx-clean-crud-jwt` | Go 1.25+ | Gin | pgx | crud | jwt |

`sany list` prints them with every field value.

The JWT code has not had a security review by a second person yet. Read `internal` in a generated Go project before you expose it.

## Planned

Docker and Compose, JWT auth for Rust, the `mvc` architecture for Go, an MCP server, a Claude Skill and a web interface. Other values are rejected with `not_supported_yet` until they work.

## Development

```bash
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
DATABASE_URL=postgres://... scripts/check-project.sh <generated-dir>
DATABASE_URL=postgres://... scripts/e2e/run.sh <server-binary> <rust|go> [minimal|crud] [none|jwt]
```

`crates/core` has no disk, network or clock access, so it also builds for `wasm32-unknown-unknown`. CI runs the workspace job on Ubuntu and Windows, then generates eight projects with `sany create` and runs `scripts/check-project.sh` on each against PostgreSQL 17: Rust and Go on the latest and the minimum toolchain (Rust 1.94, Go 1.25), the `crud` example for both languages, and Go with JWT, with and without `crud`. It also checks that the same configuration gives identical files. `scripts/e2e/run.sh` is not run in CI. The workflow runs again every Monday.

## License

MIT.
