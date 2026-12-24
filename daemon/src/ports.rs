//! `byteprint-node ports`, and the same at the end of a pairing: which ports names and doors may lead to, and a few set aside
//! for doors. Both stand in the settings of the machine, so only its owner changes them, with a command as root. The panel
//! says which allocations there are; what is set already is never changed, new allocations are added to `server_ports`.
use crate::{
    client,
    config::{Config, NEVER_SERVERS, Ports},
    pair::{Owner, WINGS, wings, write},
    problem::{Result, problem},
    tls::Identity,
};
use serde::Deserialize;
use std::{ffi::OsString, io::ErrorKind, net::TcpListener, path::PathBuf, time::Duration};
use toml::Spanned;

/// So many are set aside at once. A server needs one.
const ASIDE: u16 = 20;

/// What the panel knows about the ports of this machine.
#[derive(Deserialize)]
pub struct Known {
    /// The allocations of this node. Older panels do not say them.
    #[serde(default)]
    pub server_ports: Option<Vec<Ports>>,
    /// Those of Wings, and of the panel in case it runs here, too.
    #[serde(default)]
    pub kept_ports: Vec<u16>,
}

/// In order, and what touches as one.
pub fn joined(mut all: Vec<Ports>) -> Vec<Ports> {
    all.sort();
    let mut end: Vec<Ports> = Vec::new();
    for ports in all {
        match end.last_mut() {
            Some(last) if u32::from(ports.0) <= u32::from(last.1) + 1 => last.1 = last.1.max(ports.1),
            _ => end.push(ports),
        }
    }
    end
}

/// The first free row. Linux takes ports of `system` for connections of its own, so a door there could find its port gone.
fn choose(taken: &[Ports], kept: &[u16], system: Ports, is_free: impl Fn(u16) -> bool) -> Option<Ports> {
    let rows = [(25700, 32740), (20000, 25680), (10000, 19980)].into_iter().flat_map(|(first, last)| (first..=last).step_by(ASIDE.into()));
    rows.map(|first| Ports(first, first + ASIDE - 1)).find(|new| {
        let touches = |other: &Ports| other.0 <= new.1 && new.0 <= other.1;
        !taken.iter().chain([&system]).any(touches) && (new.0..=new.1).all(|port| !kept.contains(&port) && !NEVER_SERVERS.contains(&port) && is_free(port))
    })
}

fn system() -> Ports {
    let text = std::fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range").unwrap_or_default();
    let mut both = text.split_whitespace().filter_map(|port| port.parse().ok());
    both.next().zip(both.next()).map_or(Ports(32768, u16::MAX), |(first, last)| Ports(first, last))
}

/// Nothing listens there, on no address of the machine.
fn is_free(port: u16) -> bool {
    TcpListener::bind(("0.0.0.0", port)).is_ok() && TcpListener::bind(("::", port)).map_or_else(|error| error.kind() != ErrorKind::AddrInUse, |_| true)
}

/// Ports for doors, unless there are some, or none are wanted. Says what it did.
pub fn set_aside(config: &mut Config, known: &Known, wanted: bool) {
    let (false, Some(allocations)) = (config.motd_ports.is_some(), &known.server_ports) else { return };
    if !wanted || config.off.iter().any(|off| off == "motd") {
        println!("No ports were set aside for answers while a server is off (motd_ports).");
        return;
    }
    let taken: Vec<Ports> = allocations.iter().chain(config.server_ports.iter().flatten()).copied().collect();
    let kept: Vec<u16> = known.kept_ports.iter().chain(&config.proxy.kept_ports).copied().chain([config.listen.port(), config.proxy.http_port, config.proxy.https_port]).collect();
    let Some(ports) = choose(&taken, &kept, system(), is_free) else {
        println!("There are no {ASIDE} free ports in a row for answers while a server is off. Choose some yourself: motd_ports in the settings.");
        return;
    };
    let ports = String::from(ports);
    println!("Set aside for answers while a server is off (motd_ports): {ports}, TCP.\n  Nothing listens there until a server uses it. Then players have to reach it: open these ports in the firewall.\n  Make no allocations there in the panel. Not wanted? Take the line motd_ports out of the settings, and say --no-motd-ports next time.");
    config.motd_ports = Some(ports);
}

/// Where the values stand in the file, so that everything else in it stays as the owner wrote it.
#[derive(Deserialize)]
struct Places {
    panel_key: Spanned<String>,
    server_ports: Option<Spanned<Vec<Ports>>>,
    motd_ports: Option<Spanned<String>>,
}

