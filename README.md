# coros

[![crates.io](https://img.shields.io/crates/v/coros.svg)](https://crates.io/crates/coros)
[![docs.rs](https://img.shields.io/docsrs/coros)](https://docs.rs/coros)
[![CI](https://github.com/nunenuh/coros-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/nunenuh/coros-rs/actions/workflows/ci.yml)
[![MSRV](https://img.shields.io/badge/MSRV-1.88-blue)](Cargo.toml)
[![License: MIT](https://img.shields.io/crates/l/coros.svg)](LICENSE)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/nunenuh/coros-rs/badge)](https://scorecard.dev/viewer/?uri=github.com/nunenuh/coros-rs)

**Read your own COROS data from Rust: activities and FIT files, sleep, HRV, training load, workouts and plans.**
An async client for the COROS Training Hub web API, with typed replies and a stable 1.x API.

> **Unofficial.** Not affiliated with, endorsed by, or supported by COROS. It uses the same
> undocumented endpoints as the Training Hub website, and COROS can change them at any time.

## Install

```sh
cargo add coros
cargo add tokio --features macros,rt-multi-thread   # the client is async
```

Needs Rust 1.88 or newer.

## Quick start

Log in, list your latest activities and save one as a FIT file:

```rust,no_run
use coros::{ActivityQuery, Coros, FileType};

#[tokio::main]
async fn main() -> coros::Result<()> {
    let coros = Coros::builder()
        .remember_me(true) // lets the session refresh itself
        .login("me@example.com", "your-password")
        .await?;

    let page = coros.activities_page(&ActivityQuery::default(), 1).await?;
    for a in page.items.iter().take(5) {
        println!("{}  {:?}  {:?}", a.label_id, a.sport, a.name);
    }

    if let Some(a) = page.items.first() {
        coros.download_to(&a.label_id, a.sport, FileType::Fit, "latest.fit").await?;
    }

    if let Some(session) = coros.session() {
        session.save("session.json")?; // private file; load it next time instead of logging in
    }
    Ok(())
}
```

**Log in once and keep the session.** Every login ends your previous web session, so a program
that logs in on every run keeps logging you out of the Training Hub in your browser. Save the
session as above and load it with `Session::load` next time ([how](docs/guide.md)).

## What you can do

| Area | Examples |
|---|---|
| **Activities** | list and filter, detail with laps, per-second streams (time, distance, GPS, heart rate), download FIT/GPX/TCX/KML/CSV, upload a FIT file, rename, delete |
| **Health** | dashboard (HRV, resting HR, LTHR), daily metrics, training load, sleep stages, personal records |
| **Training** | workout library, create workouts from a draft (run, bike, strength), copy, rename, schedule on the calendar, training plans, estimate a workout's load |
| **Profile** | heart-rate, pace and power zones, thresholds, edit profile fields |
| **Account** | session save and refresh, notifications |

Every method, with what it reads or writes and whether it has run on a real account:
**[docs/api.md](docs/api.md)**.

More short examples:

```rust,no_run
# use coros::Coros;
# async fn run(coros: Coros) -> coros::Result<()> {
use chrono::{Duration, Utc};

let today = Utc::now().date_naive();

// Last two weeks of sleep (needs the account password; uses the phone-app API)
for night in coros.sleep(today - Duration::days(14), today).await? {
    println!("{}  {:?} min asleep", night.date, night.total_minutes);
}

// Today's recovery numbers
let d = coros.dashboard().await?;
println!("resting HR {:?}  LTHR {:?}", d.resting_hr_bpm, d.lthr_bpm);

// Your workout library and what is on the calendar
let workouts = coros.workouts().await?;
let planned = coros.schedule(today, today + Duration::days(7)).await?;
println!("{} workouts, {} items this week", workouts.len(), planned.len());
# Ok(()) }
```

## Before you rely on it

- **The Rust API is stable.** 1.x adds and does not break ([stability policy](docs/stability.md)).
  COROS's web API is not: if COROS changes an endpoint, a method returns an `Error` until a 1.x
  release adapts. That is a fix, not a semver break.
- **Tested against a fake server, and run on a real US account.** No automated test calls COROS.
  The examples in `examples/` were run on a real account, and every write created a throwaway
  object and deleted it ([record](docs/real-account.md)). The table in [docs/api.md](docs/api.md)
  marks each method as confirmed or not.
- **Writes change your real account.** Read the method's documentation first.
- **Not confirmed on a real account yet:** two-factor login
  ([v1.0.0 step 14/21: Two-factor and other login methods](https://github.com/nunenuh/coros-rs/issues/91)),
  the EU and CN regions
  ([v1.1.0: EU and CN regions](https://github.com/nunenuh/coros-rs/issues/96)) and the phone-app
  API beyond sleep ([v1.1.0: Phone-app API inventory](https://github.com/nunenuh/coros-rs/issues/97)).
- **Not supported:** strength load, bike power or speed targets, swim workouts.

## Try it on your own account (read-only)

Put `COROS_EMAIL`, `COROS_PASSWORD` and optionally `COROS_REGION` (`us`, `eu`, `cn`) in a `.env`
file (gitignored). Put the password in single quotes: unquoted, a `$` in it is read as a variable and
login fails with `bad credentials (1030)`.

```sh
COROS_EMAIL=me@example.com
COROS_PASSWORD='your-password'
```

Then run:

```sh
cargo run --example probe
```

It logs in, calls a few read endpoints and prints only status, counts and key names, never your values.

## Documentation

[Guide](docs/guide.md) · [API coverage](docs/api.md) · [Stability](docs/stability.md) ·
[FAQ](docs/faq.md) · [Architecture](docs/architecture.md) · [Real-account record](docs/real-account.md) ·
[Releasing](docs/releasing.md) · [all docs](docs/README.md) · [docs.rs](https://docs.rs/coros) ·
[Changelog](CHANGELOG.md)

## How this is checked

Only checks that exist and run are listed.

| Check | What it does |
|---|---|
| Tests on three systems | Every method is tested for its verb, path, query, body, error and empty answer against a fake server, on Ubuntu, macOS and Windows, with and without all features |
| A real account | The examples were run against a real US account; what ran and what it touched is in [docs/real-account.md](docs/real-account.md) |
| Coverage | `cargo llvm-cov`: 95.4% of lines on 2026-12-12; CI fails below 90% |
| Lints | `cargo fmt`, clippy `pedantic` with warnings as errors, `rustdoc` warnings as errors, `unsafe_code = "forbid"`, `missing_docs` |
| Dependencies | `cargo deny`, `cargo machete`, Dependabot. One advisory is accepted by ID with a review date (chrono, see [stability](docs/stability.md)) |
| API compatibility | `cargo semver-checks` against the latest crates.io release on every change |
| Rust version and packaging | Builds on 1.88 with the committed and a freshly resolved lockfile; `cargo package --locked`; a weekly run |
| Code scanning | CodeQL for Rust on push, pull request and weekly |
| OpenSSF Scorecard | Run weekly and on every push to `main`: **6.8 of 10 on 2026-12-11** ([live result](https://scorecard.dev/viewer/?uri=github.com/nunenuh/coros-rs)) |
| Releases | Built by CI from a signed tag, published with trusted publishing, attested, with an SBOM ([how to verify](docs/releasing.md)) |

## Contributing and security

[CONTRIBUTING.md](CONTRIBUTING.md) · [SECURITY.md](SECURITY.md) (private reporting) ·
[SUPPORT.md](SUPPORT.md) · [Code of conduct](CODE_OF_CONDUCT.md)

## License

MIT, see [LICENSE](LICENSE). Experimental two-factor login lives behind the `experimental` feature
and has never run against a real account.
