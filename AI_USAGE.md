# AI usage

## Tools used

- **Claude Code** (Anthropic), in the VS Code extension. It read the assessment PDF, proposed a plan, scaffolded the backend, frontend, Docker setup and tests, and ran the build, lint, test and validation commands.

## What the AI generated

- **Backend** (Rust / Axum / SQLx): the module layout (`routes` → `services` → `repo`), the migration, the 2FA flow (HMAC-hashed one-time codes, row locking, expiry, attempt limits), JWT and Argon2 helpers, the `AuthUser` / `AdminUser` extractors, the Redis and in-memory cache with invalidation, the task limits (409 Conflict, guarded by a PostgreSQL advisory lock), and the error type.
- **Tests:** 14 unit tests and 35 integration tests (`#[sqlx::test]` plus in-process HTTP calls), and Vitest tests for the frontend API client.
- **Frontend** (React / TypeScript): the API layer, auth context, components (including the limit counters on the admin screen) and the three pages.
- **Infrastructure:** Dockerfiles, `docker-compose.yml` (including the `test` and `validate` profiles), `scripts/validate.sh`, `.env.example`, and the README.

## How the output was checked

- `cargo build`, `cargo fmt`, `cargo clippy --all-targets -- -D warnings` (clean)
- `cargo test` against PostgreSQL and Redis running in Docker (all 49 passing)
- `npm run build` (strict TypeScript) and `npm test` (passing)
- `docker compose up --build`, then the scripted validation (`docker compose --profile validate run --rm validate`), which passed. It covers the 11 required steps plus the 409 limit checks. The final response in the README was captured from that run.
- Manual testing in the browser at http://localhost:3000 (admin screen: creating and assigning tasks).

## What I changed or decided manually

- **Stack and setup:** I chose Rust + Axum + SQLx + PostgreSQL + React/TypeScript, and required the whole application to start with one Docker Compose command.
- **Plan review:** I reviewed and approved the implementation plan before any code was written.
- **Found a requirements gap by testing the UI:** when I used the admin screen, I could create a 6th task and assign 4 tasks to James Bond. The PDF lists "Exactly 5 tasks" and "Exactly 3 tasks must be assigned to James Bond" under Business Rules, so I raised this.
- **Decided how to enforce it:** of the options (enforce in the API with configurable limits, hard-code the limits, or only document the rule), I chose API enforcement:
  - The API returns 409 Conflict for a 6th task or a 4th task for one user, with a clear message.
  - The limits are settings: `MAX_TASKS=5` and `MAX_TASKS_PER_ASSIGNEE=3`, with `0` meaning unlimited.
  - The admin screen shows counters such as `Tasks created: 5 / 5`.
  - I then re-ran the validation flow to confirm the end state: exactly 5 tasks, exactly 3 assigned to James Bond.
