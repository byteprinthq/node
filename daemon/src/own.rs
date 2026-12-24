//! The file this program runs from. Linux reads parts of it only when they are needed, so a file that is written over
//! changes the program while it runs: it goes on, but no longer finds what it should. A new file beside it, moved to its
//! name, does no harm, because the running program keeps the old one.
use std::{fs::Metadata, os::unix::fs::MetadataExt, path::Path, sync::OnceLock};

type Print = (u64, u64, u64, i64, i64);

static AT_START: OnceLock<Option<Print>> = OnceLock::new();

fn print(file: &Path) -> Option<Print> {
    let of = |about: Metadata| (about.dev(), about.ino(), about.len(), about.mtime(), about.mtime_nsec());
    std::fs::metadata(file).ok().map(of)
}

/// This follows the program itself, also after another file has taken its name.
fn own() -> Option<Print> {
    print(Path::new("/proc/self/exe"))
}

pub fn remember() {
    AT_START.get_or_init(own);
}

/// Was the file written over since the start? Without /proc nobody can tell, and it is not said.
pub fn exchanged() -> bool {
    AT_START.get().is_some_and(|start| start.is_some() && *start != own())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_over_is_not_the_same_as_replaced() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("program");
        std::fs::write(&file, "one").unwrap();
        // What /proc/self/exe does: it stays with the file, whatever its name is by now.
        let held = std::fs::File::open(&file).unwrap();
        let link = std::path::PathBuf::from(format!("/proc/self/fd/{}", std::os::fd::AsRawFd::as_raw_fd(&held)));
        let start = print(&link);
        std::fs::write(folder.path().join("new"), "two").unwrap();
        std::fs::rename(folder.path().join("new"), &file).unwrap();
        assert_eq!(print(&link), start);
        drop(held);

        std::fs::write(&file, "one").unwrap();
        let start = print(&file);
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(&file, "eno").unwrap();
        assert_ne!(print(&file), start);
        remember();
        assert!(!exchanged());
    }
}
