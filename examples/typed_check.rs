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
    if let Ok(p) = c.profile().await {
        let z = &p.zones;
        println!(
            "zones: lthr {:?} bpm, {} lthr zones, {} max-hr zones, {} resting-hr zones, threshold pace {:?} s/km, {} pace zones, ftp {:?} W, {} power zones, hr_zone_type {:?}",
            z.lthr_bpm,
            z.lthr_zones.len(),
            z.max_hr_zones.len(),
            z.resting_hr_zones.len(),
            z.threshold_pace_sec_per_km,
            z.pace_zones.len(),
            z.ftp_watts,
            z.power_zones.len(),
            p.hr_zone_type
        );
    }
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
    stat("dashboard detail", c.dashboard_detail().await);
    if let Ok(d) = c.dashboard_detail().await {
        println!(
            "dashboard detail: {} days, {} activities, summary {}, last day ati {:?} cti {:?}",
            d.days.len(),
            d.activities.len(),
            d.summary.is_some(),
            d.days.last().and_then(|x| x.ati),
            d.days.last().and_then(|x| x.cti)
        );
    }
    stat("cycle records", c.cycle_records().await);
    if let Ok(r) = c.cycle_records().await {
        println!(
            "cycle records: {} cycles, kinds {:?}",
            r.len(),
            r.first()
                .map(|c| c.records.iter().map(|e| e.kind).collect::<Vec<_>>())
        );
    }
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
    if let Ok(w) = c.workouts().await {
        if let Some(w) = w.first() {
            stat("workout detail", c.workout(&w.id).await);
        }
    }
    if let Ok(p) = c.plans().await {
        if let Some(p) = p.first() {
            stat("plan detail", c.plan(&p.id).await);
        }
    }
    if let Ok(list) = c.activities(&coros::ActivityQuery::default()).await {
        if let Some(a) = list.first() {
            for ft in [coros::FileType::Fit, coros::FileType::Gpx] {
                match c.download(&a.label_id, a.sport, ft).await {
                    Ok(b) => println!(
                        "download {ft:?}: ok, {} bytes, starts {:02x?}",
                        b.len(),
                        &b[..b.len().min(4)]
                    ),
                    Err(e) => println!("download {ft:?}: ERR {e}"),
                }
            }
        }
    }
    stat(
        "daily_metrics 200 days",
        c.daily_metrics(today - Duration::days(200), today).await,
    );
    let md5 = coros::Coros::builder()
        .login_method(coros::LoginMethod::Md5)
        .login(&e, &p)
        .await;
    match md5 {
        Ok(_) => println!("md5 login: ok"),
        Err(e) => println!("md5 login: ERR {e}"),
    }
}
