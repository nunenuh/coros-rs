//! WRITES, then cleans up. Needs COROS_ALLOW_WRITES=1.
//! Copies the first saved workout with COROS's own copy call, reads the copy back, estimates the
//! workout for tomorrow, then deletes ONLY the copy.
use coros::Coros;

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
    let before = c.workouts().await.unwrap();
    let Some(src) = before.first() else {
        println!("no workout to copy; stopping");
        return;
    };
    let tomorrow = chrono::Local::now().date_naive() + chrono::Duration::days(1);
    match c.estimate_workout(&src.id, tomorrow).await {
        Ok(est) => println!(
            "estimate: distance {:?} duration {:?} load {:?} unit {:?}; reply keys {:?}",
            est.distance,
            est.duration_s,
            est.training_load,
            est.distance_display_unit,
            est.raw.as_object().map(|m| m.keys().collect::<Vec<_>>())
        ),
        Err(e) => println!("estimate: ERR {e}"),
    }
    match c
        .copy_workout(&src.id, "coros-rs copy check (delete me)")
        .await
    {
        Ok(id) => {
            println!("copy: ok, id of {} chars", id.len());
            match c.workout(&id).await {
                Ok(w) => println!("read back: name={:?} steps={}", w.name, w.steps.len()),
                Err(e) => println!("read back ERR {e}"),
            }
            println!(
                "workouts while testing: {}",
                c.workouts().await.unwrap().len()
            );
            println!("delete: {:?}", c.delete_workout(&id).await);
        }
        Err(e) => println!("copy: ERR {e}"),
    }
    println!(
        "workouts before {} after {}",
        before.len(),
        c.workouts().await.unwrap().len()
    );
}
