# coros-rs

[![crates.io](https://img.shields.io/crates/v/coros.svg)](https://crates.io/crates/coros)
[![docs.rs](https://img.shields.io/docsrs/coros)](https://docs.rs/coros)
[![CI](https://github.com/nunenuh/coros-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/nunenuh/coros-rs/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/badge/MSRV-1.88-blue)](Cargo.toml)
[![License: MIT](https://img.shields.io/crates/l/coros.svg)](LICENSE)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/nunenuh/coros-rs/badge)](https://scorecard.dev/viewer/?uri=github.com/nunenuh/coros-rs)

> **Unofficial.** Not affiliated with, endorsed by, or supported by COROS.
> It talks to undocumented endpoints that COROS can change at any time.

A Rust client for COROS Training Hub (login, activities, FIT download, health and training data).

## Status

**1.0.0, still unofficial.** The Rust API is stable under semver: no breaking change until 2.0. COROS's own web API is not: it is undocumented and COROS can change or remove an endpoint at any time, and then a method will return an error until a 1.x release adapts to it. Endpoints, parameters and reply shapes come from the Training Hub web app's JavaScript and from probing a real US-region account. Before 1.0.0 (last full run 2026-12-11) the methods marked "yes" below were run against that account; reads touched nothing and writes only touched objects the run created, which were deleted again. Everything marked "no" or "unconfirmed" has never run against COROS, or ran only for part of its fields. Not supported, with the reason, in `docs/WEB_INVENTORY.md`: two-factor and other logins (needs a test account, issue 91), EU and CN regions (issue 96) and the phone-app API (issue 97). Each request is pinned by
tests against a fake server (no test calls the real COROS), which proves the client does what it
intends, not that COROS accepts it. Anything marked "no" below may have wrong paths, parameters or shapes: about half of the first guesses were wrong when checked.

| Area | Methods | Kind | Confirmed on real account |
|------|---------|------|---------------------------|
| Login | `Coros::builder().login` with bcrypt (default) | write (login) | yes |
| Login | `LoginMethod::Md5` | write (login) | yes (also accepted on the US region) |
| Login | `remember_me(true)`, `refresh()`, `logout()`, `Session::can_refresh` | write (login); remember_me asks COROS to remember the login (`rmbm`), which gives refresh cookies; `refresh()` renews the token with them and a 1019 now refreshes before it logs in again; `logout()` ends the session at COROS | yes: two refreshes in a row gave new working tokens and the old token stopped working; logout ended the session. A new login always ends the previous web session, and a refresh invalidates the token it replaces |
| Login | `Session::save/load` | local file | no real-account check needed |
| Profile | `profile` (typed `zones`: LTHR, max-HR and resting-HR zones, threshold pace and pace zones, FTP and power zones) | read | yes (6 LTHR, 6 max-HR, 6 resting-HR, 7 pace and 7 power boundaries on a US account; whether an entry is a zone's lower or upper edge is not confirmed) |
| Profile | `update_profile(&ProfileUpdate)`, `set_climb_config` | write (changes real settings); FTP and power zones, LTHR / max-HR / resting-HR zones, threshold pace and pace zones, nickname, birthday, country, height, weight, units; zones are sent as ratios as the web app does | yes for FTP and power zones, and climb config: saved unchanged, changed by 1 W, restored, zones equal to the first reading. The other fields use the web app's exact form but were not changed on the real account |
| Activities | `activities`, `activities_page`, `activity`, `export_url` | read | yes |
| Activities | `activity_streams`, `activity_window`, `ActivityDetail::points` | read; per-second time, distance (m), GPS (degrees), heart rate (bpm) and heart zone; window statistics (elevation gain, descent, normalised power) | yes (7178 points on a real trail run; a window of 1795 points; window gain and descent). Pace, altitude, cadence and power are not in this stream; use the FIT download |
| Activities | `download`, `download_to` | read | yes (FIT and GPX) |
| Activities | `upload_fit`, `upload_fit_file` | write; STS credentials, a zip, a signed S3 PUT, then `POST /activity/fit/import`; US region only (EU and CN hosts are refused) | yes: a synthetic FIT became an activity on a real US account and was deleted again |
| Activities | `rename_activity`, `update_activity(&ActivityEdit)` | write; name (`{type:1, labelId, name}`), feeling and training note (`{labelId, feelType, sportNote}`) | yes: on a synthetic uploaded activity the name, feeling 3 and note read back, then it was deleted. The 200-character name cap and 10 000-character note cap are this client's own limits, not COROS's |
| Activities | `create_export_task(ExportFileType, email)` | write; COROS e-mails a download link for all activities (`.fit` or `.tcx`) to the address; there is no call to fetch the result | yes: one `.fit` export to the account's own address was accepted. Codes `30014` and `30015` (the web app shows a warning and a second notice) are passed through as `Api` errors, their meaning is not confirmed |
| Activities | `import_jobs(size)`, `delete_import(id)` | read the FIT import queue (id, status Done/Failed/Other, file name, md5, size); write removes one job record, not the imported activity | yes: 5 jobs read; the 3 failed jobs left by this crate's upload tests were removed (queue 5 to 2). Deleting a job whose activity still exists was not tried |
| Notifications | `unread_count()`, `messages(&MessageQuery)`, `mark_read(ids)`, `mark_all_read()`, `delete_messages(ids)`, `delete_all_messages()` | unread counts, the message list (group id, type, read flag, text, raw) and mark read or delete | counts and the list: yes, read on a real account that had no messages, so the message fields are unconfirmed; mark read and delete: bodies accepted for a made-up id (no reply data), effect on a real message not seen |
| Activities | `delete_activity(label_id, sport)` | write, permanent | yes: `GET /activity/delete` removed a real (synthetic, uploaded) activity; every POST form fails |
| Health | `dashboard`, `daily_metrics`, `analyse` | read | yes (`analyse` only gives the load ratio; no VO2max or LTHR in that reply) |
| Health | `dashboard_detail`, `cycle_records` | read; 7 days of training indices and load (`DashboardDay`), a summary block, the week's activities, and personal records per cycle | yes (7 days, 7 activities, 4 cycles with record kinds 13, 101, 102 on a US account). Units of most fields are not documented; kind 101 equals the longest run's distance in metres, the other kinds are not mapped |
| Health | `sleep(from, to)` | read; phone-app API with its own login (needs the account and password); deep, light, REM, awake, nap and sleep heart rate in minutes and bpm, no bedtime or wake time | yes (US region; 44 nights over 120 days) |
| Training | `workouts`, `workout`, `plans`, `plan`, `exercises` | read | yes (`PlanDay::workout_id` is empty on real data) |
| Training | `schedule` | read | yes |
| Training | `duplicate_workout`, `rename_workout`, `delete_workout`, `schedule_workout`, `unschedule` | write | yes (run with `examples/write_check`; cleaned up, library and calendar back to start) |
| Training | `create_workout`, `update_workout` (from a draft) | write; run, bike (road or indoor) and strength; steps are COROS catalogue exercises (warm-up, interval, cool-down, rest) with a time or distance end and an optional heart-rate range; a strength `Interval` is a catalogue lift (`exercise_id`) with reps, sets and rest | yes: run created, read back, updated and deleted; bike and strength created, read back (steps, sport, totals) and deleted on a real US account. Not done: bike power or speed targets, strength load (weight units not confirmed), swim |
| Training | `create_plan`, `delete_plan` | write | yes (library plan only, never activated; cleaned up) |
| Training | `sync_plan(id)`, `plan_sync_status(task)` | write; re-applies a library plan to the calendar copy that is already running (the web app's "update plan"; it does not send anything to a watch) and reports `Running`, `Done` or another code | partly: on a throwaway plan that was not on the calendar, sync returned a task id and the status was `Done` at once, then the plan was deleted. The effect on a running plan was not tried (needs `executeSubPlan`, step 11) |
| Training | `copy_plan(id, name)`, `update_plan(id, &PlanEdit)` | write; copy duplicates a saved plan under a new name, update changes its name or overview; both send the plan as the web app's editor reads it | yes: a throwaway plan was copied, the copy renamed and given an overview, both read back, both deleted (plans 2, 4, 2) |
| Training | `copy_workout(id, name)`, `estimate_workout(id, day)` | write / read; copy uses COROS's own call (`duplicate_workout` still rebuilds a copy client-side); estimate gives distance, duration and training load of a workout placed on a day, and saves nothing | yes: a copy was made, read back (5 steps) and deleted (workouts 1, 2, 1); estimate returned distance 1 051 213 (looks like centimetres), 3480 s and load 258 for a real workout |
| Training | `schedule_summary(from, to)` | read; planned and actual totals per day (up to today) and per week, plus today | yes (a 14 day window on a US account) |
| Training | `add_exercise(&ExerciseDraft)`, `update_exercise(id, &ExerciseEdit)`, `delete_exercise(id)` | write; your own strength exercises (name, description, body part, muscle, equipment codes); catalogue exercises are refused before any request | yes: one throwaway exercise was added (catalogue 395 to 396), renamed and described, read back, deleted (395) |
| Training | `copy_week`, `delete_week`, `start_plan`, `quit_plan`, `running_plans` | write; copy or empty a calendar week, put a saved plan on the calendar from a day, take a running plan off, list running plans | yes, in three empty weeks 40 weeks ahead: a scheduled workout was copied to the next week, both weeks emptied; a throwaway plan was started (1 entry, 1 running plan), quit (0 entries) and deleted. The calendar and the running-plan count ended as they began |
| Two-factor | `begin_login`, `send_code`, `verify` (feature `experimental`) | write (login) | no |

Login sends bcrypt `p1`/`p2` by default (what the production web client sends); `LoginMethod::Md5`
is opt-in and there is no automatic fallback. Writes need your explicit decision per call; read the
method docs first.

Release check, 2026-12-11 (1.0.0): every example in `examples/` that has a "yes" row above was run again on the real US account (`typed_check`, `sleep_check`, `write_check`, `upload_check`, `draft_check`, `draft_sports_check`, `streams_check`, `import_check`, `plan_sync_check`, `plan_copy_check`, `workout_copy_check`, `schedule_extras_check`, `exercise_check`, `messages_check`, `session_check`). All passed, and each write example left the account as it found it, except that `upload_check` leaves three finished import-queue records (file `coros-rs-check.fit`) that only `delete_import` can remove. The account has no notifications, so message fields stay unconfirmed. `export_check` was not re-run (it sends an e-mail).

## How this is checked

Only checks that exist and run are listed here.

| Check | What it does | Where |
|---|---|---|
| Tests on three systems | Every method is tested for its verb, path, query, body, error and empty answer against a fake server (no test calls the real COROS), on Ubuntu, macOS and Windows, with and without all features | [CI](https://github.com/nunenuh/coros-rs/actions/workflows/ci.yml) |
| A real account | The examples in `examples/` were run against a real US account on 2026-12-11; each write creates a throwaway object and deletes it. What ran and what it touched: [docs/real-account.md](docs/real-account.md) | `examples/` |
| Coverage | `cargo llvm-cov`: 95.4% of lines on 2026-12-12; CI fails below 90% | CI job `coverage` |
| Lints | `cargo fmt`, clippy `pedantic` with warnings as errors, `rustdoc` warnings as errors, `unsafe_code = "forbid"`, `missing_docs` | CI, `[lints]` in `Cargo.toml` |
| Dependencies | `cargo deny` (advisories, licences, bans, sources), `cargo machete`, Dependabot for cargo and Actions. One advisory is accepted by ID with a review date (chrono, see [stability](docs/stability.md)) | [`deny.toml`](deny.toml) |
| API compatibility | `cargo semver-checks` against the latest crates.io release on every change | CI job `semver` |
| Minimum Rust version | Builds on Rust 1.88 with the committed `Cargo.lock` and with a freshly resolved one | CI |
| Packaging | `cargo package --locked` on every change; a weekly run catches a dependency that breaks without a commit | CI |
| Code scanning | CodeQL for Rust on push, pull request and weekly | [CodeQL](https://github.com/nunenuh/coros-rs/actions/workflows/codeql.yml) |
| OpenSSF Scorecard | An outside scorer of supply-chain practice, run weekly and on every push to `main`: **6.8 of 10 on 2026-12-11**. Full marks for pinned dependencies, token permissions, dangerous workflows, security policy, licence, update tool and CI tests. Zero for code review (one maintainer), "maintained" (the repository is under 90 days old), fuzzing and the OpenSSF badge; partial for branch protection (no approval is required with one maintainer), SAST and vulnerabilities (the accepted chrono advisory) | [scorecard.dev](https://scorecard.dev/viewer/?uri=github.com/nunenuh/coros-rs) |
| Supply chain | Actions pinned by commit SHA, read-only workflow permissions, branch ruleset on `main`, private vulnerability reporting | [SECURITY.md](SECURITY.md) |

What is **not** checked, said plainly:

- **Two-factor and other logins** have never run on a real account: [v1.0.0 step 14/21: Two-factor and other login methods](https://github.com/nunenuh/coros-rs/issues/91).
- **EU and CN regions** have never run on a real account: [v1.1.0: EU and CN regions](https://github.com/nunenuh/coros-rs/issues/96).
- **The phone-app API** is known only for sleep: [v1.1.0: Phone-app API inventory](https://github.com/nunenuh/coros-rs/issues/97).
- **Message fields**: the account had no notifications, so `messages` was read but its fields are unconfirmed.
- **Strength load, bike power or speed targets and swim workouts** are not supported.
- **COROS can change an endpoint at any time**, and this crate does nothing to hide that it is not the COROS web app.

## Documentation

See the [docs index](docs/README.md): [guide](docs/guide.md), [stability](docs/stability.md), [FAQ](docs/faq.md), [architecture](docs/architecture.md) and the [real-account record](docs/real-account.md).

## Install

```toml
coros = "1"
```

## A first program

```rust,no_run
use coros::Coros;

#[tokio::main]
async fn main() -> coros::Result<()> {
    // Log in once; `remember_me` lets the session refresh itself instead of logging in again.
    let coros = Coros::builder().remember_me(true).login("me@example.com", "secret").await?;
    let profile = coros.profile().await?;
    println!("{profile:?}");
    if let Some(session) = coros.session() {
        session.save("session.json")?; // mode 0600; reload with Session::load
    }
    Ok(())
}
```

Every login ends the previous web session, so reuse the saved session instead of logging in on every run.

## Not confirmed yet

These are not in 1.0 and have never run on a real account. Each has an open issue:

- [v1.0.0 step 14/21: Two-factor and other login methods](https://github.com/nunenuh/coros-rs/issues/91)
- [v1.1.0: EU and CN regions](https://github.com/nunenuh/coros-rs/issues/96)
- [v1.1.0: Phone-app API inventory](https://github.com/nunenuh/coros-rs/issues/97)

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
