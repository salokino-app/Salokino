//! The HTTPS and WSS server paired phones talk to (ADR-006): axum over rustls.
//! Every request but `POST /pair` needs a device token, checked before any
//! data is read or a socket upgraded.

use std::{
    collections::HashMap,
    net::{IpAddr, Ipv6Addr, SocketAddr, TcpListener},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use axum::{
    Extension, Router,
    body::Bytes,
    extract::{
        ConnectInfo, DefaultBodyLimit, Request, State, WebSocketUpgrade,
        ws::{CloseFrame, Message, WebSocket, close_code},
    },
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use axum_server::{Handle, tls_rustls::RustlsConfig};
use hyper_util::rt::TokioTimer;
use rusqlite::Connection;
use serde_json::json;
use socket2::{Domain, Protocol, Socket, Type};
use tokio::{sync::broadcast, time};
use zeroize::Zeroizing;

use super::{
    control::{SharedPublisher, Tv},
    error::{ApiError, Body, json_body},
    identity::Identity,
    pairing::{self, PairError, Pairing},
    share,
};
use crate::{auth::Auth, library::Library};

/// Preferred port; another one is taken when it is busy.
pub const PORT: u16 = 8443;
/// Events a connection may be late by before it is closed (1013).
const EVENT_BUFFER: usize = 64;
const MAX_BODY: usize = 16 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// A song takes longer to arrive; silence in it is timed on its own.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const SOCKETS_PER_DEVICE: usize = 4;
/// Pairing and unauthenticated requests one address may make per minute.
const UNAUTHENTICATED_PER_MINUTE: u32 = 20;

/// What the event hub sends to every socket, in order.
#[derive(Clone, Debug)]
pub enum Signal {
    Event(Arc<str>),
    Revoked(i64),
    Shutdown,
}

/// Publishes to the connected phones.
#[derive(Clone)]
pub struct Hub {
    sender: broadcast::Sender<Signal>,
    /// The revision of the last event, shared with the state snapshot.
    revision: Arc<Mutex<u64>>,
}

impl Default for Hub {
    fn default() -> Self {
        Self {
            sender: broadcast::channel(EVENT_BUFFER).0,
            revision: Arc::default(),
        }
    }
}

impl Hub {
    fn lock(&self) -> MutexGuard<'_, u64> {
        self.revision.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Sends an event under the next revision. The lock keeps the delivery
    /// order equal to the revision order.
    pub fn publish(&self, event: &str, data: serde_json::Value) {
        let mut revision = self.lock();
        *revision += 1;
        let message = json!({"event": event, "revision": *revision, "data": data});
        let _ = self
            .sender
            .send(Signal::Event(format!("{message}\n").into()));
    }

    pub fn revision(&self) -> u64 {
        *self.lock()
    }

    /// The sockets subscribed right now.
    pub fn listeners(&self) -> usize {
        self.sender.receiver_count()
    }

    pub fn revoke(&self, device: i64) {
        let _ = self.sender.send(Signal::Revoked(device));
    }

    pub fn shutdown(&self) {
        let _ = self.sender.send(Signal::Shutdown);
    }
}

#[derive(Clone, Copy)]
pub struct Heartbeat {
    pub ping_every: Duration,
    pub pong_within: Duration,
}

impl Default for Heartbeat {
    fn default() -> Self {
        Self {
            ping_every: Duration::from_secs(30),
            pong_within: Duration::from_secs(10),
        }
    }
}

/// The state shared by the request handlers.
#[derive(Clone)]
pub struct Api {
    pub library: Library,
    pub auth: Auth,
    pub tv: Arc<dyn Tv>,
    pub publisher: SharedPublisher,
    pub pairing: Arc<Pairing>,
    pub hub: Hub,
    pub heartbeat: Heartbeat,
    /// Which addresses a shared link may lead to.
    pub link_policy: fn(IpAddr) -> bool,
    /// Held while a song is received: one at a time bounds the disk use.
    pub upload: Arc<tokio::sync::Mutex<()>>,
    /// Called after a phone paired, so the TV can refresh its list.
    pub paired: Arc<dyn Fn() + Send + Sync>,
    requests: Arc<Mutex<HashMap<IpAddr, (Instant, u32)>>>,
    sockets: Arc<Mutex<HashMap<i64, usize>>>,
}

/// The paired device making the request.
#[derive(Clone, Copy)]
pub struct DeviceId(pub i64);

impl Api {
    pub fn new(library: Library, auth: Auth, tv: Arc<dyn Tv>) -> Self {
        Self {
            library,
            auth,
            tv,
            publisher: Arc::default(),
            pairing: Arc::default(),
            hub: Hub::default(),
            heartbeat: Heartbeat::default(),
            link_policy: share::public_or_local,
            upload: Arc::default(),
            paired: Arc::new(|| {}),
            requests: Arc::default(),
            sockets: Arc::default(),
        }
    }

    /// Runs database work off the async threads.
    pub async fn database<T: Send + 'static>(
        &self,
        work: impl FnOnce(Connection) -> Result<T, ApiError> + Send + 'static,
    ) -> Result<T, ApiError> {
        let library = self.library.clone();
        tokio::task::spawn_blocking(move || work(library.open().map_err(ApiError::internal)?))
            .await
            .map_err(ApiError::internal)?
    }

    /// Counts a request that no device token vouches for.
    fn limit(&self, address: IpAddr) -> Result<(), ApiError> {
        let mut requests = self.requests.lock().unwrap_or_else(PoisonError::into_inner);
        let now = Instant::now();
        let minute = Duration::from_secs(60);
        requests.retain(|_, (since, _)| now - *since < minute);
        let (since, count) = requests.entry(address).or_insert((now, 0));
        if *count >= UNAUTHENTICATED_PER_MINUTE {
            let left = minute.saturating_sub(now - *since);
            return Err(ApiError::rate_limited(left.as_secs().max(1)));
        }
        *count += 1;
        Ok(())
    }
}

/// The routes of `/api/v1`, plus those of later features.
fn router(api: Api, extra: Router<Api>) -> Router {
    let routes = Router::new()
        .route("/pair", post(pair))
        .route("/events", get(events))
        .merge(extra)
        .method_not_allowed_fallback(async || {
            ApiError::new(
                StatusCode::METHOD_NOT_ALLOWED,
                "method_not_allowed",
                "This method is not accepted here.",
            )
        });
    Router::new()
        .nest("/api/v1", routes)
        .fallback(async || ApiError::not_found())
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .layer(middleware::from_fn_with_state(api.clone(), guard))
        .with_state(api)
}

/// Authenticates everything but pairing, and bounds how long a request takes.
async fn guard(
    State(api): State<Api>,
    ConnectInfo(address): ConnectInfo<SocketAddr>,
    mut request: Request,
    next: Next,
) -> Response {
    let limit = if request.uri().path() == "/api/v1/share/song" {
        UPLOAD_TIMEOUT
    } else {
        REQUEST_TIMEOUT
    };
    let work = async {
        if request.uri().path() == "/api/v1/pair" {
            api.limit(address.ip())?;
        } else {
            let device = authenticate(&api, request.headers()).await;
            let device = match device {
                Ok(device) => device,
                Err(error) => {
                    api.limit(address.ip())?;
                    return Err(error);
                }
            };
            request.extensions_mut().insert(device);
        }
        Ok::<_, ApiError>(next.run(request).await)
    };
    match time::timeout(limit, work).await {
        Ok(Ok(response)) => response,
        Ok(Err(error)) => error.into_response(),
        Err(_) => ApiError::new(
            StatusCode::REQUEST_TIMEOUT,
            "invalid_request",
            "The request took too long.",
        )
        .into_response(),
    }
}

async fn authenticate(api: &Api, headers: &HeaderMap) -> Result<DeviceId, ApiError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .filter(|token| !token.is_empty() && token.len() <= 128)
        .map(|token| Zeroizing::new(token.to_owned()))
        .ok_or_else(ApiError::invalid_token)?;
    api.database(move |conn| {
        pairing::authenticate(&conn, &token)
            .map_err(ApiError::internal)?
            .map(DeviceId)
            .ok_or_else(ApiError::invalid_token)
    })
    .await
}

