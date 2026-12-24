#![windows_subsystem = "windows"]

use eframe::egui;
use std::{fs, path::{Path, PathBuf}, sync::mpsc, thread};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

const FILES: [(&str, &[u8]); 3] = [
    ("yt-install.exe", include_bytes!("../../dist/yt-install.exe")),
    ("lib\\runtime-ixd.exe", include_bytes!("../../dist/runtime-ixd.exe")),
    ("lib\\runtime-yt-dlp.exe", include_bytes!("../../dist/runtime-yt-dlp.exe")),
];
const ICON: &[u8] = include_bytes!("../icon.ico");
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\YT_install";
const ACCENT: egui::Color32 = egui::Color32::from_rgb(220, 38, 38);

enum Msg { Progress(f32, String), Done(Result<(), String>) }

#[derive(PartialEq)]
enum Page { Options, Installing, Done, Error }

struct Setup {
    page: Page,
    dir: String,
    desktop: bool,
    menu: bool,
    progress: f32,
    status: String,
    rx: Option<mpsc::Receiver<Msg>>,
}

fn install(dir: &Path, desktop: bool, menu: bool, tx: &mpsc::Sender<Msg>, ctx: &egui::Context) -> Result<(), String> {
    let err = |what: &str, e: &dyn std::fmt::Display| format!("{what} : {e}");
    fs::create_dir_all(dir.join("lib")).map_err(|e| err("Création du dossier", &e))?;
    let total: usize = FILES.iter().map(|f| f.1.len()).sum();
    let mut done = 0;
    for (name, data) in FILES {
        let _ = tx.send(Msg::Progress(done as f32 / total as f32, format!("Copie de {name}")));
        ctx.request_repaint();
        fs::write(dir.join(name), data).map_err(|e| err(name, &e))?;
        done += data.len();
    }

    let exe = dir.join("yt-install.exe");
    let mut links: Vec<PathBuf> = Vec::new();
    if desktop {
        if let Some(d) = dirs::desktop_dir() { links.push(d.join("YT_install.lnk")); }
    }
    if menu {
        if let Some(d) = dirs::data_dir() {
            links.push(d.join(r"Microsoft\Windows\Start Menu\Programs\YT_install.lnk"));
        }
    }
    for link in &links {
        mslnk::ShellLink::new(&exe)
            .and_then(|l| l.create_lnk(link))
            .map_err(|e| err("Raccourci", &e))?;
    }

    // Désinstallation sans 4e exe : seuls nos fichiers sont supprimés.
    let mut del: Vec<String> = FILES.iter().map(|f| format!("\"{}\"", dir.join(f.0).display())).collect();
    del.extend(links.iter().map(|l| format!("\"{}\"", l.display())));
    let uninstall = format!(
        "cmd /c \"del /q {} & rmdir \"{}\" & rmdir \"{}\" & reg delete \"HKCU\\{KEY}\" /f\"",
        del.join(" "),
        dir.join("lib").display(),
        dir.display()
    );
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(KEY)
        .map_err(|e| err("Registre", &e))?;
    for (name, value) in [
        ("DisplayName", "YT_install".to_string()),
        ("Publisher", "Corex Institut".to_string()),
        ("DisplayVersion", env!("CARGO_PKG_VERSION").to_string()),
        ("DisplayIcon", exe.display().to_string()),
        ("InstallLocation", dir.display().to_string()),
        ("UninstallString", uninstall),
    ] {
        key.set_value(name, &value).map_err(|e| err("Registre", &e))?;
    }
    Ok(())
}

impl Setup {
    fn start(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let (dir, desktop, menu, ctx) = (PathBuf::from(self.dir.trim()), self.desktop, self.menu, ctx.clone());
        self.rx = Some(rx);
        self.page = Page::Installing;
        thread::spawn(move || {
            let result = install(&dir, desktop, menu, &tx, &ctx);
            let _ = tx.send(Msg::Done(result));
            ctx.request_repaint();
        });
    }
}

fn primary(ui: &mut egui::Ui, text: &str) -> bool {
    let label = egui::RichText::new(text).size(16.0).color(egui::Color32::WHITE);
    ui.add(egui::Button::new(label).fill(ACCENT).min_size(egui::vec2(150.0, 36.0))).clicked()
}

impl eframe::App for Setup {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(rx) = &self.rx {
            for msg in rx.try_iter() {
                match msg {
                    Msg::Progress(p, s) => { self.progress = p; self.status = s; }
                    Msg::Done(Ok(())) => self.page = Page::Done,
                    Msg::Done(Err(e)) => { self.status = e; self.page = Page::Error; }
                }
            }
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(8.0);
            ui.heading(egui::RichText::new("YT_install").size(30.0).color(ACCENT));
            ui.label("Téléchargeur audio et vidéo (yt-dlp et IXD)");
            ui.separator();
            ui.add_space(10.0);
            match self.page {
                Page::Options => {
                    ui.label("Dossier d'installation");
                    ui.add(egui::TextEdit::singleline(&mut self.dir).desired_width(f32::INFINITY));
                    ui.add_space(8.0);
                    ui.checkbox(&mut self.desktop, "Raccourci sur le Bureau");
                    ui.checkbox(&mut self.menu, "Raccourci dans le menu Démarrer");
                    ui.add_space(16.0);
                    let valid = Path::new(self.dir.trim()).is_absolute();
                    ui.add_enabled_ui(valid, |ui| {
                        if primary(ui, "Installer") { self.start(ctx); }
                    });
                }
                Page::Installing => {
                    ui.label(&self.status);
                    ui.add(egui::ProgressBar::new(self.progress).show_percentage().fill(ACCENT));
                }
                Page::Done => {
                    ui.label("Installation terminée.");
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        if primary(ui, "Lancer") {
                            let dir = PathBuf::from(self.dir.trim());
                            let _ = std::process::Command::new(dir.join("yt-install.exe")).current_dir(&dir).spawn();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if ui.button("Fermer").clicked() { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                    });
                }
                Page::Error => {
                    ui.colored_label(ACCENT, &self.status);
                    ui.add_space(16.0);
                    if primary(ui, "Retour") { self.page = Page::Options; }
                }
            }
        });
    }
}

fn main() -> eframe::Result {
    let img = image::load_from_memory(ICON).expect("icône").into_rgba8();
    let (width, height) = img.dimensions();
    let icon = egui::IconData { rgba: img.into_raw(), width, height };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([480.0, 320.0])
            .with_resizable(false)
            .with_icon(icon),
        ..Default::default()
    };
    let dir = dirs::data_local_dir().unwrap_or_default().join(r"Programs\yt-install");
    let app = Setup {
        page: Page::Options,
        dir: dir.display().to_string(),
        desktop: true,
        menu: true,
        progress: 0.0,
        status: String::new(),
        rx: None,
    };
    eframe::run_native("Installation de YT_install", options, Box::new(|_| Ok(Box::new(app))))
}
