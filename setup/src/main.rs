#![windows_subsystem = "windows"]

mod install;

use eframe::egui::{self, Color32, RichText, ViewportCommand};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
};

const ICON: &[u8] = include_bytes!("../../icon.ico");
const ACCENT: Color32 = Color32::from_rgb(220, 38, 38);
const BACKGROUND: Color32 = Color32::from_rgb(17, 17, 21);
const SURFACE: Color32 = Color32::from_rgb(28, 28, 34);
const MUTED: Color32 = Color32::from_rgb(150, 150, 160);

enum Msg {
    Progress(f32, String),
    Done(Result<(), String>),
}

#[derive(PartialEq)]
enum Page {
    Options,
    Working,
    Done,
    Error,
    ConfirmUninstall,
}

struct Setup {
    page: Page,
    uninstalling: bool,
    dir: String,
    desktop: bool,
    menu: bool,
    progress: f32,
    status: String,
    rx: Option<mpsc::Receiver<Msg>>,
    cancel: Arc<AtomicBool>,
    logo: egui::TextureHandle,
}

impl Setup {
    fn start(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let options = install::Options {
            dir: PathBuf::from(self.dir.trim()),
            desktop: self.desktop,
            menu: self.menu,
        };
        let uninstalling = self.uninstalling;
        let ctx = ctx.clone();
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        self.rx = Some(rx);
        self.page = Page::Working;
        self.progress = 0.0;
        self.status = "Préparation…".into();

        thread::spawn(move || {
            let report = |p: f32, s: String| {
                let _ = tx.send(Msg::Progress(p, s));
                ctx.request_repaint();
            };
            let result = if uninstalling {
                install::uninstall(&options.dir)
            } else {
                install::install(&options, &cancel, &report)
            };
            let _ = tx.send(Msg::Done(result));
            ctx.request_repaint();
        });
    }

    fn receive(&mut self) {
        let Some(rx) = &self.rx else { return };
        for msg in rx.try_iter() {
            match msg {
                Msg::Progress(p, s) => (self.progress, self.status) = (p, s),
                Msg::Done(Ok(())) => self.page = Page::Done,
                Msg::Done(Err(e)) => (self.status, self.page) = (e, Page::Error),
            }
        }
    }

    fn header(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(&self.logo).fit_to_exact_size(egui::vec2(48.0, 48.0)));
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("YT-install").size(24.0).strong().color(Color32::WHITE));
                ui.label(
                    RichText::new(format!("Version {}  •  Corex Institut", install::VERSION))
                        .color(MUTED),
                );
            });
        });
    }

    fn options(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Dossier d'installation").color(MUTED));
        ui.horizontal(|ui| {
            let width = ui.available_width() - 100.0;
            ui.add(egui::TextEdit::singleline(&mut self.dir).desired_width(width));
            if ui.button("Parcourir…").clicked() {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    self.dir = folder.join("yt-install").display().to_string();
                }
            }
        });
        ui.add_space(10.0);
        ui.checkbox(&mut self.desktop, "Créer un raccourci sur le Bureau");
        ui.checkbox(&mut self.menu, "Créer un raccourci dans le menu Démarrer");
        ui.add_space(10.0);
        let size = install::download_size() as f64 / 1_048_576.0;
        ui.label(
            RichText::new(format!("Connexion Internet requise : {size:.0} Mo à télécharger."))
                .small()
                .color(MUTED),
        );
    }

    fn footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| match self.page {
            Page::Options => {
                let valid = Path::new(self.dir.trim()).is_absolute();
                let text = if install::installed_dir().is_some() { "Mettre à jour" } else { "Installer" };
                if ui.add_enabled(valid, primary(text)).clicked() {
                    self.start(ctx);
                }
                if ui.add(secondary("Annuler")).clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Page::Working => {
                if !self.uninstalling && ui.add(secondary("Annuler")).clicked() {
                    self.cancel.store(true, Ordering::Relaxed);
                }
            }
            Page::Done => {
                if !self.uninstalling && ui.add(primary("Lancer YT-install")).clicked() {
                    // Passer par l'Explorateur donne à l'application sa propre console.
                    let exe = Path::new(self.dir.trim()).join(install::APP_EXE);
                    let _ = std::process::Command::new("explorer.exe").arg(exe).spawn();
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                if ui.add(secondary("Fermer")).clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
            Page::Error => {
                if ui.add(primary("Réessayer")).clicked() {
                    self.start(ctx);
                }
                if ui.add(secondary("Retour")).clicked() {
                    self.page = if self.uninstalling { Page::ConfirmUninstall } else { Page::Options };
                }
            }
            Page::ConfirmUninstall => {
                if ui.add(primary("Désinstaller")).clicked() {
                    self.start(ctx);
                }
                if ui.add(secondary("Annuler")).clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        });
    }
}

fn primary(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).size(15.0).strong().color(Color32::WHITE))
        .fill(ACCENT)
        .rounding(6.0)
        .min_size(egui::vec2(140.0, 34.0))
}

