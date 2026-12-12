//! Tests for activity upload.
use coros::{Coros, Error, Region, Session, MAX_FIT_BYTES};
use serde_json::json;
use wiremock::matchers::{header_regex, method, path, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .s3_endpoint(s.uri().parse().unwrap())
        .session(Session::new("tok", "u"))
        .build()
        .unwrap()
}

/// 12-byte FIT header with the ".FIT" marker, then some payload.
fn fit_bytes() -> Vec<u8> {
    let mut v = vec![12, 0x10, 0x00, 0x00, 4, 0, 0, 0, b'.', b'F', b'I', b'T'];
    v.extend_from_slice(&[1, 2, 3, 4, 5, 6]);
    v
}

fn sts_reply() -> ResponseTemplate {
    use base64::Engine;
    let creds = json!({
        "AccessKeyId": "AKIDTEST", "SecretAccessKey": "secrettest", "SessionToken": "tokTOKEN",
        "Bucket": "bkt", "Region": "us-west-1"
    });
    let enc = base64::engine::general_purpose::STANDARD.encode(creds.to_string());
    ResponseTemplate::new(200).set_body_json(json!({
        "code": 200, "msg": "success",
        "data": {"credentials": format!("{enc}ABCDEFGHIJKLMNOP"), "v": 1, "service": 3}
    }))
}

async fn mount_sts_and_s3(s: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/api/proxy/oss/sts"))
        .respond_with(sts_reply())
        .mount(s)
        .await;
    Mock::given(method("PUT"))
        .and(path_regex(r"^/fit_zip/u/[0-9a-f]{32}\.zip$"))
        .respond_with(ResponseTemplate::new(200))
        .mount(s)
        .await;
}

async fn ok(s: &MockServer) {
    mount_sts_and_s3(s).await;
    Mock::given(method("POST"))
        .and(path("/activity/fit/import"))
        .and(header_regex("content-type", "multipart/form-data"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"result":"0000","data":{"importId": "99"}})),
        )
        .mount(s)
        .await;
}

async fn request(s: &MockServer, m: &str) -> wiremock::Request {
    s.received_requests()
        .await
        .unwrap()
        .into_iter()
        .find(|r| r.method.as_str() == m && r.url.path() != "/api/proxy/oss/sts")
        .unwrap_or_else(|| panic!("no {m} request"))
}

#[tokio::test]
async fn valid_fit_goes_sts_then_signed_s3_put_then_import() {
    let s = MockServer::start().await;
    ok(&s).await;
    let data = client(&s).upload_fit("run.fit", fit_bytes()).await.unwrap();
    assert_eq!(data["importId"], "99");
    let methods: Vec<String> = s
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.method.to_string())
        .collect();
    assert_eq!(methods, ["GET", "PUT", "POST"]);

    let sts = &s.received_requests().await.unwrap()[0];
    let cookie = sts.headers.get("cookie").unwrap().to_str().unwrap();
    assert!(cookie.contains("CPL-coros-token=tok"));
    assert!(sts.headers.get("x-csrf-token").is_some());

    let put = request(&s, "PUT").await;
    let auth = put.headers.get("authorization").unwrap().to_str().unwrap();
    assert!(
        auth.starts_with("AWS4-HMAC-SHA256 Credential=AKIDTEST/"),
        "{auth}"
    );
    assert!(
        auth.contains("SignedHeaders=host;x-amz-content-sha256;x-amz-date;x-amz-security-token")
    );
    assert_eq!(put.headers.get("x-amz-security-token").unwrap(), "tokTOKEN");
    assert!(put.body.starts_with(b"PK\x03\x04"), "a zip");
    assert!(put.body.windows(8).any(|w| w == b"/run.fit".as_slice()));
    assert!(
        put.body.windows(6).any(|w| w == [1, 2, 3, 4, 5, 6]),
        "payload inside"
    );

    let imp = request(&s, "POST").await;
    let text = String::from_utf8_lossy(&imp.body).into_owned();
    assert!(text.contains("name=\"jsonParameter\""));
    assert!(text.contains("\"bucket\":\"bkt\""));
    assert!(text.contains("\"oriFileName\":\"run.fit\""));
    assert!(text.contains("\"object\":\"fit_zip/u/"));
    assert!(imp.headers.get("accessToken").is_some());
}

