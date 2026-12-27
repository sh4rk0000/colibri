//! Https for `web.serve_https`: Mbed TLS (included/mbedtls) and the few functions that use it
//! (included/https.c). They are compiled the first time that a program needs them, and kept.

use super::{age, stop, Compiler};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// The first line of a program that needs it.
pub const FRONT: &str = "#define HTTPS 1\n";

const OURS: &str = include_str!("../included/https.c");
const FILES: &[(&str, &str)] = include!("../included/mbedtls/files.rs");
/// Where the files look for each other, like in update.py. "" is for the two with the settings.
const FOLDERS: &[&str] = &[
    "",
    "library",
    "include",
    "tf-psa-crypto/include",
    "tf-psa-crypto/core",
    "tf-psa-crypto/dispatch",
    "tf-psa-crypto/platform",
    "tf-psa-crypto/utilities",
    "tf-psa-crypto/extras",
    "tf-psa-crypto/drivers/builtin/include",
    "tf-psa-crypto/drivers/builtin/src",
];
const SETTINGS: &[&str] = &["-DMBEDTLS_CONFIG_FILE=<mbedtls_config.h>", "-DTF_PSA_CRYPTO_CONFIG_FILE=<crypto_config.h>"];

/// The compiled files, for one system.
pub fn library(cc: &Compiler, cache: &Path, work: &Path) -> Vec<PathBuf> {
    // `coli build` makes several systems at once, and each library already uses every core
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock();
    let mut h = DefaultHasher::new();
    (OURS, FILES, SETTINGS, cc.version, cc.target, std::env::var("COLIBRI_CFLAGS").ok()).hash(&mut h);
    let done = cache.join("https").join(format!("{:016x}", h.finish()));
    let mut sources: Vec<&str> = FILES.iter().map(|f| f.0).filter(|f| f.ends_with(".c")).collect();
    sources.push("https.c");
    let object = |dir: &Path, source: &str| dir.join(Path::new(source).with_extension("o").file_name().unwrap());
    let all: Vec<PathBuf> = sources.iter().map(|s| object(&done, s)).collect();
    if all.iter().all(|f| f.exists()) {
        if age(&done).is_some_and(|a| a > 86400) {
            let used = done.join("used"); // see `clean`: what is used stays
            let _ = std::fs::write(&used, "");
            let _ = std::fs::remove_file(used);
        }
        return all;
    }
    super::say_ready();
    let (from, to) = (work.join("https"), work.join("objects"));
    let write = |name: &str, text: &str| {
        let f = from.join(name);
        std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(&f, text))
    };
    let mut files = FILES.iter().chain(&[("https.c", OURS)]);
    if let Err(e) = std::fs::create_dir_all(&to).and_then(|_| files.try_for_each(|(name, text)| write(name, text))) {
        let _ = std::fs::remove_dir_all(work);
        stop(&format!("Error: can't write in the folder {} ({e})", cache.display()));
    }
    let (next, problem) = (AtomicUsize::new(0), Mutex::new(None));
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
            s.spawn(|| {
                while let Some(source) = sources.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let mut c = cc.command(work);
                    c.args(["-c", "-ffunction-sections", "-fdata-sections"]).args(SETTINGS);
                    c.args(FOLDERS.iter().map(|f| format!("-I{}", from.join(f).display())));
                    c.arg(from.join(source)).arg("-o").arg(object(&to, source));
                    let bad = match c.output() {
                        Ok(r) if r.status.success() => continue,
                        Ok(r) => String::from_utf8_lossy(&r.stderr).lines().take(15).collect::<Vec<_>>().join("\n"),
                        Err(e) => e.to_string(),
                    };
                    next.store(sources.len(), Ordering::Relaxed); // the others stop too
                    problem.lock().unwrap().get_or_insert(bad);
                }
            });
        }
    });
    if let Some(p) = problem.into_inner().unwrap() {
        let _ = std::fs::remove_dir_all(work);
        std::eprintln!("{p}");
        stop("Error: can't prepare https for this program: is the disk full? If not, this is a bug in Colibri");
    }
    // in one step: another coli may do the same now
    let _ = std::fs::create_dir_all(cache.join("https"));
    if std::fs::rename(&to, &done).is_err() && !all.iter().all(|f| f.exists()) {
        let _ = std::fs::remove_dir_all(&done); // incomplete
        if let Err(e) = std::fs::rename(&to, &done) {
            let _ = std::fs::remove_dir_all(work);
            stop(&format!("Error: can't write in the folder {} ({e})", cache.display()));
        }
    }
    all
}
