//! WRITES: asks COROS to e-mail a bulk export to the account's own address. Needs
//! COROS_ALLOW_WRITES=1. Run it once; a second run shortly after shows COROS's reply for a
//! task that is already queued.
use coros::{Coros, ExportFileType};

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
    // Only ever the account's own address.
    println!("{:?}", c.create_export_task(ExportFileType::Fit, &e).await);
}
