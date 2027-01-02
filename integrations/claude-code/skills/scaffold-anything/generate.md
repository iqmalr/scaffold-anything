# Generate

Needed: a project name (ask if missing) and a parent directory (the current directory if not named).

1. Map the request to options.

   | The user says | Option |
   |---|---|
   | Rust, Axum | `--language rust` |
   | Go, Golang, Gin | `--language go` (Gin is the default Go framework) |
   | Echo | `--language go --framework echo` |
   | Java, Spring, Spring Boot | `--language java` |
   | MVC, models and controllers | `--architecture mvc` (all languages, with or without JWT). `clean` is the default. |
   | Gradle, Maven | `--build-tool gradle` or `maven` (Java) |
   | JPA, Hibernate | `--data-access jpa` (Java). `jdbc` is the other choice. |
   | login, auth, JWT, tokens | `--auth jwt` (Rust, Go and Java, both architectures) |
   | CRUD, full resource | `--example crud` |
   | products and categories, catalog | `--example catalog` (every language, both architectures, with or without JWT). It replaces `items` with `categories` and `products`. |
   | Docker | `--delivery docker` |
   | Compose, docker-compose | `--delivery docker,compose` (`compose` needs `docker`) |
   | a version, "Go 1.26", "JDK 25" | `--language-version <v>` |

   Pass `--delivery` only when the request says Docker or Compose. Without it, pass no `--delivery`: the generated project then has no Dockerfile and no compose file.

2. Apply `refuse.md` to anything unsupported or conflicting before you go on.
3. Validate: `sany validate NAME --json --language L ...` (or `validate_config`).
4. Generate: `sany create NAME --dir PARENT --yes --language L ...` (or `generate_project`). It writes `PARENT/NAME` and a `sany.yaml` with the resolved configuration.
5. Inspect: list the files, read the generated `README.md` for its commands, and tell the user which environment variables it needs (`DATABASE_URL`, and `JWT_SECRET` with JWT).
6. Continue with `checks.md`.
