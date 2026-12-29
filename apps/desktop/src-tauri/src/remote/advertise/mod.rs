//! Announces the TV on the LAN as `_salokino._tcp`, through the system's own
//! responder (ADR-007): Avahi on Linux, the DNS-SD API on Windows.
//! Advertisements are public: the TXT record holds no secret.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::Advertiser;
#[cfg(windows)]
pub use windows::Advertiser;

pub const SERVICE_TYPE: &str = "_salokino._tcp";

/// What is announced.
#[derive(Clone)]
pub struct Service {
    /// The name shown in the phone's list, for example `Salokino (living)`.
    pub instance: String,
    /// The TLS name of the certificate, the `host` TXT attribute.
    pub tls_name: String,
    pub port: u16,
}

impl Service {
    pub fn new(app: &str, host: &str, tls_name: &str, port: u16) -> Self {
        let mut instance = match host {
            "" => app.to_owned(),
            host => format!("{app} ({host})"),
        };
        // A DNS label holds 63 bytes.
        while instance.len() > 63 {
            instance.pop();
        }
        Self {
            instance,
            tls_name: tls_name.to_owned(),
            port,
        }
    }

    /// The TXT attributes the pairing contract requires.
    pub fn attributes(&self) -> [(&'static str, &str); 2] {
        [("api", "1"), ("host", &self.tls_name)]
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
pub struct Advertiser;

#[cfg(not(any(target_os = "linux", windows)))]
impl Advertiser {
    pub fn start(_app: &str, _tls_name: &str, _port: u16) -> Self {
        Self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn announces_the_version_and_tls_name_under_a_short_label() {
        let service = Service::new("Salokino", "living", "salokino-ab.local", 8443);
        assert_eq!(service.instance, "Salokino (living)");
        assert_eq!(
            service.attributes(),
            [("api", "1"), ("host", "salokino-ab.local")]
        );
        let long = Service::new("Salokino", &"é".repeat(80), "a.local", 1);
        assert!(long.instance.len() <= 63 && long.instance.starts_with("Salokino ("));
        assert_eq!(
            Service::new("Salokino", "", "a.local", 1).instance,
            "Salokino"
        );
    }

    /// Needs an Avahi daemon: `cargo test -- --ignored announces_on_avahi`,
    /// then `avahi-browse -rpt _salokino._tcp` while it waits.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "needs a running Avahi daemon"]
    fn announces_on_avahi() {
        let advertiser = Advertiser::start("Salokino", "salokino-ab.local", 8443);
        std::thread::sleep(std::time::Duration::from_secs(8));
        drop(advertiser);
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
}
