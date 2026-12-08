use actix_probe::start;
use probe_support::{
    TOKEN, assert_port_released, expect_close, expect_pong, https_request, next_event, ping,
    ws_connect,
};

const NAVIGATION: &str = "/api/v1/navigation";

#[tokio::test]
async fn authenticated_command_returns_204() {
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
    assert!(response.body.is_empty());
    server.shutdown().await;
}

#[tokio::test]
async fn missing_and_wrong_tokens_return_401() {
    let server = start().await.unwrap();
    for token in [None, Some("wrong-token")] {
        let response = https_request(
            &server.tls,
            server.addr,
            "POST",
            NAVIGATION,
            token,
            Some(r#"{"key":"up"}"#),
        )
        .await
        .unwrap();
        assert_eq!(response.status, 401);
        assert_eq!(
            response.headers.get("www-authenticate").unwrap(),
            "Bearer"
        );
        let body: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
        assert_eq!(body["error"]["code"], "invalid_token");
    }
    server.shutdown().await;
}

#[tokio::test]
async fn websocket_sends_authenticated_event_and_pong() {
    let server = start().await.unwrap();
    let mut ws = ws_connect(&server.tls, server.addr, Some(TOKEN))
        .await
        .unwrap();
    let event = next_event(&mut ws).await;
    assert_eq!(event["event"], "playback.state");
    assert_eq!(event["revision"], 1);
    assert_eq!(event["data"]["state"], "paused");
    assert_eq!(event["data"]["volume"], 35);
    ping(&mut ws).await;
    expect_pong(&mut ws).await;
    server.shutdown().await;
}

#[tokio::test]
async fn websocket_rejects_missing_and_wrong_tokens() {
    let server = start().await.unwrap();
    for token in [None, Some("wrong-token")] {
        let error = ws_connect(&server.tls, server.addr, token)
            .await
            .expect_err("handshake must fail");
        match error {
            tokio_tungstenite::tungstenite::Error::Http(response) => {
                assert_eq!(response.status(), 401)
            }
            other => panic!("expected HTTP 401 before upgrade, got {other:?}"),
        }
    }
    server.shutdown().await;
}

#[tokio::test]
async fn shutdown_closes_wss_with_1001_and_releases_port() {
    let server = start().await.unwrap();
    let addr = server.addr;
    let mut ws = ws_connect(&server.tls, addr, Some(TOKEN)).await.unwrap();
    let event = next_event(&mut ws).await;
    assert_eq!(event["event"], "playback.state");

    server.shutdown().await;
    assert_eq!(expect_close(&mut ws).await, 1001);
    assert_port_released(addr).await;
}
