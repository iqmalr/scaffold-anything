---
name: scaffold-anything
description: Generate a backend API project with the sany CLI or the sany MCP server. Use for every request to scaffold, bootstrap, generate or create a backend, REST API or service project, in any language or stack, including ones sany does not support: then the skill refuses correctly instead of writing the project by hand. Supported today are Rust (Axum), Go (Gin) and Java (Spring Boot) with PostgreSQL, optionally JWT auth, a CRUD example, Docker or Compose.
---

# scaffold-anything

Turn a request into a validated `sany` configuration, generate the project, check it and report what happened.

## Tools

- MCP tools `list_languages`, `list_frameworks`, `validate_config`, `get_template`, `generate_project` if the `sany` MCP server is connected. `generate_project` needs an absolute `dir`.
- Otherwise the CLI: `sany list`, `sany validate`, `sany create`.
- Neither present: tell the user to run `cargo install --git https://github.com/iqmalr/scaffold-anything sany` and stop.

## Rules

1. Read what is supported from `sany list` (or the MCP tools) on every run. Never from memory: the registry changes.
2. Only use values the registry lists as supported. Do not invent a language, framework, database, template or dependency.
3. Always pass the language explicitly. Options such as `--auth jwt` do not name a language, and the default language is used when none is given.
4. Validate before you generate. On exit 2 read each issue (`field`, `code`, `allowed`) and act on it. Do not retry the same input.
5. Never overwrite. Never delete a directory to make room. If the target exists and is not empty, ask for another name or directory.
6. Prefer the defaults and the listed combinations. Add an option only when the request asks for it. The example is `minimal` unless the request says CRUD or lists several endpoints. A resource name such as "orders" is not a request for CRUD.
7. Never write the project by hand, never copy a template, never use another generator. If `sany` cannot produce it, say so and stop.
8. Report failures as failures. Do not say "done" for a step you did not run or that failed.

## Steps

1. Map the request to options. Needed: a project name (ask if missing) and a parent directory (the current directory if not named).

   | The user says | Option |
   |---|---|
   | Rust, Axum | `--language rust` |
   | Go, Golang, Gin | `--language go` |
   | Java, Spring, Spring Boot | `--language java` |
   | Gradle, Maven | `--build-tool gradle` or `maven` (Java) |
   | JPA, Hibernate | `--data-access jpa` (Java). `jdbc` is the other choice. |
   | login, auth, JWT, tokens | `--auth jwt` (Rust and Go today, not Java) |
   | CRUD, full resource | `--example crud` |
   | Docker | `--delivery docker` |
   | Compose, docker-compose | `--delivery docker,compose` (`compose` needs `docker`) |
   | a version, "Go 1.26", "JDK 25" | `--language-version <v>` |

2. A value that is a plain typo of one supported value (`rus`, `golnag`) is corrected, and say so. Several close matches: ask which.
3. A value that is planned or unknown (TypeScript, Python, MySQL, MongoDB, microservices, Kubernetes, gRPC) is not generated. Say it is not supported, name what is, and ask whether to continue with that. Generate nothing, not even the supported part of the request, until the user answers.
4. A combination that is refused (`unsupported_combination`, for example Java with JWT or Go with JPA): quote the refusal, offer the nearest supported combination, and generate nothing until the user answers. Two things the user named that conflict ("Go with JPA") are not for you to resolve: do not pick one reading.
5. Validate: `sany validate NAME --json --language L ...` (or `validate_config`).
6. Generate: `sany create NAME --dir PARENT --yes --language L ...` (or `generate_project`). It writes `PARENT/NAME` and a `sany.yaml` with the resolved configuration.
7. Inspect: list the files, read the generated `README.md` for its commands, and tell the user which environment variables it needs (`DATABASE_URL`, and `JWT_SECRET` with JWT).
8. Run the checks the generated README lists for tests that need no database, if the toolchain is installed: `cargo fmt --check`, `cargo clippy`, `cargo test` for Rust; `go vet ./...`, `go test ./...` for Go; `./mvnw test` or `./gradlew test` for Java. Skip the PostgreSQL tests unless the user gives a database.
9. Report in this order: the resolved configuration copied from the generated `sany.yaml`, not from `sany list`, the path, the checks that passed, the checks that failed (with the first error line), the checks not run and why, and the next command the user should run.
