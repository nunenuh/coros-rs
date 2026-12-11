//! Tests for activity import.
use coros::{Coros, Error, ImportStatus, Region, Session};
use serde_json::json;
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u7"))
        .build()
        .unwrap()
}

fn ok(data: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"result": "0000", "data": data}))
}

#[tokio::test]
async fn jobs_are_listed_with_the_web_apps_body() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/fit/getImportSportList"))
        .and(body_json(json!({"size": 10})))
        .respond_with(ok(json!([
            {"id": 123456789012345678i64, "idString": "123456789012345678", "md5": "m1",
             "originalFilename": "a.fit", "status": 2, "size": 100, "finishSize": 100,
             "createTime": 1700000000},
            {"id": "55", "md5": "m2", "originalFilename": "b.fit", "status": -1},
            {"id": 9, "status": 7},
            "junk"
        ])))
        .expect(1)
        .mount(&s)
        .await;
    let jobs = client(&s).import_jobs(10).await.unwrap();
    assert_eq!(jobs.len(), 3);
    assert_eq!(jobs[0].id, "123456789012345678", "ids stay exact text");
    assert_eq!(jobs[0].status, ImportStatus::Done);
    assert_eq!(jobs[0].filename.as_deref(), Some("a.fit"));
    assert_eq!(jobs[0].size, Some(100));
    assert_eq!(jobs[1].id, "55");
    assert_eq!(jobs[1].status, ImportStatus::Failed);
    assert_eq!(jobs[2].status, ImportStatus::Other(7));
}

#[tokio::test]
async fn a_missing_list_is_empty() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/fit/getImportSportList"))
        .respond_with(ok(json!({})))
        .mount(&s)
        .await;
    assert_eq!(client(&s).import_jobs(10).await.unwrap().len(), 0);
}

#[tokio::test]
async fn delete_sends_the_import_id() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/fit/deleteSportImport"))
        .and(body_json(json!({"importId": "55"})))
        .respond_with(ok(json!(null)))
        .expect(1)
        .mount(&s)
        .await;
    client(&s).delete_import("55").await.unwrap();
}

#[tokio::test]
async fn bad_input_makes_no_request() {
    let s = MockServer::start().await;
    let c = client(&s);
    for n in [0usize, 101] {
        assert!(
            matches!(c.import_jobs(n).await, Err(Error::InvalidInput(_))),
            "{n}"
        );
    }
    for id in ["", "../x", "a b"] {
        assert!(
            matches!(c.delete_import(id).await, Err(Error::InvalidInput(_))),
            "{id}"
        );
    }
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn rejection_comes_back_as_api() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/fit/deleteSportImport"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"result": "1001", "message": "x"})),
        )
        .mount(&s)
        .await;
    let e = client(&s).delete_import("5").await.unwrap_err();
    assert!(matches!(e, Error::Api { .. }), "{e:?}");
}
