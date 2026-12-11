//! Read-only check of per-second data on the real account.
use coros::{Coros, Region};

#[tokio::main]
async fn main() -> coros::Result<()> {
    let c = Coros::builder()
        .region(Region::Us)
        .login(
            &std::env::var("COROS_EMAIL").expect("COROS_EMAIL"),
            &std::env::var("COROS_PASSWORD").expect("COROS_PASSWORD"),
        )
        .await?;
    let page = c.activities(&coros::ActivityQuery::default()).await?;
    let a = page.first().expect("no activity");
    let id = &a.label_id;
    let d = c.activity(id, a.sport).await?;
    let pts = d.points();
    let hr: Vec<f64> = pts.iter().filter_map(|p| p.heart_bpm).collect();
    println!(
        "detail points={} avg_hr={:.1} last_dist_m={:?}",
        pts.len(),
        hr.iter().sum::<f64>() / hr.len().max(1) as f64,
        pts.last().and_then(|p| p.distance_m)
    );
    if let (Some(f), Some(l)) = (pts.first(), pts.get(pts.len() / 4)) {
        let s = c
            .activity_streams(id, a.sport, Some((f.timestamp_cs, l.timestamp_cs)))
            .await?;
        println!("window points={}", s.points.len());
        let w = c
            .activity_window(id, a.sport, f.timestamp_cs / 100, l.timestamp_cs / 100)
            .await?;
        println!(
            "filter gain={:?} descent={:?}",
            w.elev_gain_m, w.total_descent_m
        );
    }
    Ok(())
}
