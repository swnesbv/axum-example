# axum-example

Sample Rust web app: server-rendered HTML plus JSON and WebSocket endpoints in one process.

Stack: Axum 0.8 and Tokio, PostgreSQL (`tokio-postgres` + `bb8`), Redis (`redis://localhost`) for the session, Tera templates (`tps/`), JWT (`jwt-simple`, JWE) and Argon2 passwords, static files via `tower-http`, CSV import and export.

Included: signup and login, profiles, a product catalog, date/hour booking and provision, schedule, orders, subscriptions, comments, photo sliders, room WebSocket chat and user chat, and user CSV export.

Listens on `0.0.0.0:8000`. Requires PostgreSQL (`DATABASE_URL`, schema in `migrations/`) and Redis on localhost.