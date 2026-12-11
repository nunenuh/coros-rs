//! WRITES to your account, then restores it. Needs COROS_ALLOW_WRITES=1, COROS_EMAIL and
//! COROS_PASSWORD. It saves the FTP and power zones unchanged, changes the FTP by one watt,
//! restores it, and fails loudly if the zones differ from the first reading.
use coros::{ClimbConfig, Coros, ProfileUpdate};

#[tokio::main]
async fn main() {
    if std::env::var("COROS_ALLOW_WRITES").as_deref() != Ok("1") {
        eprintln!("set COROS_ALLOW_WRITES=1 (this example writes to your account)");
        std::process::exit(2)
    }
    let (Ok(e), Ok(p)) = (
        std::env::var("COROS_EMAIL"),
        std::env::var("COROS_PASSWORD"),
    ) else {
        eprintln!("set COROS_EMAIL and COROS_PASSWORD");
        std::process::exit(2)
    };
    let c = Coros::builder().login(&e, &p).await.expect("login");
    let first = c.profile().await.expect("read");
    let ftp = first.zones.ftp_watts.expect("account has an FTP");
    let ratios = first.zones.power_ratios();
    println!("before: ftp {ftp}, {} power zones", ratios.len());

    // 1. A save with the same values.
    c.update_profile(&ProfileUpdate::new().ftp(ftp, &ratios))
        .await
        .expect("no-op save");
    let after_noop = c.profile().await.expect("read");
    println!(
        "no-op save: zones equal = {}",
        after_noop.zones == first.zones
    );

    // 2. One change, then restore, whatever happens in between.
    let changed = c
        .update_profile(&ProfileUpdate::new().ftp(ftp + 1.0, &ratios))
        .await;
    let seen = c.profile().await.map(|p| p.zones.ftp_watts);
    println!("change: {changed:?}, read back ftp {seen:?}");
    let mut restored = false;
    for _ in 0..3 {
        if c.update_profile(&ProfileUpdate::new().ftp(ftp, &ratios))
            .await
            .is_ok()
        {
            restored = true;
            break;
        }
    }
    let last = c.profile().await.expect("read");
    let same = last.zones == first.zones;
    println!("restore: sent = {restored}, zones equal to the first reading = {same}");

    // 3. Climbing grades saved unchanged.
    let cfg: Vec<ClimbConfig> = first.extra["climbConfig"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    Some(ClimbConfig {
                        sport_type: x["sportType"].as_u64()? as u32,
                        grading_system: x["gradingSystem"].as_u64()? as u32,
                        grade_index: x["gradeIndex"].as_u64()? as u32,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    if cfg.is_empty() {
        println!("climb config: none to save");
    } else {
        let r = c.set_climb_config(&cfg).await;
        let again = c.profile().await.expect("read");
        println!(
            "climb config: save {r:?}, extra equal = {}",
            again.extra["climbConfig"]
                .as_array()
                .map(std::vec::Vec::len)
                == first.extra["climbConfig"]
                    .as_array()
                    .map(std::vec::Vec::len)
        );
    }
    if !same || !restored {
        println!("ACCOUNT NOT RESTORED: check FTP {ftp} and the power zones by hand");
        std::process::exit(1);
    }
}
