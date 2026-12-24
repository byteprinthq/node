//! The only way out for git and restic. It listens on this machine for as long as they run, wants a password only they
//! were told, and makes the connection itself, to an address that was checked. So a name that suddenly points inside,
//! or a server that sends them on to one, leads nowhere.
use crate::{
    jobs::random_id,
    outside::Outside,
    problem::{Problem, Result, problem},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    net::IpAddr,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinHandle,
};

pub struct Gateway {
    pub port: u16,
    password: String,
    task: JoinHandle<()>,
    seen: Arc<Seen>,
}

/// What came of the ways out. The programs themselves only see "forbidden".
#[derive(Default)]
struct Seen {
    /// Something wanted to go where nobody may.
    refused: AtomicBool,
    /// No connection since then, and why.
    trouble: Mutex<Option<(Instant, Problem)>>,
}

impl Gateway {
    pub async fn open(outside: Outside) -> Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();
        let password = random_id();
        let expected = format!("Basic {}", STANDARD.encode(format!("box:{password}")));
        let seen = Arc::new(Seen::default());
        let say = seen.clone();
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let (outside, expected, say) = (outside.clone(), expected.clone(), say.clone());
                tokio::spawn(async move {
                    let _ = pass(stream, &outside, &expected, &say).await;
                });
            }
        });
        Ok(Self { port, password, task, seen })
    }

    /// Did something want to go where nobody may?
    pub fn refused(&self) -> bool {
        self.seen.refused.load(Relaxed)
    }

    /// Why there has been no connection for so long, if the last try failed, too.
    pub fn trouble(&self, lasting: Duration) -> Option<Problem> {
        let trouble = self.seen.trouble.lock().unwrap_or_else(PoisonError::into_inner);
        trouble.as_ref().filter(|(since, _)| since.elapsed() >= lasting).map(|(_, problem)| problem.clone())
    }

    pub fn password(&self) -> &str {
        &self.password
    }

    /// The address for `HTTPS_PROXY` and the like. It holds the password, so it goes into the environment, not into arguments.
    pub fn address(&self) -> String {
        format!("http://box:{}@127.0.0.1:{}", self.password, self.port)
    }
}

impl Drop for Gateway {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The other end: a connection through the gateway of another process of ours.
pub async fn through(port: u16, password: &str, host: &str, far: u16) -> Result<TcpStream> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await?;
    let host = if host.contains(':') && !host.starts_with('[') { format!("[{host}]") } else { host.to_owned() };
    let head = format!("CONNECT {host}:{far} HTTP/1.1\r\nProxy-Authorization: Basic {}\r\n\r\n", STANDARD.encode(format!("box:{password}")));
    stream.write_all(head.as_bytes()).await?;
    let mut answer = Vec::new();
    while !answer.ends_with(b"\r\n\r\n") && answer.len() < 1000 {
        answer.push(stream.read_u8().await?);
    }
    if answer.starts_with(b"HTTP/1.1 200") { Ok(stream) } else { Err(problem("no_connection", "No connection, or the address leads into a private network.")) }
}

async fn pass(mut stream: TcpStream, outside: &Outside, expected: &str, say: &Seen) -> std::io::Result<()> {
    // The head of the question, byte by byte up to the empty line, so nothing of what follows is swallowed.
    let mut head = Vec::with_capacity(512);
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 16 * 1024 {
            return Ok(());
        }
        head.push(tokio::time::timeout(Duration::from_secs(20), stream.read_u8()).await??);
    }
    let text = String::from_utf8_lossy(&head).into_owned();
    let mut lines = text.split("\r\n");
    let first = lines.next().unwrap_or("");
    let allowed = text.split("\r\n").filter_map(|line| line.split_once(':')).any(|(name, value)| name.eq_ignore_ascii_case("proxy-authorization") && value.trim() == expected);
    if !allowed {
        return stream.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"box\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
    }
    let mut words = first.split(' ');
    let (method, target) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
    let refused = b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    let (mut far, send_first) = if method == "CONNECT" {
        let Some(far) = connect(outside, target, say).await else { return stream.write_all(refused).await };
        stream.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n").await?;
        (far, Vec::new())
    } else {
        // Without TLS only to machines the owner made an exception for, such as a storage box in the same rack.
        let Some(place) = target.strip_prefix("http://").and_then(|rest| rest.split('/').next()) else { return stream.write_all(refused).await };
        let place = if place.rsplit_once(':').is_some_and(|(_, port)| port.parse::<u16>().is_ok()) { place.to_owned() } else { format!("{place}:80") };
        let Some(far) = connect(outside, &place, say).await else { return stream.write_all(refused).await };
        if !far.peer_addr().is_ok_and(|address| outside.excepted(address.ip())) {
            return stream.write_all(refused).await;
        }
        let kept: Vec<&str> = lines.filter(|line| !line.to_ascii_lowercase().starts_with("proxy-")).collect();
        (far, format!("{first}\r\n{}", kept.join("\r\n")).into_bytes())
    };
    far.write_all(&send_first).await?;
    tokio::io::copy_bidirectional(&mut stream, &mut far).await?;
    Ok(())
}

