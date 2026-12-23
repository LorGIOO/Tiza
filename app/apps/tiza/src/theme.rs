//! Aspecto: una gama de grises sin color, tipos de letra y ajustes de egui.
use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, Visuals};
use std::sync::Arc;

const fn g(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    pub lienzo: Color32,
    pub panel: Color32,
    pub menu: Color32,
    pub ribbon: Color32,
    pub hover: Color32,
    pub checked: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub input: Color32,
    pub input_border: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_disabled: Color32,
    pub icon: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub orange: Color32,
}
pub const OSCURO: Tokens = Tokens {
    dark: true,
    lienzo: g(0x191919),
    panel: g(0x202020),
    menu: g(0x262626),
    ribbon: g(0x1D1D1D),
    hover: g(0x2E2E2E),
    checked: g(0x3A3A39),
    border: g(0x323231),
    border_strong: g(0x4A4A48),
    input: g(0x1A1A1A),
    input_border: g(0x3A3A38),
    text: g(0xEDEDEC),
    text_dim: g(0x9B9A97),
    text_disabled: g(0x5F5E5B),
    icon: g(0xC9C8C5),
    accent: g(0xD5D3CE),
    accent_text: g(0xFFFFFF),
    orange: g(0xD9A05B),
};
pub const CLARO: Tokens = Tokens {
    dark: false,
    lienzo: g(0xFAFAF9),
    panel: g(0xFFFFFF),
    menu: g(0xFFFFFF),
    ribbon: g(0xF4F4F2),
    hover: g(0xEFEFED),
    checked: g(0xE3E2DF),
    border: g(0xE4E3E0),
    border_strong: g(0xC9C8C4),
    input: g(0xFFFFFF),
    input_border: g(0xD9D8D4),
    text: g(0x1F1E1D),
    text_dim: g(0x787774),
    text_disabled: g(0xB4B3AF),
    icon: g(0x4B4A47),
    accent: g(0x45443F),
    accent_text: g(0x111110),
    orange: g(0xB26A1B),
};
impl Tokens {
    pub fn get(ctx: &egui::Context) -> Tokens {
        if ctx.global_style().visuals.dark_mode { OSCURO } else { CLARO }
    }
}
pub fn regular(z: f32) -> FontId {
    FontId::proportional(z)
}
pub fn medium(z: f32) -> FontId {
    FontId::new(z, FontFamily::Name("medium".into()))
}
pub fn semibold(z: f32) -> FontId {
    FontId::new(z, FontFamily::Name("semibold".into()))
}
pub fn mono(z: f32) -> FontId {
    FontId::monospace(z)
}

