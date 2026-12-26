#![windows_subsystem = "windows"]

mod install;
mod widgets;

use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, RichText, Sense, Stroke, ViewportCommand};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
};
use widgets::*;

const ICON: &[u8] = include_bytes!("../../icon.ico");
const LICENSE: &str = include_str!("../../LICENSE-YT-install");
const LICENSE_URL: &str = "https://github.com/glito-corex/yt-install/blob/main/LICENSE-YT-install";
const SIZE: [f32; 2] = [878.0, 573.0];
const LEFT: f32 = 325.5;
const MARGIN: f32 = 53.0;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Welcome,
    License,
    Location,
    Installing,
    Finish,
    ConfirmUninstall,
}

enum Msg {
    Progress(f32, String),
    Done(Result<(), String>),
}

struct Setup {
    page: Page,
    uninstalling: bool,
    accepted: bool,
    dir: String,
    desktop: bool,
    menu: bool,
    progress: f32,
    status: String,
    error: Option<String>,
    rx: Option<mpsc::Receiver<Msg>>,
    cancel: Arc<AtomicBool>,
}

impl Setup {
    fn new(uninstalling: bool) -> Self {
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
        Setup {
            page: if uninstalling { Page::ConfirmUninstall } else { Page::Welcome },
            uninstalling,
            accepted: false,
            dir: dir.display().to_string(),
            desktop: true,
            menu: true,
            progress: 0.0,
            status: String::new(),
            error: None,
            rx: None,
            cancel: Arc::default(),
        }
    }

    fn busy(&self) -> bool {
        self.page == Page::Installing && self.error.is_none()
    }

