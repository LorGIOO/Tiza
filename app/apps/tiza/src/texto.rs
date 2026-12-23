//! Tipos de letra del sistema y composición de los textos con formato.
use crate::modelo::{Letra, Rico, rgb, sobre};
use crate::theme;
use egui::epaint::text::{FontInsert, FontPriority, InsertFontFamily};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{Align, Color32, FontData, FontFamily, FontId, Stroke};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

struct Cara {
    negrita: bool,
    cursiva: bool,
    ruta: PathBuf,
    indice: u32,
}
type Lista = BTreeMap<String, Vec<Cara>>;
static LISTA: OnceLock<Lista> = OnceLock::new();

/// Busca los tipos instalados, en segundo plano.
pub(crate) fn busca(ctx: &egui::Context) {
    if cfg!(any(target_arch = "wasm32", target_os = "android")) {
        return;
    }
    static YA: std::sync::Once = std::sync::Once::new();
    let ctx = ctx.clone();
    YA.call_once(|| {
        std::thread::spawn(move || {
            let mut l = Lista::new();
            for d in carpetas() {
                let Ok(dir) = std::fs::read_dir(d) else { continue };
                for f in dir.flatten().take(4000) {
                    let ruta = f.path();
                    let ext = ruta.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                    if !matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc") || f.metadata().map_or(0, |m| m.len()) > 60 << 20 {
                        continue;
                    }
                    let Ok(b) = std::fs::read(&ruta) else { continue };
                    for indice in 0..ttf_parser::fonts_in_collection(&b).unwrap_or(1).min(16) {
                        let Ok(c) = ttf_parser::Face::parse(&b, indice) else { continue };
                        // Sin letras latinas no sirve para escribir (símbolos, iconos).
                        if c.glyph_index('a').is_none() || c.glyph_index('ñ').is_none() {
                            continue;
                        }
                        let n = |id| c.names().into_iter().filter(|n| n.name_id == id && n.is_unicode()).find_map(|n| n.to_string());
                        // Los pesos intermedios se quedan con su nombre completo: «Segoe UI Light».
                        let Some(n) = n(ttf_parser::name_id::FAMILY) else { continue };
                        if n.starts_with('.') || n.starts_with('@') {
                            continue;
                        }
                        l.entry(n).or_default().push(Cara { negrita: c.is_bold(), cursiva: c.is_italic() || c.is_oblique(), ruta: ruta.clone(), indice });
                    }
                }
            }
            let _ = LISTA.set(l);
            ctx.request_repaint();
        });
    });
}
fn carpetas() -> Vec<PathBuf> {
    let e = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let mut v = vec![];
    if cfg!(windows) {
        v.push(e("SystemRoot").unwrap_or_else(|| "C:/Windows".into()).join("Fonts"));
        v.extend(e("LOCALAPPDATA").map(|p| p.join("Microsoft/Windows/Fonts")));
    } else if cfg!(target_os = "macos") {
        v.extend(["/System/Library/Fonts".into(), "/Library/Fonts".into()]);
        v.extend(e("HOME").map(|p| p.join("Library/Fonts")));
    } else {
        v.extend(["/usr/share/fonts/truetype".into(), "/usr/share/fonts".into()]);
        v.extend(e("HOME").map(|p| p.join(".fonts")));
    }
    v
}
/// Nombres para el selector: primero los que trae la app.
pub(crate) fn nombres() -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for (n, ..) in theme::PROPIOS {
        if !v.iter().any(|x| x == n) {
            v.push(n.into());
        }
    }
    v.extend(LISTA.get().into_iter().flat_map(|l| l.keys()).filter(|k| !theme::PROPIOS.iter().any(|p| p.0 == k.as_str())).cloned());
    v
}
/// Familia de egui para una letra y si hay que inclinarla a mano. Mientras un tipo se carga, o si
/// no está en este equipo, se usa el de la app.
pub(crate) fn familia(ctx: &egui::Context, n: &str, b: bool, i: bool) -> (FontFamily, bool) {
    let hay = |k: &str| {
        let f = FontFamily::Name(k.into());
        ctx.fonts(|x| x.definitions().families.contains_key(&f)).then_some(f)
    };
    let suplente = || {
        let (b, i) = if hay(&theme::clave("Source Sans 3", b, i)).is_some() { (b, i) } else { (b, false) };
        hay(&theme::clave("Source Sans 3", b, i)).unwrap_or(FontFamily::Proportional)
    };
    if theme::PROPIOS.iter().any(|p| p.0 == n) {
        for (x, y) in [(b, i), (b, false), (false, i), (false, false)] {
            if let Some(f) = hay(&theme::clave(n, x, y)) {
                return (f, i && !y);
            }
        }
    }
    let Some(caras) = LISTA.get().and_then(|l| l.get(n)) else { return (suplente(), false) };
    let Some(c) = caras.iter().max_by_key(|c| u8::from(c.negrita == b) * 2 + u8::from(c.cursiva == i)) else { return (suplente(), false) };
    let k = theme::clave(n, c.negrita, c.cursiva);
    if let Some(f) = hay(&k) {
        return (f, i && !c.cursiva);
    }
    static PEDIDAS: Mutex<Vec<String>> = Mutex::new(vec![]);
    if let Ok(mut p) = PEDIDAS.lock()
        && !p.contains(&k)
        && let Ok(b) = std::fs::read(&c.ruta)
    {
        p.push(k.clone());
        let mut d = FontData::from_owned(b);
        d.index = c.indice;
        let en = |priority| vec![InsertFontFamily { family: FontFamily::Name(k.as_str().into()), priority }];
        ctx.add_font(FontInsert::new(&k, d, en(FontPriority::Highest)));
        ctx.add_font(FontInsert::new(&format!("{k}/r"), FontData::from_static(theme::PROPIOS[0].4), en(FontPriority::Lowest)));
        ctx.request_repaint();
    }
    (suplente(), false)
}
/// Compone un texto a tamaño `z` (aumento) sobre un fondo, partido a `ancho`.
pub(crate) fn compone(ctx: &egui::Context, r: &Rico, texto: &str, z: f32, ancho: f32, fondo: Color32) -> LayoutJob {
    let mut j = LayoutJob { wrap: TextWrapping { max_width: ancho, ..Default::default() }, halign: [Align::LEFT, Align::Center, Align::RIGHT][usize::from(r.alinea.min(2))], ..Default::default() };
    let formato = |l: &Letra| {
        let (f, sesga) = familia(ctx, &l.tipo, l.negrita, l.cursiva);
        let c = sobre(l.color, l.resalte.map_or(fondo, rgb));
        let cuerpo = (l.cuerpo * z).clamp(1.0, 2400.0);
        let raya = |on: bool| if on { Stroke::new((cuerpo * 0.06).max(0.6), c) } else { Stroke::NONE };
        TextFormat {
            font_id: FontId::new(if l.sube == 0 { cuerpo } else { cuerpo * 0.64 }, f),
            line_height: Some(cuerpo * r.interlinea),
            color: c,
            background: l.resalte.map_or(Color32::TRANSPARENT, rgb),
            italics: sesga,
            underline: raya(l.subrayado),
            strikethrough: raya(l.tachado),
            valign: match l.sube {
                1.. => Align::TOP,
                0 => Align::BOTTOM,
                _ => Align::BOTTOM,
            },
            ..Default::default()
        }
    };
    let mut resto = texto;
    let n = r.tramos.len();
    for (i, (k, l)) in r.tramos.iter().enumerate() {
        let corte = if i + 1 == n { resto.len() } else { resto.char_indices().nth(*k).map_or(resto.len(), |x| x.0) };
        let (a, b) = resto.split_at(corte);
        j.append(a, 0.0, formato(l));
        resto = b;
    }
    if n == 0 {
        j.append(texto, 0.0, formato(&Letra::default()));
    }
    j
}
/// Aumento con el que el texto cabe en un hueco (para notas y formas). Nunca mayor que 1.
pub(crate) fn cabe(ctx: &egui::Context, r: &Rico, hueco: egui::Vec2) -> f32 {
    let mut k = 1.0f32;
    for _ in 0..24 {
        // Fuera de `fonts_mut`: componer también consulta los tipos de letra.
        let j = compone_vacio(ctx, r, k, hueco.x);
        let g = ctx.fonts_mut(|f| f.layout_job(j));
        if (g.size().y <= hueco.y && g.size().x <= hueco.x + 1.0) || k < 0.12 {
            break;
        }
        k *= 0.9;
    }
    k
}
fn compone_vacio(ctx: &egui::Context, r: &Rico, k: f32, ancho: f32) -> LayoutJob {
    compone(ctx, r, &r.texto, k, ancho, Color32::BLACK)
}
