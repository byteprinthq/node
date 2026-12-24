//! `byteprint-node update`: run by the owner of the machine, as root. The panel hands out the program, but whoever has taken
//! over the panel could hand out another one. So this looks for the signature of the people who make the program, with a key
//! that is in here. As long as there is no such key, it says so and changes nothing.
use crate::{
    config::Config,
    problem::{Problem, Result, problem},
};
use std::{
    ffi::OsString,
    io::Write,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// The public key of the releases. docs/releasing.md says how it is made; an empty file switches this off.
const KEY: &str = include_str!("../../resources/release-key.pub");
/// The very installer this program came with, and never the one of the panel: it runs as root.
const INSTALLER: &str = include_str!("../../resources/install.sh");
const NAME: &str = "byteprint-node";
const MOST_PROGRAM: u64 = 100 << 20;

/// Is there a key at all?
pub fn is_signed() -> bool {
    !KEY.trim().is_empty()
}

fn wrong(text: impl Into<String>) -> Problem {
    problem("not_signed", format!("{} Nothing was changed.", text.into()))
}

/// Does this list of sums carry the signature of this key?
fn check(key: &str, sums: &[u8], signature: &[u8]) -> Result<()> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let body: String = key.lines().filter(|line| !line.starts_with("-----")).map(str::trim).collect();
    // The last 65 bytes of such a key are the point, the rest only says which kind it is.
    let key = STANDARD.decode(body).ok().filter(|key| key.len() == 91 && key[26] == 4).ok_or_else(|| wrong("This program was built with a key it cannot read."))?;
    let key = ring::signature::UnparsedPublicKey::new(&ring::signature::ECDSA_P256_SHA256_ASN1, &key[26..]);
    key.verify(sums, signature).map_err(|_| wrong("What the panel offers is not signed by the people who make this program. Do not install it by other ways either, and look after your panel."))
}

fn numbers(version: &str) -> Option<[u64; 3]> {
    let all: Vec<u64> = version.split('.').map(|part| part.parse().ok()).collect::<Option<_>>()?;
    all.try_into().ok()
}

/// The first line names the program and its version, and is signed with the rest: an old release, or one of another program,
/// cannot be passed off as the newest. Then the sum of the file for this machine.
fn offered(sums: &str, mine: &str, file: &str) -> Result<(String, String)> {
    let version = sums.lines().next().and_then(|line| line.strip_prefix("# ")?.strip_prefix(NAME)?.strip_prefix(' ')).map(str::trim);
    let version = version.filter(|version| numbers(version).is_some()).ok_or_else(|| wrong("This is not a release of this program."))?;
    if numbers(version) < numbers(mine) {
        return Err(wrong(format!("The panel offers {version}, which is older than this one, {mine}.")));
    }
    let sum = sums.lines().filter_map(|line| line.split_once("  ")).find(|(_, name)| *name == file).map(|(sum, _)| sum);
    let sum = sum.filter(|sum| sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit())).ok_or_else(|| wrong(format!("The release has no {file}.")))?;
    Ok((version.to_owned(), sum.to_ascii_lowercase()))
}

/// The installer with what the panel would have put into it. Both end up in a script that runs as root.
fn script(panel: &str, sum: &str) -> Result<String> {
    let rest = panel.strip_prefix("https://").or_else(|| panel.strip_prefix("http://"));
    if !rest.is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b".-[]:/_".contains(&b))) {
        return Err(wrong("The address of the panel in the settings cannot be used."));
    }
    let none = |kind: &str| if kind == std::env::consts::ARCH { sum } else { "none" };
    Ok(INSTALLER.replace("@PANEL@", panel).replace("@SUM_x86_64@", none("x86_64")).replace("@SUM_aarch64@", none("aarch64")))
}

