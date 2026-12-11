//! WRITES to your account (one throwaway bike and one strength workout, each deleted at the end).
//! Needs COROS_ALLOW_WRITES=1, COROS_EMAIL and COROS_PASSWORD.
use coros::{Coros, DraftStep, SportType, StepEnd, StepKind, WorkoutDraft};

fn step(name: &str, kind: StepKind, end: StepEnd) -> DraftStep {
    DraftStep {
        name: name.into(),
        kind,
        end,
        hr_target: None,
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
        std::process::exit(2)
    };
    let c = Coros::builder().login(&e, &p).await.expect("login");
    let cat: serde_json::Value = c.get_json("/training/exercise/query", &[]).await.unwrap();
    let lift_id = cat
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["sportType"] == 4 && x["exerciseType"] == 2)
        .and_then(|x| x["id"].as_str())
        .unwrap()
        .to_string();
    let bike = WorkoutDraft {
        name: "coros-rs bike check".into(),
        sport: SportType::RoadBike,
        steps: vec![
            step("warm", StepKind::Warmup, StepEnd::Time(600)),
            DraftStep {
                hr_target: Some((130, 150)),
                ..step("main", StepKind::Interval, StepEnd::Distance(10000))
            },
            step("cool", StepKind::Cooldown, StepEnd::Time(300)),
        ],
    };
    let strength = WorkoutDraft {
        name: "coros-rs strength check".into(),
        sport: SportType::Strength,
        steps: vec![
            step("warm", StepKind::Warmup, StepEnd::Time(300)),
            DraftStep {
                exercise_id: Some(lift_id),
                sets: Some(3),
                rest_secs: Some(45),
                ..step("lift", StepKind::Interval, StepEnd::Reps(10))
            },
            step("cool", StepKind::Cooldown, StepEnd::Time(300)),
        ],
    };
    for d in [bike, strength] {
        match c.create_workout(&d).await {
            Err(e) => println!("{}: create ERR {e}", d.sport.name()),
            Ok(id) => {
                match c.workout(&id).await {
                    Ok(w) => println!(
                        "{}: ok, read back {} steps, sport {}, duration {} sets {}",
                        d.sport.name(),
                        w.steps.len(),
                        w.raw["sportType"],
                        w.raw["duration"],
                        w.raw["totalSets"]
                    ),
                    Err(e) => println!("{}: read ERR {e}", d.sport.name()),
                }
                match c.delete_workout(&id).await {
                    Ok(()) => println!("{}: deleted", d.sport.name()),
                    Err(e) => println!("{}: delete ERR {e}", d.sport.name()),
                }
            }
        }
    }
}
