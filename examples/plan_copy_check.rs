//! WRITES, then cleans up. Needs COROS_ALLOW_WRITES=1.
//! Creates a throwaway plan, copies it, renames the copy, reads both back, deletes both.
use coros::{Coros, PlanDraft, PlanDraftDay, PlanEdit};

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
    let before = c.plans().await.unwrap().len();
    let Some(w) = c.workouts().await.unwrap().into_iter().next() else {
        println!("no workout to copy; stopping");
        return;
    };
    let a = c
        .create_plan(&PlanDraft {
            name: "coros-rs copy check A (delete me)".into(),
            days: vec![PlanDraftDay {
                offset_day: 0,
                workout_id: w.id,
            }],
        })
        .await
        .unwrap();
    let mut made = vec![a.clone()];
    match c.copy_plan(&a, "coros-rs copy check B (delete me)").await {
        Ok(b) => {
            println!("copy: ok, new id of {} chars", b.len());
            made.push(b.clone());
            let r = c
                .update_plan(
                    &b,
                    &PlanEdit::new()
                        .name("coros-rs copy check B renamed")
                        .overview("note"),
                )
                .await;
            println!("update: {r:?}");
            for id in [&a, &b] {
                match c.plan(id).await {
                    Ok(p) => println!("read back: name={:?} days={}", p.name, p.days.len()),
                    Err(e) => println!("read back ERR {e}"),
                }
            }
        }
        Err(e) => println!("copy: ERR {e}"),
    }
    println!("plans while testing: {}", c.plans().await.unwrap().len());
    for id in &made {
        println!("delete: {:?}", c.delete_plan(id).await);
    }
    println!(
        "plans before {} after {}",
        before,
        c.plans().await.unwrap().len()
    );
}
