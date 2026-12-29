//! Colours, fonts and small text helpers.

use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Galley, RichText, Stroke, Ui,
    text::LayoutJob,
};
use shot_map::data::Status;
use std::{fs, sync::Arc};

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// Outlines, and text on bright buttons.
pub const INK: Color32 = rgb(0x120d2b);
pub const SEA: Color32 = rgb(0x1b2150);
pub const SEA_DEEP: Color32 = rgb(0x171b45);
pub const SHALLOW: Color32 = rgb(0x2a3a78);
pub const LAND: Color32 = rgb(0x2d5f63);
pub const LAND_WARM: Color32 = rgb(0x366e64);
pub const TREE: Color32 = rgb(0x24504f);
pub const SHORE: Color32 = rgb(0x86a987);
pub const ICE: Color32 = rgb(0x8ba3c7);
pub const BORDER: Color32 = rgb(0x1f454f);
pub const TWINKLE: Color32 = rgb(0x7f93dc);
pub const PANEL: Color32 = rgb(0x231a4a);
pub const RAISED: Color32 = rgb(0x3a2d70);
pub const EDGE: Color32 = rgb(0x5a4a9c);
pub const SHADE: Color32 = rgb(0x19123a);
pub const RULE: Color32 = rgb(0x4a3c86);
/// Roofs and big buttons.
pub const WARM: Color32 = rgb(0xffa96b);
pub const LAMP: Color32 = rgb(0xffd966);
pub const SKY: Color32 = rgb(0x8fd3ff);
pub const PINK: Color32 = rgb(0xff5c8a);
pub const MINT: Color32 = rgb(0x6fe8b7);
pub const TEXT: Color32 = rgb(0xfff6e2);
pub const QUIET: Color32 = rgb(0xbfb5e0);

/// The size at which one square of the pixel font is one point. Use whole or half multiples.
const SQUARE: f32 = 56.0 / 3.0;
pub const BODY: f32 = SQUARE;
pub const TITLE: f32 = SQUARE * 1.5;
pub const BIG: f32 = SQUARE * 2.0;
pub const HUGE: f32 = SQUARE * 4.0;
/// For the clean font, where the reading happens.
pub const READ: f32 = 15.0;

pub fn status_color(status: Status) -> Color32 {
    match status {
        Status::Sent => SKY,
        Status::Auto => rgb(0xb9a8ff),
        Status::Todo => PINK,
        Status::Replied => LAMP,
        Status::Yes => MINT,
        Status::No => rgb(0x8d8fb0),
    }
}

pub fn pixel(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("pixel".into()))
}

/// Clean text for anything longer than a label.
pub fn read(text: impl Into<String>) -> RichText {
    RichText::new(text).size(READ)
}

/// The first font that exists wins: (file, face inside the file).
const CLEAN: &[(&str, u32)] = &[
    ("/System/Library/Fonts/Avenir Next.ttc", 7),
    ("/System/Library/Fonts/SFNS.ttf", 0),
    ("C:\\Windows\\Fonts\\segoeui.ttf", 0),
    ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", 0),
    ("/usr/share/fonts/noto/NotoSans-Regular.ttf", 0),
    ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
];

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut names = fonts.families[&FontFamily::Proportional].clone();
    if let Some((bytes, face)) = CLEAN
        .iter()
        .find_map(|(path, face)| Some((fs::read(path).ok()?, *face)))
    {
        let mut font = FontData::from_owned(bytes);
        font.index = face;
        fonts.font_data.insert("clean".into(), Arc::new(font));
        names.insert(0, "clean".into());
    }
    fonts
        .families
        .insert(FontFamily::Proportional, names.clone());
    let font = FontData::from_static(include_bytes!("../assets/fonts/Jersey10-Regular.ttf"));
    fonts.font_data.insert("pixel".into(), Arc::new(font));
    names.insert(0, "pixel".into());
    fonts
        .families
        .insert(FontFamily::Name("pixel".into()), names);
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        for font in style.text_styles.values_mut() {
            *font = FontId::proportional(READ);
        }
        style
            .text_styles
            .insert(egui::TextStyle::Button, pixel(BODY));
        style.interaction.tooltip_delay = 0.0;
        style.interaction.show_tooltips_only_when_still = false;
        style.interaction.selectable_labels = false;
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.button_padding = egui::vec2(8.0, 5.0);
        style.spacing.scroll.bar_width = 6.0;
        // Always visible: a column that goes on should say so.
        style.spacing.scroll.dormant_handle_opacity = 0.5;
        let visuals = &mut style.visuals;
        visuals.override_text_color = Some(TEXT);
        visuals.window_fill = PANEL;
        visuals.window_stroke = Stroke::new(2.0, INK);
        visuals.window_corner_radius = 0.into();
        visuals.menu_corner_radius = 0.into();
        visuals.window_shadow = egui::Shadow::NONE;
        visuals.popup_shadow = egui::Shadow::NONE;
        visuals.panel_fill = PANEL;
        visuals.extreme_bg_color = SHADE;
        let widgets = &mut visuals.widgets;
        for look in [
            &mut widgets.noninteractive,
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            look.corner_radius = 0.into();
            look.expansion = 0.0;
            look.bg_stroke = Stroke::NONE;
            look.weak_bg_fill = RAISED;
        }
        widgets.hovered.weak_bg_fill = EDGE;
        widgets.active.weak_bg_fill = SHADE;
    });
}

/// One line of pixel text that ends in an ellipsis when it is too wide.
pub fn line(ui: &Ui, text: &str, size: f32, color: Color32, width: f32) -> Arc<Galley> {
    one_line(ui, text, pixel(size), color, width)
}

/// The same in the clean font.
pub fn clean(ui: &Ui, text: &str, color: Color32, width: f32) -> Arc<Galley> {
    one_line(ui, text, FontId::proportional(READ), color, width)
}

fn one_line(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.replace('\n', " "), font, color);
    job.wrap.max_width = width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}
