//! Addresses outside. A person can type any address, so none may lead back into the owner's own network:
//! every connection, also the ones of git and restic, is made here, to an address that was checked first.
use crate::problem::{Problem, Result, problem};
use serde::{Deserialize, Serialize};
use std::{
    fmt,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket},
    str::FromStr,
    time::Duration,
};
use tokio::net::TcpStream;

/// An address with a length, such as 10.0.0.0/8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Network {
    address: IpAddr,
    length: u8,
}

impl Network {
    pub fn holds(&self, address: IpAddr) -> bool {
        fn same(a: &[u8], b: &[u8], length: u8) -> bool {
            let (whole, rest) = (usize::from(length / 8), length % 8);
            a[..whole] == b[..whole] && (rest == 0 || (a[whole] ^ b[whole]) >> (8 - rest) == 0)
        }
        match (self.address, address.to_canonical()) {
            (IpAddr::V4(a), IpAddr::V4(b)) => same(&a.octets(), &b.octets(), self.length),
            (IpAddr::V6(a), IpAddr::V6(b)) => same(&a.octets(), &b.octets(), self.length),
            _ => false,
        }
    }
}

impl FromStr for Network {
    type Err = String;

    fn from_str(text: &str) -> std::result::Result<Self, String> {
        let (address, length) = text.split_once('/').map_or((text, None), |(a, l)| (a, Some(l)));
        let address: IpAddr = address.parse().map_err(|_| format!("{text} is not an address or network"))?;
        let most = if address.is_ipv4() { 32 } else { 128 };
        let length = length.map_or(Ok(most), str::parse).ok().filter(|length| *length <= most).ok_or(format!("{text} has a wrong length"))?;
        Ok(Self { address, length })
    }
}

impl TryFrom<String> for Network {
    type Error = String;
    fn try_from(text: String) -> std::result::Result<Self, String> {
        text.parse()
    }
}

impl From<Network> for String {
    fn from(network: Network) -> Self {
        network.to_string()
    }
}

impl fmt::Display for Network {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.address, self.length)
    }
}

/// People get a whole /64 of the new addresses, so that counts as one.
pub fn neighbours(address: IpAddr) -> IpAddr {
    match address {
        IpAddr::V6(address) => IpAddr::V6((u128::from(address) >> 64 << 64).into()),
        IpAddr::V4(_) => address,
    }
}

/// Is this an ordinary address of the internet?
pub fn is_public(address: IpAddr) -> bool {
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
            | (198, 18 | 19, _)
            | (198, 51, 100)
            | (203, 0, 113)
            | (224..=255, ..)
    )
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    let s = address.segments();
    // An IPv4 address in an IPv6 coat counts as what it is inside.
    let inner = |a: u16, b: u16| Ipv4Addr::new((a >> 8) as u8, a as u8, (b >> 8) as u8, b as u8);
    if s[..5] == [0; 5] && s[5] == 0xffff || s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        return is_public_v4(inner(s[6], s[7]));
    }
    if s[0] == 0x2002 {
        return is_public_v4(inner(s[1], s[2]));
    }
    // Only 2000::/3 is given out. Inside it: Teredo, documentation, benchmarks and other special blocks.
    s[0] & 0xe000 == 0x2000 && !(s[0] == 0x2001 && (s[1] < 0x0200 || s[1] == 0x0db8)) && !(s[0] == 0x3fff && s[1] < 0x1000)
}

/// The machine itself, also under its public address: a service meant for the inside may listen there.
pub fn is_this_machine(address: IpAddr) -> bool {
    UdpSocket::bind(SocketAddr::new(address, 0)).is_ok()
}

/// Of one name. Whoever runs its DNS says how many there are.
pub const MOST_ADDRESSES: usize = 32;

async fn look_up(host: &str, port: u16) -> Vec<SocketAddr> {
    let found = tokio::time::timeout(Duration::from_secs(10), tokio::net::lookup_host((host, port))).await;
    found.ok().and_then(std::result::Result::ok).map(|all| all.take(MOST_ADDRESSES).collect()).unwrap_or_default()
}

#[derive(Debug, Clone, Default)]
pub struct Outside {
    exceptions: Vec<Network>,
    /// Names of this machine: behind a router its public address is on none of its cards.
    own_names: Vec<String>,
}

