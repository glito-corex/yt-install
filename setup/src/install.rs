//! Logique d'installation et de désinstallation (aucune interface ici).

use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{Interface, HSTRING},
    Win32::{
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED,
        },
        UI::Shell::{IShellLinkW, ShellLink},
    },
};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

pub const VERSION: &str = env!("APP_VERSION");
pub const APP_EXE: &str = "yt-install.exe";
const UNINSTALLER: &str = "uninstall.exe";
const APP: &[u8] = include_bytes!(env!("YT_INSTALL_EXE"));
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\YT_install";

struct Runtime {
    file: &'static str,
    url: &'static str,
    size: u64,
    sha256: &'static str,
}

// Si tu remplaces un fichier dans la release, mets à jour sa taille et son SHA-256 ici.
const RUNTIMES: [Runtime; 2] = [
    Runtime {
        file: "Runtime-IXD.exe",
        url: "https://github.com/glito-corex/yt-install/releases/download/v1.0/Runtime-IXD.exe",
        size: 13_235_319,
        sha256: "8293bfdd7efee867d527c4e66ab3ae1b452e853ff41934db7ce6958bd159664d",
    },
    Runtime {
        file: "Runtime-yt-dlp.exe",
        url: "https://github.com/glito-corex/yt-install/releases/download/v1.0/Runtime-yt-dlp.exe",
        size: 26_474_219,
        sha256: "d1b6703ad6ddcc0814a0b527152656eaef1d59721a56b67fe6996e0d8fedd208",
    },
];

pub struct Options {
    pub dir: PathBuf,
    pub desktop: bool,
    pub menu: bool,
}

/// Avancement global (0.0 à 1.0) et texte d'état.
pub type Report<'a> = dyn Fn(f32, String) + 'a;

pub fn default_dir() -> PathBuf {
    // Réinstallation : on reprend le dossier déjà utilisé.
    installed_dir().unwrap_or_else(|| {
        dirs::data_local_dir()
            .unwrap_or_default()
            .join(r"Programs\yt-install")
    })
}

pub fn installed_dir() -> Option<PathBuf> {
    let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey(KEY).ok()?;
    let dir: String = key.get_value("InstallLocation").ok()?;
    Some(PathBuf::from(dir))
}

pub fn download_size() -> u64 {
    RUNTIMES.iter().map(|r| r.size).sum()
}

fn fail(what: &str, e: impl std::fmt::Display) -> String {
    format!("{what} : {e}")
}

fn links(desktop: bool, menu: bool) -> Vec<PathBuf> {
    let mut list = Vec::new();
    if let (true, Some(d)) = (desktop, dirs::desktop_dir()) {
        list.push(d.join("YT-install.lnk"));
    }
    if let (true, Some(d)) = (menu, dirs::data_dir()) {
        list.push(d.join(r"Microsoft\Windows\Start Menu\Programs\YT-install.lnk"));
    }
    list
}

fn hash_file(path: &Path) -> io::Result<String> {
    let mut hasher = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn part(dir: &Path, r: &Runtime) -> PathBuf {
    dir.join("lib").join(format!("{}.part", r.file))
}

fn download(
    agent: &ureq::Agent,
    r: &Runtime,
    dest: &Path,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Result<(), String> {
    let response = agent.get(r.url).call().map_err(|e| fail("Connexion", e))?;
    let mut reader = response.into_reader();
    let mut file = fs::File::create(dest).map_err(|e| fail("Écriture", e))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Installation annulée.".into());
        }
        let n = reader.read(&mut buffer).map_err(|e| fail("Réseau", e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n]).map_err(|e| fail("Écriture", e))?;
        hasher.update(&buffer[..n]);
        done += n as u64;
        progress(done);
    }
    file.sync_all().map_err(|e| fail("Écriture", e))?;
    if format!("{:x}", hasher.finalize()) != r.sha256 {
        return Err("Fichier corrompu ou modifié (SHA-256 différent).".into());
    }
    Ok(())
}

/// Télécharge les runtimes manquants dans des fichiers .part (rien n'est remplacé avant la fin).
fn fetch_runtimes(dir: &Path, cancel: &AtomicBool, report: &Report) -> Result<Vec<&'static Runtime>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(30))
        .user_agent("yt-install-setup")
        .build();
    let total = download_size() as f64;
    let mut before = 0u64;
    let mut fetched = Vec::new();

    for r in &RUNTIMES {
        let target = dir.join("lib").join(r.file);
        if hash_file(&target).is_ok_and(|h| h == r.sha256) {
            before += r.size;
            continue;
        }
        let start = Instant::now();
        let progress = |done: u64| {
            let mb = |b: u64| b as f64 / 1_048_576.0;
            let speed = mb(done) / start.elapsed().as_secs_f64().max(0.001);
            report(
                (0.9 * (before + done) as f64 / total) as f32,
                format!("{} : {:.1} / {:.1} Mo ({speed:.1} Mo/s)", r.file, mb(done), mb(r.size)),
            );
        };
        let mut attempt = 1;
        loop {
            match download(&agent, r, &part(dir, r), cancel, &progress) {
                Ok(()) => break,
                Err(e) if attempt >= 3 || cancel.load(Ordering::Relaxed) => {
                    return Err(format!("{}\n{e}", r.file));
                }
                Err(_) => {
                    attempt += 1;
                    report((0.9 * before as f64 / total) as f32, format!("Nouvel essai ({attempt}/3)…"));
                    thread::sleep(Duration::from_secs(2));
                }
            }
        }
        before += r.size;
        fetched.push(r);
    }
    Ok(fetched)
}

