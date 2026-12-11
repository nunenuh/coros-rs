//! WRITES to your account, then cleans up. Needs COROS_ALLOW_WRITES=1.
//! Copies one saved workout under a throwaway name, renames it, schedules it on 2031-01-01, unschedules it
//! and deletes it. It only ever touches the id its own create call returned.
use chrono::NaiveDate;

#[tokio::main]
async fn main() {
    if std::env::var("COROS_ALLOW_WRITES").as_deref() != Ok("1") {
        eprintln!("refusing: set COROS_ALLOW_WRITES=1 (this example writes to your account)");
        std::process::exit(2);
    }
    let (Ok(e), Ok(p)) = (
        std::env::var("COROS_EMAIL"),
        std::env::var("COROS_PASSWORD"),
    ) else {
        std::process::exit(2)
    };
    let region = std::env::var("COROS_REGION")
        .unwrap_or("us".into())
        .parse()
        .unwrap();
    let c = coros::Coros::builder()
        .region(region)
        .login(&e, &p)
        .await
        .unwrap();
    let list = c.workouts().await.unwrap();
    let before = list.len();
    println!("workouts before: {before}");
    let Some(source) = list.first() else {
        println!("no workout to copy; nothing to do");
        return;
    };
    let id = match c
        .duplicate_workout(&source.id, "coros-rs write check (delete me)")
        .await
    {
        Ok(id) => id,
        Err(e) => {
            println!("duplicate: ERR {e}");
            println!("workouts now: {}", c.workouts().await.unwrap().len());
            return;
        }
    };
    println!("duplicate: ok");
    let mut cleanup_ok = true;
    println!(
        "read back steps: {}",
        c.workout(&id).await.map(|w| w.steps.len()).unwrap_or(0)
    );
    match c
        .rename_workout(&id, "coros-rs write check renamed (delete me)")
        .await
    {
        Ok(()) => println!(
            "rename: ok, name now {:?}",
            c.workout(&id).await.map(|w| w.name)
        ),
        Err(e) => println!("rename: ERR {e}"),
    }
    let day = NaiveDate::from_ymd_opt(2031, 1, 1).unwrap();
    match c.schedule_workout(&id, day).await {
        Ok(()) => {
            let items = c.schedule(day, day).await.unwrap();
            println!("schedule: ok, calendar has {} entry", items.len());
            for it in &items {
                if let Err(e) = c.unschedule(it).await {
                    println!("unschedule: ERR {e}");
                    cleanup_ok = false;
                }
            }
            println!(
                "calendar after unschedule: {}",
                c.schedule(day, day).await.unwrap().len()
            );
        }
        Err(e) => println!("schedule: ERR {e}"),
    }
    if cleanup_ok {
        match c.delete_workout(&id).await {
            Ok(()) => println!("delete: ok"),
            Err(e) => println!("delete: ERR {e}"),
        }
    } else {
        println!("STOP: leaving workout {id} in place; remove it by hand (name starts 'coros-rs write check')");
    }
    println!("workouts after: {}", c.workouts().await.unwrap().len());
    // Plan cycle: a library plan (not activated) from the source workout, then delete only that plan.
    let plans_before: Vec<String> = c.plans().await.unwrap().into_iter().map(|p| p.id).collect();
    match c
        .create_plan(&coros::PlanDraft {
            name: "coros-rs plan check (delete me)".into(),
            days: vec![coros::PlanDraftDay {
                offset_day: 0,
                workout_id: source.id.clone(),
            }],
        })
        .await
    {
        Ok(pid) => {
            println!(
                "create_plan: ok, plans {} -> {}",
                plans_before.len(),
                c.plans().await.unwrap().len()
            );
            match c.delete_plan(&pid).await {
                Ok(()) => println!("delete_plan: ok"),
                Err(e) => println!("delete_plan: ERR {e} (remove plan {pid} by hand)"),
            }
        }
        Err(e) => println!("create_plan: ERR {e}"),
    }
    println!("plans after: {}", c.plans().await.unwrap().len());
}
