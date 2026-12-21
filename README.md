# Task Manager: Rust API + React frontend

A small full-stack task management app with email two-factor login, JWT auth, role-based access (admin / staff), task assignment, and a per-user Redis cache.

| Layer | Stack |
|---|---|
| Backend | Rust 2021, **Axum 0.8**, Tokio, **SQLx** (PostgreSQL, embedded migrations), Serde, Argon2id, jsonwebtoken (HS256), HMAC-SHA256 for 2FA codes, tracing |
| Database | **PostgreSQL 16** |
| Cache | **Redis 7** (per-user cache for `GET /tasks/view-my-tasks`) |
| Frontend | **React 18 + TypeScript**, Vite, React Router, served by nginx |
| Tooling | **Docker Compose**, cargo test (unit and integration), Vitest, rustfmt, clippy |

---

## Quick start (one command)

Requirements: Docker with Compose v2.

```bash
docker compose up --build
```

| What | URL |
|---|---|
| Frontend | http://localhost:3000 |
| API | http://localhost:8080 (also proxied at http://localhost:3000/api) |
| Health | http://localhost:8080/health |

Compose starts PostgreSQL and Redis, waits until both are healthy, then starts the API. The API runs its migrations on boot. The frontend starts once the API is healthy. No `.env` file is needed, because every variable has a development default. To override any value, copy `.env.example` to `.env`. If a port is already taken, change it there (for example `FRONTEND_PORT=3001`).

Stop the stack with `docker compose down`. Add `-v` to also delete the database volume.

### Demo accounts

`POST /seed/users` creates these accounts. The login page has a **Seed Admin + James Bond** button that calls it.

| User | Email | Password | Role |
|---|---|---|---|
| Admin | `admin@example.com` | `Admin@12345` | admin |
| James Bond | `jamesbond@example.com` | `Bond@007007` | staff |

---

## Validation workflow

### Option A: scripted (all 11 steps, with assertions)

```bash
docker compose --profile validate run --rm validate
```

This runs [scripts/validate.sh](scripts/validate.sh) in a small curl and jq container against the running API. The script first calls `POST /dev/reset`, so "exactly 5 tasks / exactly 3 assigned" holds every time you run it. It then performs each step and fails loudly if any rule is broken: no JWT before 2FA, 409 for a sixth task and for a fourth assignment, 403 for Bond, 3 tasks, `cache.hit` false then true. From the host, with curl and jq installed, you can run `API_URL=http://localhost:8080 bash scripts/validate.sh` instead.

### Option B: in the browser (http://localhost:3000)

1. Click **Seed Admin + James Bond**.
2. Click the **Admin** demo-account link and then **Continue**. The API returns a `login_challenge_id`, not a JWT.
3. On the verification screen, click **Open latest email**. This reads the dev mailbox through `GET /dev/email-logs/latest`. Then click **Use code …**.
4. Click **Verify and sign in**. You now hold the Admin JWT and land on the Admin screen.
5. Create **5 tasks** with the form. The counter shows `Tasks created: 5 / 5 · limit reached`. A sixth task is rejected with a clear message.
6. Tick **3 tasks**, keep **James Bond** as the assignee, and click **Assign selected**. The counter shows `Assigned to James Bond: 3 / 3`. Assigning a fourth task is rejected.
7. Sign out, then sign in as **James Bond** and complete 2FA the same way (steps 2–4).
8. On **My tasks**, use the **Create a task** form. The page shows *"403 Forbidden: your account is not allowed to create tasks. Only admins can create tasks."*
9. **My tasks** lists exactly the 3 assigned tasks with the badge `cache.hit = false`.
10. Click **Refresh**. The badge now shows `cache.hit = true · served from Redis`. Expand **Raw API response** to see the JSON.

Use **Reset tasks** on the login page to start over.

### Option C: manual curl

