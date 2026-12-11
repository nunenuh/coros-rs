# coros-rs

> **Unofficial.** Not affiliated with, endorsed by, or supported by COROS.
> It talks to undocumented endpoints that COROS can change at any time.

A Rust client for COROS Training Hub (login, activities, FIT download, health and training data).

## Status

**Mostly research.** Endpoints, parameters and reply shapes come from reading other people's code and notes. On 2026-12-11 the read methods marked "yes" below were run once against a real US-region account (reads only, nothing written). The workout and calendar writes marked "yes" were run once and cleaned up. Everything else has never run against COROS. Each request is pinned by
tests against a fake server (no test calls the real COROS), which proves the client does what it
intends, not that COROS accepts it. Anything marked "no" below may have wrong paths, parameters or shapes: about half of the first guesses were wrong when checked.

| Area | Methods | Kind | Confirmed on real account |
|------|---------|------|---------------------------|
| Login | `Coros::builder().login` with bcrypt (default) | write (login) | yes |
| Login | `LoginMethod::Md5` | write (login) | yes (also accepted on the US region) |
| Login | `Session::save/load` | local file | no real-account check needed |
| Profile | `profile` | read | yes |
| Activities | `activities`, `activities_page`, `activity`, `export_url` | read | yes |
| Activities | `download`, `download_to` | read | yes (FIT and GPX) |
| Activities | `upload_fit`, `upload_fit_file` | write; known to be incomplete: the real flow is STS credentials, a zip, a signed S3 PUT, then `POST /activity/fit/import`, and the STS endpoint is not known | no |
| Activities | `delete_activity(label_id, sport)` | write, permanent | partly: `GET /activity/delete` is accepted (`0000`) for an id that does not exist and every POST form fails; deleting a real activity was deliberately never run |
| Health | `dashboard`, `daily_metrics`, `analyse` | read | yes (`analyse` only gives the load ratio; no VO2max or LTHR in that reply) |
| Training | `workouts`, `workout`, `plans`, `plan`, `exercises` | read | yes (`PlanDay::workout_id` is empty on real data) |
| Training | `schedule` | read | yes |
| Training | `duplicate_workout`, `rename_workout`, `delete_workout`, `schedule_workout`, `unschedule` | write | yes (run with `examples/write_check`; cleaned up, library and calendar back to start) |
| Training | `create_workout`, `update_workout` (from a draft) | write | tried: rejected with 1001, nothing created; use `duplicate_workout` |
| Training | `create_plan`, `delete_plan` | write | yes (library plan only, never activated; cleaned up) |
| Two-factor | `begin_login`, `send_code`, `verify` (feature `experimental`) | write (login) | no |

Login sends bcrypt `p1`/`p2` by default (what the production web client sends); `LoginMethod::Md5`
is opt-in and there is no automatic fallback. Writes need your explicit decision per call; read the
method docs first.

## Install

```toml
coros = "0.6"
```

## License

MIT, see [LICENSE](LICENSE).

## Probe your own account (read-only)

Put `COROS_EMAIL`, `COROS_PASSWORD` and optionally `COROS_REGION` (`us`, `eu`, `cn`) in a `.env` file (gitignored), then:

```sh
cargo run --example probe
```

It logs in and calls a few read endpoints, printing only status, counts and key names, never your values.

## Experimental: two-factor login

With `features = ["experimental"]`, `Coros::builder().begin_login(email, password)` can stop at a two-factor
challenge: call `send_code()` then `verify("123456")`. The flow comes from a single source and has never been
run against a real account.
