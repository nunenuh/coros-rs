## Guide

### Log in once, then reuse the session

Every login ends the previous web session for that account, so a program that logs in on every run
logs you out of the Training Hub in your browser. Log in once with `remember_me(true)`, save the
session, and load it next time.

```rust,no_run
use coros::{Coros, Session};

# async fn run() -> coros::Result<()> {
let path = "session.json";
let coros = match Session::load(path) {
    Ok(session) => Coros::builder().session(session).build()?,
    Err(_) => Coros::builder().remember_me(true).login("me@example.com", "secret").await?,
};
if let Some(session) = coros.session() {
    session.save(path)?; // written with mode 0600; it holds a token
}
# Ok(()) }
```

`remember_me` makes COROS set refresh cookies, which the session keeps. When a call answers
"token invalid" (1019), the client refreshes the token with them, and only if that fails logs in
again (when it holds your credentials). `Coros::refresh()` and `Coros::logout()` do the same by hand.
Keep the session file private: it is as good as a password until it expires.

### Regions

`Region::Us` is the default and the only region checked on a real account. `Region::Eu`, `Region::Cn`
and `Region::Custom(url)` exist; EU and CN have never run against a real account.

### Reads and writes

Reads (`profile`, `activities`, `dashboard`, `sleep`, `workouts`, `plans`, ...) change nothing.
A write changes the real account. The [API coverage table](api.md) marks which writes ran on a real account. Before
you run a write on your own account, read the method's documentation, and follow the rule this crate
follows in its own checks: **a write touches only an object you just created, and you delete it
again** (a throwaway workout, plan or exercise).

### Errors

Every call returns `coros::Result<T>`. `Error::TokenInvalid` means the session expired,
`Error::BadCredentials` a wrong e-mail or password, `Error::TwoFactorRequired` that the account has
two-factor login on (see the `experimental` feature), `Error::Api { code, message }` any other
refusal from COROS, `Error::Decode` a reply the crate could not read and `Error::InvalidInput` an
argument it refused before sending anything. COROS answers HTTP 200 even on failure; the crate reads
the `result` field.

### Reply shapes

COROS sends units that are not obvious (centimetres, centiseconds, degrees times 10^7). The typed
structs convert what was confirmed, and keep the original reply in a `raw` field so nothing is lost.
Output types are `#[non_exhaustive]` and may gain fields in a minor release.

### Testing your own code

No test in this crate calls COROS. Point the client at a fake server instead:
`Region::Custom(url)` takes any base URL, so a `wiremock` server works. The tests in `tests/` show
a request and reply for every method.
