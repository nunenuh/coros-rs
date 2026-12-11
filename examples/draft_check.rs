//! WRITES to your account (one throwaway workout, deleted at the end).
//! Needs COROS_ALLOW_WRITES=1, COROS_EMAIL and COROS_PASSWORD.
use coros::{Coros, DraftStep, SportType, StepEnd, StepKind, WorkoutDraft};

fn step(name: &str, kind: StepKind, end: StepEnd, hr: Option<(u16, u16)>) -> DraftStep {
    DraftStep {
        name: name.into(),
        kind,
        end,
        hr_target: hr,
        exercise_id: None,
        sets: None,
        rest_secs: None,
    }
}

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
    let before = c.workouts().await.expect("list").len();
    let draft = WorkoutDraft {
        name: "coros-rs draft check".into(),
        sport: SportType::Run,
        steps: vec![
            step(
                "warm",
                StepKind::Warmup,
                StepEnd::Distance(2000),
                Some((120, 135)),
            ),
            step(
                "main",
                StepKind::Interval,
                StepEnd::Time(1200),
                Some((150, 165)),
            ),
            step("jog", StepKind::Rest, StepEnd::Time(120), None),
            step("cool", StepKind::Cooldown, StepEnd::Distance(1000), None),
        ],
    };
    let id = match c.create_workout(&draft).await {
        Ok(id) => {
            println!("create: ok");
            id
        }
        Err(e) => {
            println!("create: ERR {e}");
            return;
        }
    };
    let result = async {
        let w = c.workout(&id).await.map_err(|e| e.to_string())?;
        println!("read back: {:?}, {} steps", w.name, w.steps.len());
        println!(
            "totals: duration {} distance {}",
            w.raw["duration"], w.raw["distance"]
        );
        let d2 = WorkoutDraft {
            name: "coros-rs draft check v2".into(),
            steps: vec![step("only", StepKind::Interval, StepEnd::Time(300), None)],
            ..draft.clone()
        };
        c.update_workout(&id, &d2)
            .await
            .map_err(|e| e.to_string())?;
        println!("update: ok");
        let w = c.workout(&id).await.map_err(|e| e.to_string())?;
        println!("after update: {:?}, {} steps", w.name, w.steps.len());
        Ok::<(), String>(())
    }
    .await;
    if let Err(e) = result {
        println!("check failed: {e}");
    }
    match c.delete_workout(&id).await {
        Ok(()) => println!("delete: ok"),
        Err(e) => println!("delete: ERR {e}"),
    }
    let after = c.workouts().await.expect("list").len();
    println!("workouts before {before}, after {after}");
}
