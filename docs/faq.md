# FAQ

**Is this official?** No. It is not affiliated with COROS. It uses the endpoints the Training Hub
web app uses, which COROS can change at any time.

**Why does my browser session end when my program runs?** Every COROS login ends the previous web
session. Log in once and reuse the saved session (see the guide).

**Does it work in the EU or China?** The regions exist in the code but have only been checked with
a US account.

**Can it push a plan to my watch?** No. `sync_plan` re-applies a library plan that is already
running on your calendar; it does not talk to a watch.

**Where does sleep data come from?** The phone-app API, which has its own login with your
account's e-mail and password. The web API does not expose sleep.

**Why is there no two-factor login in the stable API?** It has not been run against a real
account with two-factor on. It is behind the `experimental` feature.

**Is it safe to run the write methods?** They change your real account. Run them first on a
throwaway object you create and delete, as the examples do.

**Where are my credentials stored?** Nowhere, unless you save a `Session`; that file holds a token
(written with mode 0600). `Debug` output hides tokens and passwords.
