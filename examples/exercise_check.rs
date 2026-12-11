//! WRITES, then cleans up. Needs COROS_ALLOW_WRITES=1.
//! Adds one custom strength exercise, renames it, reads it back, deletes ONLY that exercise.
use coros::{Coros, ExerciseDraft, ExerciseEdit};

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
    let before = c.exercises().await.unwrap().len();
    let id = match c
        .add_exercise(&ExerciseDraft {
            name: "coros-rs exercise check (delete me)".into(),
            overview: "temporary".into(),
            part: 2,
            muscle: Some(2),
            equipment: Some(16),
        })
        .await
    {
        Ok(id) => id,
        Err(e) => {
            println!("add: ERR {e}");
            return;
        }
    };
    println!(
        "add: ok, id of {} chars; catalogue {} -> {}",
        id.len(),
        before,
        c.exercises().await.unwrap().len()
    );
    let show = |label: &str, list: &[coros::Exercise]| match list.iter().find(|x| x.id == id) {
        Some(x) => println!(
            "{label}: name={:?} access={} part={} muscle={} equipment={}",
            x.name, x.raw["access"], x.raw["part"], x.raw["muscle"], x.raw["equipment"]
        ),
        None => println!("{label}: not found"),
    };
    show("read back", &c.exercises().await.unwrap());
    println!(
        "update: {:?}",
        c.update_exercise(
            &id,
            &ExerciseEdit::new()
                .name("coros-rs exercise check renamed")
                .overview("changed")
        )
        .await
    );
    show("after update", &c.exercises().await.unwrap());
    println!("delete: {:?}", c.delete_exercise(&id).await);
    println!(
        "catalogue before {} after {}",
        before,
        c.exercises().await.unwrap().len()
    );
}
