# coros-rs

> **Unofficial.** Not affiliated with, endorsed by, or supported by COROS.
> It talks to undocumented endpoints that COROS can change at any time.

A Rust client for COROS Training Hub (login, activities, FIT download, health and training data).

## Status

Scaffold only. Endpoints are being researched; each one is checked against a real account
(reads only) before code, and every request is pinned by tests against a fake server.
No test calls the real COROS.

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
