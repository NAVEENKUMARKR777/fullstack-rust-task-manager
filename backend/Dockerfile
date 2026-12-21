# ---- build ---------------------------------------------------------------
FROM rust:1-bookworm AS builder
WORKDIR /app

# Build dependencies first against stub sources, so this layer is cached
# until Cargo.toml / Cargo.lock change.
COPY Cargo.toml Cargo.lock ./
RUN mkdir src \
 && echo "fn main() {}" > src/main.rs \
 && touch src/lib.rs \
 && cargo build --release --locked \
 && rm -rf src

COPY migrations ./migrations
COPY src ./src
# Bump mtimes so cargo rebuilds our crate rather than reusing the stubs.
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

# ---- test (docker compose --profile test run --rm backend-test) ----------
FROM builder AS test
COPY tests ./tests
RUN cargo test --release --locked --no-run
CMD ["cargo", "test", "--release", "--locked"]

# ---- runtime -------------------------------------------------------------
FROM debian:bookworm-slim AS runtime
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates curl \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 app
COPY --from=builder /app/target/release/task-api /usr/local/bin/task-api
USER app
ENV PORT=8080
EXPOSE 8080
HEALTHCHECK --interval=5s --timeout=3s --retries=20 CMD curl -fsS http://localhost:8080/health || exit 1
CMD ["task-api"]
