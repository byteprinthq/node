//! Other machines that never come to an end: endless lists, answers that drip, and silence.
use super::*;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader},
    net::{TcpListener, TcpStream},
};

#[derive(Clone, Copy, PartialEq)]
enum Trap {
    /// Names without end.
    Names,
    /// One name without end.
    Name,
    /// One byte a second.
    Drip,
    /// Not even a greeting.
    Silence,
    /// No trap: an old server without MLSD that knows `LIST -a`, and one that takes `-a` for a name.
    Dots,
    NoDots,
}

/// FTP as far as our side of it needs it.
fn ftp(trap: Trap) -> u16 {
    let door = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = door.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in door.incoming() {
            std::thread::spawn(move || talk(stream?, trap));
        }
        Ok::<(), std::io::Error>(())
    });
    port
}

fn talk(mut stream: TcpStream, trap: Trap) -> std::io::Result<()> {
    if trap == Trap::Silence {
        std::thread::sleep(Duration::from_secs(60));
    }
    stream.write_all(b"220 welcome\r\n")?;
    let data = TcpListener::bind("127.0.0.1:0")?;
    let port = data.local_addr()?.port();
    for line in BufReader::new(stream.try_clone()?).lines() {
        let line = line?;
        let word = line.split(' ').next().unwrap_or("");
        let answer = match word {
            "USER" => "331 and the password?".to_owned(),
            "PASS" => "230 come in".to_owned(),
            "FEAT" if matches!(trap, Trap::Dots | Trap::NoDots) => "502 no".to_owned(),
            "PWD" => "257 \"/\"".to_owned(),
            "LIST" if trap == Trap::NoDots && line.contains("-a") => "550 no such file".to_owned(),
            "FEAT" => "211-this\r\n MLST type*;size*;modify*;\r\n211 end".to_owned(),
            "EPSV" => format!("229 there (|||{port}|)"),
            "PASV" => format!("227 there (127,0,0,1,{},{})", port / 256, port % 256),
            "MLSD" | "LIST" => "150 here it comes".to_owned(),
            _ => "200 fine".to_owned(),
        };
        stream.write_all(format!("{answer}\r\n").as_bytes())?;
        if word == "LIST" && answer.starts_with('5') {
            // The other side has opened this already.
            data.accept()?;
        }
        if (word == "MLSD" || word == "LIST") && answer.starts_with('1') {
            let (mut out, _) = data.accept()?;
            if matches!(trap, Trap::Dots | Trap::NoDots) {
                for name in [".", "..", ".hidden", "a.txt"].iter().filter(|name| line.contains("-a") || !name.starts_with('.')) {
                    out.write_all(format!("-rw-r--r-- 1 1000 1000 5 Jan 02 2020 {name}\r\n").as_bytes())?;
                }
                drop(out);
                stream.write_all(b"226 done\r\n")?;
                continue;
            }
            for n in 0u64.. {
                match trap {
                    Trap::Names => out.write_all(format!("type=file;size=1;modify=20200101000000; {n}.txt\r\n").as_bytes())?,
                    Trap::Name => out.write_all(&[b'a'; 4096])?,
                    _ => {
                        out.write_all(b"a")?;
                        std::thread::sleep(Duration::from_millis(300));
                    }
                }
            }
        }
    }
    Ok(())
}

struct Ssh;

impl russh::server::Handler for Ssh {
    type Error = russh::Error;

    async fn auth_password(&mut self, _: &str, _: &str) -> std::result::Result<russh::server::Auth, russh::Error> {
        Ok(russh::server::Auth::Accept)
    }

    async fn channel_open_session(&mut self, channel: russh::Channel<russh::server::Msg>, reply: russh::server::ChannelOpenHandle, _: &mut russh::server::Session) -> std::result::Result<(), russh::Error> {
        reply.accept().await;
        tokio::spawn(russh_sftp::server::run(channel.into_stream(), Endless(0)));
        Ok(())
    }

    async fn subsystem_request(&mut self, channel: russh::ChannelId, _: &str, session: &mut russh::server::Session) -> std::result::Result<(), russh::Error> {
        session.channel_success(channel)
    }
}

/// Every answer has more names.
struct Endless(u64);

impl russh_sftp::server::Handler for Endless {
    type Error = russh_sftp::protocol::StatusCode;

    fn unimplemented(&self) -> Self::Error {
        Self::Error::OpUnsupported
    }

    async fn init(&mut self, _: u32, _: HashMap<String, String>) -> std::result::Result<russh_sftp::protocol::Version, Self::Error> {
        Ok(russh_sftp::protocol::Version::new())
    }

