//! What the owner of the machine decides. The panel cannot change any of it.
use crate::{
    outside::Network,
    problem::{Result, problem},
};
use serde::{Deserialize, Serialize};
use std::{
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// Address of the panel, only for people who read this file.
    pub panel: String,
    /// The node this machine is, as the panel calls it.
    pub node: String,
    /// The public half of the key the panel signs with (base64, Ed25519).
    pub panel_key: String,
    #[serde(default = "listen")]
    pub listen: SocketAddr,
    /// Only these addresses may connect at all. Empty: everybody, and the signature decides.
    #[serde(default)]
    pub only_from: Vec<Network>,
    /// `system.data` of Wings: one folder per server.
    pub volumes: PathBuf,
    /// Keys, jobs, caches. Never inside `volumes`.
    #[serde(default = "state")]
    pub state: PathBuf,
    /// Where backups in a local folder go.
    #[serde(default = "backups")]
    pub backups: PathBuf,
    /// Jobs that are not done here, whatever the panel asks: search, sizes, fetch, backup, proxy, motd, scan.
    #[serde(default)]
    pub off: Vec<String>,
    /// Private networks that may be reached all the same, such as "10.0.0.5/32". Everything private is refused otherwise.
    #[serde(default)]
    pub private_networks: Vec<Network>,
    /// Names of this machine. They count as private, too.
    #[serde(default)]
    pub own_names: Vec<String>,
    #[serde(default)]
    pub limits: Limits,
    #[serde(default)]
    pub proxy: ProxyConfig,
    /// Where Wings puts ports that are for 127.0.0.1: `docker.network.interface`.
    #[serde(default = "inside")]
    pub inside: IpAddr,
    /// Ports set aside for answers while a server is off, such as "25700-25719". No allocations of the panel may lie there.
    #[serde(default)]
    pub motd_ports: Option<String>,
    /// The only ports names and doors may lead to. The pairing writes the allocations of that day into it. Without it: every
    /// port from 1024 on, except well-known ones of databases and the like.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_ports: Option<Vec<Ports>>,
    /// The socket of ClamAV, if it runs here.
    #[serde(default = "clamd")]
    pub clamd: PathBuf,
}

/// One port, or a first and a last one: "25565" or "25565-25600".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Ports(pub u16, pub u16);

impl TryFrom<String> for Ports {
    type Error = String;

    fn try_from(text: String) -> std::result::Result<Self, String> {
        let (first, last) = text.split_once('-').unwrap_or((&text, &text));
        match (first.trim().parse(), last.trim().parse()) {
            (Ok(first), Ok(last)) if 1024 <= first && first <= last => Ok(Self(first, last)),
            _ => Err(format!("{text}: a port from 1024 on, or two such as 25565-25600")),
        }
    }
}

impl From<Ports> for String {
    fn from(Ports(first, last): Ports) -> Self {
        if first == last { first.to_string() } else { format!("{first}-{last}") }
    }
}

