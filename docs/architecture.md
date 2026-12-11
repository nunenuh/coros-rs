# Architecture

`src/lib.rs` re-exports the public types. The modules:

| Module | What it holds |
|---|---|
| `client.rs` | `Coros` and `CorosBuilder`: login, session, refresh, and the `authed` wrapper that retries after a 1019 |
| `http.rs`, `auth.rs`, `session.rs` | requests and the `{result, message, apiCode, data}` envelope; login (bcrypt or md5); the saved `Session` |
| `activity/` | list, detail, streams, download, upload (S3), edit, export, import queue |
| `health/` | dashboard, daily metrics, analyse, sleep (phone-app API) |
| `training/` | workouts, plans, exercises, calendar and the writes |
| `profile.rs`, `profile_write.rs`, `messages.rs` | profile and zones, profile writes, notifications |
| `experimental/` | two-factor login (feature `experimental`) |

## How a request travels

A method builds its path, query and JSON body, and calls `Coros::get_json` or `post_json`. Those go
through `authed`: the call runs with the session token; on a 1019 the client refreshes the token
(or logs in again) and retries once. `Http` adds the `accessToken` and `yfheader` headers, limits
the size of the reply, reads the envelope (`0000` or `1000` is success, anything else becomes an
`Error`) and decodes `data`. The typed struct is built from `data` and keeps the original in `raw`.