fn create_shortcut(link: &Path, target: &Path, workdir: &Path) -> windows::core::Result<()> {
    // SAFETY : appels COM standard, sur le thread qui a initialisé COM.
    unsafe {
        let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| {
            let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            shell.SetPath(&HSTRING::from(target.as_os_str()))?;
            shell.SetWorkingDirectory(&HSTRING::from(workdir.as_os_str()))?;
            shell
                .cast::<IPersistFile>()?
                .Save(&HSTRING::from(link.as_os_str()), true)
        })();
        if init.is_ok() {
            CoUninitialize();
        }
        result
    }
}

fn register(dir: &Path) -> io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(KEY)?;
    let uninstaller = dir.join(UNINSTALLER);
    for (name, value) in [
        ("DisplayName", "YT-install".to_string()),
        ("Publisher", "Corex Institut".to_string()),
        ("DisplayVersion", VERSION.to_string()),
        ("URLInfoAbout", "https://corexinstitut.netlify.app".to_string()),
        ("DisplayIcon", dir.join(APP_EXE).display().to_string()),
        ("InstallLocation", dir.display().to_string()),
        ("UninstallString", format!("\"{}\" --uninstall", uninstaller.display())),
    ] {
        key.set_value(name, &value)?;
    }
    let size_kb = ((APP.len() as u64 + download_size()) / 1024) as u32;
    key.set_value("EstimatedSize", &size_kb)?;
    key.set_value("NoModify", &1u32)?;
    key.set_value("NoRepair", &1u32)
}

fn write_files(o: &Options, cancel: &AtomicBool, report: &Report) -> Result<(), String> {
    let dir = &o.dir;
    fs::create_dir_all(dir.join("lib")).map_err(|e| fail("Création du dossier", e))?;
    let fetched = fetch_runtimes(dir, cancel, report)?;

    report(0.92, "Copie de l'application…".into());
    let locked = |name: &str, e: io::Error| format!("{name} : {e}\nFerme YT-install puis réessaie.");
    for r in fetched {
        fs::rename(part(dir, r), dir.join("lib").join(r.file)).map_err(|e| locked(r.file, e))?;
    }
    fs::write(dir.join(APP_EXE), APP).map_err(|e| locked(APP_EXE, e))?;

    report(0.95, "Création des raccourcis…".into());
    let me = std::env::current_exe().map_err(|e| fail("Désinstalleur", e))?;
    let uninstaller = dir.join(UNINSTALLER);
    if me != uninstaller {
        fs::copy(me, uninstaller).map_err(|e| fail("Désinstalleur", e))?;
    }
    for link in links(o.desktop, o.menu) {
        create_shortcut(&link, &dir.join(APP_EXE), dir).map_err(|e| fail("Raccourci", e))?;
    }
    register(dir).map_err(|e| fail("Registre", e))?;
    report(1.0, "Terminé".into());
    Ok(())
}

pub fn install(o: &Options, cancel: &AtomicBool, report: &Report) -> Result<(), String> {
    let result = write_files(o, cancel, report);
    if result.is_err() {
        for r in &RUNTIMES {
            let _ = fs::remove_file(part(&o.dir, r));
        }
        // remove_dir ne supprime que les dossiers vides.
        let _ = fs::remove_dir(o.dir.join("lib"));
        let _ = fs::remove_dir(&o.dir);
    }
    result
}

/// Ne supprime que nos fichiers : le reste du dossier est conservé.
pub fn uninstall(dir: &Path) -> Result<(), String> {
    // Un dossier courant à l'intérieur empêcherait sa suppression.
    let _ = std::env::set_current_dir(std::env::temp_dir());

    let mut files = vec![dir.join(APP_EXE)];
    files.extend(RUNTIMES.iter().map(|r| dir.join("lib").join(r.file)));
    files.extend(links(true, true));
    for file in files {
        match fs::remove_file(&file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                return Err(format!("{} : {e}\nFerme YT-install puis réessaie.", file.display()));
            }
            _ => {}
        }
    }

    let uninstaller = dir.join(UNINSTALLER);
    if std::env::current_exe().is_ok_and(|me| me == uninstaller) {
        self_replace::self_delete_outside_path(dir).map_err(|e| fail("Désinstalleur", e))?;
    } else {
        let _ = fs::remove_file(uninstaller);
    }
    let _ = fs::remove_dir(dir.join("lib"));
    let _ = fs::remove_dir(dir);
    let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(KEY);
    Ok(())
}
