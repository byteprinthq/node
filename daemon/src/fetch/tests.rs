use super::{sftp::read_key, *};
use base64::{Engine, engine::general_purpose::STANDARD};
use russh::keys::ssh_key::{Cipher, Kdf, LineEnding, PrivateKey, private::{Ed25519Keypair, KeypairData}};
use std::{
    os::unix::fs::{MetadataExt, symlink},
};

const SERVER: &str = "438a9b95-a9b8-44fb-ae8b-c85800a4b0d0";

struct Place {
    base: tempfile::TempDir,
    volume: Volume,
}

impl Place {
    fn new() -> Self {
        let base = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(base.path().join("volumes").join(SERVER)).unwrap();
        std::fs::write(base.path().join("secret"), "of the owner").unwrap();
        let volume = Volume::open(&base.path().join("volumes"), SERVER).unwrap();
        Self { base, volume }
    }

    fn at(&self, path: &str) -> PathBuf {
        self.base.path().join("volumes").join(SERVER).join(path)
    }

    fn text(&self, path: &str) -> String {
        std::fs::read_to_string(self.at(path)).unwrap_or_else(|error| format!("{path}: {error}"))
    }
}

fn order(extra: Value) -> Order {
    let mut all = json!({ "source": { "kind": "archive", "address": "https://a.example/x.zip" }, "disk": 0 });
    all.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    serde_json::from_value(all).unwrap()
}

fn with_writer(place: &Place, order: &Order, disk: u64, most: u64, work: impl FnOnce(&mut Writer<'_>) -> Result<()>) -> Result<Report> {
    let (job, room) = (Job::for_tests(), Room::measure(&place.volume, disk, 0)?);
    let mut writer = Writer::new(&job, &place.volume, &room, order, most)?;
    work(&mut writer)?;
    Ok(writer.report)
}

fn unpack(place: &Place, order: &Order, disk: u64, bytes: &[u8]) -> Result<Report> {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(bytes).unwrap();
    with_writer(place, order, disk, 1000, |writer| archive::unpack(&file, writer))
}

fn zipped(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, content) in entries {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(content).unwrap();
    }
    zip.add_symlink("way-out", "../../secret", zip::write::SimpleFileOptions::default()).unwrap();
    zip.finish().unwrap().into_inner()
}

/// The crate refuses to write bad names, so they are written into the bytes of the header.
fn tarred(entries: &[(&str, tar::EntryType, &str, &[u8])]) -> Vec<u8> {
    let mut tar = tar::Builder::new(Vec::new());
    for (name, kind, link, content) in entries {
        let mut header = tar::Header::new_gnu();
        header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
        header.as_old_mut().linkname[..link.len()].copy_from_slice(link.as_bytes());
        header.set_entry_type(*kind);
        header.set_size(content.len() as u64);
        header.set_mode(0o4755);
        header.set_mtime(1_700_000_000);
        header.set_cksum();
        tar.append(&header, *content).unwrap();
    }
    tar.into_inner().unwrap()
}

#[test]
fn a_zip_that_wants_out() {
    let place = Place::new();
    let zip = zipped(&[("../../secret", b"mine"), ("/etc/passwd", b"root"), ("a\\b.txt", b"windows"), ("plugins/x.jar", b"jar"), ("hidden/key", b"k")]);
    let report = unpack(&place, &order(json!({ "hidden": ["/in/hidden"], "to": "in" })), 0, &zip).unwrap();
    assert_eq!(std::fs::read_to_string(place.base.path().join("secret")).unwrap(), "of the owner");
    assert_eq!((place.text("in/a/b.txt").as_str(), place.text("in/plugins/x.jar").as_str()), ("windows", "jar"));
    assert_eq!(place.text("in/etc/passwd"), "root", "a slash in front means nothing");
    assert!(!place.at("in/way-out").exists() && !place.at("in/hidden/key").exists());
    assert_eq!((report.files, report.left_out), (3, 3), "{report:?}");
}