```bash
API=http://localhost:8080

# 1. Create users
curl -s -X POST $API/seed/users

# 2. Admin login: returns login_challenge_id, NOT a JWT
curl -s -X POST $API/auth/login -H 'Content-Type: application/json' \
  -d '{"email":"admin@example.com","password":"Admin@12345"}'

# 3. Read the code from the dev mailbox (it is also printed in `docker compose logs backend`)
curl -s "$API/dev/email-logs/latest?email=admin@example.com"

# 4. Verify 2FA -> access_token
curl -s -X POST $API/auth/verify-2fa -H 'Content-Type: application/json' \
  -d '{"login_challenge_id":"<id>","code":"<code>"}'
ADMIN=<access_token>

# 5. Create a task (repeat 5 times with different titles/priorities)
curl -s -X POST $API/tasks -H "Authorization: Bearer $ADMIN" -H 'Content-Type: application/json' \
  -d '{"title":"Infiltrate the casino","description":"Royale-les-Eaux","priority":"high"}'

# 6. Assign 3 of them to James Bond
curl -s -X POST $API/tasks/assign -H "Authorization: Bearer $ADMIN" -H 'Content-Type: application/json' \
  -d '{"task_ids":["<id1>","<id2>","<id3>"],"assignee_email":"jamesbond@example.com"}'

# 7-8. Repeat steps 2-4 for jamesbond@example.com / Bond@007007 -> BOND=<access_token>

# 9. Must return 403
curl -s -i -X POST $API/tasks -H "Authorization: Bearer $BOND" -H 'Content-Type: application/json' \
  -d '{"title":"Rogue task"}'

# 10-11. First call: cache.hit=false. Second call: cache.hit=true
curl -s $API/tasks/view-my-tasks -H "Authorization: Bearer $BOND"
curl -s $API/tasks/view-my-tasks -H "Authorization: Bearer $BOND"
```

### Final validation response

This is the real output of `GET /tasks/view-my-tasks` with James Bond's token, on the second call, captured from the running stack:

```json
{
  "user": {
    "email": "jamesbond@example.com",
    "role": "staff"
  },
  "tasks": [
    {
      "id": "04ab86ad-5b6b-43d6-ae67-1122abc42176",
      "title": "Infiltrate the casino",
      "status": "todo",
      "priority": "high",
      "assigned_to": "jamesbond@example.com"
    },
    {
      "id": "0ddbdeab-a054-4c4c-a3e9-30a4907e516b",
      "title": "Recover the microfilm",
      "status": "todo",
      "priority": "medium",
      "assigned_to": "jamesbond@example.com"
    },
    {
      "id": "070ff5a9-acc3-4870-b002-c02655bae963",
      "title": "Report to M",
      "status": "todo",
      "priority": "low",
      "assigned_to": "jamesbond@example.com"
    }
  ],
  "summary": {
    "total_assigned_tasks": 3
  },
  "cache": {
    "hit": true
  }
}
```

The tasks also carry `description`, `created_by_id`, `created_at` and `updated_at`, and the `user` object also has `full_name`. Those fields are omitted above for brevity. Tasks are ordered by priority (high, then medium, then low), then by creation time.

---

## API reference

Every error has the same shape: `{"error": {"code": "forbidden", "message": "..."}}`. The status codes used are 400, 401, 403, 404, 409, 429 and 500.

| Method & path | Auth | Purpose |
|---|---|---|
| `GET /health` | none | Liveness check (also pings the DB); reports the cache backend |
| `POST /seed/users` | none, **dev only** | Creates or resets Admin and James Bond (idempotent) |
| `POST /auth/login` | none | `{email, password}` → `{login_challenge_id, expires_at, message}`. Emails a 6-digit code. **No JWT.** |
| `GET /dev/email-logs/latest?email=` | none, **dev only** | Latest email in the dev mailbox, with `verification_code` parsed out |
| `POST /auth/verify-2fa` | none | `{login_challenge_id, code}` → `{access_token, token_type, expires_in, user}` |
| `POST /tasks` | **admin** | `{title, description?, priority?, status?}` → `201` task. Staff users get **403**. Returns **409** once `MAX_TASKS` (5) tasks exist. |
| `GET /tasks` | **admin** | All tasks (used by the admin screen) |
| `POST /tasks/assign` | **admin** | `{task_ids[], assignee_email}`. All-or-nothing; invalidates the affected caches. Returns **409** if the assignee would have more than `MAX_TASKS_PER_ASSIGNEE` (3) tasks. |
| `GET /tasks/limits` | **admin** | `{max_tasks, max_tasks_per_assignee}` (`null` = unlimited), used for the admin screen's counters |
| `PATCH /tasks/{id}` | admin, or the assignee | Admins may change any field. The assignee may change only `status`. Invalidates the assignee's cache. |
| `GET /users` | **admin** | Lists users (fills the assignee dropdown) |
| `GET /tasks/view-my-tasks` | any user | The caller's assigned tasks, plus `summary` and `cache.hit` |
| `POST /dev/reset` | none, **dev only** | Truncates tasks, challenges and emails and clears the task cache. Users are kept. |

