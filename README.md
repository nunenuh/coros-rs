# coros-rs

> **Unofficial.** Not affiliated with, endorsed by, or supported by COROS.
> It talks to undocumented endpoints that COROS can change at any time.

A Rust client for COROS Training Hub (login, activities, FIT download, health and training data).

## Status

**Mostly research.** Endpoints, parameters and reply shapes come from reading other people's code and notes. On 2026-12-11 the read methods marked "yes" below were run once against a real US-region account (reads only, nothing written). Everything else, every write included, has never run against COROS. Each request is pinned by
tests against a fake server (no test calls the real COROS), which proves the client does what it
intends, not that COROS accepts it. Expect wrong paths, parameters and shapes until the probe run
in the plan has been done with a real account. Nothing is released to crates.io.

| Area | Methods | Kind | Confirmed on real account |
|------|---------|------|---------------------------|
| Login | `Coros::builder().login` with bcrypt (default) | write (login) | yes |
| Login | `LoginMethod::Md5` | write (login) | yes (also accepted on the US region) |
| Login | `Session::save/load` | local file | no real-account check needed |
| Profile | `profile` | read | yes |
| Activities | `activities`, `activities_page`, `activity`, `export_url` | read | yes |
| Activities | `download`, `download_to` | read | yes (FIT and GPX) |
| Activities | `upload_fit`, `upload_fit_file` | write; likely incomplete (the reference client stages through a zip and object storage) | no |
| Activities | `delete_activity` | write, permanent | no |
| Health | `dashboard`, `daily_metrics`, `analyse` | read | yes (`analyse` only gives the load ratio; no VO2max or LTHR in that reply) |
| Training | `workouts`, `workout`, `plans`, `plan`, `exercises` | read | yes (`PlanDay::workout_id` is empty on real data) |
| Training | `schedule` | read | call works, calendar was empty so the shape is unconfirmed |
| Training | `create_workout`, `update_workout`, `delete_workout`, `create_plan`, `delete_plan`, `schedule_workout`, `unschedule` | write | no |
| Two-factor | `begin_login`, `send_code`, `verify` (feature `experimental`) | write (login) | no |

Login sends bcrypt `p1`/`p2` by default (what the production web client sends); `LoginMethod::Md5`
is opt-in and there is no automatic fallback. Writes need your explicit decision per call; read the
method docs first.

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
