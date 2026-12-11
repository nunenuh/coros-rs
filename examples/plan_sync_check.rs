//! WRITES, then cleans up. Needs COROS_ALLOW_WRITES=1.
//! Creates a throwaway plan (not on the calendar), calls sync on it, polls the task, deletes it.
use coros::{Coros, PlanDraft, PlanDraftDay};

#[tokio::main]
async fn main() {
    if std::env::var("COROS_ALLOW_WRITES").as_deref() != Ok("1") {
        eprintln!("refusing: set COROS_ALLOW_WRITES=1");
        std::process::exit(2);
    }
    let (Ok(e), Ok(p)) = (
        std::env::var("COROS_EMAIL"),
        std::env::var("COROS_PASSWORD"),
    ) else {
        std::process::exit(2)
    };
    let c = Coros::builder().login(&e, &p).await.unwrap();
    println!(
        "status of an unknown task: {:?}",
        c.plan_sync_status("1").await
    );
    let Some(w) = c.workouts().await.unwrap().into_iter().next() else {
        println!("no workout to copy; stopping");
        return;
    };
    let pid = c
        .create_plan(&PlanDraft {
            name: "coros-rs sync check (delete me)".into(),
            days: vec![PlanDraftDay {
                offset_day: 0,
                workout_id: w.id,
            }],
        })
        .await
        .unwrap();
    match c.sync_plan(&pid).await {
        Ok(task) => {
            println!("sync: task id of {} chars", task.len());
            for i in 0..8 {
                let st = c.plan_sync_status(&task).await;
                println!("  status {i}: {st:?}");
                if st.as_ref().is_ok_and(|s| *s == coros::PlanSyncState::Done) {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            }
        }
        Err(e) => println!("sync: ERR {e}"),
    }
    println!("delete_plan: {:?}", c.delete_plan(&pid).await);
}
