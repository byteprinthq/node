//! `byteprint-node pair`: run once, as root, by the owner of the machine. It reads from the config of Wings where the
//! servers are and whose files they are, tells the panel the key of this program, and gets the key of the panel.
use crate::{
    auth::is_uuid,
    beneath::private_folder,
    client,
    config::{Config, Limits, ProxyConfig},
    ports::{self, Known},
    problem::{Result, problem},
    outside::Network,
    tls::Identity,
};
use rustix::{
    fd::OwnedFd,
    fs::{Gid, Mode, OFlags, Uid},
};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::HashMap,
    ffi::OsString,
    io::{IsTerminal, Read, Write},
    net::SocketAddr,
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Welcome {
    node: String,
    panel_key: String,
    #[serde(default)]
    own_names: Vec<String>,
    #[serde(flatten)]
    ports: Known,
}

/// Both lists, each once.
fn both<T: Ord + Clone>(one: Option<&Vec<T>>, two: Vec<T>) -> Vec<T> {
    let mut all: Vec<T> = one.cloned().unwrap_or_default();
    all.extend(two);
    all.sort();
    all.dedup();
    all
}

/// The settings of Wings as `system.user.uid` = `988`. Wings writes this file itself, so its shape is always the same;
/// lists and everything unusual are left out.
fn flat(yaml: &str) -> HashMap<String, String> {
    let mut stack: Vec<(usize, String)> = Vec::new();
    let mut all = HashMap::new();
    for line in yaml.lines() {
        let text = line.trim_start();
        let depth = line.len() - text.len();
        if text.is_empty() || text.starts_with(['#', '-']) {
            continue;
        }
        let Some((key, value)) = text.split_once(':') else { continue };
        while stack.last().is_some_and(|(above, _)| *above >= depth) {
            stack.pop();
        }
        stack.push((depth, key.trim().to_owned()));
        let value = value.trim().trim_matches(['"', '\'']);
        if !value.is_empty() {
            all.insert(stack.iter().map(|(_, key)| key.as_str()).collect::<Vec<_>>().join("."), value.to_owned());
        }
    }
    all
}

/// The user the servers belong to, and with that this program.
#[derive(Clone, Copy)]
pub struct Owner {
    uid: u32,
    pub gid: u32,
}

impl Owner {
    pub fn of(wings: &HashMap<String, String>) -> Result<Self> {
        let number = |key: &str| wings.get(key).and_then(|value| value.parse::<u32>().ok());
        let (Some(uid), Some(gid)) = (number("system.user.uid"), number("system.user.gid")) else {
            return Err(problem("config", "The config of Wings does not say whose the files are (system.user). Start Wings once (systemctl start wings), then run the same command again."));
        };
        if uid == 0 { Err(problem("config", "The servers of this Wings belong to root. This program does not run as root. Give them to a user of their own (system.user in the config of Wings), then run the same command again.")) } else { Ok(Self { uid, gid }) }
    }

    fn is_me(self) -> bool {
        rustix::process::geteuid().as_raw() == self.uid
    }

    /// Does something as this user, on a thread that gives the rights of root away for good. In a folder this user owns,
    /// every name may be a link to anywhere, so root does nothing in there.
    pub fn does<T: Send>(self, work: impl FnOnce() -> Result<T> + Send) -> Result<T> {
        if self.is_me() {
            return work();
        }
        let (uid, gid) = (Uid::from_raw(self.uid), Gid::from_raw(self.gid));
        let become_him = || {
            rustix::thread::set_thread_groups(&[gid])?;
            rustix::thread::set_thread_res_gid(gid, gid, gid)?;
            rustix::thread::set_thread_res_uid(uid, uid, uid)
        };
        let end = std::thread::scope(|scope| {
            scope.spawn(|| become_him().map_err(|error| problem("no_access", format!("{error}. Run this as root."))).and_then(|()| work())).join()
        });
        end.unwrap_or_else(|_| Err(problem("inside", "The program made a mistake.")))
    }

