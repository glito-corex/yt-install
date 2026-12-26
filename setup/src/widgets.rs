//! Composants graphiques dessinés à la main, aux couleurs de la maquette.

use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Pos2, Rect, Sense, Shape, Stroke, ViewportCommand};

pub const BACKGROUND: Color32 = Color32::from_rgb(10, 9, 14);
pub const SIDEBAR: Color32 = Color32::from_rgb(20, 19, 25);
pub const CARD: Color32 = Color32::from_rgb(21, 20, 26);
pub const BORDER: Color32 = Color32::from_rgb(42, 41, 49);
pub const TEXT: Color32 = Color32::from_rgb(232, 231, 236);
pub const MUTED: Color32 = Color32::from_rgb(156, 154, 164);
pub const DOT: Color32 = Color32::from_rgb(92, 90, 100);
pub const ACCENT: Color32 = Color32::from_rgb(128, 82, 234);
const ACCENT_END: Color32 = Color32::from_rgb(92, 96, 214);
const BUTTON: Color32 = Color32::from_rgb(40, 39, 46);

pub enum Style {
    Primary,
    Secondary,
    Outline,
}

/// Polices de Windows (Segoe UI) ; la police d'egui sert de repli.
pub fn setup_style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    fonts.families.insert(FontFamily::Name("bold".into()), fallback);
    for (file, family) in [
        (r"C:\Windows\Fonts\segoeui.ttf", FontFamily::Proportional),
        (r"C:\Windows\Fonts\seguisb.ttf", FontFamily::Name("bold".into())),
    ] {
        if let Ok(bytes) = std::fs::read(file) {
            fonts.font_data.insert(file.into(), egui::FontData::from_owned(bytes));
            fonts.families.entry(family).or_default().insert(0, file.into());
        }
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.interaction.selectable_labels = false;
        s.visuals.selection.bg_fill = ACCENT;
    });
}

pub fn font(size: f32, bold: bool) -> FontId {
    let family = if bold { FontFamily::Name("bold".into()) } else { FontFamily::Proportional };
    FontId::new(size, family)
}

pub fn text(ui: &egui::Ui, pos: Pos2, value: &str, size: f32, bold: bool, color: Color32) {
    ui.painter().text(pos, Align2::LEFT_CENTER, value, font(size, bold), color);
}

/// Fond de la fenêtre : barre latérale, zone principale et séparateurs.
pub fn chrome(ui: &egui::Ui) {
    let all = ui.ctx().screen_rect();
    let footer = all.max.y - 74.0;
    let line = Stroke::new(1.0_f32, BORDER);
    let p = ui.painter();
    p.rect_filled(all, 14.0, BACKGROUND);
    let left = egui::Rounding { nw: 14.0, sw: 14.0, ne: 0.0, se: 0.0 };
    p.rect_filled(Rect::from_min_max(all.min, pos2(265.0, all.max.y)), left, SIDEBAR);
    p.line_segment([pos2(265.0, 0.0), pos2(265.0, all.max.y)], line);
    p.line_segment([pos2(265.0, footer), pos2(all.max.x, footer)], line);
    p.rect_stroke(all.shrink(0.5), 14.0, line);
}

/// Les trois boutons : fermer, réduire, agrandir.
pub fn window_dots(ui: &mut egui::Ui, ctx: &egui::Context) {
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let buttons = [
        (Color32::from_rgb(255, 95, 87), ViewportCommand::Close),
        (Color32::from_rgb(254, 188, 46), ViewportCommand::Minimized(true)),
        (Color32::from_rgb(40, 200, 64), ViewportCommand::Maximized(!maximized)),
    ];
    for (i, (color, action)) in buttons.into_iter().enumerate() {
        let c = pos2(24.0 + 26.0 * i as f32, 22.0);
        let response = ui.interact(Rect::from_center_size(c, vec2(24.0, 24.0)), egui::Id::new(("window", i)), Sense::click());
        let hovered = response.hovered();
        let p = ui.painter();
        p.circle_filled(c, 9.0, if hovered { color } else { Color32::from_rgb(66, 64, 74) });
        // Symbole : croix, trait ou carré.
        let line = Stroke::new(1.5_f32, if hovered { Color32::from_black_alpha(190) } else { TEXT });
        match i {
            0 => {
                p.line_segment([c + vec2(-3.5, -3.5), c + vec2(3.5, 3.5)], line);
                p.line_segment([c + vec2(-3.5, 3.5), c + vec2(3.5, -3.5)], line);
            }
            1 => {
                p.line_segment([c - vec2(4.0, 0.0), c + vec2(4.0, 0.0)], line);
            }
            _ => {
                p.rect_stroke(Rect::from_center_size(c, vec2(7.0, 7.0)), 1.0, line);
            }
        }
        if response.clicked() {
            ctx.send_viewport_cmd(action);
        }
    }
}