#[test]
fn a_tar_that_wants_out() {
    use tar::EntryType as T;
    let place = Place::new();
    let evil = tarred(&[
        ("../secret", T::Regular, "", b"mine"),
        ("door", T::Symlink, "../..", b""),
        ("door/secret", T::Regular, "", b"through"),
        ("twin", T::Link, "../../secret", b""),
        ("disk", T::Block, "", b""),
        ("pipe", T::Fifo, "", b""),
        ("fine", T::Regular, "", b"yes"),
    ]);
    let report = unpack(&place, &order(json!({})), 0, &evil).unwrap();
    assert_eq!(std::fs::read_to_string(place.base.path().join("secret")).unwrap(), "of the owner");
    assert_eq!(place.text("door/secret"), "through", "the link was never made, so this is an ordinary folder");
    assert!(!place.at("twin").exists() && !place.at("disk").exists() && !place.at("pipe").exists());
    let about = std::fs::metadata(place.at("fine")).unwrap();
    assert_eq!((about.mode() & 0o7777, about.mtime()), (0o755, 1_700_000_000), "no setuid");
    assert_eq!((report.files, report.left_out), (2, 5));

    // A link the server itself put there.
    symlink(place.base.path(), place.at("plugins")).unwrap();
    let report = unpack(&place, &order(json!({})), 0, &tarred(&[("plugins/secret", T::Regular, "", b"mine"), ("later", T::Regular, "", b"yes")])).unwrap();
    assert_eq!(std::fs::read_to_string(place.base.path().join("secret")).unwrap(), "of the owner");
    assert_eq!((report.failed, report.files, place.text("later").as_str()), (1, 1, "yes"));
}

#[test]
fn archives_that_are_traps() {
    use tar::EntryType as T;
    let place = Place::new();
    let packed = |bytes: &mut dyn Read| {
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        std::io::copy(bytes, &mut gz).unwrap();
        gz.finish().unwrap()
    };
    // Eight MB of nothing into a server that may hold one.
    let big = packed(&mut tarred(&[("zero", T::Regular, "", &vec![0; 8 << 20])]).as_slice());
    assert!(big.len() < 100_000);
    assert_eq!(unpack(&place, &order(json!({})), 1, &big).unwrap_err().code, "no_room");
    assert_eq!(std::fs::read_dir(place.at("")).unwrap().count(), 0, "nothing half done stays");
    // A name of two gigabytes. Only its start is read, and the growth is noticed.
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(T::GNULongName);
    header.set_size(4 << 30);
    header.set_cksum();
    let mut endless = std::io::Read::chain(&header.as_bytes()[..], std::io::repeat(b'a').take(40 << 20));
    let name = packed(&mut endless);
    assert_eq!(unpack(&place, &order(json!({})), 0, &name).unwrap_err().code, "bomb");
    // Too many entries.
    let many = with_writer(&place, &order(json!({})), 0, 3, |writer| (0..4).try_for_each(|at| writer.entry(&format!("f{at}"), Some(&mut &b"x"[..]), 1, None, false)));
    assert_eq!(many.unwrap_err().code, "too_many");
    assert_eq!(unpack(&place, &order(json!({})), 0, b"<!DOCTYPE html>").unwrap_err().code, "no_archive");
    assert_eq!(unpack(&place, &order(json!({})), 0, b"PK\x03\x04 cut off").unwrap_err().code, "broken");
}

#[test]
fn only_some_and_unwrapped() {
    let place = Place::new();
    let files = ["pack-1.2/plugins/a.jar", "pack-1.2/server.properties", "pack-1.2/world/level.dat"];
    let tar = tarred(&files.map(|name| (name, tar::EntryType::Regular, "", &b"new"[..])));
    std::fs::write(place.at("server.properties"), "old").unwrap();
    let report = unpack(&place, &order(json!({ "unwrap": true, "replace": "never", "names": ["plugins", "server.properties"] })), 0, &tar).unwrap();
    assert_eq!((place.text("plugins/a.jar").as_str(), place.text("server.properties").as_str()), ("new", "old"));
    assert!(!place.at("pack-1.2").exists() && !place.at("world").exists());
    assert_eq!((report.files, report.kept, report.left_out), (1, 1, 1));
}

