//! Tests for activity edit.
use coros::{ActivityEdit, Coros, Error, Region, Session};
use serde_json::{json, Value};
use wiremock::matchers::{body_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u7"))
        .build()
        .unwrap()
}

fn ok() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"result": "0000", "message": "OK"}))
}

#[tokio::test]
async fn rename_sends_the_web_apps_body() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/update"))
        .and(body_json(
            json!({"type": 1, "labelId": "42", "name": "Morning run"}),
        ))
        .respond_with(ok())
        .expect(1)
        .mount(&s)
        .await;
    client(&s)
        .rename_activity("42", "Morning run")
        .await
        .unwrap();
}

#[tokio::test]
async fn feeling_and_note_send_the_web_apps_body() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/update"))
        .and(body_json(
            json!({"labelId": "42", "feelType": 3, "sportNote": "legs heavy"}),
        ))
        .respond_with(ok())
        .expect(1)
        .mount(&s)
        .await;
    client(&s)
        .update_activity("42", &ActivityEdit::new().feel(3).note("legs heavy"))
        .await
        .unwrap();
}

#[tokio::test]
async fn a_name_and_a_note_go_as_two_requests() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/update"))
        .respond_with(ok())
        .expect(2)
        .mount(&s)
        .await;
    client(&s)
        .update_activity("42", &ActivityEdit::new().name("A").note("b"))
        .await
        .unwrap();
    let bodies: Vec<Value> = s
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.body_json().unwrap())
        .collect();
    assert_eq!(bodies[0], json!({"type": 1, "labelId": "42", "name": "A"}));
    assert_eq!(bodies[1], json!({"labelId": "42", "sportNote": "b"}));
}

#[tokio::test]
async fn bad_input_makes_no_request() {
    let s = MockServer::start().await;
    let c = client(&s);
    for name in ["", "   ", &"x".repeat(201)] {
        assert!(matches!(
            c.rename_activity("42", name).await,
            Err(Error::InvalidInput(_))
        ));
    }
    assert!(matches!(
        c.rename_activity("", "ok").await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.rename_activity("../x", "ok").await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.update_activity("42", &ActivityEdit::new()).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.update_activity("42", &ActivityEdit::new().note(&"x".repeat(10_001)))
            .await,
        Err(Error::InvalidInput(_))
    ));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn rejection_comes_back_as_api() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/update"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"result": "1001", "message": "Service exceptions"})),
        )
        .mount(&s)
        .await;
    let e = client(&s).rename_activity("42", "x").await.unwrap_err();
    assert!(matches!(e, Error::Api { .. }), "{e:?}");
}
