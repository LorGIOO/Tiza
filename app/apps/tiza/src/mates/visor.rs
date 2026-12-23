//! Mide y pinta fórmulas con egui.
use super::arbol::{Clase, Fila, Nodo, Pieza, Trazado};
use super::compone::{Composicion, Taller, Tipo, Trazo};
use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Pos2, Shape, Stroke, pos2, vec2};
use std::sync::{Arc, OnceLock};

pub(crate) fn familia(k: Tipo) -> FontFamily {
    FontFamily::Name(
        match k {
            Tipo::Redonda => "mates_redonda",
            Tipo::Cursiva => "mates_cursiva",
            Tipo::Negrita => "mates_negrita",
            Tipo::Palo => "mates_palo",
            Tipo::Maquina => "mates_maquina",
            Tipo::Mates => "mates",
        }
        .into(),
    )
}

/// En Windows, los tipos instalados en el sistema, que nunca se distribuyen con la app. En los
/// demás, unos libres de aspecto parecido.
fn sistema() -> &'static [(&'static str, u32, Vec<u8>)] {
    static F: OnceLock<Vec<(&'static str, u32, Vec<u8>)>> = OnceLock::new();
    F.get_or_init(|| {
        let mut v = vec![];
        #[cfg(windows)]
        {
            let base = std::env::var_os("SystemRoot").map_or_else(|| "C:/Windows".into(), std::path::PathBuf::from).join("Fonts");
            for (n, f, i) in [
                ("fm_r", "times.ttf", 0),
                ("fm_i", "timesi.ttf", 0),
                ("fm_b", "timesbd.ttf", 0),
                ("fm_math", "cambria.ttc", 1),
                ("fm_sym", "seguisym.ttf", 0),
                ("fm_sans", "arial.ttf", 0),
                ("fm_mono", "cour.ttf", 0),
            ] {
                if let Ok(b) = std::fs::read(base.join(f)) {
                    v.push((n, i, b));
                }
            }
        }
        #[cfg(not(windows))]
        for (n, b) in [
            ("fm_r", &include_bytes!("../../../../assets/fonts/texgyretermes-regular.otf")[..]),
            ("fm_i", include_bytes!("../../../../assets/fonts/texgyretermes-italic.otf")),
            ("fm_b", include_bytes!("../../../../assets/fonts/texgyretermes-bold.otf")),
            ("fm_math", include_bytes!("../../../../assets/fonts/latinmodern-math.otf")),
            ("fm_sans", include_bytes!("../../../../assets/fonts/texgyreheros-regular.otf")),
            ("fm_mono", include_bytes!("../../../../assets/fonts/JetBrainsMono-Regular.ttf")),
        ] {
            v.push((n, 0, b.to_vec()));
        }
        v
    })
}
/// Añade las familias de las fórmulas a los tipos de la interfaz.
pub(crate) fn familias(d: &mut FontDefinitions) {
    for (n, i, b) in sistema() {
        let mut f = FontData::from_static(b);
        f.index = *i;
        d.font_data.insert((*n).into(), Arc::new(f));
    }
    let resto = d.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let hay = |n: &str| sistema().iter().any(|f| f.0 == n);
    let mut pon = |k: &str, v: &[&str]| {
        let mut l: Vec<String> = v.iter().filter(|n| hay(n)).map(|n| (*n).to_string()).collect();
        l.extend(resto.iter().cloned());
        d.families.insert(FontFamily::Name(k.into()), l);
    };
    pon("mates_redonda", &["fm_r", "fm_math", "fm_sym"]);
    pon("mates_cursiva", &["fm_i", "fm_r", "fm_math", "fm_sym"]);
    pon("mates_negrita", &["fm_b", "fm_r", "fm_math", "fm_sym"]);
    pon("mates_palo", &["fm_sans", "fm_math", "fm_sym"]);
    pon("mates_maquina", &["fm_mono", "fm_math", "fm_sym"]);
    pon("mates", &["fm_math", "fm_sym", "fm_r"]);
}

thread_local! {
    /// Variables con valor: `2 m` es una longitud sólo si no hay una variable `m`.
    static VARIABLES: std::cell::RefCell<std::collections::BTreeSet<String>> = const { std::cell::RefCell::new(std::collections::BTreeSet::new()) };
}
/// Cambia las variables conocidas. `true` si no son las de antes.
pub(crate) fn variables(v: std::collections::BTreeSet<String>) -> bool {
    VARIABLES.with(|x| std::mem::replace(&mut *x.borrow_mut(), v.clone()) != v)
}
/// Un trozo sin letras: `\sqrt{9}`, `(2+3)`.
fn cifras(n: &Nodo) -> bool {
    n.huecos.iter().flatten().all(|n| match n.clase() {
        Some(c) => matches!(c, Clase::Cifra | Clase::Operador | Clase::Puntuacion),
        None => cifras(n),
    })
}
fn es_punto(n: &Nodo) -> bool {
    n.es("·") || n.es("∙")
}
/// ¿Son estas letras una unidad, y no una variable de la pizarra?
fn unidad(s: &str) -> bool {
    nucleo::unidades::unidad(s).is_some() && !VARIABLES.with(|v| v.borrow().contains(s))
}
/// Unidades tras un número: en redonda, como manda la notación científica (3 m, 25 kN/m²).
fn rectas(f: &mut Fila) {
    // Venimos de un número o de otra unidad, así que lo siguiente puede ser una unidad.
    let mut tras = false;
    let mut hay_unidad = false;
    let mut i = 0;
    while i < f.len() {
        f[i].huecos.iter_mut().for_each(rectas);
        let palabra: Vec<String> = f[i..]
            .iter()
            .map_while(|n| match n.como_signo() {
                Some((t, Clase::Letra, _)) if t.chars().all(char::is_alphabetic) => Some(t.to_string()),
                _ => None,
            })
            .collect();
        if palabra.is_empty() {
            let punto = f[i].es("/") || es_punto(&f[i]);
            let sigue = tras;
            tras = match &f[i].pieza {
                Pieza::Signo { clase: Clase::Cifra, .. } => true,
                Pieza::Signo { .. } => sigue && punto,
                Pieza::Aire(_) => sigue,
                Pieza::Indices { .. } => sigue || i > 0 && cifras(&f[i]) && (matches!(f[i - 1].pieza, Pieza::Cerco(..)) || f[i - 1].clase() == Some(Clase::Cifra)),
                Pieza::Fraccion(_) | Pieza::Raiz { .. } | Pieza::Cerco(Some('('), _) => cifras(&f[i]),
                _ => false,
            };
            hay_unidad &= punto || matches!(f[i].pieza, Pieza::Indices { .. } | Pieza::Aire(_));
            i += 1;
            continue;
        }
        // `kN m`: unidades seguidas, separadas sólo por un espacio que ya no se ve.
        let mut n = palabra.len();
        if tras && n > 2 && nucleo::unidades::unidad(&palabra.concat()).is_none() {
            n = (2..n).rev().find(|k| unidad(&palabra[..*k].concat()) && unidad(&palabra[*k..].concat())).unwrap_or(n);
        }
        tras = tras && unidad(&palabra[..n].concat());
        if tras {
            // 12 · cm lleva aire a los lados del punto; kN·m va junto.
            let punto = i > 0 && es_punto(&f[i - 1]);
            for (k, m) in f[i..i + n].iter_mut().enumerate() {
                if let Pieza::Signo { clase, trazado, .. } = &mut m.pieza {
                    *trazado = Trazado::Recta;
                    if k == 0 && !punto {
                        *clase = Clase::Unidad;
                    }
                }
            }
            if punto
                && hay_unidad
                && let Pieza::Signo { clase, .. } = &mut f[i - 1].pieza
            {
                *clase = Clase::Letra;
            }
            hay_unidad = true;
        }
        i += n;
    }
}
/// Compone una fórmula. `cuerpo` es el de la letra; las medidas salen en las mismas unidades.
pub(crate) fn compone(ctx: &egui::Context, f: &Fila, cuerpo: f32, c: Color32, editando: bool) -> Composicion {
    if f.is_empty() && !editando {
        return Composicion { asc: 0.7 * cuerpo, desc: 0.14 * cuerpo, ..Default::default() };
    }
    let mide = |c: char, t: Tipo| ctx.fonts_mut(|f| f.glyph_width(&FontId::new(100.0, familia(t)), c)) / 100.0;
    let t = Taller { mide: &mide, cuerpo, color: c.to_array(), editando };
    if editando {
        return t.formula(f);
    }
    let mut f = f.clone();
    rectas(&mut f);
    t.formula(&f)
}

pub(crate) fn pinta(p: &egui::Painter, b: &Composicion, o: Pos2, s: f32) {
    let color = |c: [u8; 4]| Color32::from_rgba_premultiplied(c[0], c[1], c[2], c[3]);
    let en = |x: f32, y: f32| pos2(o.x + x * s, o.y + y * s);
    for t in &b.trazos {
        match t {
            Trazo::Letras { x, y, texto, cuerpo, tipo, color: c } => {
                let z = cuerpo * s;
                if z < 1.5 {
                    continue;
                }
                let g = p.layout_no_wrap(texto.clone(), FontId::new(z, familia(*tipo)), color(*c));
                let base = g.rows.first().and_then(|r| r.glyphs.first()).map_or(z * 0.8, |g| g.pos.y);
                p.galley(en(*x, *y) - vec2(0.0, base), g, color(*c));
            }
            Trazo::Linea { puntos, grosor, color: c } => {
                let v: Vec<Pos2> = puntos.iter().map(|q| en(q[0], q[1])).collect();
                if *grosor == 0.0 {
                    p.add(Shape::convex_polygon(v, color(*c), Stroke::NONE));
                } else {
                    p.add(Shape::line(v, Stroke::new((grosor * s).max(0.8), color(*c))));
                }
            }
            Trazo::Hueco { x, y, ancho, alto } => {
                // Hueco de puntos, como en Word.
                let (a, z) = (en(*x, *y), en(x + ancho, y + alto));
                let v = [a, pos2(z.x, a.y), z, pos2(a.x, z.y), a];
                let k = (alto * s / 13.0).clamp(0.8, 2.0);
                p.extend(Shape::dotted_line(&v, Color32::from_rgb(143, 142, 136), 2.6 * k, 0.62 * k));
            }
        }
    }
}