/// A machine whose connection breaks in the middle of a file, a few times.
struct Shaky {
    breaks: std::rc::Rc<std::cell::Cell<u32>>,
}

const LONG: usize = 700_000;

impl Far for Shaky {
    fn list(&mut self, folder: &str, _: &mut Space) -> Result<Vec<Item>> {
        let file = |name: &str, size| Item { name: name.into(), kind: Kind::File, size, modified: Some(1_600_000_000), executable: false };
        let folder_ = |name: &str| Item { name: name.into(), kind: Kind::Folder, size: 0, modified: None, executable: false };
        Ok(match folder {
            "/srv" => vec![folder_("world"), file("..", 1), file("a/b", 1), file("small", 5), Item { kind: Kind::Other, ..file("pipe", 0) }],
            "/srv/world" => vec![file("big", LONG as u64), file("gone", 3)],
            _ => return Err(problem("not_found", "")),
        })
    }

    fn open(&mut self, path: &str, from: u64) -> Result<Box<dyn Read + '_>> {
        let from = usize::try_from(from).unwrap();
        Ok(match path {
            "/srv/small" => Box::new(&b"small"[from..]),
            "/srv/world/big" if self.breaks.get() > 0 => {
                self.breaks.set(self.breaks.get() - 1);
                Box::new(std::io::repeat(b'x').take(300_000).chain(Broken))
            }
            "/srv/world/big" => Box::new(std::io::repeat(b'x').take((LONG - from) as u64)),
            _ => return Err(problem("not_found", "")),
        })
    }
}

struct Broken;

impl Read for Broken {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::ConnectionReset.into())
    }
}

#[test]
fn goes_on_after_a_break_and_the_second_time() {
    let place = Place::new();
    let breaks = std::rc::Rc::new(std::cell::Cell::new(1));
    let order = order(json!({ "folder": "/srv" }));
    let shaky = || Shaky { breaks: breaks.clone() };
    let mut again = 0;
    let first = with_writer(&place, &order, 0, 100, |writer| {
        writer.copy(Box::new(shaky()), &mut || {
            again += 1;
            Ok(Box::new(shaky()))
        })
    })
    .unwrap();
    assert_eq!((first.files, first.failed, first.left_out, again), (2, 1, 3, 1), "{first:?}");
    assert_eq!((place.text("small").as_str(), std::fs::metadata(place.at("world/big")).unwrap().len()), ("small", LONG as u64));
    assert_eq!(first.bytes, 5 + 400_000, "the second try brought only the rest");
    let second = with_writer(&place, &order, 0, 100, |writer| writer.copy(Box::new(shaky()), &mut || Ok(Box::new(shaky())))).unwrap();
    assert_eq!((second.files, second.same, second.bytes), (0, 2, 0));
}