/// Databases, queues, Docker and the like, which often listen for this machine only and trust whoever comes.
pub const NEVER_SERVERS: [u16; 27] = [1433, 1521, 2375, 2376, 2379, 2380, 3306, 5432, 5672, 5984, 6379, 6380, 6443, 7474, 7687, 8086, 9000, 9042, 9200, 9300, 10250, 11211, 15672, 26257, 27017, 27018, 33060];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Limits {
    /// Long jobs at the same time on this machine.
    pub jobs: usize,
    /// One job is stopped after so many hours.
    pub job_hours: u64,
    /// So much stays free on the disk of the machine.
    pub keep_free_mb: u64,
    /// Biggest archive that is fetched.
    pub archive_mb: u64,
    /// Files in one fetch.
    pub files: u64,
    /// Files bigger than this are not searched or scanned.
    pub read_mb: u64,
    /// Files that were moved away from one server, together.
    pub away_mb: u64,
    /// After so many days the page of the administrator asks what is to become of them.
    pub away_days: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self { jobs: 2, job_hours: 12, keep_free_mb: 1024, archive_mb: 20480, files: 500_000, read_mb: 32, away_mb: 2048, away_days: 30 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ProxyConfig {
    /// The admin address of the Caddy that belongs to this program.
    pub socket: PathBuf,
    /// "public" asks Let's Encrypt, "internal" makes certificates of its own (for tests and closed networks).
    pub certificates: String,
    /// Names nobody may put in front of a server, such as the panel's.
    pub kept_names: Vec<String>,
    /// Only these: "play.example.com" is this one, "*.example.com" everything below it. Empty: all that are not kept.
    pub allowed_names: Vec<String>,
    /// Names one server may have.
    pub names_per_server: usize,
    /// Ports nobody may put a name in front of.
    pub kept_ports: Vec<u16>,
    /// Other ones only when a router or another web server in front hands 80 and 443 on to them.
    pub http_port: u16,
    pub https_port: u16,
    /// Where Let's Encrypt writes to when a certificate has a problem. Empty: nowhere.
    pub email: String,
}

impl Default for ProxyConfig {
    fn default() -> Self {
        Self { socket: "/run/byteprint-proxy/admin.sock".into(), certificates: "public".into(), kept_names: vec![], allowed_names: vec![], names_per_server: 25, kept_ports: vec![], http_port: 80, https_port: 443, email: String::new() }
    }
}

fn listen() -> SocketAddr {
    SocketAddr::from(([0, 0, 0, 0], 8446))
}

fn inside() -> IpAddr {
    IpAddr::from([127, 0, 0, 1])
}

fn clamd() -> PathBuf {
    "/run/clamav/clamd.ctl".into()
}

fn state() -> PathBuf {
    "/var/lib/byteprint-node".into()
}

fn backups() -> PathBuf {
    "/var/lib/byteprint-node/backups".into()
}

pub const JOBS: [&str; 9] = ["search", "sizes", "fetch", "backup", "proxy", "motd", "scan", "read", "join"];

impl Config {
    pub fn read(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path).map_err(|error| problem("config", format!("{}: {error}", path.display())))?;
        let config: Self = toml::from_str(&text).map_err(|error| problem("config", format!("{}: {error}", path.display())))?;
        config.check()?;
        Ok(config)
    }

    /// Where a port of a server really is on this machine.
    pub fn place(&self, address: IpAddr) -> IpAddr {
        if address.is_unspecified() { IpAddr::from([127, 0, 0, 1]) } else if address.is_loopback() { self.inside } else { address }
    }

    /// May a name or a door lead to this port? The panel says it is one of the server's; this is what the machine says.
    pub fn may_lead_to(&self, port: u16) -> Result<()> {
        if port < 1024 || self.proxy.kept_ports.contains(&port) {
            return Err(problem("port_kept", "Nothing may lead there."));
        }
        let open = self.server_ports.as_ref().map_or_else(|| !NEVER_SERVERS.contains(&port), |all| all.iter().any(|Ports(first, last)| (*first..=*last).contains(&port)));
        if open { Ok(()) } else { Err(problem("port_closed", "server_ports in the settings on the machine does not have this port.")) }
    }

    /// First and last of the ports set aside.
    pub fn motd_ports(&self) -> Option<(u16, u16)> {
        let (first, last) = self.motd_ports.as_deref()?.split_once('-')?;
        Some((first.trim().parse().ok()?, last.trim().parse().ok()?)).filter(|(first, last)| *first >= 1024 && first <= last)
    }

    fn check(&self) -> Result<()> {
        let wrong = |text: String| Err(problem("config", text));
        for (name, path) in [("volumes", &self.volumes), ("state", &self.state), ("backups", &self.backups)] {
            if !path.is_absolute() || path.components().count() < 3 || path.components().any(|part| part.as_os_str() == "..") {
                return wrong(format!("{name} has to be a complete path, at least two folders deep."));
            }
        }
        if self.state.starts_with(&self.volumes) || self.volumes.starts_with(&self.state) || self.backups.starts_with(&self.volumes) || self.volumes.starts_with(&self.backups) {
            return wrong("state and backups may not lie inside volumes, or the other way round.".into());
        }
        if let Some(name) = self.off.iter().find(|name| !JOBS.contains(&name.as_str())) {
            return wrong(format!("off: there is no job named {name}."));
        }
        if !["public", "internal"].contains(&self.proxy.certificates.as_str()) {
            return wrong("proxy.certificates is \"public\" or \"internal\".".into());
        }
        let email = &self.proxy.email;
        if !email.is_empty() && (email.len() > 254 || !email.contains('@') || !email.bytes().all(|b| b.is_ascii_graphic() && !b"{}\"\\".contains(&b))) {
            return wrong("proxy.email is an address such as \"you@example.com\".".into());
        }
        if self.motd_ports.is_some() && self.motd_ports().is_none() {
            return wrong("motd_ports is a first and a last port from 1024 on, such as \"25700-25719\".".into());
        }
        if !self.proxy.allowed_names.iter().all(|name| name.strip_prefix("*.").unwrap_or(name).split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))) {
            return wrong("proxy.allowed_names are names such as \"play.example.com\" or \"*.example.com\".".into());
        }
        if self.limits.jobs == 0 || self.limits.job_hours == 0 {
            return wrong("limits.jobs and limits.job_hours are at least 1.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn where_names_may_lead() {
        let with = |more: &str| toml::from_str::<Config>(&format!("panel = \"p\"\nnode = \"n\"\npanel_key = \"k\"\nvolumes = \"/srv/volumes\"\n{more}"));
        let config = with("[proxy]\nkept_ports = [8080]").unwrap();
        assert!([25565, 8123, 30120].iter().all(|port| config.may_lead_to(*port).is_ok()));
        assert!([22, 8080, 3306, 6379, 27017].iter().all(|port| config.may_lead_to(*port).is_err()));
        let config = with("server_ports = [\"25565-25570\", \"3306\"]\n[proxy]\nkept_ports = [25566]").unwrap();
        assert!([25565, 25570, 3306].iter().all(|port| config.may_lead_to(*port).is_ok()));
        assert_eq!([25566, 25571, 8123].map(|port| config.may_lead_to(port).unwrap_err().code), ["port_kept", "port_closed", "port_closed"]);
        for bad in ["80", "25570-25565", "x", "25565-", ""] {
            assert!(with(&format!("server_ports = [\"{bad}\"]")).is_err(), "{bad}");
        }
    }
}