fn secondary(text: &str) -> egui::Button<'static> {
    egui::Button::new(RichText::new(text).size(15.0))
        .rounding(6.0)
        .min_size(egui::vec2(100.0, 34.0))
}

impl eframe::App for Setup {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.receive();

        // Fermer pendant le travail : on annule proprement au lieu de couper l'écriture.
        if self.page == Page::Working && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.cancel.store(true, Ordering::Relaxed);
        }

        let frame = egui::Frame::none().fill(BACKGROUND).inner_margin(20.0);
        egui::TopBottomPanel::top("header").frame(frame).show(ctx, |ui| self.header(ui));
        egui::TopBottomPanel::bottom("footer")
            .frame(frame)
            .show(ctx, |ui| self.footer(ui, ctx));
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BACKGROUND).inner_margin(egui::Margin::symmetric(20.0, 0.0)))
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(SURFACE)
                    .rounding(10.0)
                    .inner_margin(16.0)
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        match self.page {
                            Page::Options => self.options(ui),
                            Page::Working => {
                                ui.label(RichText::new(if self.uninstalling {
                                    "Désinstallation en cours"
                                } else {
                                    "Installation en cours"
                                }).size(18.0).strong());
                                ui.add_space(14.0);
                                ui.add(egui::ProgressBar::new(self.progress).fill(ACCENT).show_percentage());
                                ui.add_space(8.0);
                                ui.label(RichText::new(&self.status).color(MUTED));
                            }
                            Page::Done => {
                                ui.label(RichText::new(if self.uninstalling {
                                    "Désinstallation terminée"
                                } else {
                                    "Installation terminée"
                                }).size(18.0).strong());
                                ui.add_space(8.0);
                                ui.label(RichText::new(if self.uninstalling {
                                    "Tes téléchargements sont conservés."
                                } else {
                                    "YT-install est prêt à être utilisé."
                                }).color(MUTED));
                            }
                            Page::Error => {
                                ui.label(RichText::new("Une erreur est survenue").size(18.0).strong().color(ACCENT));
                                ui.add_space(8.0);
                                egui::ScrollArea::vertical().show(ui, |ui| ui.label(&self.status));
                            }
                            Page::ConfirmUninstall => {
                                ui.label(RichText::new("Désinstaller YT-install ?").size(18.0).strong());
                                ui.add_space(8.0);
                                ui.label(RichText::new(&self.dir).color(MUTED));
                            }
                        }
                    });
            });
    }
}

fn main() -> eframe::Result {
    let uninstalling = std::env::args().any(|a| a == "--uninstall");
    let img = image::load_from_memory(ICON).expect("icône").into_rgba8();
    let (width, height) = img.dimensions();
    let size = [width as usize, height as usize];
    let title = if uninstalling { "Désinstallation de YT-install" } else { "Installation de YT-install" };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([540.0, 390.0])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(egui::IconData { rgba: img.as_raw().clone(), width, height }),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        title,
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            cc.egui_ctx.all_styles_mut(|s| s.spacing.item_spacing = egui::vec2(8.0, 6.0));
            let logo = cc.egui_ctx.load_texture(
                "logo",
                egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
                egui::TextureOptions::LINEAR,
            );
            // Le désinstalleur se trouve dans le dossier installé.
            let dir = if uninstalling {
                install::installed_dir().unwrap_or_else(|| {
                    std::env::current_exe()
                        .ok()
                        .and_then(|e| e.parent().map(Path::to_path_buf))
                        .unwrap_or_default()
                })
            } else {
                install::default_dir()
            };
            Ok(Box::new(Setup {
                page: if uninstalling { Page::ConfirmUninstall } else { Page::Options },
                uninstalling,
                dir: dir.display().to_string(),
                desktop: true,
                menu: true,
                progress: 0.0,
                status: String::new(),
                rx: None,
                cancel: Arc::default(),
                logo,
            }))
        }),
    )
}