#[test]
fn only_newer_ones_and_a_comparison() {
    let place = Place::new();
    let shaky = || Shaky { breaks: std::rc::Rc::default() };
    let here = |path: &str, text: &str, time: u64| {
        std::fs::create_dir_all(place.at("world")).unwrap();
        std::fs::write(place.at(path), text).unwrap();
        std::fs::File::options().write(true).open(place.at(path)).unwrap().set_modified(std::time::UNIX_EPOCH + Duration::from_secs(time)).unwrap();
    };
    let compare = || {
        let (job, room, order) = (Job::for_tests(), Room::measure(&place.volume, 0, 0).unwrap(), order(json!({ "folder": "/srv" })));
        Writer::new(&job, &place.volume, &room, &order, 100).unwrap().compare(&mut shaky()).unwrap()
    };
    let all = compare();
    assert_eq!((all.files, all.bytes, all.missing, all.missing_bytes, all.left_out), (3, LONG as u64 + 8, 3, LONG as u64 + 8, 3), "{all:?}");
    assert!(!place.at("world").exists(), "a comparison writes nothing");

    here("small", "mine!", 1_700_000_000);
    here("world/big", "old", 1_500_000_000);
    let some = compare();
    assert_eq!((some.missing, some.different, some.newer_here, some.newer_there, some.other_size, some.same), (1, 2, 1, 1, 1, 0), "{some:?}");
    assert!(some.differ.contains(&("small".into(), "time")) && some.differ.contains(&("world/big".into(), "size")) && some.differ.contains(&("world/gone".into(), "missing")));

    let newer = order(json!({ "folder": "/srv", "replace": "newer" }));
    let end = with_writer(&place, &newer, 0, 100, |writer| writer.copy(Box::new(shaky()), &mut || Ok(Box::new(shaky())))).unwrap();
    assert_eq!((end.files, end.kept, end.failed), (1, 1, 1), "{end:?}");
    assert_eq!((place.text("small").as_str(), std::fs::metadata(place.at("world/big")).unwrap().len()), ("mine!", LONG as u64));
    assert_eq!(compare().same, 1);
}

#[test]
fn what_cannot_fit_does_not_begin() {
    let place = Place::new();
    std::fs::write(place.at("full"), vec![0; 500_000]).unwrap();
    let shaky = || Shaky { breaks: std::rc::Rc::default() };
    let end = with_writer(&place, &order(json!({ "folder": "/srv" })), 1, 100, |writer| writer.copy(Box::new(shaky()), &mut || Ok(Box::new(shaky()))));
    assert_eq!(end.unwrap_err().code, "no_room");
    assert!(!place.at("world").exists() && !place.at("small").exists());
    assert!(check(&order(json!({ "compare": true }))).is_err(), "an archive has nothing to compare");
}

#[test]
fn orders_are_read_strictly() {
    assert!(check(&order(json!({ "to": "../x" }))).is_err());
    assert!(check(&order(json!({ "names": ["a/b"] }))).is_err());
    for address in ["http://a.example/x", "https://localhost/x", "https://a:b@a.example/", "ssh://a.example", "file:///etc", "ext::sh -c id", "--upload-pack=x"] {
        assert!(check(&order(json!({ "source": { "kind": "git", "address": address } }))).is_err(), "{address}");
    }
    for branch in ["--x", "a b", "a..b", ""] {
        assert!(check(&order(json!({ "source": { "kind": "git", "address": "https://a.example/x", "branch": branch } }))).is_err(), "{branch}");
    }
    assert!(check(&order(json!({ "source": { "kind": "git", "address": "https://a.example/x.git", "branch": "feature/x" } }))).is_ok());
    assert!(serde_json::from_value::<Order>(json!({ "source": { "kind": "file", "path": "/etc" }, "disk": 0 })).is_err());
}

/// One of the kinds with a header, from its text without line breaks.
fn pem(kind: &str, body: &str) -> String {
    let lines: Vec<&str> = body.as_bytes().chunks(64).map(|line| std::str::from_utf8(line).unwrap()).collect();
    format!("-----BEGIN {kind}-----\n{}\n-----END {kind}-----\n", lines.join("\n"))
}