The routes marked **dev only** exist only when `APP_ENV=development`, which is the compose default.

Enum values: `priority` is `low`, `medium` or `high`, and `status` is `todo`, `in_progress` or `done`. Ids are UUIDs.

---

## Architecture

```
browser ──► nginx :3000 ──/api/*──► Axum API :8080 ──► PostgreSQL (users, tasks, login_challenges, email_logs)
            (React SPA)                    └─────────► Redis      (tasks:user:{id} → cached view-my-tasks payload)
```

### Backend ([backend/src](backend/src))

The code is split into layers: `routes` (HTTP) call `services` (business rules), which call `repo` (SQL).

| Module | Responsibility |
|---|---|
| [routes/](backend/src/routes) | Thin Axum handlers. They extract the input, call a service and wrap the result. |
| [auth/extractor.rs](backend/src/auth/extractor.rs) | `AuthUser` (valid Bearer JWT → 401 otherwise) and `AdminUser` (→ 403 for non-admins). Permissions are declared in the handler signature. |
| [services/](backend/src/services) | Business logic: login and 2FA, task rules, cache invalidation, the dev mail transport, seeding |
| [repo/](backend/src/repo) | Every SQL statement. Functions take `impl PgExecutor`, so they work with the pool or inside a transaction. |
| [models/](backend/src/models) / [dto.rs](backend/src/dto.rs) | Database rows and the JSON contract are kept separate. For example, `hashed_password` can never be serialized. |
| [error.rs](backend/src/error.rs) | One `AppError` enum mapped to status codes and JSON. Database and internal errors are logged and returned without details. |
| [migrations/](backend/migrations) | SQL schema with Postgres enums, foreign keys and indexes. It is embedded with `sqlx::migrate!` and applied at startup. |

### Frontend ([frontend/src](frontend/src))

| Folder | Responsibility |
|---|---|
| [api/](frontend/src/api) | The only code that calls `fetch`. `client.ts` attaches `Authorization: Bearer <JWT>` and turns error bodies into a typed `ApiError` (`isForbidden`, `isUnauthorized`). It has one module per resource. |
| [auth/](frontend/src/auth) | `AuthContext` holds the session (stored in `localStorage` and dropped on expiry or a 401). `RequireAuth` guards routes by role. |
| [components/](frontend/src/components) | Reusable pieces: `LoginForm`, `TwoFactorForm`, `DevCodeHint`, `TaskForm`, `TaskList`, `StatusBanner` (loading / error / empty / success), badges, `NavBar` |
| [pages/](frontend/src/pages) | `LoginPage`, `AdminPage` (create and assign), `MyTasksPage` (assigned tasks, cache badge, blocked-create demo) |

---

## Design notes

### Two-factor authentication
- `POST /auth/login` verifies the Argon2id password hash. If the email is unknown, it still checks a dummy hash and returns the same 401 message, so attackers cannot tell from the response or its timing which emails exist. It then creates a `login_challenges` row and "emails" a code. **It never returns a token.**
- Codes are 6 digits from the OS CSPRNG. The table stores only `HMAC-SHA256(OTP_PEPPER, challenge_id ":" code)`. Because of the server-side pepper, a leaked table cannot be brute-forced offline, which a plain hash of a 6-digit code could be. Because the challenge id is part of the HMAC input, a stored hash cannot be reused for another challenge.
- `POST /auth/verify-2fa` locks the challenge row (`SELECT … FOR UPDATE`) inside a transaction and rejects **unknown**, **already used**, **expired** (after 5 minutes, `OTP_TTL_SECONDS`) and **over-attempted** (5 wrong guesses → 429) challenges. It compares codes in constant time. On success it sets `consumed_at` and only then issues the JWT.
- Email delivery: `services/email.rs` is the dev transport. It writes to the `email_logs` table, which acts as the recipient's inbox and can be read through the dev endpoint, and logs the code to the console (`docker compose logs backend`). A real SMTP sender would replace only that function.

### Authorization
- The JWT (HS256, 1 h) carries `sub`, `email`, `role` and `exp`. On every request the extractor **re-reads the user from the database**, so role changes or deleted users take effect immediately. The role inside the token is never trusted for authorization.
- Permission checks happen in extractors that run before the body is parsed. A staff user therefore gets 403 even when the request body is malformed.

