# coros-rs

> **Unofficial.** Not affiliated with, endorsed by, or supported by COROS.
> It talks to undocumented endpoints that COROS can change at any time.

A Rust client for COROS Training Hub (login, activities, FIT download, health and training data).

## Status

**Research only.** Every endpoint, parameter and reply shape here comes from reading other people's
code and notes; none of it has been run against a real COROS account. Each request is pinned by
tests against a fake server (no test calls the real COROS), which proves the client does what it
intends, not that COROS accepts it. Expect wrong paths, parameters and shapes until the probe run
in the plan has been done with a real account. Nothing is released to crates.io.

| Area | Methods | Kind | Confirmed on real account |
|------|---------|------|---------------------------|
| Login | `Coros::builder().login`, `LoginMethod::{Bcrypt, Md5}`, `Session::save/load` | write (login) | no |
| Profile | `profile` | read | no |
| Activities | `activities`, `activities_page`, `activity`, `export_url`, `download`, `download_to` | read | no |
| Activities | `upload_fit`, `upload_fit_file` | write; likely incomplete (the reference client stages through a zip and object storage) | no |
| Activities | `delete_activity` | write, permanent | no |
| Health | `dashboard`, `daily_metrics`, `analyse` | read | no |
| Training | `workouts`, `workout`, `plans`, `plan`, `schedule`, `exercises` | read | no |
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
