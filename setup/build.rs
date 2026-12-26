use std::{env, fs, path::PathBuf};

// Manifeste : pas de demande admin (installation par utilisateur), rendu net sur écrans HiDPI.
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security><requestedPrivileges>
      <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
    </requestedPrivileges></security>
  </trustInfo>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
      processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
</assembly>"#;

fn main() {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");

    // yt-install.exe à embarquer (variable YT_INSTALL_EXE, sinon la compilation du dépôt).
    println!("cargo:rerun-if-env-changed=YT_INSTALL_EXE");
    let exe = env::var("YT_INSTALL_EXE")
        .map(PathBuf::from)
        .unwrap_or_else(|_| root.join("target/release/YT_install.exe"));
    assert!(
        exe.is_file(),
        "{} introuvable : lance d'abord `cargo build --release` à la racine du dépôt",
        exe.display()
    );
    let exe = std::path::absolute(exe).unwrap();
    println!("cargo:rerun-if-changed={}", exe.display());
    println!("cargo:rustc-env=YT_INSTALL_EXE={}", exe.display());

    // Version affichée = celle de l'application (Cargo.toml racine).
    let manifest = root.join("Cargo.toml");
    println!("cargo:rerun-if-changed={}", manifest.display());
    let version = fs::read_to_string(&manifest)
        .expect("Cargo.toml racine")
        .lines()
        .find(|l| l.starts_with("version"))
        .and_then(|l| l.split('"').nth(1))
        .expect("version dans le Cargo.toml racine")
        .to_string();
    println!("cargo:rustc-env=APP_VERSION={version}");

    println!("cargo:rerun-if-changed=../icon.ico");
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../icon.ico");
    res.set_manifest(MANIFEST);
    res.set("ProductName", "YT-install");
    res.set("FileDescription", "Installation de YT-install");
    res.set("CompanyName", "Corex Institut");
    res.compile().expect("ressources Windows");
}