### Task limits ("exactly 5 tasks", "exactly 3 assigned to James Bond")
- The assessment lists these under Business Rules, so the API enforces them as upper limits. It returns **409 Conflict** when a request would create a sixth task, or give one user a fourth assigned task. Together with the validation flow, which creates 5 tasks and assigns 3, the end state is exactly 5 tasks with exactly 3 assigned to James Bond.
- The limits are settings, not hard-coded values: `MAX_TASKS=5` and `MAX_TASKS_PER_ASSIGNEE=3`, where `0` means unlimited. The per-assignee limit applies to every user, not only James Bond.
- **Race-safe:** each check-and-write runs in a transaction that first takes a PostgreSQL advisory lock (`pg_advisory_xact_lock`). Two requests that arrive together therefore cannot both see "4 of 5" and create a sixth task. `limits::concurrent_creates_cannot_exceed_the_limit` sends 8 create requests at once and checks that exactly 5 succeed.
- Assigning a task to the user who already holds it does not count twice. Moving a task away from a user frees one of their slots.
- If you use the UI before running the validation flow and reach a limit, click **Reset tasks** on the login page, or run the scripted validation, which resets first.

### Caching (Redis)
- `GET /tasks/view-my-tasks` uses the key `tasks:user:{user_id}` with a 300 s TTL (`CACHE_TTL_SECONDS`). On a miss the API reads from PostgreSQL, stores the payload and returns `cache.hit = false`. The next call returns the stored payload with `cache.hit = true`.
- **Invalidation:** `POST /tasks/assign` deletes the cache of the new assignee **and of every previous assignee** of the moved tasks. `PATCH /tasks/{id}` deletes the cache of the task's assignee. The integration tests cover both.
- The cache is never the source of truth. If Redis is unreachable, the API logs a warning and serves from the database. The TTL limits how long an entry can stay stale.
- An in-memory variant of `TaskCache` exists. The integration tests use it, and the API falls back to it when `REDIS_URL` is unset. **Its limitation:** it lives in one process, so several API instances would neither share entries nor invalidate each other's. Use Redis for anything beyond a single instance.

### SQLx
The queries use the runtime-checked `sqlx::query_as::<_, T>` instead of the compile-time `query!` macros. That way neither `cargo build` nor the Docker build needs a live database or a `.sqlx` offline cache. The integration tests run every query against a real PostgreSQL database.

---

## Running without Docker

Start only the infrastructure, then run the backend and frontend on the host:

```bash
docker compose up -d db redis
```

**Backend** (Rust stable, 1.80 or newer):

```bash
cd backend
export DATABASE_URL=postgres://postgres:postgres@localhost:5432/tasks
export REDIS_URL=redis://localhost:6379
cargo run          # applies migrations, then listens on :8080
```

On Windows PowerShell, set the variables with `$env:DATABASE_URL="..."` instead of `export`.

**Migrations** are embedded and run automatically at startup. To manage them by hand, use `sqlx-cli` (`cargo install sqlx-cli --no-default-features --features postgres`), then run `sqlx migrate run` or `sqlx migrate info` from `backend/`.

**Frontend** (Node 20 or newer):

```bash
cd frontend
npm install
npm run dev        # http://localhost:5173 ; /api is proxied to localhost:8080
```

---

## Tests

### Backend: 14 unit tests and 35 integration tests

```bash
# Inside Docker, against the compose Postgres and Redis:
docker compose --profile test run --rm backend-test

# Or on the host, with `docker compose up -d db redis` running:
cd backend
DATABASE_URL=postgres://postgres:postgres@localhost:5432/tasks REDIS_URL=redis://localhost:6379 cargo test
```

The integration tests ([backend/tests](backend/tests)) send real HTTP requests through the full Axum router (`tower::ServiceExt::oneshot`). `#[sqlx::test]` gives each test its own freshly migrated database, so the tests can run in parallel without affecting each other.

