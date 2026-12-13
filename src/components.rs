//! Optional offline workers. All downloads are explicitly requested, pinned
//! to the shipped manifest and verified before extraction or execution.
use crate::i18n::tr;
use flate2::read::GzDecoder;
use ring::digest::{Context, SHA256};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Pack {
    Translation,
    Ocr,
}

#[derive(Deserialize)]
struct Asset {
    url: String,
    size: u64,
    sha256: String,
}
impl Asset {
    fn name(&self) -> &str {
        self.url.rsplit('/').next().unwrap()
    }
}

#[derive(Deserialize)]
struct Platform {
    python: Vec<Asset>,
    translate: Vec<Asset>,
    ocr: Vec<Asset>,
}
#[derive(Deserialize)]
struct Catalog {
    models: Vec<Asset>,
    tessdata: Vec<Asset>,
    #[serde(flatten)]
    platforms: BTreeMap<String, Platform>,
}
fn catalog() -> &'static Catalog {
    static DATA: OnceLock<Catalog> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../resources/components.json"))
            .expect("bundled component catalog")
    })
}

fn target() -> &'static str {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => "x86_64-unknown-linux-gnu",
        ("windows", "x86_64") => "x86_64-pc-windows-msvc",
        ("macos", "x86_64") => "x86_64-apple-darwin",
        ("macos", "aarch64") => "aarch64-apple-darwin",
        _ => "unsupported",
    }
}

fn base() -> PathBuf {
    let root = std::env::var_os("GLINT_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            directories::ProjectDirs::from("dev", "Glint", "glint")
                .unwrap()
                .data_local_dir()
                .to_owned()
        });
    root.join("components").join("v1").join(target())
}

fn runtime_path(root: &Path) -> PathBuf {
    root.join(if cfg!(windows) {
        "python/python.exe"
    } else {
        "python/bin/python3.12"
    })
}

fn quiet(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
}
fn python(root: &Path) -> Command {
    let mut cmd = Command::new(runtime_path(root));
    quiet(&mut cmd);
    cmd.args(["-I", "-S", "-B", "-X", "utf8", "-c"]);
    if std::env::var_os("GLINT_SETUP_DEBUG").is_some() {
        cmd.stderr(Stdio::inherit());
    }
    cmd
}
fn has_runtime(root: &Path) -> bool {
    runtime_path(root).is_file()
        && python(root)
            .arg("import zipfile, shutil")
            .status()
            .is_ok_and(|s| s.success())
}

const BOOT: &str = r#"import os, sys
lib = os.path.join(os.environ["GLINT_DATA"], "lib")
sys.path.insert(0, lib)
if os.name == "nt":
    dll_path = os.add_dll_directory(lib)
"#;
fn worker(root: &Path, data: &Path, pack: Pack) -> Command {
    let mut cmd = python(root);
    let script = match pack {
        Pack::Translation => include_str!("../scripts/translate.py"),
        Pack::Ocr => include_str!("../scripts/offline-ocr.py"),
    };
    cmd.arg(format!("{BOOT}{script}"))
        .env("GLINT_DATA", data)
        .env("GLINT_MODELS", data)
        .env("OMP_THREAD_LIMIT", "2")
        .env("OPENBLAS_NUM_THREADS", "1")
        .env_remove("TESSDATA_PREFIX");
    cmd
}

impl Pack {
    fn directory(self) -> PathBuf {
        base().join(match self {
            Self::Translation => "translation",
            Self::Ocr => "ocr",
        })
    }
    pub fn installed(self) -> bool {
        self.directory().join(".ready").is_file() && runtime_path(&base()).is_file()
    }
    pub fn command(self) -> Option<Command> {
        self.installed()
            .then(|| worker(&base(), &self.directory(), self))
    }
    fn files(self, include_runtime: bool) -> Vec<&'static Asset> {
        let data = catalog();
        let Some(platform) = data.platforms.get(target()) else {
            return vec![];
        };
        let mut files = vec![];
        if include_runtime {
            files.extend(&platform.python);
        }
        match self {
            Self::Translation => {
                files.extend(&platform.translate);
                files.extend(&data.models);
            }
            Self::Ocr => {
                files.extend(&platform.ocr);
                files.extend(&data.tessdata);
            }
        }
        files
    }
    pub fn size_mb(self) -> u64 {
        self.files(!runtime_path(&base()).is_file())
            .iter()
            .map(|a| a.size)
            .sum::<u64>()
            .div_ceil(1_000_000)
    }
}

type Result<T> = std::result::Result<T, &'static str>;
fn disk<T>(_: T) -> &'static str {
    "Cannot save files. Check storage space and permissions."
}
const NETWORK: &str = "Download failed. Check your connection and try again.";
const CORRUPT: &str = "File verification failed. Please retry.";
const BAD_WORKER: &str = "The offline engine could not start. Retry or choose a service.";
const CANCELED: &str = "Installation canceled";

