//! Reads the notification counts and the first page (read-only). Prints no message text.
use coros::{Coros, MessageQuery};

#[tokio::main]
async fn main() {
    let (Ok(e), Ok(p)) = (
        std::env::var("COROS_EMAIL"),
        std::env::var("COROS_PASSWORD"),
    ) else {
        std::process::exit(2)
    };
    let c = Coros::builder().login(&e, &p).await.unwrap();
    let n = c.unread_count().await.unwrap();
    println!("unread: {n:?}");
    let m = c.messages(&MessageQuery::default()).await.unwrap();
    println!("messages: {}", m.len());
}
