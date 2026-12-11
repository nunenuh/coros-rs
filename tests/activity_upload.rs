use coros::{Coros, Error, Region, Session, MAX_FIT_BYTES};
use serde_json::json;
use wiremock::matchers::{header_regex, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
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

async fn ok(s: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/activity/fit/import"))
        .and(header_regex("content-type", "multipart/form-data"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"result":"0000","data":{"imported": 1}})),
        )
        .mount(s)
        .await;
}

#[tokio::test]
async fn valid_fit_makes_one_multipart_request_with_the_bytes() {
    let s = MockServer::start().await;
    ok(&s).await;
    let data = client(&s).upload_fit("run.fit", fit_bytes()).await.unwrap();
    assert_eq!(data["imported"], 1);
    let reqs = s.received_requests().await.unwrap();
    assert_eq!(reqs.len(), 1);
    let body = &reqs[0].body;
    assert!(
        body.windows(8)
            .any(|w| w == b"run.fit\"".as_slice() || w == b"run.fit".as_slice()),
        "file name present"
    );
    assert!(
        body.windows(6).any(|w| w == [1, 2, 3, 4, 5, 6]),
        "payload present"
    );
    assert!(reqs[0].headers.get("accessToken").is_some());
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
    assert!(s.received_requests().await.unwrap().is_empty());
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
    assert!(s.received_requests().await.unwrap().is_empty());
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
    let body = &s.received_requests().await.unwrap()[0].body;
    assert!(body.windows(11).any(|w| w == b"morning.fit".as_slice()));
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
    assert!(matches!(e, Error::Api { ref message, .. } if message == "duplicate"));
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
    assert!(s.received_requests().await.unwrap().is_empty());
}