/// Made for these tests, they open nothing.
const RSA: &str = "MIIEogIBAAKCAQEAi+UMEWiP3iOkI2mB4Eha0uWFS6I2Ay/J5d9t4i7HauVT0PcfLyTQouVkILO+ezqJj9EkHoKDHx5Lu38cEZi4cMzCqCO43V/ZeCGyzSa24zlsCtY+xmh1S/FXgKKms6Ba60IdHUS8xPPuPcQQ49noa4Irb7wJvDODxmLl1uKE68deIoO5gTPR62PTnJN0PFo8BOeNQVW8LYOT4xM8vs5gy6YjMHJFbU9+GTGwZQkFe3kcePCbkXQC9vFGubTesar4rAClmXxCcHPR3I+GtnPDx8mulygXfD7cJ7ps0STK2ukmq9bIcM1dQOKr+VslArAs/+L8i1vDH1wZg7XkmszVfQIDAQABAoIBAAwvE4kpRgJvBeV5qRtAt1GlNiHwtkCPzHHuBDLN/TCaWYhFGvJZrqbJUMT9B/V76ILd5bCXOwFI+7KQRFW6AIepJbj20ivMTx3vMr87BHRaH3FQLeEiNDkRg3FLeTZYHHhfO+GSh4L7IGrrunGFxyrPMvuacRny6KKszAoWP2+4vp0/f+RxyBxmSFOpVmiwZXBnf1ejXnrll9q079iXYk5/C5JbheSDA4XOgKDkGEK6GYo92aF3sjFg7L9BFkalOL8ZzHhVKd8lRVdfEwauEbJrrIxxgWZz1h+t3LDdUHpxJI/LsYy7JEJdQguuzy3cFmAEeLwfXnVZ1CkcaJ0thGcCgYEAwszN9NajTT1mHJ2dveFOmV5bYgGPvGLlqqLCFZ/zvvBbbVY38f7p4Ju+OlZLAYFyz/txDqlOuaA860/Afv4Q5oFGIj+0oBUL67WKP//PHr+IbheHk6XCXolGg3sNMimAIxzSO3dKpHEVYwVBgVyqUyKhPOdHhPTXVWeJNdDeMx8CgYEAt9heq2FnwvJXO+nQFkKUp+J2n0G3B1oRfrPaqZrPlq/LGYmRMqa9s0fSzx7sXo2U/ny0DcdDUHOe1KMb9e0Eq7xql/I6iErdUZA2z5YR4F6/ZzqyVc7Z37ERAbW+UDfDKd0mrnWDmrtMAcz1o0okTx02l4Z5Ffwo+ovm4KqTX+MCgYA0uhDJQ8uh3YulFTicK78Fnlen2HpaaH53yGQ2TDxCo3ZrytmLxA7z/9PmoHLe7nXwO8PnTwaDEg9LNiQJe6WBbt5X6NxwNCIs48+O8SPT084O1omY+lX5FrkiX4071aXcWzHAbNKkXgOG8OZBKJ7lr8rq3EMshsU+Va77BRUPywKBgGPA211SdOKqa/ruWyI47kBJ+ONg3Nb4YBXHsRXmEk1JBYLNyiMZpkTo69HGjaqgV//d2jS/sh6tHbly53EBMk+c5JmdrXTWalAfWB4652g/AMwaZTl6C238vaWX37PXDeZhQOPYj5gdmJhBheccC6eBymVdacYsFHAeCSBObbjRAoGAHyeCyWmUS1Qpl/Dfx+54YxboySM/eCjyOI0tGHKRqRRjmpenFWxMlIIQIg9z3C7H92ZSAqNIHiXo+RgeEKNx7rzuPL6w1bcrGNlBS9VWZJqCkkH4TyHDr4y5FNTyuxj6QPBOjQHi3cE9fNc/hF+mAOu3ikZL3CPBRRQbLF45y00=";
const EC: &str = "MHcCAQEEIAil4otiB+97lnT6SUXNVBrBQ2rQUlaNtp9iKQv/5zy+oAoGCCqGSM49AwEHoUQDQgAETOBMWVN31/pefbJDc2uhfH3wSm41sozD9Pz1W8uW84lTzVKs7DjzhSa0QGktvoCFu3T4mvEKv678gRt2APEQGw==";

