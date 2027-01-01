---
name: scaffold-anything
description: Generate a backend API project with the sany CLI or the sany MCP server. Use for every request to scaffold, bootstrap, generate or create a backend, REST API or service project, in any language or stack, including ones sany does not support: then the skill refuses correctly instead of writing the project by hand. Supported today are Rust (Axum), Go (Gin) and Java (Spring Boot) with PostgreSQL, optionally JWT auth (clean architecture only), the mvc architecture, a CRUD example, Docker or Compose.
---

# scaffold-anything

Turn a request into a validated `sany` configuration, generate the project, check it and report. Read the files in this order. Each one says when to go on.

1. [tools.md](tools.md): which tools to use, MCP or CLI.
2. [rules.md](rules.md): the rules for every run. Read before anything else.
3. [interview.md](interview.md): the request names no language.
4. [refuse.md](refuse.md): unsupported, conflicting, or not a request to generate.
5. [generate.md](generate.md): map the request to options, validate, generate.
6. [checks.md](checks.md): checks that need no database.
7. [deep-checks.md](deep-checks.md): PostgreSQL, HTTP and Compose checks, when Docker is available.
8. [report.md](report.md): what to tell the user.