async fn connect(outside: &Outside, place: &str, say: &Seen) -> Option<TcpStream> {
    let (host, port) = place.rsplit_once(':')?;
    let end = outside.connect(host, port.parse().ok()?).await;
    let mut trouble = say.trouble.lock().unwrap_or_else(PoisonError::into_inner);
    match &end {
        Err(problem) if problem.code == "address_private" => say.refused.store(true, Relaxed),
        Err(problem) => *trouble = Some((trouble.as_ref().map_or_else(Instant::now, |(since, _)| *since), problem.clone())),
        Ok(_) => *trouble = None,
    }
    end.ok()
}

/// git and restic talk to their own machine directly, past the gateway, and the box then stops them. Say it before they try.
pub fn not_this_machine(host: &str) -> Result<()> {
    let host = host.trim_start_matches('[').trim_end_matches(']').trim_end_matches('.');
    if host.eq_ignore_ascii_case("localhost") || host.parse::<IpAddr>().is_ok_and(|address| address.to_canonical().is_loopback()) {
        return Err(problem("address_private", "This address leads to this machine."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn ask(gateway: &Gateway, text: String) -> String {
        let mut stream = TcpStream::connect(("127.0.0.1", gateway.port)).await.unwrap();
        stream.write_all(text.as_bytes()).await.unwrap();
        let mut answer = vec![0; 256];
        let read = stream.read(&mut answer).await.unwrap();
        String::from_utf8_lossy(&answer[..read]).into_owned()
    }

    #[tokio::test]
    async fn who_and_where_to() {
        let echo = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let place = echo.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = echo.accept().await {
                let mut bytes = vec![0; 1024];
                let read = stream.read(&mut bytes).await.unwrap();
                stream.write_all(&bytes[..read]).await.unwrap();
            }
        });
        let strict = Gateway::open(Outside::default()).await.unwrap();
        let key = |gateway: &Gateway| STANDARD.encode(format!("box:{}", gateway.password));
        assert!(ask(&strict, format!("CONNECT {place} HTTP/1.1\r\n\r\n")).await.contains(" 407 "), "without the password");
        assert!(ask(&strict, format!("CONNECT {place} HTTP/1.1\r\nProxy-Authorization: Basic {}\r\n\r\n", key(&strict))).await.contains(" 403 "), "to the inside");
        assert!(ask(&strict, format!("GET http://{place}/ HTTP/1.1\r\nProxy-Authorization: Basic {}\r\n\r\n", key(&strict))).await.contains(" 403 "));
        let open = Gateway::open(Outside::new(vec!["127.0.0.1".parse().unwrap()], vec![])).await.unwrap();
        assert!(ask(&open, format!("CONNECT {place} HTTP/1.1\r\nproxy-authorization: Basic {}\r\n\r\n", key(&open))).await.contains(" 200 "));
        let answer = ask(&open, format!("GET http://{place}/x HTTP/1.1\r\nHost: a\r\nProxy-Authorization: Basic {}\r\n\r\n", key(&open))).await;
        assert!(answer.starts_with("GET http://") && answer.contains("Host: a") && !answer.contains("Authorization"), "the password stays here: {answer}");
        assert!(open.trouble(Duration::ZERO).is_none());
        let closed = TcpListener::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap();
        ask(&open, format!("CONNECT {closed} HTTP/1.1\r\nproxy-authorization: Basic {}\r\n\r\n", key(&open))).await;
        assert_eq!(open.trouble(Duration::ZERO).unwrap().code, "no_connection");
        assert!(open.trouble(Duration::from_secs(60)).is_none() && strict.trouble(Duration::ZERO).is_none() && strict.refused());
        ask(&open, format!("CONNECT {place} HTTP/1.1\r\nproxy-authorization: Basic {}\r\n\r\n", key(&open))).await;
        assert!(open.trouble(Duration::ZERO).is_none(), "one that worked makes up for it");
        assert!(not_this_machine("LOCALHOST.").is_err() && not_this_machine("[::1]").is_err() && not_this_machine("127.0.0.9").is_err() && not_this_machine("a.example").is_ok());
    }
}
