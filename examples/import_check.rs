//! Lists the import queue (read-only). With COROS_ALLOW_WRITES=1 it also removes FAILED jobs
//! whose file name starts with "coros-rs" (left by this crate's own upload tests), and nothing else.
use coros::{Coros, ImportStatus};

#[tokio::main]
async fn main() {
    let (Ok(e), Ok(p)) = (
        std::env::var("COROS_EMAIL"),
        std::env::var("COROS_PASSWORD"),
    ) else {
        std::process::exit(2)
    };
    let c = Coros::builder().login(&e, &p).await.unwrap();
    let jobs = c.import_jobs(100).await.unwrap();
    println!("jobs: {}", jobs.len());
    for j in &jobs {
        println!(
            "  status={:?} file={:?} size={:?} id_len={}",
            j.status,
            j.filename,
            j.size,
            j.id.len()
        );
    }
    if std::env::var("COROS_ALLOW_WRITES").as_deref() != Ok("1") {
        return;
    }
    for j in jobs.iter().filter(|j| {
        j.status == ImportStatus::Failed
            && j.filename
                .as_deref()
                .is_some_and(|f| f.starts_with("coros-rs"))
    }) {
        println!(
            "delete {:?}: {:?}",
            j.filename,
            c.delete_import(&j.id).await
        );
    }
    println!("jobs after: {}", c.import_jobs(100).await.unwrap().len());
}