    /// A folder only this user may open. Root makes it where only root can change names, and nowhere else.
    fn folder(self, path: &Path) -> Result<()> {
        if self.is_me() || !only_root_changes(path.parent().unwrap_or(path)) {
            return self.does(|| private_folder(path)).map_err(|error| problem("no_access", format!("{}: {}", path.display(), error.text)));
        }
        private_folder(path)?;
        let folder = this_folder(path)?;
        let about = rustix::fs::fstat(&folder)?;
        if ![0, self.uid].contains(&about.st_uid) {
            return Err(problem("no_access", format!("{} belongs to user {}, not to user {}. Look why. If nobody needs it, move that folder away, then run the same command again.", path.display(), about.st_uid, self.uid)));
        }
        rustix::fs::fchown(&folder, Some(Uid::from_raw(self.uid)), Some(Gid::from_raw(self.gid)))?;
        Ok(rustix::fs::fchmod(&folder, Mode::from_raw_mode(0o700))?)
    }
}

/// The folder itself, not what a link of this name leads to.
fn this_folder(path: &Path) -> Result<OwnedFd> {
    rustix::fs::open(path, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty()).map_err(|error| problem("no_access", format!("{}: {error}", path.display())))
}

/// Can nobody but root put something else in the place of this folder, or of a new name in it? Of what is not there yet, the
/// nearest folder above counts.
fn only_root_changes(path: &Path) -> bool {
    let is_fine = |folder: &Path| match std::fs::symlink_metadata(folder) {
        // A link of root's own leads where root wants. What is at its end is looked at below.
        Ok(about) if about.is_symlink() => about.uid() == 0,
        // In a folder such as /tmp everybody may make names, but not change the ones of others.
        Ok(about) => about.is_dir() && about.uid() == 0 && (about.mode() & 0o022 == 0 || about.mode() & 0o1000 != 0),
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    };
    let there = path.ancestors().find_map(|path| path.canonicalize().ok());
    // The way as it is written first: a link of somebody else on it could lead to a folder of root.
    path.ancestors().all(is_fine) && there.is_some_and(|there| there.ancestors().all(is_fine))
}

/// The settings of Wings.
pub fn wings(path: &Path) -> Result<HashMap<String, String>> {
    let text = std::fs::read_to_string(path).map_err(|error| problem("config", format!("{}: {error}. Is Wings installed here? Then say where with --wings.", path.display())))?;
    Ok(flat(&text))
}

/// `byteprint-node user --wings <file>`: for the installer, which writes the service.
pub fn user(mut arguments: impl Iterator<Item = OsString>) -> Result<()> {
    let path = match (arguments.next(), arguments.next()) {
        (Some(name), Some(path)) if name == "--wings" => path.into(),
        _ => PathBuf::from(WINGS),
    };
    let owner = Owner::of(&wings(&path)?)?;
    println!("{} {}", owner.uid, owner.gid);
    Ok(())
}

/// The code never stands in the command, where everybody on the machine could read it in the list of programs.
fn read_code() -> Result<String> {
    let mut from = std::io::stdin();
    let mut text = String::new();
    if from.is_terminal() {
        eprint!("The code from the page Node: ");
        from.read_line(&mut text)?;
    } else {
        Read::by_ref(&mut from).take(1000).read_to_string(&mut text)?;
    }
    let code = text.trim();
    if code.len() == 40 && code.bytes().all(|b| b.is_ascii_alphanumeric()) { Ok(code.to_owned()) } else { Err(problem("arguments", "This is not a code. Copy the whole command from the page Node of the panel.")) }
}

pub const WINGS: &str = "/etc/pterodactyl/config.yml";

