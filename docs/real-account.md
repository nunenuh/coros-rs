# What ran on a real account

All runs: a US-region COROS account, run by the owner by hand. Reads touch nothing. Each write
example creates a throwaway object, reads it back and deletes it. Last full run: **2026-12-11**,
for 1.0.0, all passed.

| Example | What it does | Touches |
|---|---|---|
| `typed_check`, `sleep_check`, `streams_check`, `messages_check` | reads | nothing |
| `write_check` | duplicate, rename, schedule and delete a workout; create and delete a library plan | the throwaway workout and plan |
| `draft_check`, `draft_sports_check` | build a run, a bike and a strength workout from a draft, read back, delete | throwaway workouts |
| `plan_copy_check`, `plan_sync_check`, `workout_copy_check` | copy, update and sync a plan; estimate and copy a workout | throwaway copies |
| `schedule_extras_check` | copy and empty calendar weeks, start and quit a plan | three empty weeks 40 weeks ahead, undone |
| `exercise_check` | add, update and delete a custom exercise | a throwaway exercise |
| `upload_check` | upload a synthetic FIT, edit it, delete it | a synthetic activity; leaves finished import-queue records that only `delete_import` removes |
| `import_check` | list the import queue | nothing unless writes are enabled |
| `session_check` | refresh the token twice, check the old token dies, log out | the session |
| `export_check` | asks COROS to e-mail an export link | sends an e-mail; not re-run for 1.0.0 |

Not confirmed: message fields (the account had no notifications), two-factor login, EU and CN
regions, the phone-app API beyond sleep, strength load and bike power targets. The [API coverage table](api.md)
has the per-method result.
