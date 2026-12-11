//! Logs in with remember_me, refreshes the token twice, logs out, and checks each step with a
//! read-only call. This ends the owner's web session at COROS (a login always does), so run it
//! when that does not matter.
use coros::Coros;

#[tokio::main]
async fn main() {
    let (Ok(e), Ok(p)) = (
        std::env::var("COROS_EMAIL"),
        std::env::var("COROS_PASSWORD"),
    ) else {
        std::process::exit(2)
    };
    let c = Coros::builder()
        .remember_me(true)
        .login(&e, &p)
        .await
        .unwrap();
    let s0 = c.session().unwrap();
    println!("logged in; can_refresh={}", s0.can_refresh());
    println!(
        "call 1: {}",
        c.workouts()
            .await
            .map(|w| w.len().to_string())
            .unwrap_or_else(|e| e.to_string())
    );
    for i in 1..=2 {
        let r = c.refresh().await;
        let s = c.session().unwrap();
        println!(
            "refresh {i}: {r:?}; token changed={}; can_refresh={}",
            s.access_token() != s0.access_token(),
            s.can_refresh()
        );
        println!(
            "call after refresh {i}: {}",
            c.workouts()
                .await
                .map(|w| w.len().to_string())
                .unwrap_or_else(|e| e.to_string())
        );
    }
    // The first token no longer works: a client that only has it and no cookies is signed out.
    let stale = Coros::builder()
        .session(coros::Session::new(s0.access_token(), s0.user_id()))
        .build()
        .unwrap();
    println!(
        "old token: {}",
        stale
            .workouts()
            .await
            .map(|w| w.len().to_string())
            .unwrap_or_else(|e| e.to_string())
    );
    println!(
        "logout: {:?}; session cleared={}",
        c.logout().await,
        c.session().is_none()
    );
    println!(
        "after logout (credentials are held, so it logs in again): {}",
        c.workouts()
            .await
            .map(|w| w.len().to_string())
            .unwrap_or_else(|e| e.to_string())
    );
}
