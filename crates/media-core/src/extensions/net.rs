//! HTTP for guests: granted hostnames only, checked at every redirect, and
//! never a connection to a non-public address.
use super::{ErrorCode, HostError, Permission};
use std::{
    collections::HashSet,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    time::{Duration, Instant},
};
use ureq::{
    Agent,
    config::Config,
    http::Uri,
    unversioned::{
        resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
        transport::{DefaultConnector, NextTimeout},
    },
};
use url::{Host, Url};

const REDIRECTS: usize = 5;

pub(super) struct Response {
    pub status: u16,
    pub url: String,
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

/// Drops non-public addresses, so the connection uses only checked ones.
#[derive(Debug, Default)]
struct PublicResolver(DefaultResolver);

impl Resolver for PublicResolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let mut public = self.empty();
        for address in self.0.resolve(uri, config, timeout)?.iter() {
            if is_public(address.ip()) {
                public.push(*address);
            }
        }
        if public.is_empty() {
            return Err(ureq::Error::Other(
                "the name resolves to no public address".into(),
            ));
        }
        Ok(public)
    }
}

/// Globally routable unicast, following the IANA special-purpose registries.
fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    !matches!(
        (a, b, c),
        (0 | 10 | 127, ..)
            | (100, 64..=127, _)
            | (169, 254, _)
            | (172, 16..=31, _)
            | (192, 0, 0 | 2)
            | (192, 88, 99)
            | (192, 168, _)
            | (198, 18..=19, _)
            | (198, 51, 100)
            | (203, 0, 113)
            | (224..=255, ..)
    )
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    let [first, second, ..] = address.segments();
    // Only 2000::/3 is global unicast; this excludes mapped and NAT64 forms.
    first & 0xe000 == 0x2000
        && !(first == 0x2001 && (second < 0x0200 || second == 0x0db8))
        && first != 0x2002
        && !(first == 0x3fff && second < 0x1000)
}

fn forbidden(message: impl Into<String>) -> HostError {
    HostError::new(ErrorCode::Network, message)
}