impl Outside {
    pub fn new(exceptions: Vec<Network>, own_names: Vec<String>) -> Self {
        Self { exceptions, own_names }
    }

    pub fn excepted(&self, address: IpAddr) -> bool {
        self.exceptions.iter().any(|network| network.holds(address))
    }

    pub fn allows(&self, address: IpAddr) -> bool {
        self.excepted(address) || (is_public(address) && !is_this_machine(address))
    }

    /// The addresses of a name. One private address among them is enough to refuse it.
    pub async fn find(&self, host: &str, port: u16) -> Result<Vec<SocketAddr>> {
        let host = host.trim_start_matches('[').trim_end_matches(']');
        if host.is_empty() || host.len() > 253 || port == 0 || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._:".contains(&b)) {
            return Err(problem("address", "This is not a complete address."));
        }
        let all = look_up(host, port).await;
        if all.is_empty() {
            return Err(problem("address_unknown", "This address was not found."));
        }
        let mut own = Vec::new();
        for name in &self.own_names {
            own.extend(look_up(name, port).await);
        }
        if all.iter().any(|address| !self.allows(address.ip()) || (own.contains(address) && !self.excepted(address.ip()))) {
            return Err(problem("address_private", "This address leads into a private network or to this machine."));
        }
        Ok(all)
    }

    pub async fn connect(&self, host: &str, port: u16) -> Result<TcpStream> {
        let mut last: Option<Problem> = None;
        for address in self.find(host, port).await?.into_iter().take(4) {
            match tokio::time::timeout(Duration::from_secs(10), TcpStream::connect(address)).await {
                Ok(Ok(stream)) => {
                    let _ = stream.set_nodelay(true);
                    return Ok(stream);
                }
                Ok(Err(error)) => last = Some(problem("no_connection", error.to_string())),
                Err(_) => last = Some(problem("no_connection", "No answer in time.")),
            }
        }
        Err(last.unwrap_or_else(|| problem("no_connection", "No connection.")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_addresses_in_every_coat() {
        for text in [
            "127.0.0.1", "10.1.2.3", "172.16.0.1", "172.31.255.255", "192.168.0.1", "169.254.169.254", "100.64.0.1", "0.0.0.0", "224.0.0.1", "255.255.255.255", "198.18.0.1", "192.0.2.1", "203.0.113.9", "::", "::1", "fe80::1", "fc00::1", "fd12::1", "ff02::1",
            "::ffff:127.0.0.1", "::ffff:10.0.0.1", "64:ff9b::7f00:1", "64:ff9b:1::1", "2002:7f00:1::", "2002:a00:1::1", "2001:db8::1", "2001::1", "3fff::1", "::7f00:1",
        ] {
            assert!(!is_public(text.parse().unwrap()), "{text}");
        }
        for text in ["1.1.1.1", "8.8.8.8", "172.32.0.1", "100.128.0.1", "2606:4700:4700::1111", "2001:4860:4860::8888", "::ffff:1.1.1.1", "2002:101:101::1"] {
            assert!(is_public(text.parse().unwrap()), "{text}");
        }
    }

    #[test]
    fn networks() {
        let ten: Network = "10.0.0.0/9".parse().unwrap();
        assert!(ten.holds("10.127.0.1".parse().unwrap()) && ten.holds("::ffff:10.1.0.1".parse().unwrap()) && !ten.holds("10.128.0.1".parse().unwrap()) && !ten.holds("fd00::1".parse().unwrap()));
        assert!("0.0.0.0/0".parse::<Network>().unwrap().holds("9.9.9.9".parse().unwrap()));
        for wrong in ["10.0.0.0/33", "host", "10.0.0.0/x", "", "::1/129"] {
            assert!(wrong.parse::<Network>().is_err(), "{wrong}");
        }
    }

    #[tokio::test]
    async fn names_and_exceptions() {
        let nothing = Outside::default();
        for host in ["127.0.0.1", "localhost", "[::1]", "0", "127.1", "2130706433", "0x7f.1"] {
            assert!(nothing.find(host, 22).await.is_err(), "{host}");
        }
        assert_eq!(nothing.find("a b", 22).await.unwrap_err().code, "address");
        assert_eq!(nothing.find("a/b@c", 22).await.unwrap_err().code, "address");
        assert!(Outside::new(vec!["127.0.0.0/8".parse().unwrap()], vec![]).find("127.0.0.1", 22).await.is_ok());
    }
}
