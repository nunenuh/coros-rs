# Changelog

## Unreleased
- Fixed: `workouts()` and `plans()` never finished on an account with 100 or more of them. COROS ignores the `pageNumber` and `size` the crate sent; it now pages with `startNo` and `limitSize`, and returns each entry once (#150).

## v1.0.3
**API errors name the failed call.** No change to the public API.
- An `Error::Api` reported by COROS now ends its `message` with the endpoint path, for example `Service exceptions (/activity/detail/query)`, so a log line says which call failed. Match on `code`, not on the message text (#145).
- README rewritten as a front door: pitch, install, a quick start, what you can do, then what to know before relying on it. The full method table moved, unchanged, to `docs/api.md`. No change to the code or the API.
- README and the `probe` example say to single-quote a `.env` password that contains `$`; the probe repeats the hint on bad credentials (#146).

## v1.0.2
**No change to the code or the public API.** First release built and published by the release workflow: the crate is published through crates.io trusted publishing (no stored token), the build is attested, an SBOM and the `.crate` are attached to the GitHub release, and the tag is signed. Verify it with `gh attestation verify` and `git verify-tag` as written in `docs/releasing.md`.

## v1.0.1
**No change to the public API** (`cargo semver-checks` passes against 1.0.0). This release is about trust: lints, checks, docs and release process.

What changed for users: `unsafe` is forbidden and clippy `pedantic` is on; the README has badges, a first program that is compiled by the tests and a "How this is checked" table with the OpenSSF Scorecard result (6.8 of 10); the docs.rs front page is the guide; `docs/` has a guide, stability policy, FAQ, architecture and the real-account record; `Debug` of `Session` and `CorosBuilder` shows that fields are hidden. For contributors: CI runs tests on three systems, `cargo deny`, `cargo machete`, coverage (95.4%), `cargo semver-checks`, CodeQL and a weekly schedule; actions are pinned by commit SHA; `main` is protected; security policy, contributing guide and issue forms exist; a tag-driven release workflow exists (publishing through it waits for the owner's crates.io trusted-publisher setting, so this release was published by hand).

Details:
- README: a "How this is checked" table (only checks that run), the first OpenSSF Scorecard result (6.8 of 10) with the reason for each low check, and a plain list of what is not checked.
- An OpenSSF Scorecard workflow runs weekly and on every push to `main`.
- Docs: `docs/guide.md` (also the docs.rs front page, compiled by `cargo test --doc`), `stability.md`, `faq.md`, `architecture.md`, `real-account.md` and an index.
- `Cargo.toml` now forbids `unsafe_code`, warns on `missing_docs` and enables clippy `pedantic`; every allowed lint has its reason written beside it. `Debug` output of `Session` and `CorosBuilder` now ends with `..` to show hidden fields. No change to the API (semver-checks passes).
- README: badges, a first program (compiled by `cargo test --doc`, so it cannot rot) and a list of what is not confirmed yet, each linked to its issue. The docs.rs front page now starts with a summary, install line and the unofficial notice. No change to the API.
- A `release` workflow builds from a version tag, checks the tag against `Cargo.toml`, writes an SBOM, attests the build and publishes with trusted publishing; `docs/releasing.md` says how to verify a release. Needs the owner's crates.io trusted-publisher setting before the first tagged run.
- CI: doc, tests on three systems, minimum-Rust build with a freshly resolved lockfile, `cargo deny`, `cargo machete`, `cargo package`, coverage (floor 90%, measured 95%) and `cargo semver-checks` against the latest release; a weekly run; actions pinned by commit; Dependabot for cargo and Actions; CodeQL. `deny.toml` accepts the chrono advisory by ID (chrono dates are in the public API; review by 2027-06-01).
- Community files: `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SUPPORT.md`, `CODEOWNERS`, issue forms and a pull request template. No change to the code or the API.

## v1.0.0
**What is stable.** The public Rust API of the default features: `Coros`, `CorosBuilder`, `Session`, `Region`, `Error`, and every method and type listed in the README. Output types and enums that can grow are `#[non_exhaustive]`; types you build yourself (drafts, queries, edits) are plain structs. Under semver, 1.x adds but does not break. The `experimental` feature (two-factor login) and the `#[doc(hidden)]` items (`get_json`, `Http`) carry no such promise.

**What is not stable.** COROS's web API is undocumented and unofficial. COROS can change a path, a field or a unit without notice. When that happens a method returns an `Error` (or fields come back empty) and a 1.x release will adapt; that is a fix, not a semver break. Methods marked unconfirmed in the README have not run against real data.

**Not in 1.0.0:** two-factor and other logins (issue 91), EU and CN regions (issue 96), the phone-app API (issue 97). Each needs an account or file only the owner has and stays open.

Changes since 0.9.0:
- Step 03: `activity_streams` (`POST /activity/detail/frequency/query`, optional centisecond window), `activity_window` (`GET /activity/detail/filter`, seconds) and `ActivityDetail::points()`. Units proven on a real account: timestamp centiseconds, distance centimetres to metres, GPS degrees x 1e7, heart 0 means none.
- Step 04: `rename_activity` and `update_activity(&ActivityEdit)` (`POST /activity/update`: name as `{type:1, labelId, name}`, feeling and note as `{labelId, feelType, sportNote}`). Confirmed on a synthetic uploaded activity that was then deleted.
- Step 05: `create_export_task(ExportFileType, email)` (`POST /activity/createExportTask`, body `{fileType: 4 fit / 3 tcx, email}`); COROS e-mails the archive link. Confirmed once to the account's own address. The web app treats `30013` as sent.
- Step 06: `import_jobs(size)` and `delete_import(id)` (`POST /activity/fit/getImportSportList` `{size}`, `POST /activity/fit/deleteSportImport` `{importId}`). Confirmed on a real account: the three failed jobs left by earlier upload tests were removed.
- Step 07: `dashboard_detail()` (`GET /dashboard/detail/query`: per-day indices, summary, recent activities, raw reply) and `cycle_records()` (`GET /dashboard/queryCycleRecord`). Both take no parameters in the web app. Confirmed read-only on a real account.
- Step 08: `sync_plan(id)` (`POST /training/plan/sync`, query `planId`) and `plan_sync_status(task)` (`GET /training/plan/syncstatus`, query `taskId`). The web app uses them to update a plan that is already running on the calendar; they do not push to a watch. Confirmed on a throwaway plan only.
- Step 09: `copy_plan(id, name)` (`POST /training/plan/copy`, query `id` and `region`, body the plan as read) and `update_plan(id, &PlanEdit)` (`POST /training/plan/update`, body the plan as read with the change). Confirmed on throwaway plans that were deleted.
- Step 10: `copy_workout(id, name)` (`POST /training/program/copy`, query `id` and `region`, body the program as read) and `estimate_workout(id, day)` (`POST /training/program/estimate`, body `{entity, program}`). Confirmed on a real account; the copy was deleted.
- Step 11: `schedule_summary`, `copy_week`, `delete_week`, `start_plan`, `quit_plan` and `running_plans` (`GET /training/schedule/querysum`, `POST` `copyWeek`, `deleteWeek`, `executeSubPlan`, `quitSubPlan`, and `POST /training/plan/query` with `statusList [1]`). Confirmed on a real account in empty future weeks; everything was undone.
- Step 12: `add_exercise`, `update_exercise` and `delete_exercise` (`POST /training/exercise/add`, `update`, `delete`). Confirmed on a real account with a throwaway exercise that was deleted.
- Step 13: `CorosBuilder::remember_me`, `Coros::refresh`, `Coros::logout`, `Session::can_refresh`. A login with `rmbm` makes COROS set refresh cookies, which the session keeps (and `Session::save` writes, mode 0600); `POST /account/refresh` with only those cookies returns a new token and rotates the cookies. A 1019 now tries a refresh before a new login. Confirmed on a real account. A session file written before this change still loads; one written after it may carry `refresh_cookies`.
- Step 15: `unread_count`, `messages(&MessageQuery)`, `mark_read`, `mark_all_read`, `delete_messages`, `delete_all_messages` (`GET /genericmessage/countAll`, `POST` `querybygroup`, `setread`, `delete`). Request bodies come from the web bundle. Checked on a real account that has no messages: counts and the list read fine (empty); a made-up id was accepted by mark read and delete. The message fields are therefore unconfirmed.
- Step 16: no code. `/share/query` and `/share/user/query` are the fishing-competition share pages (`/team/competition/fish/...`, opened with a public id and key); there is no activity share endpoint in the web app. Marked not applicable in the inventory.
- Step 17: no code. Searching the whole web bundle, `/user/query` and `/user/save` appear only under `/team/competition/fish` (fishing participants) and as `/team/user/save` (team members). No personal `/user/*` endpoint is called, so nothing to support. `/user/delete` stays out of scope.
- Step 18: `create_workout` and `update_workout` now take bike (`RoadBike`, `IndoorBike`, program sport 2) and `Strength` (sport 4) drafts. Bike steps use the bike catalogue entries. A strength `Interval` step is a catalogue lift: `StepEnd::Reps`, `exercise_id`, `sets`, `rest_secs`; the lift is copied from `GET /training/exercise/query`. **Breaking**: `DraftStep` has three new fields (`exercise_id`, `sets`, `rest_secs`) and `StepEnd` a new variant `Reps`. Confirmed on a real US account with throwaway workouts that were deleted. Load (weight), bike power/speed targets and swim are not supported.

## v0.9.0 - 2026-12-11
- `create_workout` and `update_workout` from a `WorkoutDraft` now work and are confirmed on a real US account (create, read back, update, delete). The old body was rejected (1001) because it used the activity sport code and no catalogue exercises. Steps are now built from COROS's catalogue exercises: time end in seconds, distance end in metres (sent as centimetres), heart-rate range in bpm (sent as bpm x 1000), no automatic rest between steps. `update_workout` now reads the saved program and replaces only its name and steps.
- Breaking: drafts are accepted for `SportType::Run` only (other sports return `InvalidInput`); a step may last at most 24 hours or 1000 km.
- New `examples/draft_check` runs the cycle and cleans up (needs `COROS_ALLOW_WRITES=1`).

## v0.8.0 - 2026-12-11
- `Coros::sleep(from, to)` returns sleep stages per night (`SleepNight`) from the phone-app API (`api.coros.com`, `apieu.coros.com`, `apicn.coros.com`), with its own login (AES-encrypted account and MD5 password, as the phone app sends). Needs the account and password on the client. Confirmed on a real US account; EU and CN hosts follow the same pattern but are untested. Request shape credit: the open-source `coros-mcp` project. Adds `aes` and `cbc`.

## v0.7.0 - 2026-12-11
- `upload_fit` and `upload_fit_file` now run the real flow (STS credentials, zip, AWS SigV4 S3 PUT, `POST /activity/fit/import`) and are confirmed on a real US account; a real `delete_activity` is confirmed too. Adds `sha2`, `hmac` and `base64`. EU and CN are refused until their STS host is known.
- Hardening: date ranges near the last representable date no longer panic; `upload_fit_file` checks the file size before reading it.
- Hardening: `Session::save` uses a unique temp file and never overwrites an existing one; file URLs on private, link-local or IPv6 loopback addresses are refused.

## v0.6.0 - 2026-12-11
- Breaking: `delete_activity(label_id, sport)` now takes the sport and uses `GET /activity/delete` (the POST form failed on a real account; the GET form is accepted for an id that does not exist, a real delete was never run).
- `create_plan` builds the real library-plan body from copies of saved workouts; `create_plan` and `delete_plan` confirmed on a real account and cleaned up.

## v0.5.0 - 2026-12-11
First release. Read methods were checked once on a real US-region account; workout and calendar writes were run on throwaway objects and cleaned up. Not confirmed on a real account: upload, delete_activity, plan writes, two-factor, create_workout/update_workout from a draft. See the README table.
- Writes confirmed on a real account and cleaned up: new `duplicate_workout` and `rename_workout`; `schedule_workout` now follows the real flow (next `idInPlan`, full program, version object) and `unschedule` sends the real version object. `create_workout` and `update_workout` (from a draft) were rejected by COROS (1001) and are marked unconfirmed. `examples/write_check` runs the whole write cycle and cleans up (needs `COROS_ALLOW_WRITES=1`).
- Real-account check: MD5 login is also accepted on the US region; a 200-day metrics range works.
- `workout` and `plan` are GET with a query `id` (confirmed on a real account; the POST guess returned error 1001). File downloads confirmed.
- First real-account read check (US region, 2026-12-11): bcrypt login works. Fixes: gzip replies are decoded (activity detail), `exercises()` is a GET with no sport argument, dashboard HRV is read from `summaryInfo`, `analyse` takes the newest `t7dayList` entry, activity detail summary needs no `labelId` and laps are flattened from `lapItemList`.
- Example `typed_check` prints only counts of filled fields, never values.
- Hardening: API replies are capped at `MAX_API_BYTES` (16 MB) and file downloads at `MAX_DOWNLOAD_BYTES` (512 MB); `Error::TooLarge`.
- Hardening: ids passed to workout, plan and schedule calls must be letters, digits, `-` or `_`.
- Hardening: redirects are never followed; `build()` rejects a custom region that is not https (or localhost http).
- Docs: README status table; every method is research only.

- `experimental` feature: two-factor login (`begin_login`, `PendingLogin::send_code`, `verify`).
- Login now sends bcrypt `p1`/`p2` by default (what the production web client sends); `LoginMethod::Md5` is opt-in; no automatic fallback. A two-factor reply is `Error::TwoFactorRequired`.
- Fix: `CorosBuilder` Debug no longer prints the password.
- `create_plan` and `delete_plan` (writes; fake server only).
- `delete_activity` (permanent; single id only).
- `upload_fit` and `upload_fit_file` (write; FIT header and 25 MB checks).
- `schedule_workout` and `unschedule` (writes; fake server only).
- `create_workout`, `update_workout`, `delete_workout` (writes; tested on a fake server only).
- `Coros::schedule` and `exercises` (reads only; ids kept for later edits).
- `Coros::plans` and `plan` (reads only; shapes unconfirmed).
- `Coros::workouts` and `workout` (reads only; shapes unconfirmed).
- `Coros::analyse` (VO2max, LTHR, stamina, load ratio; shapes unconfirmed).
- `Coros::daily_metrics` (ranges over 168 days are split).
- `Coros::dashboard` (HRV, RHR, LTHR, race predictions; shapes unconfirmed).
- `Coros::export_url`, `download`, `download_to` and `FileType`.
- `Coros::activity` (detail with laps and raw reply).
- `Coros::activities` and `activities_page` with filters and paging; `ActivitySummary`.
- `SportType` table (codes from research, unconfirmed).
- `Coros::profile()` and `examples/probe.rs` (read-only).
- `Coros::builder()` (region, timeout, user agent, session, credentials, login).
- `Session::save`/`load` (0600, atomic); `Coros` re-logs in once on 1019.
- `Http::login` (MD5), `Session` with redacted Debug, `post_json`.
- `Region` (Us, Eu, Cn, Custom) with `FromStr`.
- HTTP client and COROS response envelope check: `Error` with `Api`, `TokenInvalid` (1019), `BadCredentials` (1030), `Status`, `Decode`.
