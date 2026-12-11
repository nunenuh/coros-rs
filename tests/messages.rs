//! Tests for messages.
use coros::{Coros, Error, MessageQuery, Region, Session};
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
async fn counts_are_read() {
    let s = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/genericmessage/countAll"))
        .respond_with(ok(
            json!({"count": 3, "messageCount": 2, "npsMessageCount": 0, "teamMessageCount": 1}),
        ))
        .mount(&s)
        .await;
    let c = client(&s).unread_count().await.unwrap();
    assert_eq!((c.total, c.messages, c.nps, c.team), (3, 2, 0, 1));
}

#[tokio::test]
async fn list_sends_the_web_apps_body_and_parses() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/genericmessage/querybygroup"))
        .and(body_json(
            json!({"readStatus": "", "startNo": 0, "size": 20, "typeList": [1,2,3,4,5]}),
        ))
        .respond_with(ok(json!([
            {"groupId": 77, "type": 3, "readStatus": 1, "contentText": "hi"},
            {"groupId": "88", "readStatus": 0},
            {"type": 1},
            "junk"
        ])))
        .mount(&s)
        .await;
    let m = client(&s).messages(&MessageQuery::default()).await.unwrap();
    assert_eq!(m.len(), 2);
    assert_eq!(m[0].group_id, "77");
    assert!(m[0].read);
    assert_eq!(m[0].text.as_deref(), Some("hi"));
    assert_eq!(m[1].group_id, "88");
    assert!(!m[1].read);
}

#[tokio::test]
async fn list_filters_are_sent_and_bad_input_is_refused() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/genericmessage/querybygroup"))
        .and(body_json(
            json!({"readStatus": 0, "startNo": 5, "size": 10, "typeList": [3,4]}),
        ))
        .respond_with(ok(json!(null)))
        .mount(&s)
        .await;
    let c = client(&s);
    let q = MessageQuery {
        start: 5,
        size: 10,
        read: Some(false),
        types: vec![3, 4],
    };
    assert_eq!(c.messages(&q).await.unwrap().len(), 0);
    for size in [0, 101] {
        let q = MessageQuery {
            size,
            ..Default::default()
        };
        assert!(matches!(c.messages(&q).await, Err(Error::InvalidInput(_))));
    }
}

#[tokio::test]
async fn read_and_delete_send_their_bodies() {
    let s = MockServer::start().await;
    for (p, b) in [
        ("/genericmessage/setread", json!({"groupIds": ["7"]})),
        ("/genericmessage/setread", json!({"forAll": 1})),
        (
            "/genericmessage/delete",
            json!({"forAll": 0, "groupIds": ["7"]}),
        ),
        ("/genericmessage/delete", json!({"forAll": 1})),
    ] {
        Mock::given(method("POST"))
            .and(path(p))
            .and(body_json(b))
            .respond_with(ok(json!(null)))
            .expect(1)
            .mount(&s)
            .await;
    }
    let c = client(&s);
    let ids = ["7".to_string()];
    c.mark_read(&ids).await.unwrap();
    c.mark_all_read().await.unwrap();
    c.delete_messages(&ids).await.unwrap();
    c.delete_all_messages().await.unwrap();
}

#[tokio::test]
async fn empty_or_bad_ids_are_refused() {
    let s = MockServer::start().await;
    let c = client(&s);
    assert!(matches!(
        c.mark_read(&[]).await,
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        c.delete_messages(&["a/b".to_string()]).await,
        Err(Error::InvalidInput(_))
    ));
}