#[tokio::test]
async fn non_fit_files_are_refused_without_a_request() {
    let s = MockServer::start().await;
    let c = client(&s);
    let png = vec![
        0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0, 0, 0, 0, 0,
    ];
    assert!(matches!(
        c.upload_fit("a.png", png).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert!(matches!(
        c.upload_fit("a.fit", vec![1, 2, 3]).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert!(matches!(
        c.upload_fit("a.fit", vec![]).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn files_over_25_mb_are_refused() {
    let s = MockServer::start().await;
    let mut big = fit_bytes();
    big.resize(MAX_FIT_BYTES + 1, 0);
    assert!(matches!(
        client(&s).upload_fit("big.fit", big).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn a_file_of_exactly_the_limit_is_accepted() {
    let s = MockServer::start().await;
    ok(&s).await;
    let mut b = fit_bytes();
    b.resize(MAX_FIT_BYTES, 0);
    client(&s).upload_fit("max.fit", b).await.unwrap();
}

#[tokio::test]
async fn upload_from_disk_uses_the_file_name() {
    let s = MockServer::start().await;
    ok(&s).await;
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("morning.fit");
    std::fs::write(&p, fit_bytes()).unwrap();
    client(&s).upload_fit_file(&p).await.unwrap();
    let put = request(&s, "PUT").await;
    assert!(put.body.windows(11).any(|w| w == b"morning.fit".as_slice()));
}

#[tokio::test]
async fn missing_file_is_an_io_error() {
    let s = MockServer::start().await;
    let e = client(&s)
        .upload_fit_file("/no/such/file.fit")
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Io(_)));
}

#[tokio::test]
async fn server_error_is_reported() {
    let s = MockServer::start().await;
    mount_sts_and_s3(&s).await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"result":"5001","message":"duplicate"})),
        )
        .mount(&s)
        .await;
    let e = client(&s)
        .upload_fit("a.fit", fit_bytes())
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Api { ref message, .. } if message.starts_with("duplicate (/")));
}

#[tokio::test]
async fn header_marker_and_size_are_both_checked() {
    let s = MockServer::start().await;
    ok(&s).await;
    let c = client(&s);
    let mk = |size: u8, marker: &[u8; 4]| {
        let mut v = vec![size, 0x10, 0, 0, 4, 0, 0, 0];
        v.extend_from_slice(marker);
        v.extend_from_slice(&[1, 2, 3, 4, 5, 6]);
        v
    };
    assert!(
        c.upload_fit("a.fit", mk(14, b".FIT")).await.is_ok(),
        "14-byte header is fine"
    );
    assert!(matches!(
        c.upload_fit("a.fit", mk(12, b"XFIT")).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
    assert!(matches!(
        c.upload_fit("a.fit", mk(13, b".FIT")).await.unwrap_err(),
        Error::InvalidInput(_)
    ));
}

#[tokio::test]
async fn a_path_without_a_file_name_is_refused() {
    let s = MockServer::start().await;
    let e = client(&s).upload_fit_file("..").await.unwrap_err();
    assert!(matches!(e, Error::InvalidInput(_)), "{e:?}");
}

#[tokio::test]
async fn an_oversized_file_is_refused_before_it_is_read() {
    let s = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("big.fit");
    let f = std::fs::File::create(&p).unwrap();
    f.set_len(coros::MAX_FIT_BYTES as u64 + 1).unwrap();
    let e = Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("t", "u"))
        .build()
        .unwrap()
        .upload_fit_file(&p)
        .await
        .unwrap_err();
    assert!(matches!(e, Error::InvalidInput(_)), "{e:?}");
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}