    fn start(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let options = install::Options {
            dir: PathBuf::from(self.dir.trim()),
            desktop: self.desktop,
            menu: self.menu,
        };
        let uninstalling = self.uninstalling;
        let ctx = ctx.clone();
        self.cancel = Arc::default();
        let cancel = self.cancel.clone();
        self.rx = Some(rx);
        self.page = Page::Installing;
        self.error = None;
        self.progress = 0.0;
        self.status = "Preparing...".into();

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
                Msg::Done(Ok(())) => self.page = Page::Finish,
                Msg::Done(Err(e)) => self.error = Some(e),
            }
        }
    }

    fn sidebar(&self, ui: &mut egui::Ui) {
        let steps: &[(&str, Page)] = if self.uninstalling {
            &[("Uninstall", Page::ConfirmUninstall), ("Removing", Page::Installing), ("Finish", Page::Finish)]
        } else {
            &[
                ("Welcome", Page::Welcome),
                ("License", Page::License),
                ("Install Location", Page::Location),
                ("Installing", Page::Installing),
                ("Finish", Page::Finish),
            ]
        };
        text(ui, pos2(31.0, 56.0), "YT-install", 20.0, false, TEXT);
        let y = |i: usize| 118.0 + 46.5 * i as f32;
        let current = steps.iter().position(|s| s.1 == self.page).unwrap_or(0);
        let p = ui.painter();
        if current + 1 < steps.len() {
            p.line_segment([pos2(35.0, y(current)), pos2(35.0, y(steps.len() - 1))], Stroke::new(1.0_f32, BORDER));
        }
        for (i, (name, _)) in steps.iter().enumerate() {
            let active = i == current;
            ui.painter().circle_filled(pos2(35.0, y(i)), 3.0, if active { ACCENT } else { DOT });
            text(ui, pos2(53.0, y(i)), name, 21.0, active, if active { Color32::WHITE } else { MUTED });
        }
    }

    fn title(&self, ui: &egui::Ui, title: &str, subtitle: &str) {
        text(ui, pos2(LEFT, 100.0), title, 41.0, false, Color32::WHITE);
        text(ui, pos2(LEFT, 147.5), subtitle, 17.5, false, MUTED);
    }

    fn content(&mut self, ui: &mut egui::Ui) {
        // La mise en page suit la taille de la fenêtre (agrandie ou non).
        let screen = ui.ctx().screen_rect();
        let right = screen.width() - MARGIN;
        let card_rect = |top: f32, bottom: f32| Rect::from_min_max(pos2(LEFT, top), pos2(right, bottom));
        let switch = right - 22.0;
        match self.page {
            Page::Welcome => {
                self.title(ui, "Welcome to YT-install", "This wizard will install YT-install on your computer.");
                card(ui, card_rect(189.0, 300.0));
                text(ui, pos2(345.0, 222.0), &format!("Version {}", install::VERSION), 19.0, true, TEXT);
                let mb = install::download_size() as f64 / 1_048_576.0;
                text(ui, pos2(345.0, 254.0), "Published by Corex Institut", 16.0, false, MUTED);
                text(ui, pos2(345.0, 278.0), &format!("Internet connection required ({mb:.0} MB to download)"), 16.0, false, MUTED);
            }
            Page::License => {
                self.title(ui, "License agreement", "Please read the license before continuing.");
                let rect = card_rect(172.0, screen.height() - 171.0);
                card(ui, rect);
                let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(16.0)));
                egui::ScrollArea::vertical().auto_shrink(false).show(&mut inner, |ui| {
                    // Les retours à la ligne du fichier sont retirés : le texte suit la largeur du cadre.
                    for paragraph in LICENSE.replace('\r', "").split("\n\n") {
                        ui.label(RichText::new(paragraph.replace('\n', " ")).size(13.5).color(MUTED));
                        ui.add_space(6.0);
                    }
                });
                let link = Rect::from_min_size(pos2(LEFT, screen.height() - 162.0), vec2(200.0, 22.0));
                let mut row = ui.new_child(egui::UiBuilder::new().max_rect(link));
                row.hyperlink_to(RichText::new("View on GitHub").size(14.0).color(ACCENT), LICENSE_URL);
                text(ui, pos2(LEFT, screen.height() - 111.0), "I accept the license agreement", 19.0, false, TEXT);
                toggle(ui, pos2(switch, screen.height() - 111.0), &mut self.accepted);
            }
            Page::Location => {
                self.title(ui, "Choose where to install", "Select the folder where YT-install will be installed.");
                card(ui, card_rect(180.0, 252.0));
                // Le chemin passe à la ligne s'il est long : il reste toujours visible en entier.
                let browse = Rect::from_min_max(pos2(right - 90.0, 201.0), pos2(right - 14.0, 231.0));
                let width = browse.left() - LEFT - 28.0;
                let id = egui::FontId::proportional(14.5);
                let height = ui.fonts(|f| f.layout(self.dir.clone(), id.clone(), TEXT, width).size().y);
                let field = Rect::from_min_size(pos2(LEFT + 16.0, 216.0 - height / 2.0), vec2(width, height));
                ui.put(field, egui::TextEdit::multiline(&mut self.dir).frame(false).font(id).text_color(TEXT).desired_rows(1).desired_width(width).margin(egui::Margin::ZERO));
                self.dir.retain(|c| c != '\n' && c != '\r');
                if button(ui, browse, "Browse", Style::Outline, true) {
                    if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                        self.dir = folder.join("YT-install").display().to_string();
                    }
                }
                text(ui, pos2(LEFT, 306.0), "Create desktop shortcut", 18.0, false, TEXT);
                toggle(ui, pos2(switch, 306.0), &mut self.desktop);
                text(ui, pos2(LEFT, 354.0), "Add to Start menu", 18.0, false, TEXT);
                toggle(ui, pos2(switch, 354.0), &mut self.menu);
            }
            Page::Installing => {
                if let Some(error) = &self.error {
                    self.title(ui, "Something went wrong", "The operation could not be completed.");
                    let rect = card_rect(189.0, 330.0);
                    card(ui, rect);
                    let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink(18.0)));
                    egui::ScrollArea::vertical().show(&mut inner, |ui| {
                        ui.label(RichText::new(error).size(15.0).color(TEXT));
                    });
                } else {
                    if self.uninstalling {
                        self.title(ui, "Uninstalling", "Removing YT-install from your computer.");
                    } else {
                        self.title(ui, "Installing", "Please wait while YT-install is being installed.");
                    }
                    card(ui, card_rect(189.0, 290.0));
                    text(ui, pos2(345.0, 222.0), &self.status, 16.0, false, TEXT);
                    let track = Rect::from_min_max(pos2(345.0, 252.0), pos2(right - 20.0, 260.0));
                    ui.painter().rect_filled(track, 4.0, BORDER);
                    let done = track.width() * self.progress.clamp(0.0, 1.0);
                    if done >= 8.0 {
                        gradient(ui, Rect::from_min_size(track.min, vec2(done, 8.0)), 4.0);
                    }
                    ui.painter().text(pos2(right - 20.0, 222.0), Align2::RIGHT_CENTER, format!("{:.0}%", self.progress * 100.0), font(16.0, true), MUTED);
                }
            }
            Page::Finish => {
                if self.uninstalling {
                    self.title(ui, "Uninstall complete", "Your downloaded files have been kept.");
                } else {
                    self.title(ui, "You're all set", "YT-install has been installed successfully.");
                }
            }
            Page::ConfirmUninstall => {
                self.title(ui, "Uninstall YT-install", "The application will be removed from this folder.");
                card(ui, card_rect(189.0, 280.5));
                text(ui, pos2(345.0, 235.0), &self.dir, 18.0, false, TEXT);
            }
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let screen = ui.ctx().screen_rect();
        let (w, h) = (screen.width(), screen.height());
        let cancel = Rect::from_min_max(pos2(290.0, h - 56.5), pos2(379.5, h - 19.0));
        let back = Rect::from_min_max(pos2(390.0, h - 56.5), pos2(464.0, h - 19.0));
        let next = Rect::from_min_max(pos2(w - 151.5, h - 57.0), pos2(w - 26.0, h - 18.0));
        let close = |ctx: &egui::Context| ctx.send_viewport_cmd(ViewportCommand::Close);
        let secondary = |ui: &mut egui::Ui, r, label| button(ui, r, label, Style::Secondary, true);

        match self.page {
            Page::Welcome => {
                if secondary(ui, cancel, "Cancel") {
                    close(ctx);
                }
                if button(ui, next, "Next", Style::Primary, true) {
                    self.page = Page::License;
                }
            }
            Page::License => {
                if secondary(ui, cancel, "Cancel") {
                    close(ctx);
                }
                if secondary(ui, back, "Back") {
                    self.page = Page::Welcome;
                }
                if button(ui, next, "Next", Style::Primary, self.accepted) {
                    self.page = Page::Location;
                }
            }
            Page::Location => {
                if secondary(ui, cancel, "Cancel") {
                    close(ctx);
                }
                if secondary(ui, back, "Back") {
                    self.page = Page::License;
                }
                let valid = Path::new(self.dir.trim()).is_absolute();
                if button(ui, next, "Next", Style::Primary, valid) {
                    self.start(ctx);
                }
            }
            Page::Installing if self.error.is_some() => {
                if secondary(ui, cancel, "Cancel") {
                    close(ctx);
                }
                if secondary(ui, back, "Back") {
                    self.page = if self.uninstalling { Page::ConfirmUninstall } else { Page::Location };
                }
                if button(ui, next, "Retry", Style::Primary, true) {
                    self.start(ctx);
                }
            }
            Page::Installing => {
                if !self.uninstalling && secondary(ui, cancel, "Cancel") {
                    self.cancel.store(true, Ordering::Relaxed);
                }
            }
            Page::Finish => {
                if self.uninstalling {
                    if button(ui, next, "Close", Style::Primary, true) {
                        close(ctx);
                    }
                } else {
                    if secondary(ui, cancel, "Close") {
                        close(ctx);
                    }
                    if button(ui, next, "Launch", Style::Primary, true) {
                        // Passer par l'Explorateur donne à l'application sa propre console.
                        let exe = Path::new(self.dir.trim()).join(install::APP_EXE);
                        let _ = std::process::Command::new("explorer.exe").arg(exe).spawn();
                        close(ctx);
                    }
                }
            }
            Page::ConfirmUninstall => {
                if secondary(ui, cancel, "Cancel") {
                    close(ctx);
                }
                if button(ui, next, "Uninstall", Style::Primary, true) {
                    self.start(ctx);
                }
            }
        }
    }
}