fn check(stop: &AtomicBool) -> Result<()> {
    if stop.load(Ordering::Relaxed) {
        Err(CANCELED)
    } else {
        Ok(())
    }
}

fn download_agent() -> ureq::Agent {
    let builder = ureq::Agent::config_builder();
    #[cfg(not(target_os = "linux"))]
    let builder = builder.tls_config(
        ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::NativeTls)
            .build(),
    );
    builder
        .user_agent(concat!("Glint/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .max_redirects(7)
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(45)))
        .timeout_per_read(Some(Duration::from_secs(45)))
        .timeout_global(Some(Duration::from_secs(1200)))
        .build()
        .into()
}

fn copy_verified(
    mut reader: impl Read,
    mut file: impl Write,
    asset: &Asset,
    stop: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<()> {
    let mut hash = Context::new(&SHA256);
    let mut bytes = 0u64;
    let mut buf = [0; 65536];
    loop {
        check(stop)?;
        let n = reader.read(&mut buf).map_err(|_| NETWORK)?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        if bytes > asset.size {
            return Err(CORRUPT);
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(disk)?;
        progress(bytes);
    }
    if bytes < asset.size {
        return Err(NETWORK);
    }
    let digest = hash
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if digest != asset.sha256 {
        return Err(CORRUPT);
    }
    Ok(())
}

fn fetch(
    agent: &ureq::Agent,
    dir: &Path,
    asset: &Asset,
    stop: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<PathBuf> {
    let dest = dir.join(asset.name());
    // Retain only completed files on failure. Recheck them before each reuse.
    if let Ok(file) = File::open(&dest) {
        if copy_verified(file, io::sink(), asset, stop, |_| {}).is_ok() {
            progress(asset.size);
            return Ok(dest);
        }
        check(stop)?;
        fs::remove_file(&dest).map_err(disk)?;
    }
    for attempt in 0..3 {
        check(stop)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(disk)?;
        let result = agent
            .get(&asset.url)
            .header("Accept-Encoding", "identity")
            .call()
            .map_err(|e| {
                if std::env::var_os("GLINT_SETUP_DEBUG").is_some() {
                    eprintln!("{}: {e}", asset.name());
                }
                NETWORK
            })
            .and_then(|mut response| {
                copy_verified(
                    response.body_mut().as_reader(),
                    &mut tmp,
                    asset,
                    stop,
                    &mut progress,
                )
            });
        match result {
            Ok(()) => {
                tmp.persist(&dest).map_err(disk)?;
                return Ok(dest);
            }
            Err(NETWORK) if attempt < 2 => std::thread::sleep(Duration::from_millis(500)),
            Err(e) => return Err(e),
        }
    }
    Err(NETWORK)
}

fn unpack_runtime(archive: &Path, dir: &Path, stop: &AtomicBool) -> Result<()> {
    let mut tar = tar::Archive::new(GzDecoder::new(File::open(archive).map_err(disk)?));
    for entry in tar.entries().map_err(disk)? {
        check(stop)?;
        let mut e = entry.map_err(disk)?;
        if !e.header().entry_type().is_file() {
            continue;
        }
        if !e.path().map_err(disk)?.starts_with("python") || !e.unpack_in(dir).map_err(disk)? {
            return Err(CORRUPT);
        }
    }
    if !has_runtime(dir) {
        return Err(BAD_WORKER);
    }
    Ok(())
}

// Swap only validated trees. Roll back on failure, including on Windows when
// an old worker still has a DLL open.
fn activate(staged: &Path, dest: &Path) -> Result<()> {
    let backup = staged.with_extension("previous");
    let old = dest.exists();
    if old {
        fs::rename(dest, &backup).map_err(disk)?;
    }
    if let Err(e) = fs::rename(staged, dest) {
        if old {
            let _ = fs::rename(backup, dest);
        }
        return Err(disk(e));
    }
    Ok(())
}

pub fn install(
    pack: Pack,
    stop: &AtomicBool,
    mut progress: impl FnMut(&str, u64, u64),
) -> Result<()> {
    let root = base();
    let cache = root.join("downloads");
    fs::create_dir_all(&cache).map_err(disk)?;
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join("install.lock"))
        .map_err(disk)?;
    lock.try_lock()
        .map_err(|_| "An installation is already in progress.")?;
    let temp = tempfile::tempdir_in(&root).map_err(disk)?;
    let need_python = !has_runtime(&root);
    let files = pack.files(need_python);
    if files.is_empty() {
        return Err("Offline packages are unavailable on this platform.");
    }
    let total = files.iter().map(|a| a.size).sum();
    let mut done = 0;
    let mut inputs = vec![];
    let agent = download_agent();
    for asset in files {
        let label = if asset.url.ends_with(".tar.gz") {
            "Downloading runtime"
        } else if asset.url.ends_with(".argosmodel") {
            "Downloading translation models"
        } else if asset.url.ends_with(".traineddata") {
            "Downloading language data"
        } else {
            "Downloading engine"
        };
        progress(label, done, total);
        let mut last = Instant::now();
        let file = fetch(&agent, &cache, asset, stop, |bytes| {
            if last.elapsed() >= Duration::from_millis(130) || bytes == asset.size {
                last = Instant::now();
                progress(label, done + bytes, total);
            }
        })?;
        done += asset.size;
        if file.extension().is_some_and(|s| s == "gz") {
            progress("Preparing runtime", done, total);
            unpack_runtime(&file, temp.path(), stop)?;
            check(stop)?;
            activate(&temp.path().join("python"), &root.join("python"))?;
            let _ = fs::remove_file(file);
        } else {
            inputs.push(file);
        }
    }
    check(stop)?;
    progress("Installing and testing", done, total);
    let data = temp.path().join("data");
    fs::create_dir(&data).map_err(disk)?;
    let success = python(&root)
        .arg(include_str!("../scripts/setup-worker.py"))
        .arg(&data)
        .args(&inputs)
        .status()
        .map_err(disk)?
        .success();
    if !success {
        return Err(BAD_WORKER);
    }
    check(stop)?;
    match pack {
        Pack::Translation => {
            for lang in ["en", "zh"] {
                if !worker(&root, &data, pack)
                    .arg(lang)
                    .status()
                    .is_ok_and(|s| s.success())
                {
                    return Err(BAD_WORKER);
                }
            }
        }
        Pack::Ocr => {
            if !worker(&root, &data, pack)
                .args(["chi_sim+eng", "--check"])
                .status()
                .is_ok_and(|s| s.success())
            {
                return Err(BAD_WORKER);
            }
        }
    }
    check(stop)?;
    fs::write(data.join(".ready"), "1").map_err(disk)?;
    activate(&data, &pack.directory())?;
    for file in inputs {
        let _ = fs::remove_file(file);
    }
    Ok(())
}

pub fn install_cli(pack: Pack) -> Result<()> {
    let mut last = 0;
    install(pack, &AtomicBool::new(false), |phase, n, total| {
        let percent = n * 100 / total;
        if percent >= last + 5 || percent == 100 {
            eprintln!("{} {percent}%", tr(phase));
            last = percent;
        }
    })
    .map_err(tr)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manifest_covers_every_release_target() {
        let c = catalog();
        assert_eq!((c.tessdata.len(), c.models.len()), (2, 2));
        for t in [
            "x86_64-unknown-linux-gnu",
            "x86_64-pc-windows-msvc",
            "aarch64-apple-darwin",
            "x86_64-apple-darwin",
        ] {
            let platform = &c.platforms[t];
            assert_eq!(
                (
                    platform.python.len(),
                    platform.ocr.len(),
                    platform.translate.len()
                ),
                (1, 1, if t.contains("windows") { 5 } else { 4 })
            );
            let mut names = std::collections::HashSet::new();
            for a in platform
                .python
                .iter()
                .chain(&platform.ocr)
                .chain(&platform.translate)
                .chain(&c.models)
                .chain(&c.tessdata)
            {
                assert!(names.insert(a.name()));
                assert!(a.url.starts_with("https://"));
                assert_eq!(a.sha256.len(), 64);
                assert!(a.sha256.chars().all(|c| c.is_ascii_hexdigit()));
                assert!(a.size > 0);
            }
        }
    }
    #[test]
    fn verified_download_rejects_changed_truncated_excess_and_canceled_input() {
        let a = Asset {
            url: String::new(),
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
        };
        let stop = AtomicBool::new(false);
        let run = |input: &[u8]| copy_verified(input, io::sink(), &a, &stop, |_| {});
        assert_eq!(run(b"abc"), Ok(()));
        assert_eq!(run(b"abc!"), Err(CORRUPT));
        assert_eq!(run(b"abd"), Err(CORRUPT));
        assert_eq!(run(b"ab"), Err(NETWORK));
        stop.store(true, Ordering::Relaxed);
        assert_eq!(run(b"abc"), Err(CANCELED));
    }
    #[test]
    fn failed_replacement_preserves_installed_pack() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("current");
        fs::create_dir(&dest).unwrap();
        fs::write(dest.join(".ready"), "old").unwrap();
        assert!(activate(&dir.path().join("missing"), &dest).is_err());
        assert_eq!(fs::read_to_string(dest.join(".ready")).unwrap(), "old");
    }
}