async fn pair(
    State(api): State<Api>,
    headers: HeaderMap,
    body: Body,
) -> Result<Response, ApiError> {
    let request: pairing::PairRequest = json_body(&headers, body)?;
    let pairing = Arc::clone(&api.pairing);
    let token = api
        .database(move |conn| {
            pairing.pair(&conn, &request).map_err(|error| match error {
                PairError::Invalid(reason) => ApiError::invalid_argument(reason),
                PairError::Closed => ApiError::new(
                    StatusCode::CONFLICT,
                    "pairing_closed",
                    "Open a new pairing window on the TV.",
                ),
                PairError::Incorrect => ApiError::new(
                    StatusCode::FORBIDDEN,
                    "pairing_proof_incorrect",
                    "Check the code or scan the TV again.",
                ),
                PairError::Storage(detail) => ApiError::internal(detail),
            })
        })
        .await?;
    (api.paired)();
    Ok((
        StatusCode::CREATED,
        [(header::CACHE_CONTROL, "no-store")],
        axum::Json(json!({"device_token": token})),
    )
        .into_response())
}

/// One of the sockets a device holds, released when dropped.
struct Slot {
    sockets: Arc<Mutex<HashMap<i64, usize>>>,
    device: i64,
}

impl Slot {
    fn take(api: &Api, device: i64) -> Result<Self, ApiError> {
        let mut sockets = api.sockets.lock().unwrap_or_else(PoisonError::into_inner);
        let count = sockets.entry(device).or_default();
        if *count >= SOCKETS_PER_DEVICE {
            return Err(ApiError::rate_limited(10));
        }
        *count += 1;
        Ok(Self {
            sockets: Arc::clone(&api.sockets),
            device,
        })
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut sockets = self.sockets.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = sockets.get_mut(&self.device) {
            *count -= 1;
        }
    }
}

