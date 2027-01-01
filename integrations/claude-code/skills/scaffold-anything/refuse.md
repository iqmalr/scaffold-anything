# Unsupported and conflicting requests

1. A value that is a plain typo of one supported value (`rus`, `golnag`) is corrected, and say so. Several close matches: ask which.
2. A value that is planned or unknown (TypeScript, Python, MySQL, MongoDB, microservices, Kubernetes, gRPC) is not generated. Say it is not supported, name what is, and ask whether to continue with that. Generate nothing, not even the supported part of the request, until the user answers.
3. A combination that is refused (`unsupported_combination`, for example Go with JPA, Rust with gRPC, or `mvc` with JWT): quote the refusal, offer the nearest supported combination, and generate nothing until the user answers. Two things the user named that conflict ("Go with JPA") are not for you to resolve: do not pick one reading.
4. A question, an explanation, or work on an existing project is not a request to generate. Answer it normally and create nothing.
