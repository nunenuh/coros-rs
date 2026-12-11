//! Read-only check of `Coros::sleep` on a real account.
//! COROS_EMAIL=... COROS_PASSWORD=... cargo run --example sleep_check
use chrono::{Duration, Utc};
use coros::Coros;

#[tokio::main]
async fn main() {
    let (Ok(e), Ok(p)) = (
        std::env::var("COROS_EMAIL"),
        std::env::var("COROS_PASSWORD"),
    ) else {
        eprintln!("set COROS_EMAIL and COROS_PASSWORD");
        std::process::exit(2)
    };
    let c = Coros::builder().login(&e, &p).await.expect("login");
    let today = Utc::now().date_naive();
    for days in [10i64, 120] {
        match c.sleep(today - Duration::days(days), today).await {
            Ok(n) => {
                let with = n.iter().filter(|x| x.total_minutes.is_some()).count();
                println!(
                    "last {days} days: {} nights, {with} with sleep data",
                    n.len()
                );
                if let Some(x) = n.iter().rev().find(|x| x.total_minutes.is_some()) {
                    println!(
                        "latest: {} total {:?} deep {:?} light {:?} rem {:?} awake {:?} nap {:?} hr {:?}/{:?}/{:?} score {:?}",
                        x.date, x.total_minutes, x.deep_minutes, x.light_minutes, x.rem_minutes,
                        x.awake_minutes, x.nap_minutes, x.min_hr_bpm, x.avg_hr_bpm, x.max_hr_bpm, x.score
                    );
                }
            }
            Err(err) => println!("last {days} days: ERR {err}"),
        }
    }
}
