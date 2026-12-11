//! Tests for activity download.
use coros::{Coros, Error, FileType, Region, Session, SportType};
use serde_json::json;
use tokio::io::AsyncWriteExt;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const BYTES: [u8; 4] = [0x0E, 0x10, 0x00, 0xFF];

fn client(s: &MockServer) -> Coros {
    Coros::builder()
        .region(Region::Custom(s.uri().parse().unwrap()))
        .session(Session::new("tok", "u"))
        .build()
        .unwrap()
}

async fn link(s: &MockServer, file_url: &str) {
    Mock::given(method("POST"))
        .and(path("/activity/detail/download"))
        .and(query_param("labelId", "42"))
        .and(query_param("sportType", "100"))
        .and(query_param("fileType", "4"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"result":"0000","data":{"fileUrl": file_url}})),
        )
        .mount(s)
        .await;
}

async fn file(s: &MockServer, status: u16) {
    Mock::given(method("GET"))
        .and(path("/files/a.fit"))
        .respond_with(ResponseTemplate::new(status).set_body_bytes(BYTES.to_vec()))
        .mount(s)
        .await;
}

#[test]
fn file_type_codes_and_extensions() {
    let all = [
        (FileType::Csv, 0, "csv"),
        (FileType::Gpx, 1, "gpx"),
        (FileType::Kml, 2, "kml"),
        (FileType::Tcx, 3, "tcx"),
        (FileType::Fit, 4, "fit"),
    ];
    for (t, c, e) in all {
        assert_eq!(t.code(), c);
        assert_eq!(t.extension(), e);
    }
}

#[tokio::test]
async fn bytes_round_trip_and_no_token_on_the_file_request() {
    let s = MockServer::start().await;
    link(&s, &format!("{}/files/a.fit", s.uri())).await;
    file(&s, 200).await;
    let got = client(&s)
        .download("42", SportType::Run, FileType::Fit)
        .await
        .unwrap();
    assert_eq!(got, BYTES);
    let reqs = s.received_requests().await.unwrap();
    let file_req = reqs
        .iter()
        .find(|r| r.url.path() == "/files/a.fit")
        .unwrap();
    assert!(file_req.headers.get("accessToken").is_none());
    assert!(file_req.headers.get("yfheader").is_none());
    let link_req = reqs
        .iter()
        .find(|r| r.url.path() == "/activity/detail/download")
        .unwrap();
    assert!(link_req.headers.get("accessToken").is_some());
}

#[tokio::test]
async fn relative_file_url_is_joined_with_the_base() {
    let s = MockServer::start().await;
    link(&s, "/files/a.fit").await;
    file(&s, 200).await;
    assert_eq!(
        client(&s)
            .download("42", SportType::Run, FileType::Fit)
            .await
            .unwrap(),
        BYTES
    );
}

#[tokio::test]
async fn plain_http_remote_url_is_refused() {
    let s = MockServer::start().await;
    link(&s, "http://example.com/a.fit").await;
    let e = client(&s)
        .export_url("42", SportType::Run, FileType::Fit)
        .await
        .unwrap_err();
    assert!(matches!(e, Error::InvalidInput(_)), "{e:?}");
}

#[tokio::test]
async fn missing_file_url_is_decode_error() {
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"result":"0000","data":{}})))
        .mount(&s)
        .await;
    let e = client(&s)
        .export_url("42", SportType::Run, FileType::Fit)
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Decode { .. }), "{e:?}");
}

#[tokio::test]
async fn not_found_on_the_file_is_status_error() {
    let s = MockServer::start().await;
    link(&s, &format!("{}/files/a.fit", s.uri())).await;
    file(&s, 404).await;
    let e = client(&s)
        .download("42", SportType::Run, FileType::Fit)
        .await
        .unwrap_err();
    assert!(matches!(e, Error::Status { status: 404, .. }), "{e:?}");
}

#[tokio::test]
async fn empty_id_makes_no_request() {
    let s = MockServer::start().await;
    let e = client(&s)
        .download("", SportType::Run, FileType::Fit)
        .await
        .unwrap_err();
    assert!(matches!(e, Error::InvalidInput(_)));
    assert_eq!(s.received_requests().await.unwrap().len(), 0);
}

#[tokio::test]
async fn download_to_writes_the_file_and_leaves_no_temp() {
    let s = MockServer::start().await;
    link(&s, &format!("{}/files/a.fit", s.uri())).await;
    file(&s, 200).await;
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("a.fit");
    client(&s)
        .download_to("42", SportType::Run, FileType::Fit, &p)
        .await
        .unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), BYTES);
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
}

#[tokio::test]
async fn broken_stream_leaves_no_file() {
    // A server that promises 100 bytes, sends 4, then hangs up.
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut sock, _) = l.accept().await.unwrap();
        let mut buf = [0u8; 1024];
        let _ = tokio::io::AsyncReadExt::read(&mut sock, &mut buf).await;
        sock.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nabcd")
            .await
            .unwrap();
        drop(sock);
    });
    let s = MockServer::start().await;
    link(&s, &format!("http://{addr}/files/a.fit")).await;
    let d = tempfile::tempdir().unwrap();
    let p = d.path().join("a.fit");
    let r = client(&s)
        .download_to("42", SportType::Run, FileType::Fit, &p)
        .await;
    assert!(r.is_err());
    assert!(!p.exists());
    assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn file_urls_pointing_at_private_addresses_are_refused() {
    for url in [
        "https://169.254.169.254/latest/meta-data",
        "https://10.0.0.5/x",
        "https://192.168.1.1/x",
        "https://172.16.0.1/x",
        "https://[::1]/x",
        "https://[fd00::1]/x",
        "https://0.0.0.0/x",
    ] {
        let s = MockServer::start().await;
        link(&s, url).await;
        let e = client(&s)
            .export_url("42", coros::SportType::Run, coros::FileType::Fit)
            .await
            .unwrap_err();
        assert!(matches!(e, coros::Error::InvalidInput(_)), "{url}: {e:?}");
    }
}
