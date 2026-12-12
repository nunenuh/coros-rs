# Stability

## What semver covers (1.x)

The public Rust API of the default features: `Coros`, `CorosBuilder`, `Session`, `Region`, `Error`,
`SportType` and every method and type in the [API coverage table](api.md). A 1.x release adds, and does not break.
Output types and enums that can grow are `#[non_exhaustive]`; types you build yourself (drafts,
queries, edits) are plain structs, so adding a field to one of them waits for 2.0. `cargo
semver-checks` runs in CI against the latest crates.io release.

## What it does not cover

- **Error message text.** Match on `Error::Api`'s `code`. The `message` is for people and may change.
- **COROS.** The web API is undocumented. COROS can change a path, a field or a unit without
  notice. A method then returns an `Error` (or empty fields) and a 1.x release adapts. That is a
  fix, not a semver break.
- **The `experimental` feature** (two-factor login) and `#[doc(hidden)]` items (`Http`, `get_json`).
- **Methods marked unconfirmed** in [api.md](api.md). They may change when first run on real data.
- **Not in 1.0:** two-factor and other logins, EU and CN regions, the phone-app API (open issues).

## Minimum Rust version

1.88 (`rust-version` in `Cargo.toml`). It is raised only in a minor release and the CHANGELOG says
so. CI builds on 1.88 with the committed `Cargo.lock` and with a freshly resolved one.

## Types from other crates

`serde_json::Value` appears in the `raw` fields of output types, and dates are `chrono::NaiveDate`.
A new major version of either is a breaking change here and waits for 2.0.

`chrono` is wound down: RustSec lists it as unmaintained (RUSTSEC-2026-0543). It still works, and
`cargo deny` accepts that one advisory by ID with a review date (2027-06-01 in `deny.toml`). Moving
to another date library would change `NaiveDate` in the public API, so it is a 2.0 change.
