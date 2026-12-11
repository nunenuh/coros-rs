//! WRITES, then cleans up. Needs COROS_ALLOW_WRITES=1.
//! Works only in three empty calendar weeks about 40 weeks ahead (it stops if they are not empty):
//! schedules a workout, copies the week, deletes both weeks; then starts a throwaway plan on the
//! third week, finds it among the running plans, quits it and deletes it.
use chrono::{Datelike, Duration, NaiveDate};
use coros::{Coros, PlanDraft, PlanDraftDay};

async fn count(c: &Coros, from: NaiveDate, to: NaiveDate) -> usize {
    c.schedule(from, to).await.unwrap().len()
}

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
    let today = chrono::Local::now().date_naive();
    let mut m1 = today + Duration::weeks(40);
    while m1.weekday() != chrono::Weekday::Mon {
        m1 += Duration::days(1);
    }
    let (m2, m3) = (m1 + Duration::weeks(1), m1 + Duration::weeks(2));
    let end = m3 + Duration::days(6);
    let s = c
        .schedule_summary(today, today + Duration::days(13))
        .await
        .unwrap();
    println!(
        "summary: {} days, {} weeks, today {}",
        s.days.len(),
        s.weeks.len(),
        s.today.is_some()
    );
    if count(&c, m1, end).await != 0 {
        println!("STOP: the test weeks are not empty");
        return;
    }
    let Some(w) = c.workouts().await.unwrap().into_iter().next() else {
        println!("no workout; stopping");
        return;
    };
    c.schedule_workout(&w.id, m1).await.unwrap();
    println!(
        "week 1 entries: {}",
        count(&c, m1, m1 + Duration::days(6)).await
    );
    println!("copy_week: {:?}", c.copy_week(m1, m2).await);
    println!(
        "week 2 entries after copy: {}",
        count(&c, m2, m2 + Duration::days(6)).await
    );
    println!("delete_week 2: {:?}", c.delete_week(m2).await);
    println!("delete_week 1: {:?}", c.delete_week(m1).await);
    println!(
        "entries left in weeks 1-2: {}",
        count(&c, m1, m2 + Duration::days(6)).await
    );

    let pid = c
        .create_plan(&PlanDraft {
            name: "coros-rs run check (delete me)".into(),
            days: vec![PlanDraftDay {
                offset_day: 0,
                workout_id: w.id.clone(),
            }],
        })
        .await
        .unwrap();
    let running_before = c.running_plans().await.unwrap().len();
    println!("start_plan: {:?}", c.start_plan(&pid, m3).await);
    println!(
        "week 3 entries after start: {}",
        count(&c, m3, m3 + Duration::days(6)).await
    );
    let running = c.running_plans().await.unwrap();
    println!("running plans {} -> {}", running_before, running.len());
    let mine: Vec<_> = running
        .iter()
        .filter(|r| r.name.as_deref() == Some("coros-rs run check (delete me)"))
        .collect();
    println!("matching running plans: {}", mine.len());
    for r in &mine {
        println!("quit_plan: {:?}", c.quit_plan(&r.id).await);
    }
    println!(
        "week 3 entries after quit: {}",
        count(&c, m3, m3 + Duration::days(6)).await
    );
    if count(&c, m3, end).await != 0 {
        println!("cleanup: delete_week 3: {:?}", c.delete_week(m3).await);
    }
    println!("delete_plan: {:?}", c.delete_plan(&pid).await);
    println!(
        "final: entries in test weeks {}, running plans {}",
        count(&c, m1, end).await,
        c.running_plans().await.unwrap().len()
    );
}
