# Training Hub web API inventory

Every API path found in the COROS Training Hub web app's JavaScript (267 chunks of coros-traininghub-v2, fetched 2026-12-11). 'used' = called by this crate. Paths built at run time (the crate also uses `/analyse/dayDetail/query` and `/training/schedule/query`) do not appear as literal strings. The phone-app API (`/coros/...` on api.coros.com) is not in the web app and is not listed. Request and response shapes are not in the bundle; each must be checked on a real account.

| Path | Status |
|---|---|
| `/account/2fa/disable/confirm` | not supported: needs a two-factor or other-login test account (issue #91, needs-owner) |
| `/account/2fa/enable/confirm` | not supported: needs a two-factor or other-login test account (issue #91, needs-owner) |
| `/account/2fa/login/verify` | used |
| `/account/bind` | not supported: needs a two-factor or other-login test account (issue #91, needs-owner) |
| `/account/captcha` | used |
| `/account/captcha/login` | not supported: needs a two-factor or other-login test account (issue #91, needs-owner) |
| `/account/login` | used |
| `/account/logout` | used |
| `/account/qrcode/auth/get` | not supported: needs a two-factor or other-login test account (issue #91, needs-owner) |
| `/account/qrcode/get` | not supported: needs a two-factor or other-login test account (issue #91, needs-owner) |
| `/account/query` | used |
| `/account/refresh` | used |
| `/account/resetPassword` | not supported on purpose: account recovery |
| `/account/resetPassword/v2` | not supported on purpose: account recovery |
| `/account/sendResetPasswordEmail` | not supported on purpose: account recovery |
| `/account/sendResetPasswordEmailV2` | not supported on purpose: account recovery |
| `/account/setclimbconfig` | used |
| `/account/update` | used |
| `/account/verifyCaptcha` | not supported: needs a two-factor or other-login test account (issue #91, needs-owner) |
| `/activity/createExportTask` | used |
| `/activity/delete` | used |
| `/activity/detail/download` | used |
| `/activity/detail/filter` | used |
| `/activity/detail/frequency/query` | used |
| `/activity/detail/query` | used |
| `/activity/detail/team/filter` | not used (team/coach) |
| `/activity/detail/team/frequency/query` | not used (team/coach) |
| `/activity/detail/team/query` | not used (team/coach) |
| `/activity/fit/deleteSportImport` | used |
| `/activity/fit/getImportSportList` | used |
| `/activity/fit/import` | used |
| `/activity/query` | used |
| `/activity/team/query` | not used (team/coach) |
| `/activity/update` | used |
| `/analyse/query` | used |
| `/api/proxy/faq/pumpUpload` | not supported: COROS support and status pages, no athlete data |
| `/api/proxy/maintenance` | not supported: COROS support and status pages, no athlete data |
| `/api/proxy/oss/sts` | used |
| `/catch/delete` | not used (team/coach) |
| `/catch/query` | not used (team/coach) |
| `/catch/save` | not used (team/coach) |
| `/catch/update` | not used (team/coach) |
| `/coros/getTraininghubCoachAccessState` | not used (team/coach) |
| `/coros/submitTraininghubCoachAccess` | not used (team/coach) |
| `/dashboard/detail/query` | used |
| `/dashboard/detail/team/query` | not used (team/coach) |
| `/dashboard/query` | used |
| `/dashboard/queryCycleRecord` | used |
| `/dashboard/team/query` | not used (team/coach) |
| `/dashboard/team/queryCycleRecord` | not used (team/coach) |
| `/genericmessage/countAll` | used |
| `/genericmessage/delete` | used |
| `/genericmessage/querybygroup` | used |
| `/genericmessage/setread` | used |
| `/leavingmessage/add` | not used (team/coach) |
| `/leavingmessage/board/view` | not used (team/coach) |
| `/leavingmessage/delete` | not used (team/coach) |
| `/leavingmessage/list` | not used (team/coach) |
| `/leavingmessage/listwithoutread` | not used (team/coach) |
| `/profile/private/query` | not supported: dashboard and analyse widget layout (`analyseProfileList`, `dashboardProfileList`), no zones |
| `/profile/private/save` | not supported: stores a team competition board layout (`competitionBoardProfile`), a team feature |
| `/profile/public/query` | not supported: returned no data on a real account (the web app uses it as an activity category list) |
| `/share/query` | not applicable: the web app calls these as `/team/competition/fish/share/query`, a fishing-competition page opened with a public id and key, not an athlete's own data |
| `/share/user/query` | not applicable: the web app calls these as `/team/competition/fish/share/user/query`, a fishing-competition page opened with a public id and key, not an athlete's own data |
| `/team/apply` | not used (team/coach) |
| `/team/approve` | not used (team/coach) |
| `/team/competition/add` | not used (team/coach) |
| `/team/competition/delete` | not used (team/coach) |
| `/team/competition/fish` | not used (team/coach) |
| `/team/competition/getTrack` | not used (team/coach) |
| `/team/competition/getTrack/share` | not used (team/coach) |
| `/team/competition/getUserInfo` | not used (team/coach) |
| `/team/competition/importTrack` | not used (team/coach) |
| `/team/competition/query` | not used (team/coach) |
| `/team/competition/queryDetail/share` | not used (team/coach) |
| `/team/competition/realtimeboard` | not used (team/coach) |
| `/team/competition/realtimeboard/share` | not used (team/coach) |
| `/team/competition/setUserInfo` | not used (team/coach) |
| `/team/competition/update` | not used (team/coach) |
| `/team/competition/userdata/update` | not used (team/coach) |
| `/team/dissolve` | not used (team/coach) |
| `/team/group/add` | not used (team/coach) |
| `/team/group/adduser` | not used (team/coach) |
| `/team/group/delete` | not used (team/coach) |
| `/team/group/deleteuser` | not used (team/coach) |
| `/team/group/query` | not used (team/coach) |
| `/team/group/update` | not used (team/coach) |
| `/team/info` | not used (team/coach) |
| `/team/mailinvite` | not used (team/coach) |
| `/team/save` | not used (team/coach) |
| `/team/update` | not used (team/coach) |
| `/team/user/data` | not used (team/coach) |
| `/team/user/delete` | not used (team/coach) |
| `/team/user/detail` | not used (team/coach) |
| `/team/user/export` | not used (team/coach) |
| `/team/user/forgroup` | not used (team/coach) |
| `/team/user/info` | not used (team/coach) |
| `/team/user/permission` | not used (team/coach) |
| `/team/user/quit` | not used (team/coach) |
| `/team/user/save` | not used (team/coach) |
| `/team/user/search` | not used (team/coach) |
| `/team/user/teamlist` | not used (team/coach) |
| `/training/exercise/add` | used |
| `/training/exercise/delete` | used |
| `/training/exercise/query` | used |
| `/training/exercise/update` | used |
| `/training/plan/add` | used |
| `/training/plan/copy` | used |
| `/training/plan/delete` | used |
| `/training/plan/detail` | used |
| `/training/plan/executinguser` | not used (team/coach) |
| `/training/plan/query` | used |
| `/training/plan/sync` | used |
| `/training/plan/syncstatus` | used |
| `/training/plan/update` | used |
| `/training/program/add` | used |
| `/training/program/calculate` | used |
| `/training/program/copy` | used |
| `/training/program/delete` | used |
| `/training/program/detail` | used |
| `/training/program/estimate` | used |
| `/training/program/query` | used |
| `/training/program/update` | used |
| `/training/schedule/copyWeek` | used |
| `/training/schedule/deleteWeek` | used |
| `/training/schedule/executeSubPlan` | used |
| `/training/schedule/querysum` | used |
| `/training/schedule/quitSubPlan` | used |
| `/training/schedule/teamexecuteplan` | not used (team/coach) |
| `/training/schedule/teamexecuteprogram` | not used (team/coach) |
| `/training/schedule/update` | used |
| `/user/delete` | never supported: deletes the account |
| `/user/query` | not applicable: the bundle calls it only as `/team/competition/fish/query` (fishing-competition participants) and `/team/user/query` (team members), never as an athlete's own `/user/query` |
| `/user/save` | not applicable: the bundle calls it only as `/team/competition/fish/save` (fishing-competition participants) and `/team/user/save` (team members), never as an athlete's own `/user/save` |
