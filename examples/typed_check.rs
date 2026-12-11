//! Read-only: calls typed methods and prints only how many fields were filled (no values).
use chrono::Duration;
fn stat<T: std::fmt::Debug>(name: &str, r: coros::Result<T>) {
    match r {
        Ok(v) => {
            let s = format!("{v:?}");
            println!(
                "{name}: ok, {} Some, {} None",
                s.matches("Some(").count(),
                s.matches("None").count()
            );
        }
        Err(e) => println!("{name}: ERR {e}"),
    }
}
#[tokio::main]
async fn main() {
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
    let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
    stat("profile", c.profile().await);
    stat(
        "activities",
        c.activities(&coros::ActivityQuery::default()).await,
    );
    stat("dashboard", c.dashboard().await);
    stat(
        "daily_metrics",
        c.daily_metrics(today - Duration::days(30), today).await,
    );
    stat("analyse", c.analyse().await);
    stat("workouts", c.workouts().await);
    stat("plans", c.plans().await);
    stat(
        "schedule",
        c.schedule(today, today + Duration::days(14)).await,
    );
    stat("exercises", c.exercises().await);
    if let Ok(list) = c.activities(&coros::ActivityQuery::default()).await {
        if let Some(a) = list.first() {
            let (id, sport) = (a.label_id.clone(), a.sport);
            stat("activity detail", c.activity(&id, sport).await);
            match c.export_url(&id, sport, coros::FileType::Fit).await {
                Ok(_) => println!("export_url: ok (url not printed)"),
                Err(e) => println!("export_url: ERR {e}"),
            }
        }
    }
}