pub fn card(ui: &egui::Ui, rect: Rect) {
    ui.painter().rect(rect, 10.0, CARD, Stroke::new(1.0_f32, BORDER));
}

/// Rectangle arrondi avec dégradé violet horizontal.
pub fn gradient(ui: &egui::Ui, rect: Rect, radius: f32) {
    let corners = [
        (rect.right() - radius, rect.top() + radius, -90.0_f32),
        (rect.right() - radius, rect.bottom() - radius, 0.0),
        (rect.left() + radius, rect.bottom() - radius, 90.0),
        (rect.left() + radius, rect.top() + radius, 180.0),
    ];
    let color = |x: f32| {
        let t = ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
        Color32::from_rgb(mix(ACCENT.r(), ACCENT_END.r()), mix(ACCENT.g(), ACCENT_END.g()), mix(ACCENT.b(), ACCENT_END.b()))
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), color(rect.center().x));
    for (cx, cy, start) in corners {
        for step in 0..=8 {
            let a = (start + 90.0 * step as f32 / 8.0).to_radians();
            let p = pos2(cx + radius * a.cos(), cy + radius * a.sin());
            mesh.colored_vertex(p, color(p.x));
        }
    }
    let n = mesh.vertices.len() as u32 - 1;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    ui.painter().add(Shape::mesh(mesh));
}

pub fn button(ui: &mut egui::Ui, rect: Rect, label: &str, style: Style, enabled: bool) -> bool {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let response = ui.interact(rect, egui::Id::new(("button", label)), sense);
    let hovered = enabled && response.hovered();
    let white = Color32::from_white_alpha(if hovered { 22 } else { 0 });
    let mut color = TEXT;
    match style {
        Style::Primary => {
            gradient(ui, rect, 6.0);
            ui.painter().rect_filled(rect, 6.0, white);
            color = Color32::WHITE;
        }
        Style::Secondary => {
            ui.painter().rect_filled(rect, 6.0, BUTTON);
            ui.painter().rect_filled(rect, 6.0, white);
            color = MUTED;
        }
        Style::Outline => {
            ui.painter().rect(rect, 6.0, BUTTON, Stroke::new(1.0_f32, if hovered { ACCENT } else { DOT }));
        }
    }
    let primary = matches!(style, Style::Primary);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, font(17.0, primary), color);
    if !enabled {
        ui.painter().rect_filled(rect, 6.0, Color32::from_black_alpha(140));
    }
    enabled && response.clicked()
}

pub fn toggle(ui: &mut egui::Ui, center: Pos2, on: &mut bool) {
    let rect = Rect::from_center_size(center, vec2(44.0, 24.0));
    let id = egui::Id::new(("toggle", center.y as i32));
    if ui.interact(rect, id, Sense::click()).clicked() {
        *on = !*on;
    }
    let t = ui.ctx().animate_bool(id, *on);
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
    let fill = Color32::from_rgb(mix(58, 118), mix(56, 80), mix(64, 212));
    ui.painter().rect_filled(rect, 12.0, fill);
    let x = rect.left() + 12.0 + 20.0 * t;
    ui.painter().circle_filled(pos2(x, center.y), 9.0, Color32::WHITE);
}