/// A key that opens itself with this many rounds; only few of them are really done here.
fn ssh(rounds: u32) -> String {
    let key = PrivateKey::new(KeypairData::Ed25519(Ed25519Keypair::from_seed(&[7; 32])), "").unwrap();
    if rounds == 0 {
        return key.to_openssh(LineEnding::LF).unwrap().to_string();
    }
    let salt = vec![9; 16];
    let bytes = key.encrypt_with(Cipher::Aes256Ctr, Kdf::Bcrypt { salt, rounds: 2 }, 1, "secret").unwrap().to_bytes().unwrap();
    let place = bytes.windows(20).position(|part| part == [&[9; 16][..], &[0, 0, 0, 2]].concat()).unwrap() + 16;
    pem("OPENSSH PRIVATE KEY", &STANDARD.encode([&bytes[..place], &rounds.to_be_bytes(), &bytes[place + 4..]].concat()))
}

#[test]
fn keys_that_cost_nothing() {
    let plain = ssh(0);
    let pkcs8 = pem("PRIVATE KEY", &STANDARD.encode([&[0x30, 0x2e, 2, 1, 0, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 4, 0x22, 4, 0x20][..], &[7; 32]].concat()));
    for key in [&plain, &ssh(2), &ssh(1000), &pem("RSA PRIVATE KEY", RSA), &pem("EC PRIVATE KEY", EC), &pkcs8] {
        for text in [key.clone(), key.replace('\n', "\r\n"), format!("\u{feff}\n \t{}\n\n", key.replace('\n', " \n"))] {
            assert!(read_key(&text).is_ok(), "{text}");
        }
    }
    assert!(read_key(&ssh(2)).unwrap().decrypt("secret").is_ok());
}

#[test]
fn all_other_keys_are_refused() {
    let code = |text: &str| read_key(text).err().map(|problem| if problem.more.is_some_and(|more| more["why"] == "putty_key") { "putty_key" } else { problem.code });
    let putty = "PuTTY-User-Key-File-3: ssh-ed25519\nEncryption: aes256-cbc\nKey-Derivation: Argon2id\nArgon2-Memory: 1048576\nArgon2-Passes: 13\n";
    for before in ["", "\n\n", " \t", "\r\n", "\u{feff}", "\u{feff}\n\u{a0}\u{2003}", "\u{b}\u{c}\u{85}\u{2028}"] {
        assert_eq!(code(&format!("{before}{putty}")), Some("putty_key"), "{before:?}");
        assert_eq!(code(&format!("{before}{putty}{}", ssh(0))), Some("putty_key"));
    }
    let (plain, rsa) = (ssh(0), pem("RSA PRIVATE KEY", RSA));
    let locked = rsa.replacen("KEY-----\n", "KEY-----\nProc-Type: 4,ENCRYPTED\nDEK-Info: AES-128-CBC,7E4BA7A243D267D59B215751B055372A\n\n", 1);
    for text in [
        String::new(), "a key".into(), ssh(1001), ssh(1_048_576), ssh(u32::MAX), locked,
        pem("ENCRYPTED PRIVATE KEY", RSA), pem("DSA PRIVATE KEY", RSA), pem("PUBLIC KEY", RSA), pem("OPENSSH PRIVATE KEY", RSA), pem("RSA PRIVATE KEY", ""),
        // Two at once, one inside another, something before, after or in between, ends that do not fit.
        format!("{plain}{rsa}"), format!("{rsa}{}", ssh(1001)), format!("{plain}{putty}"), format!("a\n{plain}"), format!("\0{putty}"), format!("\u{200b}{putty}"),
        plain.replacen("KEY-----\n", &format!("KEY-----\n{putty}"), 1), plain.replacen("KEY-----\n", "KEY-----\n-----BEGIN ENCRYPTED PRIVATE KEY-----\n", 1),
        plain.replace("END OPENSSH", "END RSA"), plain.replace("-----END OPENSSH PRIVATE KEY-----", ""), plain.replace('\n', ""), plain.to_lowercase(),
        format!("{}{plain}", " \n".repeat(9000)).replace("KEY-----\n", &format!("KEY-----\n{}", "\n".repeat(17000))),
    ] {
        assert_eq!(code(&text), Some("key"), "{}", &text[..text.len().min(300)]);
    }
}