/// The URL shape and the grant, before any name resolution.
fn check(granted: &HashSet<Permission>, url: &Url) -> Result<(), HostError> {
    if url.scheme() != "https" || url.port_or_known_default() != Some(443) {
        return Err(forbidden("only https on port 443 is allowed"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(forbidden("credentials in URLs are not allowed"));
    }
    let Some(Host::Domain(host)) = url.host() else {
        return Err(forbidden("IP addresses are not allowed"));
    };
    let allowed = granted.iter().any(|permission| match permission {
        Permission::Network(pattern) => match pattern.strip_prefix('*') {
            Some(suffix) => host.len() > suffix.len() && host.ends_with(suffix),
            None => host == pattern,
        },
        _ => false,
    });
    if allowed {
        Ok(())
    } else {
        Err(HostError::denied(format!("no network grant for {host}")))
    }
}

fn agent(config: Config, resolver: impl Resolver) -> Agent {
    Agent::with_parts(config, DefaultConnector::default(), resolver)
}

fn config(https_only: bool) -> Config {
    Agent::config_builder()
        // A proxy would resolve names itself and bypass the address check.
        .proxy(None)
        .https_only(https_only)
        .max_redirects(0)
        .http_status_as_error(false)
        .max_idle_connections(0)
        .build()
}

pub(super) struct Network {
    agent: Agent,
    #[cfg(any(test, feature = "test-support"))]
    routes: std::sync::Mutex<std::collections::HashMap<String, std::net::SocketAddr>>,
}

impl Network {
    pub fn new() -> Self {
        Self {
            agent: agent(config(true), PublicResolver::default()),
            #[cfg(any(test, feature = "test-support"))]
            routes: Default::default(),
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn route(&self, host: &str, address: std::net::SocketAddr) {
        super::lock(&self.routes).insert(host.to_owned(), address);
    }

    #[cfg(any(test, feature = "test-support"))]
    fn routed(&self, url: &Url) -> Option<(Agent, String)> {
        let address = *super::lock(&self.routes).get(url.host_str()?)?;
        let query = url.query().map(|q| format!("?{q}")).unwrap_or_default();
        Some((
            agent(config(false), DefaultResolver::default()),
            format!("http://{address}{}{query}", url.path()),
        ))
    }

    /// Follows redirects, applying the rules to every destination. Reads at
    /// most `limit` bytes of the final body, or none when `limit` is zero.
    fn follow(
        &self,
        granted: &HashSet<Permission>,
        url: &str,
        deadline: Instant,
        limit: usize,
    ) -> Result<Response, HostError> {
        let mut url = Url::parse(url).map_err(|_| forbidden("invalid URL"))?;
        for _ in 0..=REDIRECTS {
            check(granted, &url)?;
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining < Duration::from_millis(1) {
                return Err(forbidden("the request timed out"));
            }
            let (agent, target) = (self.agent.clone(), url.to_string());
            #[cfg(any(test, feature = "test-support"))]
            let (agent, target) = self.routed(&url).unwrap_or((agent, target));
            let mut request = agent
                .get(&target)
                .config()
                .timeout_global(Some(remaining))
                .build();
            if limit == 0 {
                request = request.header("range", "bytes=0-0");
            }
            let mut response = request
                .call()
                .map_err(|e| forbidden(format!("request failed: {e}")))?;
            let status = response.status().as_u16();
            let header = |name: &str| {
                response
                    .headers()
                    .get(name)
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_owned)
            };
            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let next =
                    header("location").ok_or_else(|| forbidden("redirect without target"))?;
                url = url.join(&next).map_err(|_| forbidden("invalid redirect"))?;
                continue;
            }
            let content_type = header("content-type");
            let body = if limit == 0 {
                Vec::new()
            } else {
                response
                    .body_mut()
                    .with_config()
                    .limit(limit as u64)
                    .read_to_vec()
                    .map_err(|e| match e {
                        ureq::Error::BodyExceedsLimit(_) => {
                            HostError::new(ErrorCode::LimitExceeded, "response too large")
                        }
                        e => forbidden(format!("request failed: {e}")),
                    })?
            };
            return Ok(Response {
                status,
                url: url.into(),
                content_type,
                body,
            });
        }
        Err(forbidden("too many redirects"))
    }

    pub fn get(
        &self,
        granted: &HashSet<Permission>,
        url: &str,
        deadline: Instant,
        limit: usize,
    ) -> Result<Response, HostError> {
        self.follow(granted, url, deadline, limit.max(1))
    }

    /// The final URL of a media file, without downloading it.
    pub fn check_media(
        &self,
        granted: &HashSet<Permission>,
        url: &str,
        deadline: Instant,
    ) -> Result<String, HostError> {
        let response = self.follow(granted, url, deadline, 0)?;
        match response.status {
            200 | 206 => Ok(response.url),
            _ => Err(HostError::new(
                ErrorCode::Unavailable,
                format!("the media server answered {}", response.status),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_global_unicast_addresses_are_public() {
        for address in [
            "0.0.0.0",
            "10.1.2.3",
            "100.64.0.1",
            "127.0.0.1",
            "169.254.169.254",
            "172.31.255.255",
            "192.168.1.1",
            "198.18.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "::ffff:127.0.0.1",
            "::ffff:8.8.8.8",
            "64:ff9b::7f00:1",
            "fc00::1",
            "fe80::1",
            "ff02::1",
            "2001:db8::1",
            "2001:0:4136::1",
            "2002:7f00:1::1",
        ] {
            assert!(!is_public(address.parse().unwrap()), "{address}");
        }
        for address in ["8.8.8.8", "172.32.0.1", "207.241.224.2", "2606:4700::1111"] {
            assert!(is_public(address.parse().unwrap()), "{address}");
        }
    }

    #[test]
    fn grants_cover_exact_names_or_subdomains() {
        let granted = HashSet::from([
            Permission::Network("archive.org".into()),
            Permission::Network("*.us.archive.org".into()),
        ]);
        let allowed = |url: &str| check(&granted, &Url::parse(url).unwrap()).is_ok();
        assert!(allowed("https://archive.org/a"));
        assert!(allowed("https://ARCHIVE.org:443/a"));
        assert!(allowed("https://ia8.us.archive.org/a"));
        assert!(!allowed("https://us.archive.org/a"));
        assert!(!allowed("https://www.archive.org/a"));
        assert!(!allowed("https://evilarchive.org/a"));
        assert!(!allowed("https://archive.org.evil.test/a"));
        assert!(!allowed("https://archive.org@evil.test/a"));
        assert!(!allowed("http://archive.org/a"));
        assert!(!allowed("https://archive.org:8443/a"));
        assert!(!allowed("https://user@archive.org/a"));
        assert!(!allowed("https://127.0.0.1/a"));
        assert!(!allowed("https://2130706433/a"));
        assert!(!allowed("https://[::1]/a"));
    }
}
