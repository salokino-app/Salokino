use actix_probe::start;
use probe_support::{TOKEN, https_request};

const NAVIGATION: &str = "/api/v1/navigation";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn starts_on_a_multi_thread_tokio_runtime() {
    let server = start().await.unwrap();
    let response = https_request(
        &server.tls,
        server.addr,
        "POST",
        NAVIGATION,
        Some(TOKEN),
        Some(r#"{"key":"up"}"#),
    )
    .await
    .unwrap();
    assert_eq!(response.status, 204);
    server.shutdown().await;
}