pub async fn pair(arguments: impl Iterator<Item = OsString>) -> Result<()> {
    let wrong = |text: String| problem("arguments", text);
    let (mut panel, mut plain, mut aside, mut only_from) = (String::new(), false, true, None::<Vec<Network>>);
    let mut wings_file = PathBuf::from(WINGS);
    let mut path = PathBuf::from(crate::CONFIG);
    let mut listen: SocketAddr = SocketAddr::from(([0, 0, 0, 0], 8446));
    let mut arguments = arguments;
    while let Some(name) = arguments.next() {
        let name = name.to_string_lossy().into_owned();
        if name == "--plain-http" {
            plain = true;
            continue;
        }
        if name == "--no-motd-ports" {
            aside = false;
            continue;
        }
        let value = arguments.next().and_then(|value| value.into_string().ok()).ok_or_else(|| wrong(format!("{name} needs a value")))?;
        match name.as_str() {
            "--panel" => value.trim_end_matches('/').clone_into(&mut panel),
            "--wings" => wings_file = value.into(),
            "--only-from" => only_from = Some(value.split(',').map(str::parse).collect::<std::result::Result<_, String>>().map_err(wrong)?),
            "--config" => path = value.into(),
            "--listen" => listen = value.parse().map_err(|_| wrong("--listen needs an address and a port, such as 0.0.0.0:8446".into()))?,
            _ => return Err(wrong(format!("There is no {name}. Copy the whole command from the page Node of the panel."))),
        }
    }
    if panel.is_empty() {
        return Err(wrong("Copy the whole command from the page Node of the panel.".into()));
    }
    if panel.starts_with("http://") && !plain {
        return Err(problem("address", "This panel has no https: anybody on the way could read and change what is agreed on now. If you want that all the same, add --plain-http."));
    }

    let wings = wings(&wings_file)?;
    let number = |key: &str| wings.get(key).and_then(|value| value.parse::<u32>().ok());
    let volumes = PathBuf::from(wings.get("system.data").map_or("/var/lib/pterodactyl/volumes", String::as_str));
    let volumes = volumes.canonicalize().map_err(|error| problem("config", format!("{}: {error}. The config of Wings says that the servers are there (system.data). Mend that, then run the same command again.", volumes.display())))?;
    let owner = Owner::of(&wings)?;

    // What the owner decided before stays.
    let before = Config::read(&path).ok();
    let state = before.as_ref().map_or_else(|| PathBuf::from("/var/lib/byteprint-node"), |config| config.state.clone());
    let backups = before.as_ref().map_or_else(|| state.join("backups"), |config| config.backups.clone());
    for folder in [&state, &backups] {
        owner.folder(folder)?;
    }
    let identity = owner.does(|| Identity::open_or_make(&state))?;
    let code = read_code()?;

    let body = json!({ "code": code, "pin": identity.pin, "port": listen.port(), "version": env!("CARGO_PKG_VERSION"), "arch": std::env::consts::ARCH });
    let (status, answer) = client::post_to_panel(&format!("{panel}/extensions/node/pair"), body.to_string().into_bytes(), plain).await.map_err(|error| problem(error.code, format!("The panel at {panel} was not reached: {} Check that this machine can open that address, then run the same command again.", error.text)))?;
    if status != 200 {
        let said = serde_json::from_slice::<serde_json::Value>(&answer).ok().and_then(|answer| answer["message"].as_str().map(str::to_owned));
        return Err(problem("panel", format!("The panel said no ({status}). {}", said.unwrap_or_else(|| "Check in the panel that the extension Node is switched on, and that the address in the command is the one of the panel. Then copy a new command from the page Node.".into()))));
    }
    let welcome: Welcome = serde_json::from_slice(&answer).map_err(|_| problem("panel", "This was not the answer of a panel with the extension Node. Update the extension on the panel, then copy a new command from the page Node."))?;
    if !is_uuid(&welcome.node) || decode_key(&welcome.panel_key).is_err() {
        return Err(problem("panel", "The panel sent something this program cannot use. Update the extension Node on the panel, then copy a new command from its page."));
    }

    let mut kept_ports = vec![listen.port()];
    kept_ports.extend(["api.port", "system.sftp.bind_port"].iter().filter_map(|key| number(key)).filter_map(|port| u16::try_from(port).ok()));
    let old = before.as_ref();
    let server_ports = match (old.and_then(|c| c.server_ports.as_ref()), welcome.ports.server_ports.clone()) {
        (old, Some(new)) => Some(ports::joined(both(old, new))),
        (old, None) => old.cloned(),
    };
    if let Some(ports) = &server_ports {
        let which = if ports.is_empty() { "none yet, the panel has no allocations for this node".to_owned() } else { ports::list(ports) };
        println!("Names and doors may lead to these ports only (server_ports): {which}.");
    }
    let mut config = Config {
        panel,
        node: welcome.node,
        panel_key: welcome.panel_key,
        listen,
        only_from: only_from.or_else(|| old.map(|c| c.only_from.clone())).unwrap_or_default(),
        volumes: volumes.clone(),
        state,
        backups,
        off: old.map(|c| c.off.clone()).unwrap_or_default(),
        private_networks: old.map(|c| c.private_networks.clone()).unwrap_or_default(),
        own_names: welcome.own_names.clone(),
        limits: old.map_or_else(Limits::default, |c| c.limits.clone()),
        inside: wings.get("docker.network.interface").and_then(|address| address.parse().ok()).unwrap_or(std::net::IpAddr::from([127, 0, 0, 1])),
        motd_ports: old.and_then(|c| c.motd_ports.clone()),
        clamd: old.map_or_else(|| "/run/clamav/clamd.ctl".into(), |c| c.clamd.clone()),
        server_ports,
        proxy: ProxyConfig { kept_names: both(old.map(|c| &c.proxy.kept_names), welcome.own_names), kept_ports: both(old.map(|c| &c.proxy.kept_ports), kept_ports), ..old.map(|c| c.proxy.clone()).unwrap_or_default() },
    };
    ports::set_aside(&mut config, &welcome.ports, aside);
    write(&path, &whole(&config)?, owner.gid)?;
    open_the_way(&volumes, owner, &path.with_file_name("volumes-before"))?;
    println!("Connected. Settings: {}. The program runs as user {} and listens on {listen}.", path.display(), owner.uid);
    Ok(())
}

