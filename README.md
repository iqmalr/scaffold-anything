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
- `--auth jwt`: add register, login, refresh and logout routes, and protect the item routes with a bearer token. Go only for now; `--auth jwt` alone selects Go. The generated README lists what is not included (rate limiting, roles, item ownership).
- `--dir PATH`: parent directory of the project.
- `--dry-run`: list the files without writing.
- `--json`: print one JSON object, `{"ok":true,"files":[...]}` or `{"ok":false,"issues":[...]}`.

Exit codes: 0 success, 1 I/O failure, 2 invalid usage or configuration. Every issue names the field and the allowed values.

The generated project also holds a `sany.yaml` with the resolved configuration. `sany validate --config my-api/sany.yaml` accepts it.

## Supported today

Two combinations, both PostgreSQL, REST, Clean Architecture, single service:

| Id | Language | Framework | Data access |
|---|---|---|---|
| `rust-axum-postgres-sqlx-clean` | Rust 1.94+ | Axum | SQLx |
| `go-gin-postgres-pgx-clean` | Go 1.25+ | Gin | pgx |

`sany list` prints them with every field value.

## Planned

Docker and Compose, JWT auth for Rust, an MCP server, a Claude Skill and a web interface. Other values are rejected with `not_supported_yet` until they work.

## Development

```bash
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
DATABASE_URL=postgres://... scripts/check-project.sh <generated-dir>
```

`crates/core` has no disk, network or clock access, so it also builds for `wasm32-unknown-unknown`. CI verifies four generated projects, for each language one on the latest toolchain and one on the minimum (Rust 1.94, Go 1.25).

## License

MIT.