| Requirement | Test |
|---|---|
| Admin and James Bond can be created (idempotent) | `workflow::full_validation_workflow`, `workflow::seeding_is_idempotent` |
| Login creates a challenge and returns no JWT | `two_factor::login_returns_a_challenge_not_a_token` |
| A correct code returns a JWT | `two_factor::correct_code_returns_jwt` |
| Incorrect / expired / reused codes are rejected | `two_factor::incorrect_code_is_rejected`, `expired_code_is_rejected`, `reused_code_is_rejected`, `too_many_wrong_attempts_lock_the_challenge` |
| Codes are not stored in plain text; 5-minute expiry | `two_factor::code_is_not_stored_in_plain_text`, `challenge_expires_five_minutes_after_login` |
| Admin creates 5 tasks and assigns exactly 3 | `workflow::full_validation_workflow` |
| James Bond cannot create, assign or list all tasks | `rbac::staff_cannot_create_assign_or_list_all` |
| James Bond sees exactly his 3 tasks | `workflow::full_validation_workflow`, `rbac::staff_only_sees_own_tasks` |
| `cache.hit` is false, then true | `cache::second_call_is_a_cache_hit`, `workflow::full_validation_workflow` |
| Assignment and update invalidate the cache | `cache::assignment_invalidates_the_assignee_cache`, `reassignment_invalidates_the_previous_assignee_cache`, `task_update_invalidates_the_assignee_cache` |
| The Redis backend works | `cache::redis_cache_roundtrip_when_available` (runs when `REDIS_URL` is set) |
| A 6th task and a 4th assignment are rejected with 409 (race-safe, all-or-nothing, configurable) | `limits::sixth_task_is_rejected`, `concurrent_creates_cannot_exceed_the_limit`, `fourth_task_for_the_same_user_is_rejected`, `oversized_batch_is_rejected_atomically`, `reassigning_tasks_already_held_does_not_double_count`, `limits_are_reported_and_configurable` |
| Validation / 401 handling | `rbac::task_input_is_validated`, `assignment_is_validated`, `protected_routes_require_a_token` |

Lint: `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` both pass.

### Frontend

```bash
cd frontend
npm test           # Vitest: JWT header attached, 403 mapped to ApiError, network errors
npm run build      # strict TypeScript type-check and production build
```

---

## Configuration

See [.env.example](.env.example). The main variables are below.

| Variable | Default | Notes |
|---|---|---|
| `APP_ENV` | `development` | Any other value disables `/seed/*` and `/dev/*` and makes `JWT_SECRET` and `OTP_PEPPER` mandatory |
| `DATABASE_URL` | compose: `postgres://postgres:postgres@db:5432/tasks` | |
| `REDIS_URL` | compose: `redis://redis:6379` | If unset, the in-memory cache is used (see its limitation above) |
| `JWT_SECRET` / `JWT_TTL_SECONDS` | dev placeholder / `3600` | |
| `OTP_PEPPER` / `OTP_TTL_SECONDS` | dev placeholder / `300` | HMAC key for 2FA codes / code lifetime |
| `CACHE_TTL_SECONDS` | `300` | |
| `MAX_TASKS` / `MAX_TASKS_PER_ASSIGNEE` | `5` / `3` | Task limits enforced with 409; `0` = unlimited |
| `FRONTEND_PORT` / `BACKEND_PORT` / `POSTGRES_PORT` / `REDIS_PORT` | `3000` / `8080` / `5432` / `6379` | Host ports |

---

## Screenshots

These were taken from the running app (`docker compose up --build`). The files are in [docs/screenshots/](docs/screenshots).

### 1. Admin: exactly 5 tasks created, 3 assigned to James Bond

Both limit counters read "limit reached" (`Tasks created: 5 / 5`, `Assigned to James Bond: 3 / 3`). The three high, medium and low tasks are assigned to `jamesbond@example.com`, and the other two are unassigned.

![Admin screen: 5 tasks, 3 assigned to James Bond](docs/screenshots/01-admin-5-tasks-3-assigned-to-james-bond.png)

### 2. James Bond, first request: `cache.hit = false`

On the first `GET /tasks/view-my-tasks`, James Bond (staff) sees exactly his 3 tasks. They were loaded from PostgreSQL and then cached in Redis.

![James Bond's tasks, first request: cache miss](docs/screenshots/02-james-bond-my-tasks-cache-miss.png)

### 3. James Bond, after Refresh: `cache.hit = true`

The same request again is served from the per-user Redis cache, with the same 3 tasks.

![James Bond's tasks, second request: cache hit](docs/screenshots/03-james-bond-my-tasks-cache-hit.png)

---

## Assumptions and limitations

- This is a local development assignment. The `/seed` and `/dev` endpoints, the demo passwords and the default secrets exist for validation only and are switched off outside `APP_ENV=development`.
- No real email is sent. The `email_logs` table and the console log stand in for an inbox.
- There is no login rate limiting beyond the 5-attempt limit per 2FA challenge. A real deployment would add per-IP and per-account throttling on `/auth/login`.
- The JWT is stored in `localStorage` for simplicity. A production frontend would prefer an httpOnly cookie.
- A read that misses the cache and runs at the same moment as an invalidation can re-cache data that is slightly stale. The TTL (300 s) limits how long that can last.
