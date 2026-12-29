//! Best-effort detection of SMB servers that advertise `_smb._tcp` over mDNS
//! (ADR-020). Manual entry stays the way to add a share.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use mdns_sd::{ServiceDaemon, ServiceEvent};
use serde::Serialize;

const SERVICE: &str = "_smb._tcp.local.";

#[derive(Debug, Serialize)]
pub struct Server {
    /// The advertised name.
    pub name: String,
    /// What to type as the server: an address, with the port when unusual.
    pub address: String,
}

/// Listens for `duration` and returns the servers seen, sorted by name.
pub fn browse(duration: Duration) -> Result<Vec<Server>, String> {
    let failed = |_| "Servers cannot be searched on this network.".to_string();
    let daemon = ServiceDaemon::new().map_err(failed)?;
    let events = daemon.browse(SERVICE).map_err(failed)?;
    let deadline = Instant::now() + duration;
    let mut servers = BTreeMap::new();
    while let Ok(event) = events.recv_deadline(deadline) {
        if let ServiceEvent::ServiceResolved(service) = event {
            let name = service
                .get_fullname()
                .trim_end_matches(SERVICE)
                .trim_end_matches('.')
                .to_owned();
            // A link-local IPv6 address needs a zone the client cannot take.
            let Some(ip) = service.get_addresses_v4().into_iter().min() else {
                continue;
            };
            let address = match service.get_port() {
                445 => ip.to_string(),
                port => format!("{ip}:{port}"),
            };
            servers.insert(name, address);
        }
    }
    let _ = daemon.shutdown();
    Ok(servers
        .into_iter()
        .map(|(name, address)| Server { name, address })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mdns_sd::ServiceInfo;

    /// Needs multicast on a network interface, which CI does not promise.
    #[test]
    #[ignore = "needs multicast"]
    fn finds_an_advertised_server() {
        let daemon = ServiceDaemon::new().unwrap();
        let info = ServiceInfo::new(
            SERVICE,
            "Salokino test",
            "salokino-test.local.",
            "",
            1445,
            None,
        )
        .unwrap()
        .enable_addr_auto();
        daemon.register(info).unwrap();
        let found = browse(Duration::from_secs(3)).unwrap();
        assert!(
            found
                .iter()
                .any(|s| s.name == "Salokino test" && s.address.ends_with(":1445")),
            "{found:?}"
        );
        let _ = daemon.shutdown();
    }
}
