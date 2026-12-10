# Endpoints

Status: `research` = from other clients only; `probed` = confirmed on a real account.

| Endpoint | Status |
|---|---|
| envelope `{result, message, data}`; 0000/1000 ok, 1019 token, 1030 credentials | research |
| `POST /account/login` with `p1`/`p2` (bcrypt of the MD5 hex, default) | research: one source read the production bundle (CorosLink `docs/coros-login-protocol.md`, 2026-09-04); shape-checked 2026-12-11 with an invalid account (1030), never logged in |
| `POST /account/login` with `pwd` (MD5, opt-in) | research; shape-checked the same way (1030), never logged in |
| `GET /account/query` (profile) | research |
| sport codes 100-104,200,201,300,301,402,10000 | research |
| `GET /activity/query` | research |
| `POST /activity/detail/query` (query params labelId, sportType, userId; GET vs POST unconfirmed) | research |
| `POST /activity/detail/download` then GET fileUrl (no token) | research |
| `GET /dashboard/query` (field locations are guesses) | research |
| `GET /analyse/dayDetail/query` (168-day chunk size is a safe guess) | research |
| `GET /analyse/query` (field locations are guesses) | research |
| `POST /training/program/query`, `/training/program/detail` | research |
| `POST /training/plan/query`, `/training/plan/detail` (few sources; lower confidence) | research |
| `GET /training/schedule/query`, `POST /training/exercise/query` | research |
| `POST /training/program/calculate`, `add`, `update`, `delete` (WRITE; step-type codes guessed) | research, untested on a real account |
| `POST /training/schedule/update` (WRITE; status 3 = remove) | research, untested on a real account |
| `POST /activity/fit/import` (WRITE; multipart; likely incomplete: the reference client stages a zip through object storage, so this direct upload may not be accepted) | research, untested on a real account |
| `POST /activity/delete` (WRITE; permanent; labelId in query is a guess) | research, untested on a real account |
| `POST /training/plan/add`, `/training/plan/delete` (WRITE; lowest confidence) | research, untested on a real account |
| `POST /account/captcha`, `POST /account/2fa/login/verify` (experimental; one source, never run on a real account) | research |
