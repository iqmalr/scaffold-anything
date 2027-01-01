# Rules

1. Read what is supported from `sany list` (or the MCP tools) on every run. Never from memory: the registry changes.
2. Only use values the registry lists as supported. Do not invent a language, framework, database, template or dependency.
3. Always pass the language explicitly. Options such as `--auth jwt` do not name a language, and the default language is used when none is given.
4. Validate before you generate. On exit 2 read each issue (`field`, `code`, `allowed`) and act on it. Do not retry the same input.
5. Never overwrite. Never delete a directory to make room. If the target exists and is not empty, ask for another name or directory.
6. Prefer the defaults and the listed combinations. Add an option only when the request asks for it. The example is `minimal` unless the request says CRUD or lists several endpoints. A resource name such as "orders" is not a request for CRUD.
7. Never write the project by hand, never copy a template, never use another generator. If `sany` cannot produce it, say so and stop.
8. Report failures as failures. Do not say "done" for a step you did not run or that failed.
9. Never write a secret into a file of the project. A secret for a check lives in an environment variable of that one command.
