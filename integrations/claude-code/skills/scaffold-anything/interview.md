# Interview

Use only when the request names no language ("a backend for a todo app", "make me an API"). A request that names a language gets no interview, and neither does "just the defaults".

1. Read the choices from `list_frameworks` or `sany list`, so a new language appears without editing this file.
2. Ask in one message, at most three questions, in this order. Skip a question the request already answers. Write each one as a question that ends with `?`.
   1. Language: the supported ones, with the default marked.
   2. Example: `minimal` (health plus a small items list) or `crud` (full items resource). Also `catalog` (categories and products with a relation), for every language.
   3. Auth: none or JWT.
3. Generate nothing until the user answers. Then continue with `generate.md`.
4. Do not ask about architecture, database, build tool, data access or delivery. Use the defaults and say which ones in the report (`report.md`).
