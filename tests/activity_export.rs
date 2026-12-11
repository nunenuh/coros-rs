//! Tests for activity export.
use coros::{Coros, Error, ExportFileType, Region, Session};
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

fn reply(code: &str) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .set_body_json(json!({"result": code, "message": "m", "data": {"email": "a@b.co"}}))
}

#[tokio::test]
async fn the_web_apps_body_is_sent_and_30013_is_success() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/createExportTask"))
        .and(body_json(json!({"fileType": 4, "email": "a@b.co"})))
        .respond_with(reply("30013"))
        .expect(1)
        .mount(&s)
        .await;
    client(&s)
        .create_export_task(ExportFileType::Fit, "a@b.co")
        .await
        .unwrap();
}

#[tokio::test]
async fn tcx_is_file_type_3() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/activity/createExportTask"))
        .and(body_json(json!({"fileType": 3, "email": "a@b.co"})))
        .respond_with(reply("0000"))
        .expect(1)
        .mount(&s)
        .await;
    client(&s)
        .create_export_task(ExportFileType::Tcx, "a@b.co")
        .await
        .unwrap();
}

#[tokio::test]
async fn other_codes_come_back_as_api() {
    let s = MockServer::start().await;
    for code in ["30014", "30015", "1001"] {
        Mock::given(method("POST"))
            .and(path("/activity/createExportTask"))
            .respond_with(reply(code))
            .up_to_n_times(1)
            .mount(&s)
            .await;
        let e = client(&s)
            .create_export_task(ExportFileType::Fit, "a@b.co")
            .await
            .unwrap_err();
        assert!(
            matches!(&e, Error::Api { code: c, .. } if c == code),
            "{e:?}"
        );
    }
}

#[tokio::test]
async fn a_bad_email_makes_no_request() {
    let s = MockServer::start().await;
    let c = client(&s);
    for email in [
        "",
        "plain",
        "a@b",
        "a b@c.de",
        "a@@b.co",
        &format!("{}@b.co", "x".repeat(250)),
    ] {
        assert!(
            matches!(
                c.create_export_task(ExportFileType::Fit, email).await,
                Err(Error::InvalidInput(_))
            ),
            "{email}"
        );
    }
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}