pub fn decode_key(text: &str) -> Result<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.decode(text).ok().filter(|key| key.len() == 32).ok_or_else(|| problem("config", "panel_key is not a key. Connect this node again: copy the command from the page Node of the panel."))
}

/// All settings as a new file.
fn whole(config: &Config) -> Result<String> {
    let text = toml::to_string_pretty(config).map_err(|error| problem("config", error.to_string()))?;
    Ok(format!("# Written by byteprint-node pair. Yours to change; the panel cannot. Restart the program afterwards.\n# Every setting is explained in docs/machine.md of the extension Node.\n{text}"))
}

/// Root's file; the program may read it, nobody else.
pub fn write(path: &Path, text: &str, gid: u32) -> Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let part = path.with_extension("part");
    let _ = std::fs::remove_file(&part);
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o640).open(&part)?;
    file.write_all(text.as_bytes())?;
    if rustix::process::geteuid().is_root() {
        rustix::fs::fchown(&file, None, Some(Gid::from_raw(gid)))?;
    }
    Ok(std::fs::rename(&part, path)?)
}

/// Wings makes the folder of all servers with rights for root only. The program is not root: the group of the servers
/// may pass through (not list) it. What is inside keeps its own rights. `note` says how it was, for `--remove`.
fn open_the_way(volumes: &Path, Owner { uid, gid }: Owner, note: &Path) -> Result<()> {
    let folder = this_folder(volumes)?;
    let about = rustix::fs::fstat(&folder)?;
    let mode = about.st_mode & 0o7777;
    if about.st_uid == uid || mode & 0o001 != 0 || (about.st_gid == gid && mode & 0o010 != 0) {
        return Ok(());
    }
    if mode & 0o070 != 0 && about.st_gid != gid || !only_root_changes(volumes) {
        println!("Note: user {uid} cannot enter {}. Give it the right to pass through, for example: setfacl -m u:{uid}:x {}", volumes.display(), volumes.display());
        return Ok(());
    }
    std::fs::write(note, format!("{mode:o} {}\n", about.st_gid))?;
    rustix::fs::fchown(&folder, None, Some(Gid::from_raw(gid)))?;
    rustix::fs::fchmod(&folder, Mode::from_raw_mode(mode | 0o010))?;
    println!("{}: group {gid} may now pass through it.", volumes.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Ports;

    #[test]
    fn the_config_of_wings() {
        let all = flat("debug: false\napi:\n  host: 0.0.0.0\n  port: 8080\n  ssl:\n    enabled: true\n  trusted_proxies: []\nsystem:\n  data: \"/srv/a b\"\n  user:\n    rootless:\n      enabled: false\n    uid: 988\n    gid: 987\n  sftp:\n    bind_port: 2022\nallowed_origins:\n- '*'\nremote: 'https://p.example:8'\n");
        for (key, value) in [("api.port", "8080"), ("system.data", "/srv/a b"), ("system.user.uid", "988"), ("system.user.gid", "987"), ("system.sftp.bind_port", "2022"), ("remote", "https://p.example:8"), ("api.ssl.enabled", "true")] {
            assert_eq!(all.get(key).map(String::as_str), Some(value), "{key}");
        }
    }

    /// The user of the servers made links of the names root is about to use.
    #[test]
    fn root_follows_no_link_of_the_user() {
        use std::os::unix::fs::{chown, symlink};
        if !rustix::process::geteuid().is_root() {
            return;
        }
        let base = tempfile::tempdir().unwrap();
        let (state, owner) = (base.path().join("state"), Owner { uid: 988, gid: 988 });
        std::fs::set_permissions(base.path(), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let of = |path: &Path| std::fs::metadata(path).map(|about| (about.uid(), about.mode() & 0o777)).unwrap();
        // The first time.
        for folder in [state.clone(), state.join("backups")] {
            owner.folder(&folder).unwrap();
            assert_eq!(of(&folder), (988, 0o700));
        }
        let pin = owner.does(|| Identity::open_or_make(&state)).unwrap().pin;
        assert_eq!(of(&state.join("tls.key")), (988, 0o600));
        assert_eq!(owner.does(|| Identity::open_or_make(&state)).unwrap().pin, pin);
        // Again, with links in the way.
        let (etc, shadow) = (base.path().join("etc"), base.path().join("etc/shadow"));
        std::fs::create_dir(&etc).unwrap();
        std::fs::write(&shadow, "secret").unwrap();
        let before = (of(&etc), of(&shadow));
        std::fs::remove_dir(state.join("backups")).unwrap();
        std::fs::remove_file(state.join("tls.key")).unwrap();
        symlink(&etc, state.join("backups")).unwrap();
        symlink(&shadow, state.join("tls.key")).unwrap();
        owner.folder(&state).unwrap();
        let _ = owner.folder(&state.join("backups"));
        let _ = owner.folder(&state.join("backups/new"));
        assert!(owner.does(|| Identity::open_or_make(&state)).is_err());
        assert_eq!((of(&etc), of(&shadow)), before);
        assert!(!etc.join("new").exists());
        // The folder itself is a link, or somebody else's.
        symlink(&etc, base.path().join("link")).unwrap();
        assert!(owner.folder(&base.path().join("link")).is_err());
        chown(&etc, Some(1234), None).unwrap();
        assert!(owner.folder(&etc).is_err());
        assert!(only_root_changes(base.path()) && !only_root_changes(&state) && !only_root_changes(&etc.join("not/there")));
    }

    #[test]
    fn the_file_can_be_read_again() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("etc/config.toml");
        let config = Config {
            panel: "https://p.example".into(),
            node: "438a9b95-a9b8-44fb-ae8b-c85800a4b0d0".into(),
            panel_key: "x".into(),
            listen: "[::]:9".parse().unwrap(),
            only_from: vec!["10.0.0.1".parse().unwrap()],
            volumes: "/var/lib/v".into(),
            state: "/var/lib/s".into(),
            backups: "/srv/b".into(),
            off: vec!["scan".into()],
            private_networks: vec!["10.0.0.0/8".parse().unwrap()],
            own_names: vec!["n.example".into()],
            limits: Limits::default(),
            proxy: ProxyConfig::default(),
            inside: [172, 18, 0, 1].into(),
            motd_ports: Some("25700-25719".into()),
            server_ports: Some(vec![Ports(25565, 25600), Ports(30000, 30000)]),
            clamd: "/run/clamav/clamd.ctl".into(),
        };
        write(&path, &whole(&config).unwrap(), 0).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().mode() & 0o777, 0o640);
        assert_eq!(toml::to_string(&Config::read(&path).unwrap()).unwrap(), toml::to_string(&config).unwrap());
        for (from, to) in [("scan", "typo"), ("/var/lib/s\"", "/var/lib/v/s\""), ("/srv/b", "/"), ("panel =", "pannel =")] {
            std::fs::write(&path, std::fs::read_to_string(&path).unwrap().replace(from, to)).unwrap();
            assert!(Config::read(&path).is_err(), "{from}");
            write(&path, &whole(&config).unwrap(), 0).unwrap();
        }
    }
}
