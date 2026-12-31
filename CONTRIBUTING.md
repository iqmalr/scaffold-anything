# Contributing

Thanks for helping. This guide covers the workflow, the gate every change must pass, and how to change or add a template.

## Setup

You need a stable Rust toolchain. Templates are checked with the real toolchains, so install what the template you touch needs: Go (stable), JDK 21 and 25, and a PostgreSQL server for the database tests.

```bash
git clone https://github.com/iqmalr/scaffold-anything
cd scaffold-anything
cargo build
```

## Layout

| Path | What it holds |
|---|---|
| `crates/core` | Config parsing, the registry, and rendering. The templates live in `crates/core/templates` and are embedded in the binary. |
| `crates/cli` | The `sany` command. |
| `crates/write` | Writes rendered files to disk. |
| `crates/mcp` | The `sany-mcp` server. |
| `integrations/claude-code` | The Claude Code skill and its written requests. |
| `scripts` | Checks that build and run a generated project. |

`sany-core` does no disk, network or clock access, so it keeps compiling for `wasm32-unknown-unknown`. Keep it that way.

The terminal UI is in `crates/cli/src/tui/`, behind the `tui` feature of `sany` (on by default; `cargo check -p sany --no-default-features` must keep passing). `App::key` takes a key event and touches no terminal, so its tests press synthetic keys and send synthetic mouse events, and `view.rs` tests draw into a `TestBackend`. Do not add a test that needs a real terminal.

## Workflow

1. Branch from an up-to-date `main`. Use a prefix: `feat/`, `fix/`, `ci/`, `docs/`, `chore/`.
2. One piece of work per branch and per pull request.
3. Commit messages and pull request titles are one line, `type: summary`, with a Conventional Commits type and no scope: `feat: add a Go mvc layout`.
4. Merge with a merge commit or a rebase. Do not squash.
5. Do not change the application version. The version in each `Cargo.toml`, the `default_version` in `install.sh` and the release tag are raised in a separate release commit by a maintainer.

## The gate

Run this before you push. CI runs the same commands.

```bash
cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

If you changed a template, also generate a project and check it. This builds it, runs its tests, and with `DATABASE_URL` set, runs its database tests and an HTTP check against the running server:

```bash
cargo run -q -p sany -- create demo --yes --language go --dir /tmp/sany-check
DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres scripts/check-project.sh /tmp/sany-check/demo
```

Change `--language`, `--example`, `--auth` and the other flags to cover the combinations your change reaches. `scripts/e2e/run.sh` runs the full request flow against a built server; its usage is in the README.

## Changing a template

A template is a directory under `crates/core/templates/<language>/<framework>`:

```text
template.yaml        the manifest
files/               one <path>.j2 source for each generated file
```

Every file in `files/` must be listed in `template.yaml`, and every listed file must exist. A test (`manifest_and_files_directory_agree`) fails on a mismatch.

### The manifest

```yaml
id: go/gin
version: 0.4.0
schema_version: "1"
language_min_version: "1.25"
files:
  - path: internal/config/jwt.go
    when: auth == "jwt"
  - path: gradlew
    executable: true
```

| Key | Meaning |
|---|---|
| `id` | Must equal the template directory, for example `go/gin`. |
| `version` | The template version, recorded in the generated `sany.yaml`. Raise it when the generated output changes. |
| `language_min_version` | The lowest toolchain CI proves. |
| `path` | Output path. It may contain template variables. It must be relative and may not contain `..`. |
| `source` | Source file under `files/` when it differs from `path`. The `.j2` suffix is added for you. |
| `when` | A template expression. The file is written only when it is true. |
| `executable` | Sets the executable bit. |
| `binary` | Copies the source byte for byte, without rendering. |

The source file is `files/<path>.j2`. A file with no `{{`, `{%` or `{#` in it is copied as it is.

### Variables

Templates use Jinja syntax. An undefined variable is an error, not an empty string, so a typo fails the render.

`project_name`, `crate_name`, `database_name`, `example` (`minimal` or `crud`), `auth` (`none` or `jwt`), `delivery` (a list: `docker`, `compose`), `language_version`, `language_min_version`, `build_tool`, `data_access`, `group_id`, `package_name`, `package_path`.

Use `when` to leave out a whole file. Use `{% if %}` inside a file for a smaller difference. Rendering is deterministic: the same configuration must give byte-identical files, so do not put a date, a random value or an absolute path into the output.

### Tests for template changes

The generated project must pass its own checks, so a template change is tested in two places:

- `crates/core/src/render.rs` has unit tests that render a configuration and look at the files. Add one when a file appears or disappears for a given option.
- `scripts/check-project.sh` builds and tests a generated project. CI runs it for the combinations in `.github/workflows/ci.yml`. Add a `sany create` line there when your change needs a combination that is not covered.

## Adding a value or a combination

Every value `sany` accepts is in `crates/core/templates/registry.yaml`.

1. Add the value under `dimensions` with `status: supported` (it can be generated) or `status: planned` (it is rejected with `not_supported_yet`). At most one value per dimension has `default: true`.
2. Add one entry under `combinations` for each configuration that may be generated, with the `template` it renders. Only configurations listed here can be generated.
3. Update the counts and tables that name them: the table in `README.md` and the counts asserted in `crates/cli/tests/plan.rs`.
4. If the change affects what the Claude Code skill can promise, update `integrations/claude-code/requests.json` and the skill. `cargo test` checks the requests against the registry.

`registry_is_consistent` checks that every combination names a template that exists and uses only values that are `supported`.

## Reporting a problem

Open an issue with the command you ran (`sany create ... --json` is best), the output, and your operating system. For a generated project that does not build, add the first error and the toolchain version.
