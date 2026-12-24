//! Landlock: the kernel keeps a process to a few folders, also when it is tricked. The program limits itself at the
//! start, and git and restic get a box of their own: only the files of the one server they work for, and only one
//! port of this machine, behind which `gateway` checks every address.
//!
//! A box is made by starting this program again as `byteprint-node box …`, which limits itself and becomes the other one.
use crate::problem::{Result, problem};
use landlock::{ABI, Access, AccessFs, AccessNet, BitFlags, CompatLevel, Compatible, NetPort, PathBeneath, PathFd, Ruleset, RulesetAttr, RulesetCreatedAttr, RulesetStatus};
use std::{
    ffi::OsString,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, Default, Clone)]
pub struct Limits {
    pub read: Vec<PathBuf>,
    pub run: Vec<PathBuf>,
    pub write: Vec<PathBuf>,
    /// The only ports that may be connected to. Nothing: any.
    pub connect: Option<Vec<u16>>,
    /// Memory of its own that it may take. Nothing: as much as the unit has.
    pub memory_mb: Option<u64>,
}

/// Without Landlock git and restic are not started at all: a server could lead them into other folders.
pub fn works() -> bool {
    Ruleset::default().set_compatibility(CompatLevel::HardRequirement).handle_access(AccessFs::from_all(ABI::V3)).and_then(Ruleset::create).is_ok()
}

fn limits_connections() -> bool {
    Ruleset::default().set_compatibility(CompatLevel::HardRequirement).handle_access(AccessNet::ConnectTcp).and_then(Ruleset::create).is_ok()
}

impl Limits {
    /// What every program needs to start and to look up names and certificates. Not all of /etc, and nothing of /proc: a server
    /// can swap a folder for a link while it is being backed up, and gets everything from the backup that can be read here.
    pub fn basics() -> Self {
        let etc = ["ssl", "pki", "ca-certificates", "crypto-policies", "gnutls", "resolv.conf", "hosts", "nsswitch.conf", "host.conf", "gai.conf", "services", "passwd", "group", "localtime", "ld.so.cache", "gitconfig"];
        // On many machines /etc/resolv.conf is a link into /run.
        let other = ["/usr/share", "/dev/urandom", "/dev/random", "/run/systemd/resolve", "/run/resolvconf", "/run/NetworkManager"];
        Self {
            read: etc.iter().map(|name| Path::new("/etc").join(name)).chain(other.map(PathBuf::from)).collect(),
            run: ["/usr", "/bin", "/lib", "/lib64"].map(PathBuf::from).to_vec(),
            write: vec!["/dev/null".into()],
            connect: None,
            memory_mb: None,
        }
    }

    pub fn apply(&self) -> Result<()> {
        let failed = |error: landlock::RulesetError| problem("sandbox", error.to_string());
        let abi = ABI::V3;
        let read = AccessFs::ReadFile | AccessFs::ReadDir;
        let mut rules = Ruleset::default().handle_access(AccessFs::from_all(abi)).map_err(failed)?;
        if self.connect.is_some() {
            rules = rules.handle_access(AccessNet::ConnectTcp).map_err(failed)?;
        }
        let mut rules = rules.create().map_err(failed)?.no_new_privs(true);
        let groups: [(&[PathBuf], BitFlags<AccessFs>); 3] = [(&self.read, read), (&self.run, read | AccessFs::Execute), (&self.write, AccessFs::from_all(abi) & !AccessFs::Execute)];
        for (paths, access) in groups {
            for path in paths {
                // What is not there needs no permission.
                let Ok(fd) = PathFd::new(path) else { continue };
                let access = if path.is_dir() { access } else { access & AccessFs::from_file(abi) };
                rules = rules.add_rule(PathBeneath::new(fd, access)).map_err(failed)?;
            }
        }
        for port in self.connect.iter().flatten() {
            rules = rules.add_rule(NetPort::new(*port, AccessNet::ConnectTcp)).map_err(failed)?;
        }
        match rules.restrict_self().map_err(failed)?.ruleset {
            RulesetStatus::NotEnforced => Err(problem("sandbox", "This kernel has no Landlock (Linux 6.2 or newer has all that is needed).")),
            _ => Ok(()),
        }
    }

    /// A command that starts `program` inside these limits, with an empty environment.
    pub fn command(&self, program: &Path) -> Result<Command> {
        if !works() {
            return Err(problem("sandbox", "This kernel has no Landlock, so other programs cannot be kept to one server."));
        }
        let mut command = Command::new(std::env::current_exe()?);
        command.arg("box");
        for (name, paths) in [("--read", &self.read), ("--run", &self.run), ("--write", &self.write)] {
            for path in paths {
                command.arg(name).arg(path);
            }
        }
        for port in self.connect.iter().flatten() {
            command.arg("--connect").arg(port.to_string());
        }
        if let Some(memory) = self.memory_mb {
            command.arg("--memory").arg(memory.to_string());
        }
        command.arg("--").arg(program);
        command.env_clear().env("PATH", "/usr/bin:/bin").env("LC_ALL", "C").stdin(std::process::Stdio::null()).process_group(0);
        Ok(command)
    }
}

/// `byteprint-node box --read … --write … -- program arguments`: limits itself, then becomes the program.
pub fn enter(arguments: impl Iterator<Item = OsString>) -> Result<()> {
    let wrong = || problem("sandbox", "box: wrong arguments");
    let mut arguments = arguments;
    let mut limits = Limits::default();
    while let Some(name) = arguments.next() {
        if name == "--" {
            break;
        }
        let value = arguments.next().ok_or_else(wrong)?;
        match name.to_str() {
            Some("--read") => limits.read.push(value.into()),
            Some("--run") => limits.run.push(value.into()),
            Some("--write") => limits.write.push(value.into()),
            Some("--connect") => limits.connect.get_or_insert_default().push(value.to_str().and_then(|port| port.parse().ok()).ok_or_else(wrong)?),
            Some("--memory") => limits.memory_mb = Some(value.to_str().and_then(|mb| mb.parse().ok()).ok_or_else(wrong)?),
            _ => return Err(wrong()),
        }
    }
    let program = arguments.next().ok_or_else(wrong)?;
    if limits.connect.is_some() && !limits_connections() {
        // Linux before 6.7 cannot limit connections. The other program still gets the gateway as its only way out by its settings.
        limits.connect = None;
    }
    let _ = rustix::process::nice(10);
    // When the memory of the unit is used up, the kernel ends this one and not the program that started it.
    let _ = std::fs::write("/proc/self/oom_score_adj", "500");
    if let Some(bytes) = limits.memory_mb.map(|mb| mb * 1024 * 1024) {
        let limit = rustix::process::Rlimit { current: Some(bytes), maximum: Some(bytes) };
        rustix::process::setrlimit(rustix::process::Resource::Data, limit)?;
    }
    limits.apply()?;
    Err(Command::new(program).args(arguments).exec().into())
}
