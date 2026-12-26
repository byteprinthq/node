//! Byteprint Node: runs beside Wings and does what its API cannot. See docs/ of the extension Node.
use crate::problem::{Result, problem};
use std::{
    path::Path,
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};

mod auth;
mod backup;
mod beneath;
mod child;
mod client;
mod config;
mod fetch;
mod few;
mod gateway;
mod jobs;
mod motd;
mod outside;
mod own;
mod pair;
mod pieces;
mod places;
mod ports;
mod problem;
mod proxy;
mod sandbox;
mod scan;
mod search;
mod server;
mod sizes;
mod tls;
mod update;
mod waiting;
mod zips;

pub const CONFIG: &str = "/etc/byteprint-node/config.toml";

const HELP: &str = "byteprint-node, the program beside Wings for the extension Node

  byteprint-node pair --panel <address>   connect to the panel; asks for the code of the page Node, or reads it from a pipe
      --wings <file>    config of Wings, /etc/pterodactyl/config.yml by default
      --listen <ip:port>    0.0.0.0:8446 by default
      --only-from <addresses>   only these may connect at all: the panel's, with commas in between
      --config <file>   /etc/byteprint-node/config.toml by default
      --plain-http      allow a panel without https
      --no-motd-ports   set no ports aside for answers while a server is off
  byteprint-node ports [--no-motd-ports] [--wings <file>] [--config <file>] [--plain-http]
                                          open new allocations for names and doors, and set ports aside; run as root
  byteprint-node run [--config <file>]    work until stopped (the service does this)
  byteprint-node update [--plain-http]    get the newest release from the panel and check its signature; run as root
  byteprint-node version
  byteprint-node licences    the work of others in this program, and its licences";

/// The program travels alone from the panel to the machine, so the texts it has to bring along are inside.
const THIRD_PARTY: &str = include_str!("../../THIRD-PARTY.md");

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs())
}

fn main() -> ExitCode {
    // Two crates bring cryptography; everything here uses the same one.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut arguments = std::env::args_os().skip(1);
    let first = arguments.next().unwrap_or_default();
    let end = match first.to_str() {
        Some("run") => {
            own::remember();
            let path = match (arguments.next(), arguments.next()) {
                (Some(name), Some(path)) if name == "--config" => path,
                _ => CONFIG.into(),
            };
            run(Path::new(&path))
        }
        Some("pair") => tokio::runtime::Runtime::new().map_err(Into::into).and_then(|runtime| runtime.block_on(pair::pair(arguments))),
        Some("ports") => tokio::runtime::Runtime::new().map_err(Into::into).and_then(|runtime| runtime.block_on(ports::ports(arguments))),
        Some("update") => update::update(arguments),
        Some("user") => pair::user(arguments),
        Some("sftp-pipe") => tokio::runtime::Runtime::new().map_err(Into::into).and_then(|runtime| runtime.block_on(backup::pipe())),
        Some("box") => sandbox::enter(arguments),
        Some("licences" | "licenses") => {
            // Whoever reads this through `head` ends it early; that is no failure.
            let _ = std::io::Write::write_all(&mut std::io::stdout(), THIRD_PARTY.as_bytes());
            Ok(())
        }
        Some("version" | "--version" | "-V") => {
            println!("byteprint-node {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => {
            println!("{HELP}");
            return if matches!(first.to_str(), Some("" | "help" | "--help" | "-h")) { ExitCode::SUCCESS } else { ExitCode::from(2) };
        }
    };
    match end {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("{}", problem.text);
            ExitCode::FAILURE
        }
    }
}

fn run(path: &Path) -> Result<()> {
    let config = config::Config::read(path)?;
    if rustix::process::geteuid().is_root() {
        return Err(problem("config", "This program does not run as root. It needs the user the servers belong to (system.user in the config of Wings)."));
    }
    // Files are made with the rights they were asked for, and nothing of ours is for others.
    rustix::process::umask(rustix::fs::Mode::from_raw_mode(0o022));
    beneath::private_folder(&config.state)?;
    beneath::private_folder(&config.backups)?;
    // What a crash left half done.
    let work = config.state.join("work");
    let _ = std::fs::remove_dir_all(&work);
    beneath::private_folder(&work)?;
    let identity = std::sync::Arc::new(tls::Identity::open_or_make(&config.state)?);
    let key = pair::decode_key(&config.panel_key)?;
    beneath::check(&config.volumes)?;

    if sandbox::works() {
        let mut limits = sandbox::Limits::basics();
        limits.write.extend([config.volumes.clone(), config.state.clone(), config.backups.clone()]);
        limits.run.push(std::env::current_exe()?);
        limits.run.extend(backup::program());
        limits.apply()?;
    } else {
        eprintln!("This kernel has no Landlock. Search, sizes and most of fetch work; git and backups do not.");
    }

    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).max_blocking_threads(48).enable_all().build()?;
    runtime.block_on(async {
        let listen = config.listen;
        // From the very start: without anybody who hears it, this signal would end the program.
        let mut finish = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::user_defined1())?;
        let node = server::Node::new(config, key, identity.clone()).await?;
        let listener = tokio::net::TcpListener::bind(listen).await.map_err(|error| problem("config", format!("{listen}: {error}")))?;
        eprintln!("byteprint-node {} listens on {listen}", env!("CARGO_PKG_VERSION"));
        let jobs = node.jobs.clone();
        server::serve(node, &identity, listener, async move {
            use tokio::signal::unix::{SignalKind, signal};
            let (Ok(mut end), Ok(mut stop)) = (signal(SignalKind::terminate()), signal(SignalKind::interrupt())) else { return std::future::pending().await };
            // The installer asks for this before it changes the files: a backup of an hour is not cut off.
            let finished = async {
                finish.recv().await;
                eprintln!("ends as soon as the running jobs are done");
                jobs.finish().await;
            };
            tokio::select! { _ = end.recv() => {}, _ = stop.recv() => {}, () = finished => {} }
        })
        .await
    })
}
