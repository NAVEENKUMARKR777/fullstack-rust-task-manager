#!/usr/bin/env bash
# Runs the assessment's 11-step validation workflow against a running API.
#
#   docker compose --profile validate run --rm validate     # inside compose
#   API_URL=http://localhost:8080 bash scripts/validate.sh  # from the host (needs curl + jq)
#
# Starts by calling POST /dev/reset so "exactly 5 tasks / exactly 3 assigned"
# holds no matter how often it is run. Users are kept (seeding is idempotent).

set -euo pipefail

API="${API_URL:-http://localhost:8080}"
ADMIN_EMAIL="admin@example.com"
ADMIN_PASSWORD="Admin@12345"
BOND_EMAIL="jamesbond@example.com"
BOND_PASSWORD="Bond@007007"

STATUS=""
RESP=""
TOKEN=""
RESP_FILE="$(mktemp)"
trap 'rm -f "$RESP_FILE"' EXIT

step() { printf '\n\033[1m== %s\033[0m\n' "$*"; }
pass() { printf '   \033[32mOK\033[0m %s\n' "$*"; }
fail() { printf '   \033[31mFAIL\033[0m %s\n' "$*" >&2; exit 1; }

# req METHOD PATH [TOKEN] [JSON_BODY]  -> sets STATUS and RESP
req() {
  local method=$1 path=$2 token=${3:-} data=${4:-}
  local args=(-sS -o "$RESP_FILE" -w '%{http_code}' -X "$method" "$API$path")
  [[ -n $token ]] && args+=(-H "Authorization: Bearer $token")
  [[ -n $data ]] && args+=(-H 'Content-Type: application/json' -d "$data")
  STATUS=$(curl "${args[@]}")
  RESP=$(cat "$RESP_FILE")
}

expect_status() {
  [[ $STATUS == "$1" ]] || fail "expected HTTP $1, got $STATUS: $RESP"
}

# login_with_2fa EMAIL PASSWORD  -> sets TOKEN
login_with_2fa() {
  local email=$1 password=$2 challenge code
  req POST /auth/login "" "{\"email\":\"$email\",\"password\":\"$password\"}"
  expect_status 200
  jq -e 'has("access_token") | not' <<<"$RESP" >/dev/null || fail "login returned a JWT before 2FA"
  challenge=$(jq -r .login_challenge_id <<<"$RESP")
  pass "login accepted, no JWT yet; login_challenge_id=$challenge"

  req GET "/dev/email-logs/latest?email=$email"
  expect_status 200
  code=$(jq -r .verification_code <<<"$RESP")
  pass "verification code from dev mailbox: $code"

  req POST /auth/verify-2fa "" "{\"login_challenge_id\":\"$challenge\",\"code\":\"$code\"}"
  expect_status 200
  TOKEN=$(jq -r .access_token <<<"$RESP")
  pass "2FA verified; JWT issued for $(jq -r '.user.email + " (" + .user.role + ")"' <<<"$RESP")"
}

step "0. Reset dev data (tasks, challenges, emails, cache)"
req POST /dev/reset
expect_status 200
pass "$(jq -r .message <<<"$RESP")"

step "1. Create users: Admin and James Bond"
req POST /seed/users
expect_status 200
pass "$(jq -r '[.users[] | "\(.full_name) <\(.email)> \(.role)"] | join(", ")' <<<"$RESP")"

step "2-4. Admin login -> email code -> verify 2FA"
login_with_2fa "$ADMIN_EMAIL" "$ADMIN_PASSWORD"
ADMIN_TOKEN=$TOKEN

step "5. Admin creates exactly 5 tasks"
TASK_IDS=()
for spec in "Infiltrate the casino|high" "Recover the microfilm|medium" "Report to M|low" \
            "Service the Aston Martin|medium" "Update gadget inventory|low"; do
  title=${spec%%|*}
  priority=${spec##*|}
  req POST /tasks "$ADMIN_TOKEN" "{\"title\":\"$title\",\"description\":\"$title details\",\"priority\":\"$priority\"}"
  expect_status 201
  TASK_IDS+=("$(jq -r .id <<<"$RESP")")
  pass "created [$priority] $title"
done
req GET /tasks "$ADMIN_TOKEN"
[[ $(jq length <<<"$RESP") == 5 ]] || fail "expected 5 tasks, found $(jq length <<<"$RESP")"
pass "GET /tasks lists exactly 5 tasks"

step "6. Admin assigns exactly 3 tasks to James Bond"
ids_json=$(printf '"%s",' "${TASK_IDS[@]:0:3}")
req POST /tasks/assign "$ADMIN_TOKEN" "{\"task_ids\":[${ids_json%,}],\"assignee_email\":\"$BOND_EMAIL\"}"
expect_status 200
pass "$(jq -r .message <<<"$RESP")"

step "6b. Limits: a 6th task and a 4th assignment are rejected"
req POST /tasks "$ADMIN_TOKEN" '{"title":"One too many","priority":"low"}'
expect_status 409
pass "409 Conflict: $(jq -r .error.message <<<"$RESP")"
req POST /tasks/assign "$ADMIN_TOKEN" "{\"task_ids\":[\"${TASK_IDS[3]}\"],\"assignee_email\":\"$BOND_EMAIL\"}"
expect_status 409
pass "409 Conflict: $(jq -r .error.message <<<"$RESP")"

step "7-8. James Bond login -> email code -> verify 2FA"
login_with_2fa "$BOND_EMAIL" "$BOND_PASSWORD"
BOND_TOKEN=$TOKEN

step "9. James Bond tries to create a task (must be 403)"
req POST /tasks "$BOND_TOKEN" '{"title":"Rogue task","priority":"high"}'
expect_status 403
pass "403 Forbidden: $(jq -r .error.message <<<"$RESP")"

step "10. GET /tasks/view-my-tasks as James Bond (first call)"
req GET /tasks/view-my-tasks "$BOND_TOKEN"
expect_status 200
[[ $(jq '.tasks | length' <<<"$RESP") == 3 ]] || fail "expected 3 tasks: $RESP"
[[ $(jq '.summary.total_assigned_tasks' <<<"$RESP") == 3 ]] || fail "summary should be 3"
[[ $(jq '[.tasks[].assigned_to] | unique' -c <<<"$RESP") == "[\"$BOND_EMAIL\"]" ]] || fail "foreign task in list"
[[ $(jq '.cache.hit' <<<"$RESP") == false ]] || fail "first call should be a cache miss"
pass "exactly 3 tasks, all assigned to $BOND_EMAIL, cache.hit = false"

step "11. GET /tasks/view-my-tasks again (must come from cache)"
req GET /tasks/view-my-tasks "$BOND_TOKEN"
expect_status 200
[[ $(jq '.cache.hit' <<<"$RESP") == true ]] || fail "second call should be a cache hit: $RESP"
pass "cache.hit = true"

step "Final response"
jq '{user: {email: .user.email, role: .user.role}, tasks: [.tasks[] | {id, title, status, priority, assigned_to}], summary, cache}' <<<"$RESP"

printf '\n\033[32mAll validation steps passed.\033[0m\n'