pub fn update(arguments: impl Iterator<Item = OsString>) -> Result<()> {
    if !is_signed() {
        return Err(problem("not_signed", "The releases of this program are not signed yet, so there is nothing here to check an update with. Use the update command of the page Node; whoever controls the panel then decides what this machine gets. Nothing was changed."));
    }
    let mut plain = false;
    for argument in arguments {
        if argument != "--plain-http" {
            return Err(problem("arguments", format!("There is no {}. Only --plain-http is possible here.", argument.to_string_lossy())));
        }
        plain = true;
    }
    if !rustix::process::geteuid().is_root() {
        return Err(problem("no_access", "This has to run as root: put sudo in front of it."));
    }
    let panel = Config::read(Path::new(crate::CONFIG))?.panel;
    if !plain && !panel.starts_with("https://") {
        return Err(problem("address", "This panel has no https, so anybody on the way can see and hold up what comes from it. If you want that all the same, add --plain-http."));
    }
    let work = Work::new()?;
    let get = |name: &str, most: u64| -> Result<Vec<u8>> {
        let (from, to) = (format!("{panel}/extensions/node/program/{name}"), work.0.join("download"));
        let mut curl = Command::new("curl");
        curl.args(["-fsSL", "--proto", if plain { "=https,http" } else { "=https" }, "--max-time", "600", "--max-filesize"]).arg(most.to_string()).arg("-o").arg(&to).arg(&from);
        let end = curl.status().map_err(|error| wrong(format!("curl cannot be started: {error}.")))?;
        let bytes = std::fs::read(&to).unwrap_or_default();
        let _ = std::fs::remove_file(&to);
        if end.success() && !bytes.is_empty() && bytes.len() as u64 <= most { Ok(bytes) } else { Err(wrong(format!("{from} could not be fetched."))) }
    };
    let (kind, mine) = (std::env::consts::ARCH, env!("CARGO_PKG_VERSION"));
    let sums = get("SHA256SUMS", 64 * 1024)?;
    check(KEY, &sums, &get("SHA256SUMS.sig", 1024)?)?;
    let (version, sum) = offered(&String::from_utf8_lossy(&sums), mine, &format!("{NAME}-{kind}"))?;
    if version == mine {
        println!("{NAME} {mine} is the newest. The program is put there once more.");
    } else {
        println!("{NAME} {mine} becomes {version}. The release is signed.");
    }
    let bytes = get(kind, MOST_PROGRAM)?;
    let found: String = ring::digest::digest(&ring::digest::SHA256, &bytes).as_ref().iter().map(|byte| format!("{byte:02x}")).collect();
    if found != sum {
        return Err(wrong("The program is not the one of the release."));
    }
    let program = work.0.join(NAME);
    std::fs::write(&program, bytes)?;
    let mut shell = Command::new("sh");
    shell.args(["-s", "--", "--program"]).arg(&program).args(plain.then_some("--plain-http")).stdin(Stdio::piped());
    let mut shell = shell.spawn()?;
    shell.stdin.take().expect("it was asked for").write_all(script(&panel, &sum)?.as_bytes())?;
    if shell.wait()?.success() { Ok(()) } else { Err(problem("failed", "The update did not come to its end. The lines above say why.")) }
}

/// A folder only root can look into. It goes with this.
struct Work(PathBuf);

impl Work {
    fn new() -> Result<Self> {
        let path = std::env::temp_dir().join(format!("{NAME}-{}", crate::jobs::random_id()));
        std::fs::create_dir(&path)?;
        let work = Self(path);
        std::fs::set_permissions(&work.0, std::fs::Permissions::from_mode(0o700))?;
        Ok(work)
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The published example of RFC 6979, A.2.5: P-256, SHA-256, the message "sample". Nobody uses that key.
    #[test]
    fn a_signature_is_checked() {
        let key = "-----BEGIN PUBLIC KEY-----\nMFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEYP7UuiVanTHJYet0xjVtaMBJuJI7\nYfps5mliLmDyn7Z5A/4QCLi8maQa6elWKLxk8vGyDC1+n1F3o8KU1EYimQ==\n-----END PUBLIC KEY-----\n";
        let hex = "3046022100efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716022100f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8";
        let good: Vec<u8> = (0..hex.len()).step_by(2).map(|n| u8::from_str_radix(&hex[n..n + 2], 16).unwrap()).collect();
        assert!(check(key, b"sample", &good).is_ok());
        for (key, text, signature) in [(key, &b"sample "[..], &good[..]), (key, b"sample", b"nothing"), ("nonsense", b"sample", &good), ("", b"sample", &good)] {
            assert_eq!(check(key, text, signature).unwrap_err().code, "not_signed");
        }
        assert!(!is_signed() || check(KEY, b"", b"").unwrap_err().text.contains("not signed by"), "the key is empty or good");
    }

    #[test]
    fn a_release_says_what_it_is() {
        let sum = "A".repeat(64);
        let list = |first: &str| format!("{first}\n{sum}  byteprint-node-x86_64\n");
        let look = |list: &str| offered(list, "1.2.0", "byteprint-node-x86_64").map_err(|problem| problem.code);
        assert_eq!(look(&list("# byteprint-node 1.10.0")), Ok(("1.10.0".into(), "a".repeat(64))));
        assert_eq!(look(&list("# byteprint-node 1.2.0")).unwrap().0, "1.2.0");
        for first in ["# byteprint-node 1.1.9", "# byp 2.0.0", "# byteprint-node", "# byteprint-nodes 2.0.0", "# byteprint-node 2", "2.0.0", ""] {
            assert_eq!(look(&list(first)), Err("not_signed"), "{first}");
        }
        assert!(offered(&list("# byteprint-node 1.2.0"), "1.2.0", "byteprint-node-aarch64").is_err());
    }

    #[test]
    fn the_installer_inside() {
        let text = script("https://panel.example.com", &"a".repeat(64)).unwrap();
        assert!(!text.contains("@PANEL@") && !text.contains("@SUM_") && text.contains("panel='https://panel.example.com'"));
        for bad in ["https://a'; reboot; '", "ftp://a", "https://", "https://a b"] {
            assert!(script(bad, "").is_err(), "{bad}");
        }
        // Both have the same key, or none.
        let body: String = KEY.lines().filter(|line| !line.starts_with("-----")).collect();
        assert!(INSTALLER.contains(&format!("\nrelease_key='{body}'\n")));
        assert_eq!(INSTALLER.lines().last(), Some("main \"$@\""), "half a download does nothing");
    }
}