    async fn opendir(&mut self, id: u32, path: russh_sftp::protocol::SftpString) -> std::result::Result<russh_sftp::protocol::Handle, Self::Error> {
        Ok(russh_sftp::protocol::Handle { id, handle: path.into() })
    }

    async fn readdir(&mut self, id: u32, _: russh_sftp::protocol::SftpHandle) -> std::result::Result<russh_sftp::protocol::Name, Self::Error> {
        self.0 += 100;
        let file = |n: u64| russh_sftp::protocol::File::new(format!("{}.txt", self.0 + n), russh_sftp::protocol::FileAttributes::empty());
        Ok(russh_sftp::protocol::Name { id, files: (0..100).map(file).collect() })
    }
}

/// The port and what the key of the machine is known by.
fn sftp(runtime: &tokio::runtime::Runtime) -> (u16, String) {
    use russh::keys::ssh_key::{HashAlg, PrivateKey, private::{Ed25519Keypair, KeypairData}};
    let key = PrivateKey::new(KeypairData::Ed25519(Ed25519Keypair::from_seed(&[7; 32])), "").unwrap();
    let print = key.public_key().fingerprint(HashAlg::Sha256).to_string();
    let config = Arc::new(russh::server::Config { keys: vec![key], ..Default::default() });
    let door = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let port = door.local_addr().unwrap().port();
    runtime.spawn(async move {
        while let Ok((stream, _)) = door.accept().await {
            let config = config.clone();
            tokio::spawn(async move { russh::server::run_stream(config, stream, Ssh).await?.await });
        }
    });
    (port, print)
}

/// How it ended, and after how many seconds.
fn ask(runtime: &tokio::runtime::Runtime, job: &Arc<Job>, source: &Value) -> (&'static str, u64) {
    let work = tempfile::tempdir().unwrap();
    let tools = Tools { outside: Outside::new(vec!["127.0.0.1".parse().unwrap()], Vec::new()), handle: runtime.handle().clone(), limits: Limits::default(), work: work.path().into() };
    let started = Instant::now();
    let end = look(job, &serde_json::from_value(json!({ "source": source })).unwrap(), &tools);
    (end.map_or_else(|problem| problem.code, |_| "fine"), started.elapsed().as_secs())
}

#[test]
fn listings_without_end() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let from = |port: u16| json!({ "kind": "ftp", "host": "127.0.0.1", "port": port, "user": "a", "tls": "none" });
    for trap in [Trap::Names, Trap::Name] {
        assert_eq!(ask(&runtime, &Job::quick(20), &from(ftp(trap))).0, "too_many");
    }
    let (port, print) = sftp(&runtime);
    let source = json!({ "kind": "sftp", "host": "127.0.0.1", "port": port, "user": "a", "password": "b", "host_key": print });
    assert_eq!(ask(&runtime, &Job::quick(20), &source).0, "too_many");
}

#[test]
fn names_with_a_dot_are_asked_for() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let work = tempfile::tempdir().unwrap();
    for (trap, names) in [(Trap::Dots, vec![".hidden", "a.txt"]), (Trap::NoDots, vec!["a.txt"])] {
        let tools = Tools { outside: Outside::new(vec!["127.0.0.1".parse().unwrap()], Vec::new()), handle: runtime.handle().clone(), limits: Limits::default(), work: work.path().into() };
        let question = json!({ "source": { "kind": "ftp", "host": "127.0.0.1", "port": ftp(trap), "user": "a", "tls": "none" } });
        let end = look(&Job::quick(20), &serde_json::from_value(question).unwrap(), &tools).unwrap();
        assert_eq!(end["items"].as_array().unwrap().iter().map(|item| item["name"].as_str().unwrap()).collect::<Vec<_>>(), names);
    }
}

#[test]
fn a_stop_and_the_time_count_while_waiting() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    for trap in [Trap::Drip, Trap::Silence] {
        let port = ftp(trap);
        for source in [json!({ "kind": "ftp", "host": "127.0.0.1", "port": port, "user": "a", "tls": "none" }), json!({ "kind": "sftp", "host": "127.0.0.1", "port": port, "user": "a", "password": "b" })] {
            if trap == Trap::Drip && source["kind"] == "sftp" {
                continue;
            }
            let (code, seconds) = ask(&runtime, &Job::quick(1), &source);
            assert!(code == "too_slow" && seconds < 4, "{code} after {seconds} s: {source}");
            let job = Job::quick(60);
            let other = job.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(1));
                other.stop();
            });
            let (code, seconds) = ask(&runtime, &job, &source);
            assert!(code == "stopped" && seconds < 4, "{code} after {seconds} s: {source}");
        }
    }
}
