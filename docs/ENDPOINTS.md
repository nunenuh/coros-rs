# Endpoints

Status: `research` = from other clients only; `probed` = confirmed on a real account.

| Endpoint | Status |
|---|---|
| envelope `{result, message, data}`; 0000/1000 ok, 1019 token, 1030 credentials | research |
| `POST /account/login` with `p1`/`p2` (bcrypt of the MD5 hex, default) | **probed 2026-12-11: logs in on the US region**. Earlier note: one source read the production bundle (CorosLink `docs/coros-login-protocol.md`, 2026-09-04); shape-checked 2026-12-11 with an invalid account (1030), never logged in |
| `POST /account/login` with `pwd` (MD5, opt-in) | **probed 2026-12-11: also logs in on the US region**, so both methods are accepted there; keep bcrypt as the default. Earlier note: shape-checked the same way (1030), never logged in |
| `POST /account/login` with `rmbm: 1` ("remember me") | confirmed (US): the reply sets cookies `acct_uid_1` and `acct_ext_1` (HttpOnly, Secure, with a Max-Age). Without `rmbm` the same cookies come back empty. **Every login ends the previous web session**: a token from an earlier login answers 1019 as soon as a new login happens, and its refresh cookies stop working (5012) |
| `POST /account/refresh` (no body, no token header; `Cookie: acct_uid_1=...; acct_ext_1=...`) | confirmed (US): `data.accessToken` is a **new** token and the cookies rotate (use the new ones next time); the replaced token stops working. With a token header added it answers 5012; with stale cookies 5012; after logout 1019 |
| `POST /account/logout` (no body, token and `yfheader` headers) | confirmed (US): `0000`; the token then answers 1019 and refresh answers 1019. A logout with an already invalid token answers 1019 |
| `GET /account/query` (profile) | probed 2026-12-11, read only, US region |
| sport codes 100-104,200,201,300,301,402,10000 | research |
| `GET /activity/query` | probed 2026-12-11, read only, US region |
| `POST /activity/detail/query` (query params labelId, sportType) | probed 2026-12-11, read only, US region; reply is gzip-compressed; GET and a JSON body both return error 1001; `lapList` is groups with `lapItemList`; `summary` has no `labelId` |
| `POST /activity/detail/frequency/query` (query params labelId, sportType, screenW, screenH, level empty, optional startTimestamp/endTimestamp in centiseconds; empty body) | confirmed (US): `{frequencyList, level}`; points `{timestamp (cs), distance (cm), gpsLat, gpsLon (degrees x 1e7), heart, heartLevel, level}`; a 2000-sample window returns 2001 points. The detail reply already holds the same `frequencyList` |
| `GET /activity/detail/filter` (query labelId, sportType, startTimestamp, endTimestamp in seconds) | confirmed (US): `lapInfo` with `elevGain`, `totalDescent`, `np`, `pitchIndex`, `routeIndex`, `sportStage`, `stageIndex` |
| `POST /activity/update` (WRITE, JSON) | confirmed (US) on a synthetic activity: `{type:1, labelId, name}` renames; `{labelId, feelType, sportNote}` sets the feeling (a number, 3 read back as 3) and the training note; reply `{result:"0000"}`. Read back from `summary.name` and `sportFeelInfo.{feelType, sportNote}` of the detail reply. The web app sends no sport code |
| `POST /activity/createExportTask` (WRITE, JSON `{fileType, email}`; 4 = fit, 3 = tcx) | confirmed (US): accepted for the account's own address; COROS e-mails a download link, no result endpoint exists in the web app. The web app reads `result` `30013` as sent (reply `data.email`), `30014` as a warning (shows the message), `30015` as a second notice; the last two were not triggered |
| `POST /activity/fit/getImportSportList` (JSON `{size}`) | confirmed (US): list of jobs `{id, idString, md5, originalFilename, status (2 done, -1 failed), size, finishSize, createTime, ...}`; ids are 18 digits, keep as text. For a failed job `size` is -1 |
| `GET /genericmessage/countAll` | confirmed (US): `{count, messageCount, npsMessageCount, teamMessageCount}` |
| `POST /genericmessage/querybygroup` (JSON `{readStatus, startNo, size, typeList}`) | body from the web bundle (`readStatus` is `""` for both, `0` unread, `1` read; `typeList` 1 to 5); accepted, reply was an empty list because the account has no messages. Item fields (`groupId`, `type`, `readStatus`, `contentText`) come from the bundle only |
| `POST /genericmessage/setread` (JSON `{groupIds}` or `{forAll:1}`) | body from the bundle; accepted for a made-up id, reply data null |
| `POST /genericmessage/delete` (JSON `{forAll:0, groupIds}` or `{forAll:1}`) | body from the bundle; accepted for a made-up id, reply data null |
| `POST /activity/fit/deleteSportImport` (WRITE, JSON `{importId}`) | confirmed (US): removed 3 failed jobs, reply `0000`; the queue went from 5 to 2 |
| `POST /activity/detail/download` then GET fileUrl (no token) | probed 2026-12-11, read only: FIT and GPX bytes downloaded (starting with the expected FIT header and `<?xml`) |
| `GET /dashboard/query` | probed 2026-12-11, read only, US region; HRV, rhr and lthr live under `summaryInfo`; no race predictions in this reply |
| `GET /dashboard/detail/query` | confirmed (US), no parameters in the web app: `detailList` (7 days: `happenDay`, `ati`, `cti`, `tib`, `tiredRate`, `trainingLoad`, `t7d`, `t28d`, `vo2max`, `staminaLevel`, `lthr`, `ltsp`, `distance`, `duration`, targets), `summaryInfo` (`ati`, `cti`, `tiredRate`, `tiredRateNew`, `trainingLoadRatio`, state codes, `recomendTlInDays`), `sportDataList` (7 activities: `labelId`, `sportType`, `mode`, `distance`, `duration`, `avgHeartRate`, `trainingLoad`, `totalElevation`, ...), `currentWeekRecord` and `record` (distance, duration and load with daily `detailList`), `targetList` |
| `GET /dashboard/queryCycleRecord` | confirmed (US), no parameters: `allRecordList` = 4 cycles (`type` 1 to 4) each with `recordList` of `{type, record, sportType, mode, subMode, labelId, happenDay, labelIndex}`. Record `type` 101 = 22380 equals the longest run's distance in metres; 13 and 102 are not mapped |
| `POST /training/plan/sync` (WRITE, query `planId`, no body) | confirmed (US) on a throwaway plan: reply `data` is an 18-digit task id. In the web app it runs when a plan already on the calendar is dragged there again ("update plan"); the team form adds `teamId`, `teamGroupId`, `userId`. Effect on a running plan not tried |
| `GET /training/plan/syncstatus` (query `taskId`) | confirmed (US): `data` is a state code; `2` = done (the web app polls every second until 2; the team code stops at anything but 1). A throwaway plan's task was `2` at once; an unknown task id returned no usable code |
| `POST /training/plan/copy` (WRITE, query `id` and `region`; JSON body = the plan from `GET /training/plan/detail?supportRestExercise=1&id&region`, `firstDayInWeek` removed from each `weekStages` entry) | confirmed (US): copied one of my own plans; reply `data` is the new 18-digit id. The web app uses it to copy a shared plan into the library |
| `POST /training/plan/update` (WRITE, JSON body = the plan as read, with `name`, `overview`, `entities`, `programs`, `weekStages`, `maxIdInPlan`, `totalDay`, `unit`, `minWeeks`, `maxWeeks`, `pbVersion`, `versionObjects`) | confirmed (US): name and overview change read back. Changing the days is not exposed |
| `POST /training/program/copy` (WRITE, query `id` and `region`; JSON body = the program from `GET /training/program/detail?supportRestExercise=1`) | confirmed (US): copied one of my own workouts under a new name; reply `data` is the new 18-digit id (the web app reads `value.id`) |
| `POST /training/program/estimate` (JSON `{entity, program}`; entity `{happenDay (YYYYMMDD), idInPlan, sortNo, dayNo, sortNoInPlan, sortNoInSchedule}`) | confirmed (US): reply keys `distance`, `distanceDisplayUnit`, `duration` (s), `pitch`, `planHybridTotalSets`, `sets`, `trainingLoad`; the web app also reads `currentDaySum` (absent here). Saves nothing. `calculate` returns the same totals under `plan*` names |
| `GET /training/schedule/querysum` (query `startDate`, `endDate`) | confirmed (US): `dayTrainSums` (`happenDay`, `dayTrainSum` with `actual*` and `plan*` totals, `sumByType`; days up to today), `todayTrainingSum`, `weekTrains` (`firstDayInWeek`, `weekTrainSum`, `sumByType`). Distances are text |
| `POST /training/exercise/add` (WRITE, JSON: `sportType` 4, `exerciseType` 2, `name`, `overview`, `part`/`muscle`/`muscleRelevance`/`equipment` as lists of category codes, `access` 1, `intensityType` 1, `restType` 1, `restValue` 30, `targetType` 3, `targetValue` 15) | confirmed (US): the exercise appears in `GET /training/exercise/query` with `access` 1 (catalogue entries have `access` 0); reply `data` is its 18-digit id |
| `POST /training/exercise/update` (WRITE, JSON = the exercise as read, with the change) | confirmed (US): name and overview changed |
| `POST /training/exercise/delete` (WRITE, JSON `[id]`; the web app adds `teamId`/`userId` only for a team view) | confirmed (US): removed the throwaway exercise |
| `POST /training/schedule/copyWeek` (WRITE, query `sourceFirstDayOfWeek`, `targetFirstDayOfWeek`, no body) | confirmed (US): copied a one-entry week to an empty week |
| `POST /training/schedule/deleteWeek` (WRITE, query `targetFirstDayOfWeek`) | confirmed (US): emptied a week |
| `POST /training/schedule/executeSubPlan` (WRITE, query `subPlanId` = a library plan id, `startDay`; body `{}`) | confirmed (US): the plan's entries appeared on the calendar and the plan became a running plan |
| `POST /training/schedule/quitSubPlan` (WRITE, query `subPlanId` = the running plan's id) | confirmed (US): the running plan and its entries were removed |
| `POST /training/plan/query` with body `{statusList: [1]}` | confirmed (US): lists running plans only; each has its own id (not the library plan's) |
| `GET /analyse/dayDetail/query` | probed 2026-12-11, read only, US region (30 days and a 200-day range split in chunks both returned data); the 168-day chunk size itself is not proven as COROS's limit |
| `GET /analyse/query` | probed 2026-12-11, read only, US region; daily numbers are in the newest entry of `t7dayList`; no top-level VO2max, LTHR or stamina |
| `POST /training/program/query` | probed 2026-12-11, read only, US region |
| `GET /training/program/detail?id=` (was guessed as POST; POST returns 1001) | probed 2026-12-11, read only, US region |
| `POST /training/plan/query` | probed 2026-12-11, read only, US region |
| `GET /training/plan/detail?id=` (was guessed as POST; POST returns 1001) | probed 2026-12-11, read only, US region; days come from `entities` (`dayNo`) but the workout id key there is `planProgramId`, not `programId`, so `PlanDay::workout_id` is empty on real data; full entries are in `raw` |
| `GET /training/schedule/query` | probed 2026-12-11: `entities` (happenDay number, idInPlan, planId, planProgramId, ...), `programs`, `maxIdInPlan` (string) |
| `GET /training/exercise/query` (was guessed as POST) | probed 2026-12-11, read only, US region: returns the whole catalogue; a `sportType` filter with COROS sport codes returned nothing; POST with a JSON body returns 1001 |
| `POST /training/program/calculate` | probed 2026-12-11 (computes only, saves nothing); reply has `plan*` totals, mapped onto the program by `apply_calculation` |
| `POST /training/program/add`, `update`, `delete` (WRITE) | probed 2026-12-11 on a copy of an existing workout: add returns the new id as a string, update takes the full program from detail, delete takes `[id]`. A program built from a `WorkoutDraft` was rejected with 1001; step-type codes and the real step structure (sportType 1 for run, catalogue exercise names like `T3001`, grouped steps with packed `sortNo`) are not mapped |
| Catalogue per sport (`GET /training/exercise/query`) | confirmed (US) 2026-12-11: `sportType` 1 run, 2 bike, 3 pool swim, 4 strength. Run, bike, swim and strength each have one warm-up (`exerciseType` 1), interval (2), cool-down (3) and rest (4) entry; strength has 379 lifts (`exerciseType` 2, `targetType` 3 = reps, rest 30 s). A program takes the sport of its steps (`sportType` 2 bike, 4 strength); `calculate` and `add` accepted drafts built from these entries |
| `POST /training/schedule/update` (WRITE) | probed 2026-12-11: add needs the day's `maxIdInPlan` plus the full program (`idInPlan` = max + 1, `versionObjects` status 1); remove sends `versionObjects` with `id`, `planProgramId`, `planId`, status 3. Both worked on a 2031 date and were cleaned up |
| `POST /activity/fit/import` (WRITE) | confirmed (US). STS: `GET https://training.coros.com/api/proxy/oss/sts` with cookies `CPL-coros-token`, `CPL-coros-region=1`, `csrfToken=X` and header `x-csrf-token=X` -> zip `<md5>/<file>` (a `<md5>/` directory entry first) -> AWS SigV4 PUT (`application/octet-stream`) to `fit_zip/<userId>/<md5>.zip` -> multipart `jsonParameter` {source 1, timezone (UTC offset in quarter hours, UTC+8 is 32), bucket, md5, size, object, serviceName, oriFileName}. A repeat md5 is not imported again |
| `GET /activity/delete?labelId=&sportType=` (WRITE; permanent) | probed 2026-12-11 with an id that cannot exist: GET returns `0000`, POST query, JSON and form all return 1001. Deleting a real activity was never run. Not in the reference source |
| `POST /training/plan/add`, `/training/plan/delete` (WRITE) | probed 2026-12-11: add takes name, entities, programs (copies of saved workouts with `idInPlan`), maxIdInPlan, totalDay, unit 1, region, pbVersion, versionObjects; delete takes `[id]`. Library plan only, never activated; cleaned up |
| `POST /account/captcha`, `POST /account/2fa/login/verify` (experimental; one source, never run on a real account) | research |

## Phone-app API (sleep)

| Endpoint | Status |
|---|---|
| `POST https://api.coros.com/coros/user/login` | confirmed (US). Body: `account` and `pwd` (MD5 of the password) each XORed with the 16-digit `appKey`, AES-128-CBC (IV `weloop3_2015_03#`, PKCS7), base64, plus `\n`; `accountType` 2, `clientType` 1, `region`; headers `yfheader` (app version, device), `user-agent: okhttp/4.12.0`. Returns `data.accessToken` |
| `POST /coros/data/statistic/daily` (read) | confirmed (US). Header `accesstoken` alone is enough. Body `{allDeviceSleep:1, dataType:[5], dataVersion:0, startTime, endTime (YYYYMMDD), statisticType:1}`. Reply `data.statisticData.dayDataList[]` with `happenDay`, `performance` (-1 = none) and `sleepData` {totalSleepTime, deepTime, lightTime, eyeTime (REM), wakeTime, shortSleepTime, avg/min/maxHeartRate}, minutes. No bedtime or wake time |

## Profile zones

| Endpoint | Status |
|---|---|
| `GET /account/query` -> `data.zoneData` | confirmed (US). `lthr`, `lthrRange [low, high]`, `lthrZone` (6 x `{index, hr, ratio}`), `maxHr`/`maxHrZone` (6), `rhr`/`rhrZone` (6), `ltsp` (threshold pace, s/km), `ltspRange`, `ltspZone` (7 x `{index, pace, ratio}`), `ftp`, `ftpRange`, `cyclePowerZone` (7 x `{index, power, ratio}`); also `hrZoneType`, `maxHr`, `rhr`. Entries are boundaries as sent; lower-versus-upper edge not confirmed |
| `GET /profile/private/query` | confirmed (US): display layout only (`analyseProfileList`, `dashboardProfileList`, `activityProfileList`, `activityDetailLapList`: lists of `{type, display, orderOfDisplay, orderOfDefault}`); no zones |
| `GET /profile/public/query` | confirmed (US): empty `data` |

## Profile writes

| Endpoint | Status |
|---|---|
| `POST /account/update` (WRITE, multipart form) | confirmed (US) for FTP and power zones. Fields from the web app's own code: `ftp` + `cyclePowerZone` (JSON `[{index, ratio}]`); `hrZoneType` 3 + `lthr` + `lthrZone` + `hasHrCalibrated=1`; 1 + `maxHr` + `maxHrZone` + `hasHrCalibrated=1`; 2 + `maxHr` + `rhr` + `rhrZone`; `ltsp` + `ltspZone`; `nickname`, `gender`, `birthday` (YYYYMMDD), `countryCode`, `stature`, `weight`, `unit` (0 metric), `temperatureUnit`, `profile`, `avatar`; privacy `allowCoachEditing`, `allowMembersView`, `showActivityMap` (1 yes, 2 no). Zones go as ratios; COROS computes the values. Reply `{result:"0000"}` |
| `POST /account/setclimbconfig` (WRITE, JSON) | confirmed (US), unchanged values. Body `{climbConfig:[{sportType, gradingSystem, gradeIndex, gradeSystemVersion:1}]}`; the web app sends sport types 6 and 7 |
| `POST /profile/private/save` | not supported: JSON `{competitionBoardProfile: <json string>}`, a team competition board layout |
