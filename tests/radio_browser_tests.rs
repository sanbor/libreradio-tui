//! Integration tests for `RadioBrowserService` against a mock HTTP server.
//! These never touch the real Radio Browser API.

use libreradio_tui::models::AppError;
use libreradio_tui::services::RadioBrowserService;
use mockito::Matcher;

const FIXTURE: &str = include_str!("fixtures/top_stations.json");
const TOPCLICK_PATH: &str = "/json/stations/topclick";

#[tokio::test]
async fn fetch_top_by_clicks_parses_stations() {
    let mut server = mockito::Server::new_async().await;
    let mock = server
        .mock("GET", TOPCLICK_PATH)
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("limit".into(), "50".into()),
            Matcher::UrlEncoded("hidebroken".into(), "true".into()),
        ]))
        .with_status(200)
        .with_header("content-type", "application/json")
        .with_body(FIXTURE)
        .create_async()
        .await;

    let service = RadioBrowserService::with_servers(vec![server.url()]);
    let stations = service
        .fetch_top_by_clicks(50)
        .await
        .expect("fetch should succeed");

    mock.assert_async().await;
    assert_eq!(stations.len(), 2);

    let first = &stations[0];
    assert_eq!(first.name, "Radio Uno");
    assert_eq!(first.stream_url(), Some("http://stream.example/uno.mp3"));
    assert_eq!(first.bitrate_label(), "128k");
    assert!(first.is_online());
    assert_eq!(first.flag_emoji().as_deref(), Some("🇦🇷"));

    // Second station exercises the empty-string normalizations.
    let second = &stations[1];
    assert_eq!(second.stream_url(), Some("http://stream.example/dos"));
    assert_eq!(second.favicon_https(), None);
    assert_eq!(second.bitrate_label(), "—");
    assert!(!second.is_online());
}

#[tokio::test]
async fn http_error_maps_to_server_error() {
    let mut server = mockito::Server::new_async().await;
    // Single server: the initial attempt plus one retry both hit it.
    let mock = server
        .mock("GET", TOPCLICK_PATH)
        .match_query(Matcher::Any)
        .with_status(500)
        .expect(2)
        .create_async()
        .await;

    let service = RadioBrowserService::with_servers(vec![server.url()]);
    let err = service.fetch_top_by_clicks(50).await.unwrap_err();

    mock.assert_async().await;
    assert!(matches!(err, AppError::ServerError(500)), "got {err:?}");
}

#[tokio::test]
async fn rotates_to_next_server_on_failure() {
    let mut bad = mockito::Server::new_async().await;
    let bad_mock = bad
        .mock("GET", TOPCLICK_PATH)
        .match_query(Matcher::Any)
        .with_status(500)
        .expect(1)
        .create_async()
        .await;

    let mut good = mockito::Server::new_async().await;
    let good_mock = good
        .mock("GET", TOPCLICK_PATH)
        .match_query(Matcher::Any)
        .with_status(200)
        .with_body(FIXTURE)
        .expect(1)
        .create_async()
        .await;

    let service = RadioBrowserService::with_servers(vec![bad.url(), good.url()]);
    let stations = service
        .fetch_top_by_clicks(50)
        .await
        .expect("should succeed after rotating to the good server");

    bad_mock.assert_async().await;
    good_mock.assert_async().await;
    assert_eq!(stations.len(), 2);
}

#[tokio::test]
async fn malformed_json_maps_to_decoding_failed() {
    let mut server = mockito::Server::new_async().await;
    let _mock = server
        .mock("GET", TOPCLICK_PATH)
        .match_query(Matcher::Any)
        .with_status(200)
        .with_body("this is not json")
        .create_async()
        .await;

    let service = RadioBrowserService::with_servers(vec![server.url()]);
    let err = service.fetch_top_by_clicks(50).await.unwrap_err();

    assert!(matches!(err, AppError::DecodingFailed(_)), "got {err:?}");
}

#[tokio::test]
async fn no_servers_yields_no_servers_available() {
    let service = RadioBrowserService::with_servers(vec![]);
    let err = service.fetch_top_by_clicks(50).await.unwrap_err();
    assert!(matches!(err, AppError::NoServersAvailable), "got {err:?}");
}
