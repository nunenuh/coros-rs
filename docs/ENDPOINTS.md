# Endpoints

Status: `research` = from other clients only; `probed` = confirmed on a real account.

| Endpoint | Status |
|---|---|
| envelope `{result, message, data}`; 0000/1000 ok, 1019 token, 1030 credentials | research |
| `POST /account/login` (MD5) | research |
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
| `POST /activity/fit/import` (WRITE; multipart; direct vs staged flow unconfirmed) | research, untested on a real account |
| `POST /activity/delete` (WRITE; permanent; labelId in query is a guess) | research, untested on a real account |
| `POST /training/plan/add`, `/training/plan/delete` (WRITE; lowest confidence) | research, untested on a real account |
