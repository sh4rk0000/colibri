//! The C libraries that Zig prepares take minutes, so the downloads bring them, in `zig/ready`. It
//! is a cache of Zig, moved to another computer. Zig remembers each file that it read with its
//! place on the disk (inode) and its date, and prepares everything again when they changed: so the
//! first time, the new ones are written in its lists. If anything is not as expected, nothing is
//! written, and Zig only takes longer.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Size, inode and date in nanoseconds, like Zig sees them.
type Stat = (u64, u64, i64);

fn stat(p: &Path) -> Option<Stat> {
    let m = p.metadata().ok()?;
    let date = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some((m.len(), inode(p, &m)?, date.try_into().ok()?))
}
#[cfg(unix)]
fn inode(_: &Path, m: &std::fs::Metadata) -> Option<u64> {
    Some(std::os::unix::fs::MetadataExt::ino(m))
}
#[cfg(windows)]
fn inode(p: &Path, _: &std::fs::Metadata) -> Option<u64> {
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileInformationByHandle(file: *mut std::ffi::c_void, about: *mut [u32; 13]) -> i32;
    }
    let (file, mut about) = (std::fs::File::open(p).ok()?, [0; 13]);
    // the last two numbers are the two halves of the inode
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle().cast(), &mut about) };
    (ok != 0).then_some((about[11] as u64) << 32 | about[12] as u64)
}

/// The cache that Zig must use, when there is something ready next to it.
pub fn find(zig: &Path, cache: &Path) -> Option<PathBuf> {
    let ready = zig.with_file_name("ready");
    if !ready.is_dir() {
        return None;
    }
    let (_, ino, date) = stat(zig)?;
    let place = format!("{ino} {date}");
    let ours = if std::fs::write(ready.join("used"), "").is_ok() { ready } else { copy(&ready, cache, &place)? };
    let done = ours.join("place");
    if std::fs::read_to_string(&done).ok().as_ref() != Some(&place) {
        let mut known = HashMap::new();
        for list in std::fs::read_dir(ours.join("h")).ok()?.flatten().filter(|f| !f.file_name().to_string_lossy().contains('.')) {
            let list = list.path();
            if let Some(new) = std::fs::read(&list).ok().and_then(|old| update(old, zig, &ours, &mut known)) {
                let temp = list.with_extension("new"); // another coli may be reading the old one
                let _ = std::fs::write(&temp, new).and_then(|_| std::fs::rename(&temp, &list));
            }
        }
        let _ = std::fs::write(done, place);
    }
    Some(ours)
}

/// One list of Zig 0.17. For each file: size, inode and date (8 bytes each), the sum of what is
/// inside (16), then a byte for the folder that the path starts from, the path, and a zero.
fn update(mut list: Vec<u8>, zig: &Path, ours: &Path, known: &mut HashMap<Vec<u8>, Option<Stat>>) -> Option<Vec<u8>> {
    let mut at = 0;
    while at + 1 < list.len() {
        let start = at + 40;
        let end = start + 1 + list.get(start + 1..)?.iter().position(|b| *b == 0)?;
        let path = Path::new(std::str::from_utf8(&list[start + 1..end]).ok()?);
        let from = match list[start] >> 2 {
            0 if path.is_absolute() => PathBuf::new(),
            1 => zig.with_file_name("lib"),
            3 => ours.to_path_buf(),
            _ => return None,
        };
        let (size, ino, date) = (*known.entry(list[start..end].to_vec()).or_insert_with(|| stat(&from.join(path))))?;
        if list[at..at + 8] != size.to_le_bytes() {
            return None;
        }
        list[at + 8..at + 16].copy_from_slice(&ino.to_le_bytes());
        list[at + 16..at + 24].copy_from_slice(&date.to_le_bytes());
        at = end + 1;
    }
    Some(list)
}

/// Colibri was installed for everybody, in a folder where this user can't write, and Zig must be
/// able to write in its cache.
fn copy(ready: &Path, cache: &Path, place: &str) -> Option<PathBuf> {
    fn all(from: &Path, to: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(to)?;
        for f in std::fs::read_dir(from)? {
            let f = f?;
            if f.file_type()?.is_dir() {
                all(&f.path(), &to.join(f.file_name()))?;
            } else {
                // not `fs::copy`: it would keep the rights of a file that nobody can change
                std::io::copy(&mut std::fs::File::open(f.path())?, &mut std::fs::File::create(to.join(f.file_name()))?)?;
            }
        }
        Ok(())
    }
    let ours = cache.join(format!("ready-{}", place.replace(' ', "-")));
    if !ours.is_dir() {
        for old in std::fs::read_dir(cache).ok()?.flatten().filter(|f| f.file_name().to_string_lossy().starts_with("ready-")) {
            let _ = std::fs::remove_dir_all(old.path()); // of another version
        }
        let work = cache.join("work").join(format!("{}-ready", std::process::id()));
        if all(ready, &work).and_then(|_| std::fs::rename(&work, &ours)).is_err() {
            let _ = std::fs::remove_dir_all(&work); // or another coli was faster
        }
    }
    ours.is_dir().then_some(ours)
}
