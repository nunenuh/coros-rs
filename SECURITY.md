# Security policy

## Reporting a vulnerability

Please **do not open a public issue** for a security problem.

Use GitHub's private reporting: on the repository open **Security**, then **Report a vulnerability**
([direct link](https://github.com/nunenuh/coros-rs/security/advisories/new)). Say what you found, what
it needs to be exploited and which version of the crate it affects. If you can, include a small
program that shows it, using made-up values and never a real account.

I aim to answer within a week. A fix is made in private, released as a patch version and announced
in the CHANGELOG.

## What counts

- Anything that leaks a COROS credential, access token or refresh cookie (logs, `Debug` output, the
  saved session file, error messages).
- A request sent to a host other than the configured COROS region.
- Unsafe handling of server replies (unbounded reads, panics on hostile input).

The crate talks to undocumented COROS endpoints; a change on COROS's side is not a vulnerability here.