/// The text of the settings with both kinds of ports as in `config`.
fn changed(text: &str, config: &Config) -> Result<String> {
    let wrong = |error: String| problem("config", error);
    let places: Places = toml::from_str(text).map_err(|error| wrong(error.to_string()))?;
    // New lines come behind the key of the panel, which is always there, and above all tables.
    let key = places.panel_key.span().end;
    let behind = key + text[key..].find('\n').unwrap_or(text.len() - key);
    let server_ports = config.server_ports.as_ref().map(|all| format!("[{}]", all.iter().map(|ports| format!("\"{}\"", String::from(*ports))).collect::<Vec<_>>().join(", ")));
    let motd_ports = config.motd_ports.as_ref().map(|ports| format!("\"{ports}\""));
    let mut edits = Vec::new();
    for (name, place, value) in [("server_ports", places.server_ports.map(|place| place.span()), server_ports), ("motd_ports", places.motd_ports.map(|place| place.span()), motd_ports)] {
        match (place, value) {
            (Some(place), Some(value)) => edits.push((place, value)),
            (None, Some(value)) => edits.push((behind..behind, format!("\n{name} = {value}"))),
            _ => {}
        }
    }
    // From the end on, so that the places before it stay right.
    edits.sort_by_key(|(place, _)| std::cmp::Reverse(place.start));
    let mut text = text.to_owned();
    for (place, value) in edits {
        text.replace_range(place, &value);
    }
    let again: Config = toml::from_str(&text).map_err(|error| wrong(error.to_string()))?;
    let same = |config: &Config| toml::to_string(config).ok();
    if same(&again) == same(config) { Ok(text) } else { Err(wrong("The settings were not changed: this file is written in a way this command cannot change. Add server_ports and motd_ports yourself.".into())) }
}

pub async fn ports(mut arguments: impl Iterator<Item = OsString>) -> Result<()> {
    let wrong = |text: String| problem("arguments", text);
    let (mut plain, mut aside, mut path, mut wings_file) = (false, true, PathBuf::from(crate::CONFIG), PathBuf::from(WINGS));
    while let Some(name) = arguments.next() {
        let name = name.to_string_lossy().into_owned();
        let mut value = || arguments.next().ok_or_else(|| wrong(format!("{name} needs a value")));
        match name.as_str() {
            "--plain-http" => plain = true,
            "--no-motd-ports" => aside = false,
            "--config" => path = value()?.into(),
            "--wings" => wings_file = value()?.into(),
            _ => return Err(wrong(format!("There is no {name}. byteprint-node help names all there are."))),
        }
    }
    let mut config = Config::read(&path)?;
    let text = std::fs::read_to_string(&path)?;
    if config.panel.starts_with("http://") && !plain {
        return Err(problem("address", "This panel has no https: anybody on the way could name other ports. If you want that all the same, add --plain-http."));
    }
    let owner = Owner::of(&wings(&wings_file)?)?;
    let identity = owner.does(|| Identity::open_or_make(&config.state))?;
    let question = serde_json::json!({ "node": config.node });
    let (status, answer) = client::ask_panel(&config.panel, &identity, "ports", question, Duration::from_secs(20)).await?;
    match status {
        200 => {}
        403 => return Err(problem("panel", "The panel does not know this program, or the clocks of the two are more than a minute apart. Set the clock, or connect again from the page Node.")),
        404 => return Err(problem("panel", "The extension Node on the panel is too old for this, or switched off.")),
        _ => return Err(problem("panel", format!("The panel said no ({status})."))),
    }
    let known: Known = serde_json::from_slice(&answer).map_err(|error| problem("panel", error.to_string()))?;

    // Without that line every port is open already, and adding it would close some.
    if let (Some(old), Some(new)) = (&config.server_ports, &known.server_ports) {
        let more: Vec<Ports> = new.iter().filter(|new| !joined(old.clone()).iter().any(|old| old.0 <= new.0 && new.1 <= old.1)).copied().collect();
        if more.is_empty() {
            println!("Names and doors may lead to all ports of servers already (server_ports).");
        } else {
            let all = joined(old.iter().chain(&more).copied().collect());
            println!("Names and doors may now lead to these, too (server_ports): {}.", list(&more));
            config.server_ports = Some(all);
        }
    }
    if let Some(ports) = &config.motd_ports {
        println!("Set aside for answers while a server is off, as before (motd_ports): {ports}.");
    }
    set_aside(&mut config, &known, aside);
    let new = changed(&text, &config)?;
    if new == text {
        println!("{} stays as it is.", path.display());
        return Ok(());
    }
    write(&path, &new, owner.gid)?;
    println!("Written to {}. It counts from the next start of the program.", path.display());
    Ok(())
}

