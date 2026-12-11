//! Tests for ids and ssrf.
use coros::{Coros, Error, Region};
use wiremock::MockServer;

async fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(coros::Session::new("tok", "uid"))
        .build()
        .unwrap()
}

#[tokio::test]
async fn ids_with_odd_characters_are_rejected_before_any_request() {
    let s = MockServer::start().await;
    let c = client(&s).await;
    let day = chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    let bad = ["", "a b", "../x", "1;2", "a/b", "x\n"];
    for id in bad {
        assert!(
            matches!(c.delete_workout(id).await, Err(Error::InvalidInput(_))),
            "delete_workout {id:?}"
        );
        assert!(
            matches!(c.delete_plan(id).await, Err(Error::InvalidInput(_))),
            "delete_plan {id:?}"
        );
        assert!(
            matches!(
                c.schedule_workout(id, day).await,
                Err(Error::InvalidInput(_))
            ),
            "schedule {id:?}"
        );
    }
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}
