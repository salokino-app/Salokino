//! Shared TLS and protocol helpers for the ADR-006 framework probes.

use std::{error::Error, net::SocketAddr, sync::Arc};

use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use http_body_util::{BodyExt, Full};
use hyper::Request;
use hyper_util::rt::TokioIo;
use rcgen::{CertificateParams, KeyPair};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{
    ClientConfig, DigitallySignedStruct, Error as RustlsError, ServerConfig, SignatureScheme,
};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{WebSocketStream, client_async};

pub const TOKEN: &str = "spike-token";
pub const EVENT: &str = r#"{"event":"playback.state","revision":1,"data":{"state":"paused","volume":35}}"#;

pub struct TlsMaterial {
    pub cert_der: Vec<u8>,
    pub key_der: Vec<u8>,
}

/// A self-signed certificate for `localhost` and `127.0.0.1`.
///
/// The probe client pins this exact certificate, matching the fingerprint
/// pinning chosen for pairing. Production certificate provisioning is out of
/// scope.
pub fn generate_tls() -> TlsMaterial {
    let key = KeyPair::generate().expect("generate key");
    let params = CertificateParams::new(vec!["localhost".into(), "127.0.0.1".into()])
        .expect("certificate parameters");
    let cert = params.self_signed(&key).expect("self-signed certificate");
    TlsMaterial {
        cert_der: cert.der().to_vec(),
        key_der: key.serialize_der(),
    }
}

pub fn server_config(tls: &TlsMaterial) -> Arc<ServerConfig> {
    let cert = CertificateDer::from(tls.cert_der.clone());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(tls.key_der.clone()));
    let mut config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .expect("server certificate");
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Arc::new(config)
}

pub fn client_config(tls: &TlsMaterial) -> Arc<ClientConfig> {
    Arc::new(
        ClientConfig::builder()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(PinnedCert {
                cert_der: tls.cert_der.clone(),
            }))
            .with_no_client_auth(),
    )
}

/// Pins the exact self-signed certificate presented by the probe server.
#[derive(Debug)]
struct PinnedCert {
    cert_der: Vec<u8>,
}

#[allow(deprecated)]
impl ServerCertVerifier for PinnedCert {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, RustlsError> {
        if end_entity.as_ref() == self.cert_der {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(RustlsError::InvalidCertificate(
                rustls::CertificateError::ApplicationVerificationFailure,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &rustls::crypto::ring::default_provider().signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &rustls::crypto::ring::default_provider().signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::crypto::ring::default_provider()
            .signature_verification_algorithms
            .supported_schemes()
    }
}

pub struct HttpResponse {
    pub status: u16,
    pub headers: hyper::HeaderMap,
    pub body: Bytes,
}

/// Send one HTTPS request over a fresh loopback connection.
pub async fn https_request(
    tls: &TlsMaterial,
    addr: SocketAddr,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<&str>,
) -> Result<HttpResponse, Box<dyn Error>> {
    let tcp = TcpStream::connect(addr).await?;
    let domain = ServerName::try_from("127.0.0.1")?;
    let stream = TlsConnector::from(client_config(tls))
        .connect(domain, tcp)
        .await?;
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream)).await?;
    tokio::spawn(async move {
        let _ = connection.await;
    });

    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header("host", format!("127.0.0.1:{}", addr.port()));
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    if body.is_some() {
        builder = builder.header("content-type", "application/json");
    }
    let request = builder.body(Full::new(Bytes::from(body.unwrap_or_default().to_owned())))?;
    let response = sender.send_request(request).await?;
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let body = response.into_body().collect().await?.to_bytes();
    Ok(HttpResponse {
        status,
        headers,
        body,
    })
}

pub type ClientWebSocket = WebSocketStream<tokio_rustls::client::TlsStream<TcpStream>>;

/// Open a WSS connection. A missing or wrong token fails the handshake.
pub async fn ws_connect(
    tls: &TlsMaterial,
    addr: SocketAddr,
    token: Option<&str>,
) -> Result<ClientWebSocket, tokio_tungstenite::tungstenite::Error> {
    let tcp = TcpStream::connect(addr)
        .await
        .map_err(tokio_tungstenite::tungstenite::Error::Io)?;
    let domain = ServerName::try_from("127.0.0.1")
        .expect("IP server name")
        .to_owned();
    let stream = TlsConnector::from(client_config(tls))
        .connect(domain, tcp)
        .await
        .expect("TLS handshake");

    let mut builder = Request::builder()
        .uri(format!("wss://127.0.0.1:{}/api/v1/events", addr.port()))
        .header("host", format!("127.0.0.1:{}", addr.port()))
        .header("connection", "upgrade")
        .header("upgrade", "websocket")
        .header("sec-websocket-version", "13")
        .header("sec-websocket-key", "dGhlIHNhbXBsZSBub25jZQ==");
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let request = builder.body(()).expect("websocket request");
    client_async(request, stream).await.map(|(socket, _)| socket)
}

pub async fn next_event(ws: &mut ClientWebSocket) -> serde_json::Value {
    loop {
        match ws.next().await {
            Some(Ok(Message::Text(text))) => {
                return serde_json::from_str(&text).expect("event JSON");
            }
            Some(Ok(Message::Ping(_))) => continue,
            other => panic!("expected a text event, got {other:?}"),
        }
    }
}

pub async fn expect_close(ws: &mut ClientWebSocket) -> u16 {
    loop {
        match ws.next().await {
            Some(Ok(Message::Close(Some(frame)))) => return u16::from(frame.code),
            Some(Ok(Message::Ping(_))) => continue,
            other => panic!("expected a close frame, got {other:?}"),
        }
    }
}

pub async fn ping(ws: &mut ClientWebSocket) {
    ws.send(Message::Ping(Bytes::from_static(b"probe")))
        .await
        .expect("send ping");
}

pub async fn expect_pong(ws: &mut ClientWebSocket) {
    loop {
        match ws.next().await {
            Some(Ok(Message::Pong(payload))) => {
                assert_eq!(payload.as_ref(), b"probe");
                return;
            }
            Some(Ok(Message::Ping(_))) => continue,
            other => panic!("expected a pong frame, got {other:?}"),
        }
    }
}

/// The listener must be closed after graceful shutdown.
pub async fn assert_port_released(addr: SocketAddr) {
    tokio::net::TcpListener::bind(addr)
        .await
        .expect("port should be released after shutdown");
}