pub fn list(all: &[Ports]) -> String {
    all.iter().map(|ports| String::from(*ports)).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINUX: Ports = Ports(32768, 60999);

    #[test]
    fn a_free_row() {
        let choose = |taken: &[Ports], kept: &[u16], system, busy: &[u16]| choose(taken, kept, system, |port| !busy.contains(&port));
        assert_eq!(choose(&[], &[], LINUX, &[]), Some(Ports(25700, 25719)));
        // An allocation at either end, Wings, something that listens: the next row.
        assert_eq!(choose(&[Ports(25565, 25700)], &[], LINUX, &[]), Some(Ports(25720, 25739)));
        assert_eq!(choose(&[Ports(25719, 25719)], &[25739], LINUX, &[25745]), Some(Ports(25760, 25779)));
        // The range of the system, wherever it is.
        assert_eq!(choose(&[], &[], Ports(20000, 60999), &[]), Some(Ports(10000, 10019)));
        assert_eq!(choose(&[], &[], Ports(1024, 65535), &[]), None);
        // Never one of a database: 27017 lies in 27000 to 27019.
        assert_eq!(choose(&[Ports(25000, 26999)], &[], LINUX, &[]), Some(Ports(27020, 27039)));
        assert_eq!(choose(&[Ports(10000, 32767)], &[], LINUX, &[]), None);
    }

    #[test]
    fn what_listens_is_not_free() {
        for address in ["0.0.0.0", "127.0.0.1"] {
            let there = TcpListener::bind((address, 0)).unwrap();
            assert!(!is_free(there.local_addr().unwrap().port()), "{address}");
        }
        assert!(system().0 >= 1024 && system().0 < system().1);
    }

    #[test]
    fn touching_ones_become_one() {
        assert_eq!(joined(vec![Ports(30, 40), Ports(10, 20), Ports(21, 25), Ports(12, 13), Ports(50, 65535), Ports(65535, 65535)]), [Ports(10, 25), Ports(30, 40), Ports(50, 65535)]);
    }

    #[test]
    fn the_rest_of_the_file_stays() {
        let start = "# mine\npanel = \"p\" # here\nnode = \"n\"\npanel_key = \"k\" # the key\nvolumes = \"/srv/volumes\"\n";
        let end = "\n# jobs\n[limits]\njobs = 3 # not more\n";
        let one = format!("{start}server_ports = [\n    \"25565\", # the lobby\n]{end}");
        let mut config: Config = toml::from_str(&one).unwrap();
        assert_eq!(changed(&one, &config).unwrap(), format!("{start}server_ports = [\"25565\"]{end}"));
        config.server_ports = Some(vec![Ports(25565, 25570), Ports(30120, 30120)]);
        config.motd_ports = Some("25700-25719".into());
        let new = changed(&one, &config).unwrap();
        assert_eq!(new, format!("{}server_ports = [\"25565-25570\", \"30120\"]{end}", start.replace("the key\n", "the key\nmotd_ports = \"25700-25719\"\n")));
        assert_eq!(changed(&new, &config).unwrap(), new);
        // Both are missing, and the file ends without a line break.
        config.limits.jobs = 2;
        let bare = "node = \"n\"\npanel = \"p\"\nvolumes = \"/srv/volumes\"\npanel_key = \"k\"";
        assert!(changed(bare, &config).unwrap().ends_with("panel_key = \"k\"\nmotd_ports = \"25700-25719\"\nserver_ports = [\"25565-25570\", \"30120\"]"));
    }

    #[test]
    fn only_when_none_is_set_and_wanted() {
        let known = Known { server_ports: Some(vec![Ports(25565, 25565)]), kept_ports: vec![] };
        let after = |more: &str, known: &Known, wanted| {
            let mut config: Config = toml::from_str(&format!("panel = \"p\"\nnode = \"n\"\npanel_key = \"k\"\nvolumes = \"/srv/volumes\"\n{more}")).unwrap();
            set_aside(&mut config, known, wanted);
            config.motd_ports
        };
        assert_eq!(after("motd_ports = \"4000-4001\"", &known, true).as_deref(), Some("4000-4001"));
        assert_eq!((after("", &known, false), after("off = [\"motd\"]", &known, true)), (None, None));
        // An older panel does not say what is taken.
        assert_eq!(after("", &Known { server_ports: None, kept_ports: vec![] }, true), None);
        assert!(after("", &known, true).is_some());
    }
}
