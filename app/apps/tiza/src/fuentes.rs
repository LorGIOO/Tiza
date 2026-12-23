//! Archivos de datos conectados a la pizarra: hojas de cálculo, texto y bases de datos.
//!
//! El archivo viaja dentro de la pizarra. Si es enorme sólo se lee, y habrá que volver a elegirlo.
//! La ruta del disco nunca se guarda: una pizarra ajena no puede hacer que se lea nada de este equipo.
use crate::importa::extension;
use crate::mates::l;
use crate::modelo::Cosa;
use crate::pizarra::Pizarra;
use crate::sistema::Llega;
use datos::{Columna, Tabla};
use egui::{Pos2, vec2};
use std::collections::HashMap;
use std::sync::Arc;
use strix_plot::fig::{Capa, Fig, Serie, Tipo};

/// Por encima de esto el archivo no se copia dentro de la pizarra.
const DENTRO: usize = 48 << 20;

/// Lo que se sabe de los archivos conectados mientras la app está abierta.
#[derive(Default)]
pub(crate) struct Tablas {
    leidas: HashMap<String, Arc<Vec<Tabla>>>,
    #[cfg(not(target_arch = "wasm32"))]
    rutas: HashMap<String, (std::path::PathBuf, Option<std::time::SystemTime>)>,
    #[cfg(not(target_arch = "wasm32"))]
    mirado: f64,
    /// Cambia cada vez que cambian los datos.
    pub version: u64,
}
fn nota(i: usize, c: &Columna) -> String {
    let n = c.v.iter().filter(|x| x.is_finite()).count();
    format!("{}{}", if i == 0 { "" } else { " · " }, n)
}
/// La tabla con más números es la que interesa.
fn principal(v: &[Tabla]) -> usize {
    (0..v.len()).max_by_key(|k| (v[*k].cols.iter().filter(|c| c.numerica()).count().min(4) * v[*k].filas.min(100_000), usize::MAX - k)).unwrap_or(0)
}
impl Pizarra {
    /// Lee los archivos conectados que aún no se hayan leído y mira si alguno ha cambiado en el disco.
    pub fn atiende_datos(&mut self, ctx: &egui::Context) {
        use base64::Engine as _;
        let faltan: Vec<(String, String)> = self.fuentes.iter().filter(|f| !self.tablas.leidas.contains_key(f.1.as_str())).map(|(a, b)| (a.clone(), b.clone())).collect();
        for (nombre, doc) in faltan {
            let v = self.docs.get(&doc).and_then(|d| base64::engine::general_purpose::STANDARD.decode(d.as_bytes()).ok()).and_then(|b| datos::lee(&nombre, &b).ok()).unwrap_or_default();
            self.tablas.leidas.insert(doc, Arc::new(v));
            self.tablas.version += 1;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let ahora = ctx.input(|i| i.time);
            if self.tablas.rutas.is_empty() || ahora - self.tablas.mirado < 1.5 {
                return;
            }
            self.tablas.mirado = ahora;
            let cambian: Vec<(String, std::path::PathBuf)> = self.tablas.rutas.iter().filter(|(_, (p, t))| std::fs::metadata(p).and_then(|m| m.modified()).ok().is_some_and(|m| Some(m) != *t)).map(|(n, (p, _))| (n.clone(), p.clone())).collect();
            for (n, p) in cambian {
                // Mientras otro programa escribe el archivo puede no leerse: se prueba en la vuelta siguiente.
                if let Ok(b) = std::fs::read(&p) && self.pon_datos(&n, &p.to_string_lossy(), &b).is_ok() {
                    self.recuerda_ruta(&n, p);
                }
            }
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
        }
        #[cfg(target_arch = "wasm32")]
        let _ = ctx;
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn recuerda_ruta(&mut self, nombre: &str, p: std::path::PathBuf) {
        let t = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
        self.tablas.rutas.insert(nombre.into(), (p, t));
    }
    fn pon_datos(&mut self, nombre: &str, archivo: &str, b: &[u8]) -> Result<(), String> {
        use base64::Engine as _;
        let base = archivo.rsplit(['/', '\\']).next().unwrap_or(archivo);
        let v = datos::lee(base, b)?;
        let doc = format!("d{}", self.nuevo_id());
        if b.len() <= DENTRO {
            self.docs.insert(doc.clone(), base64::engine::general_purpose::STANDARD.encode(b).into());
        }
        self.tablas.leidas.insert(doc.clone(), Arc::new(v));
        self.tablas.version += 1;
        self.fuentes.insert(nombre.into(), doc);
        self.sucio = true;
        Ok(())
    }
    /// Conecta un archivo. Devuelve el nombre con el que se citan sus columnas.
    pub fn conecta(&mut self, x: &Llega) -> Result<String, String> {
        let base: String = x.nombre.rsplit_once('.').map_or(x.nombre.as_str(), |n| n.0).chars().filter(|c| !matches!(c, '!' | '[' | ']' | '/' | ';' | '"') && !c.is_control()).take(40).collect();
        let base = if base.trim().is_empty() { l("Datos", "Data").to_string() } else { base.trim().to_string() };
        // El mismo archivo, otra vez, son sus datos puestos al día.
        let ya = self.fuentes.contains_key(&base) && self.mismas_columnas(&base, &x.nombre, &x.bytes);
        let mut nombre = base.clone();
        let mut k = 2;
        while !ya && self.fuentes.contains_key(&nombre) {
            nombre = format!("{base} {k}");
            k += 1;
        }
        self.pon_datos(&nombre, &x.nombre, &x.bytes)?;
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = &x.ruta {
            self.recuerda_ruta(&nombre, p.clone());
        }
        Ok(nombre)
    }
    fn mismas_columnas(&self, fuente: &str, archivo: &str, b: &[u8]) -> bool {
        let Some(a) = self.tablas_de(fuente) else { return true };
        let cols = |v: &[Tabla]| v.iter().flat_map(|t| t.cols.iter().map(|c| format!("{}!{}", t.nombre, c.nombre))).collect::<Vec<_>>();
        a.is_empty() || datos::lee(archivo, b).is_ok_and(|v| cols(&v) == cols(&a))
    }
    pub fn tablas_de(&self, fuente: &str) -> Option<Arc<Vec<Tabla>>> {
        self.tablas.leidas.get(self.fuentes.get(fuente)?).cloned()
    }
    /// Los datos de un archivo grande no viajan con la pizarra: `true` si hay que volver a elegirlo.
    pub fn falta(&self, fuente: &str) -> bool {
        self.tablas_de(fuente).is_none_or(|v| v.is_empty())
    }
    pub fn desconecta(&mut self, fuente: &str) {
        if let Some(d) = self.fuentes.remove(fuente) {
            self.tablas.leidas.remove(&d);
            self.docs.remove(&d);
        }
        #[cfg(not(target_arch = "wasm32"))]
        self.tablas.rutas.remove(fuente);
        self.tablas.version += 1;
        self.sucio = true;
    }
    /// Cómo se cita una tabla: «ventas», o «ventas/Enero» si el archivo tiene varias.
    pub fn cita(fuente: &str, v: &[Tabla], k: usize) -> String {
        if v.len() == 1 { fuente.into() } else { format!("{fuente}/{}", v.get(k).map(|t| t.nombre.as_str()).unwrap_or_default()) }
    }
    /// Columna de «ventas!Precio» o «ventas/Enero!Precio».
    pub fn columna_de(&self, s: &str) -> Option<Serie> {
        let (t, c) = s.split_once('!')?;
        let (f, h) = t.split_once('/').map_or((t, None), |(f, h)| (f, Some(h)));
        let v = self.tablas_de(f.trim())?;
        let t = match h {
            Some(h) => v.iter().find(|t| t.nombre == h.trim())?,
            None => v.first()?,
        };
        t.col(c).map(Serie::from)
    }
    /// Todas las columnas que se pueden citar.
    pub fn columnas_datos(&self) -> Vec<String> {
        let mut o = vec![];
        for f in self.fuentes.keys() {
            if let Some(v) = self.tablas_de(f) {
                for (k, t) in v.iter().enumerate() {
                    let c = Self::cita(f, &v, k);
                    o.extend(t.cols.iter().map(|x| format!("{c}!{}", x.nombre)));
                }
            }
        }
        o.truncate(4000);
        o
    }
    /// Un archivo de datos que llega a la pizarra se convierte en un gráfico. `false` si no es una tabla.
    pub fn datos_nuevos(&mut self, ctx: &egui::Context, x: &Llega, en: Pos2) -> bool {
        let e = extension(&x.nombre);
        if !datos::EXTENSIONES.contains(&e.as_str()) {
            return false;
        }
        match self.conecta(x) {
            Err(m) => {
                self.di(ctx, m);
                false
            }
            Ok(n) => {
                self.recuerda();
                let fig = self.propone(&n);
                let id = self.agrega(egui::Rect::from_min_size(en, vec2(520.0, 340.0)), Cosa::Grafica { fig });
                self.sel = vec![id];
                self.abre_estudio(id);
                if let Some(e) = &mut self.estudio {
                    (e.datos, e.fuente) = (true, Some((n.clone(), self.tablas.leidas.get(self.fuentes.get(&n).map_or("", String::as_str)).map_or(0, |v| principal(v)))));
                }
                true
            }
        }
    }
    /// Conecta un archivo pedido desde un gráfico. Si estaba vacío, además lo prepara.
    pub fn conecta_datos(&mut self, ctx: &egui::Context, id: u64, x: &Llega) {
        match self.conecta(x) {
            Err(m) => self.di(ctx, m),
            Ok(n) => {
                let p = self.propone(&n);
                self.recuerda();
                if let Some(Cosa::Grafica { fig }) = self.muta(id).map(|i| &mut i.cosa) {
                    let vacia = |c: &Capa| [&c.a, &c.b, &c.c].iter().all(|s| s.trim().is_empty());
                    if fig.capas.iter().all(vacia) {
                        *fig = Fig { titulo: fig.titulo.clone(), ..p };
                    }
                }
                if let Some(e) = &mut self.estudio {
                    (e.datos, e.fuente) = (true, Some((n, 0)));
                }
            }
        }
    }
    /// Primer dibujo de una tabla: qué va en cada eje según lo que haya en sus columnas.
    fn propone(&self, fuente: &str) -> Fig {
        let Some(v) = self.tablas_de(fuente) else { return Fig::de(Tipo::Linea) };
        let k = principal(&v);
        let (t, cita) = (&v[k], Self::cita(fuente, &v, k));
        let num: Vec<&Columna> = t.cols.iter().filter(|c| c.numerica()).collect();
        let sube = |c: &Columna| c.v.windows(2).all(|w| w[1] > w[0]);
        // Un número de fila o un código no dice nada en vertical.
        let util: Vec<&Columna> = num.iter().copied().filter(|c| !matches!(c.nombre.to_lowercase().as_str(), "id" | "rowid" | "index" | "índice")).collect();
        let fecha = t.cols.iter().find(|c| c.fecha);
        let texto = t.cols.iter().find(|c| c.textos.as_ref().is_some_and(|x| x.len() <= 60 && x.len() > 1));
        let r = |c: &Columna| format!("{cita}!{}", c.nombre);
        let mut f = Fig::de(Tipo::Linea);
        let base = f.capas.pop().unwrap_or_default();
        let mut pon = |x: &str, y: &Columna, c: Capa| f.capas.push(Capa { a: x.into(), b: r(y), ..c });
        let repetida = |c: &Columna| {
            let mut v: Vec<u64> = c.v.iter().map(|x| x.to_bits()).collect();
            v.sort_unstable();
            v.windows(2).any(|w| w[0] == w[1])
        };
        let mut rot = [String::new(), String::new()];
        if let (Some(x), false) = (fecha, util.is_empty()) {
            let (primera, ultima) = x.v.iter().filter(|v| v.is_finite()).fold((f64::MAX, f64::MIN), |m, v| (m.0.min(*v), m.1.max(*v)));
            let varias = repetida(x);
            // Con varias filas por fecha se enseña su media, por meses si abarca años.
            let c = Capa { resumen: if varias { 2 } else { 0 }, cada: if varias && ultima - primera > 400.0 { 3 } else { 0 }, ordena: true, ..base };
            util.iter().take(if varias { 1 } else { 3 }).for_each(|y| pon(&r(x), y, c.clone()));
            rot[0] = x.nombre.clone();
        } else if let (Some(x), false) = (texto, util.is_empty()) {
            let y = util[0];
            pon(&r(x), y, Capa { tipo: Tipo::Barras, resumen: u8::from(repetida(x)), ..base });
            rot[0] = x.nombre.clone();
        } else if let (true, [x, y, z]) = (util.len() == 3 && repetida(util[0]) && repetida(util[1]), util.as_slice()) {
            // x, y repetidas y un valor en cada cruce: una malla.
            f = Fig::de(Tipo::SuperficieDatos);
            if let Some(c) = f.capas.first_mut() {
                (c.a, c.b, c.c) = (r(x), r(y), r(z));
            }
            f.ejes = [x.nombre.clone(), y.nombre.clone(), z.nombre.clone()];
            return f;
        } else if util.len() >= 2 {
            if sube(util[0]) {
                util[1..].iter().take(4).for_each(|y| pon(&r(util[0]), y, base.clone()));
            } else {
                pon(&r(util[0]), util[1], Capa { tipo: Tipo::Puntos, ..base });
            }
            rot[0] = util[0].nombre.clone();
        } else if let Some(y) = util.first().or(num.first()) {
            pon("", y, base);
        }
        if f.capas.len() == 1 {
            rot[1] = f.capas[0].b.split_once('!').map(|x| x.1.to_string()).unwrap_or_default();
        }
        f.ejes[0].clone_from(&rot[0]);
        f.ejes[1].clone_from(&rot[1]);
        f
    }
    /// Copia una tabla en una hoja de cálculo de la pizarra.
    pub fn a_hoja(&mut self, fuente: &str, k: usize) -> bool {
        let Some(v) = self.tablas_de(fuente) else { return false };
        let Some(t) = v.get(k) else { return false };
        let mut b = crate::hoja::Libro { titulo: format!("{fuente} {}", if v.len() > 1 { t.nombre.as_str() } else { "" }).trim().to_string(), ..Default::default() };
        for (c, col) in t.cols.iter().enumerate().take(crate::hoja::COLS as usize) {
            let en = |f: u32| strix_calc::grid::CellRef::new(f, c as u32).a1();
            b.celdas.insert(en(0), col.nombre.clone());
            for f in 0..t.filas.min(crate::hoja::FILAS as usize - 1) {
                let s = col.escrito(f);
                if !s.is_empty() {
                    b.celdas.insert(en(f as u32 + 1), s);
                }
            }
        }
        self.recuerda();
        let id = self.nuevo_grande(Cosa::Hoja { libro: b }, vec2(520.0, 300.0));
        self.sel = vec![id];
        true
    }
    /// Resumen de una columna: cuántos, mínimo, media, máximo.
    pub fn resumen_columna(c: &Columna) -> String {
        let v: Vec<f64> = c.v.iter().copied().filter(|x| x.is_finite()).collect();
        if let Some(t) = &c.textos {
            return format!("{} {}, {} {}", v.len(), l("valores", "values"), t.len(), l("distintos", "distinct"));
        }
        let (a, b) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |m, x| (m.0.min(*x), m.1.max(*x)));
        if c.fecha {
            return format!("{}\n{} → {}", nota(0, c), datos::fecha(a), datos::fecha(b));
        }
        let m = v.iter().sum::<f64>() / v.len().max(1) as f64;
        let s = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len().saturating_sub(1).max(1) as f64).sqrt();
        let n = crate::numero;
        format!("{} {}\n{} {}\n{} {}\n{} {}\n{} {}", v.len(), l("valores", "values"), l("Mínimo", "Minimum"), n(a), l("Media", "Mean"), n(m), l("Máximo", "Maximum"), n(b), l("Desviación", "Deviation"), n(s))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::sistema::Para;
    fn llega(n: &str, b: &str) -> Llega {
        Llega { para: Para::Datos(0), nombre: n.into(), ruta: None, bytes: b.as_bytes().to_vec() }
    }
    #[test]
    fn un_archivo_se_convierte_en_grafico_y_viaja_dentro() {
        let ctx = egui::Context::default();
        let mut z = Pizarra::default();
        assert!(z.datos_nuevos(&ctx, &llega("ventas.csv", "Zona;Importe\nNorte;10\nSur;20\nNorte;5\n"), Pos2::ZERO));
        let Cosa::Grafica { fig } = &z.items()[0].cosa else { panic!() };
        assert_eq!((fig.capas[0].tipo, fig.capas[0].a.as_str(), fig.capas[0].b.as_str(), fig.capas[0].resumen), (Tipo::Barras, "ventas!Zona", "ventas!Importe", 1));
        assert_eq!(z.columna_de("ventas!importe").unwrap().v, [10.0, 20.0, 5.0]);
        // El mismo archivo con más filas sustituye a los datos; otro distinto con su nombre, no.
        z.conecta(&llega("ventas.csv", "Zona;Importe\nNorte;1\nSur;2\nEste;3\nOeste;4\n")).unwrap();
        assert_eq!(z.columna_de("ventas!Importe").unwrap().v.len(), 4);
        assert_eq!(z.conecta(&llega("ventas.csv", "a,b\n1,2\n3,4\n")).unwrap(), "ventas 2");
        let a = crate::modelo::lee(&z.serializa().unwrap()).unwrap();
        assert_eq!(a.fuentes.len(), 2);
        let mut o = Pizarra::default();
        o.abre_bytes(&ctx, &z.serializa().unwrap(), None, "x");
        o.atiende_datos(&ctx);
        assert_eq!(o.columna_de("ventas!Importe").unwrap().v, [1.0, 2.0, 3.0, 4.0]);
        assert!(!z.datos_nuevos(&ctx, &llega("carta.txt", "Hola, qué tal.\nAdiós."), Pos2::ZERO));
    }
}