impl eframe::App for Setup {
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4] // coins arrondis : le fond de la fenêtre reste transparent
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.receive();

        // Fermer pendant le travail : on annule proprement au lieu de couper l'écriture.
        if self.busy() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.cancel.store(true, Ordering::Relaxed);
        }

        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            chrome(ui);
            // La fenêtre n'a pas de barre de titre : le haut sert à la déplacer.
            let bar = Rect::from_min_size(pos2(0.0, 0.0), vec2(ui.ctx().screen_rect().width(), 40.0));
            if ui.interact(bar, egui::Id::new("drag"), Sense::drag()).drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            window_dots(ui, ctx);
            self.sidebar(ui);
            self.content(ui);
            self.footer(ui, ctx);
        });
    }
}

fn main() -> eframe::Result {
    let uninstalling = std::env::args().any(|a| a == "--uninstall");
    let img = image::load_from_memory(ICON).expect("icône").into_rgba8();
    let (width, height) = img.dimensions();
    let title = if uninstalling { "YT-install Uninstall" } else { "YT-install Setup" };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(SIZE)
            .with_resizable(false)
            .with_decorations(false)
            .with_transparent(true)
            .with_icon(egui::IconData { rgba: img.into_raw(), width, height }),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        title,
        options,
        Box::new(move |cc| {
            setup_style(&cc.egui_ctx);
            Ok(Box::new(Setup::new(uninstalling)))
        }),
    )
}
