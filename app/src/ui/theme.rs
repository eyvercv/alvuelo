//! Alvuelo's colours and type, and the egui style built from them.

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow,
    Stroke, TextStyle, Vec2,
};
use std::sync::Arc;

pub static TEXT_FONT: &[u8] = include_bytes!("../../resources/fonts/texto.ttf");
pub static STRONG_FONT: &[u8] = include_bytes!("../../resources/fonts/fuerte.ttf");
pub static DISPLAY_FONT: &[u8] = include_bytes!("../../resources/fonts/titular.ttf");

pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub alt: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub primary: Color32,
    pub primary_hover: Color32,
    pub on_primary: Color32,
    pub accent: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub danger: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

static LIGHT: Palette = Palette {
    dark: false,
    bg: hex(0xffffff),
    surface: hex(0xfcfaf9),
    alt: hex(0xf5f2f2),
    border: hex(0xe9e5e4),
    text: hex(0x251815),
    muted: hex(0x60514e),
    primary: hex(0xbf2508),
    primary_hover: hex(0x9f1c04),
    on_primary: hex(0xffffff),
    accent: hex(0x4a0f2a),
    success: hex(0x08795d),
    warning: hex(0x8f5a06),
    danger: hex(0xb33039),
};

static DARK: Palette = Palette {
    dark: true,
    bg: hex(0x170c0a),
    surface: hex(0x251815),
    alt: hex(0x352825),
    border: hex(0x4c3d3a),
    text: hex(0xf5f2f2),
    muted: hex(0xaa9f9c),
    primary: hex(0xf9674d),
    primary_hover: hex(0xfe8872),
    on_primary: hex(0x170c0a),
    accent: hex(0xcf7e9b),
    success: hex(0x3fc79e),
    warning: hex(0xe59b37),
    danger: hex(0xfe8281),
};

pub fn palette(dark: bool) -> &'static Palette {
    if dark {
        &DARK
    } else {
        &LIGHT
    }
}

pub fn of(ui: &egui::Ui) -> &'static Palette {
    palette(ui.visuals().dark_mode)
}

/// Windows' colour for apps.
pub fn windows_is_dark() -> bool {
    personalize("AppsUseLightTheme") == Some(0)
}

/// Windows' "Transparency effects" switch.
pub fn transparency_on() -> bool {
    personalize("EnableTransparency") != Some(0)
}

fn personalize(value: &str) -> Option<u32> {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_value(value))
        .ok()
}

/// One frame's wait, asleep. With the screen off `DwmFlush` returns at once, hence the floor.
pub fn wait_for_screen() {
    let start = std::time::Instant::now();
    let _ = unsafe { windows::Win32::Graphics::Dwm::DwmFlush() };
    if let Some(rest) = std::time::Duration::from_millis(4).checked_sub(start.elapsed()) {
        std::thread::sleep(rest);
    }
}

pub fn strong() -> FontFamily {
    FontFamily::Name("strong".into())
}

pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}

pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, strong())
}

pub fn title(size: f32) -> FontId {
    FontId::new(size, display())
}

pub fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    for (name, bytes) in [
        ("text", TEXT_FONT),
        ("strong", STRONG_FONT),
        ("display", DISPLAY_FONT),
    ] {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    let mut family = |family: FontFamily, names: &[&str]| {
        fonts
            .families
            .insert(family, names.iter().map(|n| n.to_string()).collect());
    };
    family(FontFamily::Proportional, &["text"]);
    family(strong(), &["strong", "text"]);
    family(display(), &["display", "text"]);
    family(FontFamily::Monospace, &["text"]);
    fonts
}

pub fn apply(ctx: &egui::Context, dark: bool) {
    let p = palette(dark);
    ctx.set_theme(if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, font(12.0)),
            (TextStyle::Body, font(14.0)),
            (TextStyle::Button, bold(13.5)),
            (TextStyle::Heading, title(22.0)),
            (TextStyle::Monospace, font(12.5)),
        ]
        .into();
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.interact_size = Vec2::new(32.0, 30.0);
        style.spacing.menu_margin = Margin::same(6);
        style.spacing.combo_width = 150.0;
        style.spacing.scroll = egui::style::ScrollStyle::floating();
        style.animation_time = if super::anim::animations_on() { 0.14 } else { 0.0 };
        style.explanation_tooltips = false;

        let v = &mut style.visuals;
        *v = if dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        v.panel_fill = p.bg;
        v.window_fill = p.bg;
        v.window_stroke = Stroke::new(1.0, p.border);
        v.window_corner_radius = CornerRadius::same(14);
        v.menu_corner_radius = CornerRadius::same(12);
        let shadow = Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(if dark { 110 } else { 34 }),
        };
        v.popup_shadow = shadow;
        v.window_shadow = shadow;
        v.extreme_bg_color = p.bg;
        v.text_edit_bg_color = Some(if dark { p.bg } else { p.surface });
        v.faint_bg_color = p.alt;
        v.hyperlink_color = p.primary;
        v.warn_fg_color = p.warning;
        v.error_fg_color = p.danger;
        v.weak_text_color = Some(p.muted);
        v.selection.bg_fill = p.primary.gamma_multiply(0.22);
        v.selection.stroke = Stroke::new(1.5, p.primary);
        v.interact_cursor = Some(egui::CursorIcon::PointingHand);
        v.slider_trailing_fill = true;
        let radius = CornerRadius::same(9);
        for (w, fill, line, ink) in [
            (&mut v.widgets.noninteractive, p.surface, p.border, p.text),
            (&mut v.widgets.inactive, p.alt, p.border, p.text),
            (&mut v.widgets.hovered, p.border, p.border, p.text),
            (&mut v.widgets.active, p.border, p.primary, p.text),
            (&mut v.widgets.open, p.alt, p.primary, p.text),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0, line);
            w.fg_stroke = Stroke::new(1.0, ink);
            w.corner_radius = radius;
            w.expansion = 0.0;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let c = egui::Rgba::from(c);
            0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b() + 0.05
        };
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn text_is_readable_on_every_ground() {
        for p in [&LIGHT, &DARK] {
            for ground in [p.bg, p.surface, p.alt] {
                for ink in [p.text, p.muted] {
                    assert!(contrast(ink, ground) >= 4.5, "dark {}", p.dark);
                }
            }
            assert!(contrast(p.on_primary, p.primary) >= 4.5);
        }
    }
}
