# scaffold-anything

`sany` generates a backend project from a short configuration. The generated project builds, passes its tests and runs. Generation is offline and deterministic: the same configuration gives byte-identical files.

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/iqmalr/scaffold-anything/v0.1.1/install.sh | bash
```

This installs `sany` and `sany-mcp` to `~/.local/bin` for Linux and macOS (x86_64 and aarch64), after checking the SHA-256 of the download. `SANY_INSTALL_DIR` changes the directory. On Windows, download the zip from the [release page](https://github.com/iqmalr/scaffold-anything/releases/tag/v0.1.1). The URL names a tag, so the script you run is the script that was released.

With a Rust toolchain you can build from source instead:

```bash
cargo install --git https://github.com/iqmalr/scaffold-anything sany
```

A generated Rust project needs Rust 1.94 or newer, and a generated Go project needs Go 1.25 or newer. Both need a PostgreSQL server.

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
- `--language java`: generate the Spring Boot project (JDK 21 or newer). Defaults are Maven and JDBC. `--language-version` takes a JDK major such as `21` or `25`.
- `--build-tool gradle`: Maven (`maven`, default) or Gradle with Kotlin DSL (`gradle`) for Java. Choosing either selects Java.
- `--data-access jpa`: Spring Data JPA instead of `jdbc` (Spring `JdbcClient`).
- `--group-id dev.acme`: Java group id, default `com.example`. The package is the group id plus the project name without `-`.
- `--auth jwt`: add register, login, refresh and logout routes, and protect the item routes with a bearer token. It works for Rust, Go and Java; `--auth jwt` alone keeps the default language, Rust. The generated README lists what is not included (rate limiting, roles, item ownership).
- `--delivery docker,compose`: add a multi-stage `Dockerfile` (non-root user) and `.dockerignore`, and with `compose` also a `compose.yaml` that starts the app and PostgreSQL. `compose` needs `docker`. Run `cp .env.example .env` and `docker compose up --build` in the project. Works with every combination. The default is no delivery files.
- `--dir PATH`: parent directory of the project. Missing directories are created. If writing fails, the project directory is cleaned up and those parent directories stay.
- `--dry-run`: list the files without writing.
- `--json`: print one JSON object, `{"ok":true,"files":[...]}` or `{"ok":false,"issues":[...]}`. Besides the validation codes, the CLI uses `io` for file system errors and a cancelled prompt, with an empty `field`.

Exit codes: 0 success, 1 I/O failure, 2 invalid usage or configuration. Every issue names the field and the allowed values.

The generated project also holds a `sany.yaml` with the resolved configuration. `sany validate --config my-api/sany.yaml` accepts it.

## Supported today

Twenty-four combinations, all PostgreSQL, REST, Clean Architecture, single service. Each language comes with the `minimal` and `crud` examples, and each also comes with JWT auth:

| Id | Language | Framework | Data access | Example | Auth |
|---|---|---|---|---|---|
| `rust-axum-postgres-sqlx-clean-minimal` | Rust 1.94+ | Axum | SQLx | minimal | none |
| `rust-axum-postgres-sqlx-clean-crud` | Rust 1.94+ | Axum | SQLx | crud | none |
| `rust-axum-postgres-sqlx-clean-minimal-jwt` | Rust 1.94+ | Axum | SQLx | minimal | jwt |
| `rust-axum-postgres-sqlx-clean-crud-jwt` | Rust 1.94+ | Axum | SQLx | crud | jwt |
| `go-gin-postgres-pgx-clean-minimal` | Go 1.25+ | Gin | pgx | minimal | none |
| `go-gin-postgres-pgx-clean-crud` | Go 1.25+ | Gin | pgx | crud | none |
| `go-gin-postgres-pgx-clean-minimal-jwt` | Go 1.25+ | Gin | pgx | minimal | jwt |
| `go-gin-postgres-pgx-clean-crud-jwt` | Go 1.25+ | Gin | pgx | crud | jwt |
| `java-spring-boot-postgres-<jdbc\|jpa>-<maven\|gradle>-clean-<minimal\|crud>` (8) | Java 21+ | Spring Boot 4.2 | JDBC or JPA | minimal or crud | none |
| `java-spring-boot-postgres-<jdbc\|jpa>-<maven\|gradle>-clean-<minimal\|crud>-jwt` (8) | Java 21+ | Spring Boot 4.2 | JDBC or JPA | minimal or crud | jwt |


For Java, `scripts/e2e/run.sh` takes a shell script that runs `exec java -jar <jar>` as the server binary.

## MCP server

`sany-mcp` lets an AI client use the same generator over stdio. The install script above installs it too. To build it from source:

```bash
cargo install --git https://github.com/iqmalr/scaffold-anything sany-mcp
claude mcp add sany -- sany-mcp
```

| Tool | What it does |
|---|---|
| `list_languages`, `list_frameworks` | Choices with `supported`, `planned` and `default`. An optional partial `config` narrows them to what fits earlier choices. |
| `validate_config` | Writes nothing. Returns `{"ok":true,"combination":...}` or the issues with `field`, `code`, `message` and `allowed`, as `sany validate --json` does. |
| `get_template` | Writes nothing. Returns the resolved config, the template and its version, and the file paths. |
| `generate_project` | Writes `<dir>/<project_name>`. `dir` must be absolute. It refuses a non-empty target and removes what a failed write created. |

The `config` argument has the same fields as `sany.yaml`.

## Claude Code skill

The skill tells Claude Code how to turn a request such as "a Go API with login and Docker" into a validated `sany` configuration, generate the project, run the checks and report the result. It uses the MCP server when it is connected and the `sany` CLI otherwise.

```bash
mkdir -p ~/.claude/skills/scaffold-anything
curl -fsSL https://raw.githubusercontent.com/iqmalr/scaffold-anything/main/integrations/claude-code/skills/scaffold-anything/SKILL.md \
  -o ~/.claude/skills/scaffold-anything/SKILL.md
```

The skill refuses what the registry does not support (another language, MySQL, Kubernetes) and asks instead of substituting. `integrations/claude-code/requests.json` holds sixteen written requests with the expected combination or refusal. `cargo test` checks them against the registry, so a registry change that breaks one fails the build.

## Planned

JWT auth for Rust, the `mvc` architecture for Go, a Claude Skill and a web interface. Other values are rejected with `not_supported_yet` until they work.

## Development

```bash
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
DATABASE_URL=postgres://... scripts/check-project.sh <generated-dir>
DATABASE_URL=postgres://... scripts/e2e/run.sh <server-binary> <rust|go|java> [minimal|crud] [none|jwt]
```

`crates/core` has no disk, network or clock access, so it also builds for `wasm32-unknown-unknown`. CI runs the workspace job on Ubuntu and Windows, then generates thirteen projects with `sany create` and runs `scripts/check-project.sh` on each against PostgreSQL 17: Rust and Go on the latest and the minimum toolchain (Rust 1.94, Go 1.25), the `crud` example for both languages, Go with JWT, with and without `crud`, and five Java projects (Maven with JDBC on JDK 25, Gradle with JPA and `crud`, the minimum JDK 21, Maven with JWT, and Gradle with JPA, `crud` and JWT). It also checks that the same configuration gives identical files. `scripts/e2e/run.sh` is not run in CI. The workflow runs again every Monday.

## License

MIT.
