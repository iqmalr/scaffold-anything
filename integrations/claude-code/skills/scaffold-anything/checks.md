# Checks without a database

Run the checks the generated `README.md` lists for tests that need no database, if the toolchain is installed:

- Rust: `cargo fmt --check`, `cargo clippy`, `cargo test`.
- Go: `go vet ./...`, `go test ./...`.
- Java: `./mvnw test` or `./gradlew test`.

Skip the PostgreSQL tests here. `deep-checks.md` covers them when Docker is available. Note every check that failed with its first error line, and every check not run with the reason.