macro_rules! tipo {
    ($f:literal) => {
        include_bytes!(concat!("../../../assets/fonts/", $f))
    };
}
/// Tipos que acompañan a la app: (nombre, negrita, cursiva, clave, datos).
pub const PROPIOS: [(&str, bool, bool, &str, &[u8]); 10] = [
    ("Inter", false, false, "Inter", tipo!("Inter-Regular.ttf")),
    ("Inter", true, false, "InterSB", tipo!("Inter-SemiBold.ttf")),
    ("Source Sans 3", false, false, "SS", tipo!("SourceSans3-Regular.ttf")),
    ("Source Sans 3", true, false, "SSb", tipo!("SourceSans3-Bold.ttf")),
    ("Source Sans 3", false, true, "SSi", tipo!("SourceSans3-It.ttf")),
    ("Source Serif 4", false, false, "SR", tipo!("SourceSerif4-Regular.ttf")),
    ("Source Serif 4", true, false, "SRb", tipo!("SourceSerif4-Bold.ttf")),
    ("Source Serif 4", false, true, "SRi", tipo!("SourceSerif4-It.ttf")),
    ("Source Serif 4", true, true, "SRbi", tipo!("SourceSerif4-BoldIt.ttf")),
    ("JetBrains Mono", false, false, "JB", tipo!("JetBrainsMono-Regular.ttf")),
];
pub fn fuentes() -> FontDefinitions {
    let mut d = FontDefinitions::default();
    d.font_data.insert("InterM".into(), Arc::new(FontData::from_static(tipo!("Inter-Medium.ttf"))));
    for (_, _, _, k, b) in PROPIOS {
        d.font_data.insert(k.into(), Arc::new(FontData::from_static(b)));
    }
    let resto = d.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut pon = |f: FontFamily, k: &str| {
        d.families.insert(f, std::iter::once(k.to_string()).chain(std::iter::once("Inter".into())).chain(resto.iter().cloned()).collect());
    };
    pon(FontFamily::Proportional, "Inter");
    pon(FontFamily::Monospace, "JB");
    pon(FontFamily::Name("medium".into()), "InterM");
    pon(FontFamily::Name("semibold".into()), "InterSB");
    for (n, b, i, k, _) in PROPIOS {
        pon(FontFamily::Name(clave(n, b, i).into()), k);
    }
    crate::mates::visor::familias(&mut d);
    d
}
/// Familia de egui para un tipo de letra con su peso e inclinación.
pub fn clave(n: &str, b: bool, i: bool) -> String {
    format!("t:{n}:{}{}", u8::from(b), u8::from(i))
}
/// Aplica los colores y medidas a egui.
pub fn aplica(ctx: &egui::Context, oscuro: bool) {
    let t = if oscuro { OSCURO } else { CLARO };
    ctx.set_theme(if oscuro { egui::Theme::Dark } else { egui::Theme::Light });
    ctx.global_style_mut(|s| {
        let mut v = if oscuro { Visuals::dark() } else { Visuals::light() };
        v.panel_fill = t.panel;
        v.window_fill = t.menu;
        v.window_stroke = Stroke::new(1.0, t.border);
        v.extreme_bg_color = t.input;
        v.faint_bg_color = t.ribbon;
        v.override_text_color = Some(t.text);
        v.hyperlink_color = t.text;
        v.selection.bg_fill = if oscuro { g(0x4A4A47) } else { g(0xD6D4CE) };
        v.selection.stroke = Stroke::new(1.0, t.text);
        v.text_cursor.stroke = Stroke::new(1.4, t.text);
        v.window_corner_radius = 10.into();
        v.menu_corner_radius = 10.into();
        let somb = |k: u8, y: i8, b: u8| egui::Shadow { offset: [0, y], blur: b, spread: 0, color: Color32::from_black_alpha(k) };
        v.popup_shadow = if oscuro { somb(110, 6, 20) } else { somb(28, 6, 20) };
        v.window_shadow = v.popup_shadow;
        let w = &mut v.widgets;
        for (q, f, b, tx) in [
            (&mut w.noninteractive, t.panel, t.border, t.text),
            (&mut w.inactive, t.input, t.input_border, t.text),
            (&mut w.hovered, t.hover, t.border_strong, t.text),
            (&mut w.active, t.checked, t.border_strong, t.text),
            (&mut w.open, t.checked, t.border_strong, t.text),
        ] {
            q.bg_fill = f;
            q.weak_bg_fill = f;
            q.bg_stroke = Stroke::new(1.0, b);
            q.fg_stroke = Stroke::new(1.2, tx);
            q.corner_radius = 6.into();
            q.expansion = 0.0;
        }
        s.visuals = v;
        s.spacing.item_spacing = egui::vec2(6.0, 6.0);
        s.spacing.button_padding = egui::vec2(9.0, 4.0);
        s.spacing.interact_size.y = 26.0;
        s.spacing.menu_margin = 6.into();
        s.spacing.icon_width = 15.0;
        s.number_formatter = egui::style::NumberFormatter::new(|x, r| {
            let v = egui::emath::format_with_decimals_in_range(x, r);
            if crate::i18n::coma() { v.replace('.', ",") } else { v }
        });
        s.interaction.tooltip_delay = 0.45;
        for (k, z) in [(egui::TextStyle::Body, 12.5), (egui::TextStyle::Button, 12.5), (egui::TextStyle::Small, 11.0)] {
            s.text_styles.insert(k, regular(z));
        }
        s.text_styles.insert(egui::TextStyle::Monospace, mono(13.0));
    });
}
