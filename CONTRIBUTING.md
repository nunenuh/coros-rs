# Contributing

Thanks for helping. A few rules keep the crate trustworthy.

- **Tests come first.** Every method is pinned by a test against a fake server (`wiremock`) for its
  verb, path, query, body, error and empty answer. **No test calls the real COROS.**
- **Real-account checks are separate.** The programs in `examples/` talk to a real account, run by the
  owner by hand. A write there touches only objects the run created and removes them again. Never put
  a real e-mail, password, token or activity in a test, fixture, issue or pull request.
- **Before you open a pull request** run, with no warnings allowed:
  `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo clippy --all-targets --all-features -- -D warnings`,
  `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`, `cargo test` and `cargo test --all-features`.
- **Say what you confirmed.** [docs/api.md](docs/api.md) says, for each method, whether it ran on a real account.
  If you add a method, add its row and say what was and was not confirmed.
- **Semver.** The public API is stable from 1.0. Output types are `#[non_exhaustive]`; a breaking
  change waits for 2.0.
- Commit messages: `type: short description` (feat, fix, docs, ci, chore, refactor, test).
