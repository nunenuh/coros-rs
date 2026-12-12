//! Tests for two factor.
#![cfg(feature = "experimental")]

use coros::{Coros, Error, LoginOutcome, Region};
use serde_json::{json, Value};
use wiremock::matchers::{body_partial_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn ok(v: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":v}))
}

fn builder(s: &MockServer) -> coros::CorosBuilder {
    Coros::builder().region(Region::Custom(s.uri().parse().unwrap()))
}

fn challenge() -> Value {
    json!({"loginTicket":"TICKET-123","appKey":"APPKEY-9","account":"verify-id","accountType2fa":1,"regionId":1,"userId":77})
}

async fn login_needs_code(s: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/account/login"))
        .respond_with(ok(challenge()))
        .mount(s)
        .await;
}

async fn pending(s: &MockServer) -> coros::PendingLogin {
    match builder(s).begin_login("me@x.y", "pw").await.unwrap() {
        LoginOutcome::NeedsCode(p) => *p,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_normal_login_is_ready_without_a_code() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/account/login"))
        .respond_with(ok(json!({"accessToken":"tok","userId":"u1"})))
        .mount(&s)
        .await;
    match builder(&s).begin_login("me@x.y", "pw").await.unwrap() {
        LoginOutcome::Ready(c) => assert_eq!(c.session().unwrap().access_token(), "tok"),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_challenge_is_returned_not_failed() {
    let s = MockServer::start().await;
    login_needs_code(&s).await;
    let _ = pending(&s).await;
}

#[tokio::test]
async fn an_incomplete_challenge_is_an_error() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ok(json!({"loginTicket":"t"})))
        .mount(&s)
        .await;
    let e = builder(&s).begin_login("a", "b").await.unwrap_err();
    assert!(
        matches!(e, Error::Api { ref code, .. } if code == "2fa-incomplete"),
        "{e:?}"
    );
}

#[tokio::test]
async fn send_code_posts_the_verification_identity_not_the_email() {
    let s = MockServer::start().await;
    login_needs_code(&s).await;
    Mock::given(method("POST"))
        .and(path("/account/captcha"))
        .and(header("yfheader", r#"{"language":"en-US"}"#))
        .and(body_partial_json(
            json!({"account":"verify-id","codeType":20,"lengthType":2,"accountType":"1"}),
        ))
        .respond_with(ok(Value::Null))
        .expect(1)
        .mount(&s)
        .await;
    pending(&s).await.send_code().await.unwrap();
}

#[tokio::test]
async fn account_type_defaults_to_2() {
    let s = MockServer::start().await;
    let mut c = challenge();
    c.as_object_mut().unwrap().remove("accountType2fa");
    Mock::given(method("POST"))
        .and(path("/account/login"))
        .respond_with(ok(c))
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path("/account/captcha"))
        .and(body_partial_json(json!({"accountType":"2"})))
        .respond_with(ok(Value::Null))
        .expect(1)
        .mount(&s)
        .await;
    pending(&s).await.send_code().await.unwrap();
}

#[tokio::test]
async fn verify_posts_ticket_app_key_and_code_and_returns_a_working_client() {
    let s = MockServer::start().await;
    login_needs_code(&s).await;
    Mock::given(method("POST"))
        .and(path("/account/2fa/login/verify"))
        .and(body_partial_json(
            json!({"loginTicket":"TICKET-123","appKey":"APPKEY-9","code":"123456"}),
        ))
        .respond_with(ok(
            json!({"accessToken":"real-token","userId":"u9","regionId":1}),
        ))
        .expect(1)
        .mount(&s)
        .await;
    let c = pending(&s).await.verify("123456").await.unwrap();
    let sess = c.session().unwrap();
    assert_eq!(sess.access_token(), "real-token");
    assert_eq!(sess.user_id(), "u9");
}

#[tokio::test]
async fn verify_falls_back_to_the_challenge_user_id() {
    let s = MockServer::start().await;
    login_needs_code(&s).await;
    Mock::given(method("POST"))
        .and(path("/account/2fa/login/verify"))
        .respond_with(ok(json!({"accessToken":"t"})))
        .mount(&s)
        .await;
    let c = pending(&s).await.verify("000000").await.unwrap();
    assert_eq!(c.session().unwrap().user_id(), "77");
}

#[tokio::test]
async fn codes_must_be_six_digits_and_make_no_request() {
    let s = MockServer::start().await;
    login_needs_code(&s).await;
    for bad in ["", "12345", "1234567", "12345a", " 123456"] {
        let p = pending(&s).await;
        let before = s.received_requests().await.unwrap().len();
        assert!(
            matches!(p.verify(bad).await.unwrap_err(), Error::InvalidInput(_)),
            "{bad:?}"
        );
        assert_eq!(
            s.received_requests().await.unwrap().len(),
            before,
            "no request for {bad:?}"
        );
    }
}

#[tokio::test]
async fn a_wrong_code_surfaces_the_servers_answer() {
    let s = MockServer::start().await;
    login_needs_code(&s).await;
    Mock::given(method("POST"))
        .and(path("/account/2fa/login/verify"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"result":"1xxx","message":"code wrong"})),
        )
        .mount(&s)
        .await;
    let e = pending(&s).await.verify("111111").await.unwrap_err();
    assert!(
        matches!(e, Error::Api { ref message, .. } if message.starts_with("code wrong (/")),
        "{e:?}"
    );
}

#[tokio::test]
async fn verify_without_a_token_is_a_decode_error() {
    let s = MockServer::start().await;
    login_needs_code(&s).await;
    Mock::given(method("POST"))
        .and(path("/account/2fa/login/verify"))
        .respond_with(ok(json!({})))
        .mount(&s)
        .await;
    let e = pending(&s).await.verify("111111").await.unwrap_err();
    assert!(matches!(e, Error::Decode { .. }), "{e:?}");
}

#[tokio::test]
async fn the_debug_output_hides_the_ticket_and_key() {
    let s = MockServer::start().await;
    login_needs_code(&s).await;
    let d = format!("{:?}", pending(&s).await);
    assert!(!d.contains("TICKET-123") && !d.contains("APPKEY-9"), "{d}");
}