async fn events(
    State(api): State<Api>,
    Extension(DeviceId(device)): Extension<DeviceId>,
    upgrade: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    // Subscribed before the check below, so a revocation cannot slip between.
    let signals = api.hub.sender.subscribe();
    api.database(move |conn| {
        match pairing::is_active(&conn, device).map_err(ApiError::internal)? {
            true => Ok(()),
            false => Err(ApiError::invalid_token()),
        }
    })
    .await?;
    let slot = Slot::take(&api, device)?;
    let heartbeat = api.heartbeat;
    Ok(upgrade
        .max_message_size(1024)
        .on_upgrade(move |socket| async move {
            let _slot = slot;
            deliver(socket, signals, device, heartbeat).await;
        }))
}

async fn send(socket: &mut WebSocket, message: Message) -> bool {
    matches!(
        time::timeout(REQUEST_TIMEOUT, socket.send(message)).await,
        Ok(Ok(()))
    )
}

async fn close(mut socket: WebSocket, code: u16, reason: &'static str) {
    let frame = CloseFrame {
        code,
        reason: reason.into(),
    };
    if send(&mut socket, Message::Close(Some(frame))).await {
        // Read the peer's answer, so the close frame is not lost.
        let _ = time::timeout(Duration::from_secs(2), async {
            while let Some(Ok(_)) = socket.recv().await {}
        })
        .await;
    }
}

/// Sends the events to one phone until it leaves or must be disconnected.
async fn deliver(
    mut socket: WebSocket,
    mut signals: broadcast::Receiver<Signal>,
    device: i64,
    heartbeat: Heartbeat,
) {
    let mut ping = time::interval_at(
        time::Instant::now() + heartbeat.ping_every,
        heartbeat.ping_every,
    );
    let mut pong_due: Option<time::Instant> = None;
    loop {
        let overdue = async {
            match pong_due {
                Some(due) => time::sleep_until(due).await,
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            signal = signals.recv() => match signal {
                Ok(Signal::Event(text)) => {
                    if !send(&mut socket, Message::text(&*text)).await {
                        return;
                    }
                }
                Ok(Signal::Revoked(revoked)) if revoked == device => {
                    return close(socket, close_code::POLICY, "revoked").await;
                }
                Ok(Signal::Revoked(_)) => {}
                Ok(Signal::Shutdown) | Err(broadcast::error::RecvError::Closed) => {
                    return close(socket, close_code::AWAY, "the TV is closing").await;
                }
                Err(broadcast::error::RecvError::Lagged(_)) => {
                    return close(socket, close_code::AGAIN, "too slow").await;
                }
            },
            message = socket.recv() => match message {
                Some(Ok(Message::Pong(_))) => pong_due = None,
                // Commands go over HTTPS; anything else is ignored.
                Some(Ok(_)) => {}
                Some(Err(_)) | None => return,
            },
            _ = ping.tick() => {
                if !send(&mut socket, Message::Ping(Bytes::new())).await {
                    return;
                }
                pong_due.get_or_insert(time::Instant::now() + heartbeat.pong_within);
            }
            () = overdue => return,
        }
    }
}

/// Listens on `port` for IPv4 and IPv6, or on any free port when it is taken.
pub fn listen(port: u16) -> std::io::Result<TcpListener> {
    let bind = |port| {
        let dual = || -> std::io::Result<TcpListener> {
            let socket = Socket::new(Domain::IPV6, Type::STREAM, Some(Protocol::TCP))?;
            socket.set_only_v6(false)?;
            // Lets the application restart while old connections linger. On
            // Windows the option would let another program share the port.
            #[cfg(unix)]
            socket.set_reuse_address(true)?;
            socket.bind(&SocketAddr::from((Ipv6Addr::UNSPECIFIED, port)).into())?;
            socket.listen(64)?;
            Ok(socket.into())
        };
        dual().or_else(|_| TcpListener::bind(("0.0.0.0", port)))
    };
    bind(port).or_else(|_| bind(0))
}

/// Serves `listener` on the current tokio runtime until the handle shuts down.
pub fn serve(
    api: Api,
    extra: Router<Api>,
    identity: &Identity,
    listener: TcpListener,
) -> std::io::Result<Handle<SocketAddr>> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut tls = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(std::io::Error::other)?
        .with_no_client_auth()
        .with_single_cert(vec![identity.certificate.clone()], identity.key.clone_key())
        .map_err(std::io::Error::other)?;
    tls.alpn_protocols = vec![b"http/1.1".to_vec()];
    listener.set_nonblocking(true)?;
    let handle = Handle::new();
    let mut server =
        axum_server::from_tcp_rustls(listener, RustlsConfig::from_config(Arc::new(tls)))?
            .handle(handle.clone());
    // A client that sends its headers one byte at a time is dropped.
    server
        .http_builder()
        .http1()
        .timer(TokioTimer::new())
        .header_read_timeout(REQUEST_TIMEOUT);
    let service = router(api, extra).into_make_service_with_connect_info::<SocketAddr>();
    tokio::spawn(async move {
        if let Err(error) = server.serve(service).await {
            eprintln!("remote API server stopped: {error}");
        }
    });
    Ok(handle)
}
