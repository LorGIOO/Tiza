//! Lee la fórmula de una imagen y la escribe en LaTeX. Todo pasa en este equipo.
//!
//! El reconocedor es Pix2Text MFR 1.5 (MIT) con los pesos en 8 bits; véase `modelo/LEEME.md`.
mod limpia;

use image::RgbaImage;
use rten::{Model, NodeId, Value, ValueOrView};
use rten_tensor::prelude::*;
use rten_tensor::{NdTensor, Tensor};

pub use limpia::limpia;

/// Lado de la imagen que espera el reconocedor.
const LADO: usize = 384;
/// Piezas que se escriben como mucho.
const TOPE: usize = 480;
/// Capas del descodificador.
const CAPAS: usize = 6;
/// Lado mayor de una imagen que se acepta.
pub const GRANDE: u32 = 12_000;

pub struct Lector {
    mira: Model,
    escribe: Model,
    piezas: Vec<Vec<u8>>,
}
/// Lo leído. `seguro` va de 0 a 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leido {
    pub tex: String,
    pub seguro: f32,
}

type Mal = Box<dyn std::error::Error + Send + Sync>;

impl Lector {
    pub fn nuevo(mira: Vec<u8>, escribe: Vec<u8>) -> Result<Lector, Mal> {
        Self::con(Model::load(mira)?, Model::load(escribe)?)
    }
    /// Con el reconocedor que va dentro del programa.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn propio() -> Result<Lector, Mal> {
        Self::con(Model::load_static_slice(include_bytes!("../modelo/mira.onnx"))?, Model::load_static_slice(include_bytes!("../modelo/escribe.onnx"))?)
    }
    fn con(mira: Model, escribe: Model) -> Result<Lector, Mal> {
        let par = |s: &[u8]| std::str::from_utf8(s).ok().and_then(|s| u8::from_str_radix(s, 16).ok());
        let piezas = include_str!("../modelo/piezas.txt").lines().map(|l| l.as_bytes().chunks(2).filter_map(par).collect()).collect();
        Ok(Lector { mira, escribe, piezas })
    }
    /// Lee una fórmula. `sigue` recibe cuánto lleva escrito y dice si se continúa.
    pub fn lee(&self, img: &RgbaImage, mut sigue: impl FnMut(usize) -> bool) -> Result<Option<Leido>, Mal> {
        let Some(g) = encuadra(img) else { return Ok(None) };
        let g = image::imageops::resize(&g, LADO as u32, LADO as u32, image::imageops::FilterType::CatmullRom);
        let x = NdTensor::<f32, 4>::from_fn([1, 3, LADO, LADO], |[_, _, y, x]| f32::from(g.get_pixel(x as u32, y as u32)[0]) / 127.5 - 1.0);
        // Lo que cada capa necesita de la imagen se calcula una vez.
        let de_imagen = self.mira.run(vec![(*self.mira.input_ids().first().ok_or("sin entrada")?, x.view().into())], self.mira.output_ids(), None)?;
        if !sigue(0) {
            return Ok(None);
        }
        let id = |n: String| self.escribe.node_id(&n);
        let nombres = || (0..CAPAS).flat_map(|c| [format!("k{c}"), format!("v{c}")]);
        let (pieza, sitio) = (id("pieza".into())?, id("sitio".into())?);
        let fijo = nombres().map(|n| id(format!("m{n}"))).collect::<Result<Vec<_>, _>>()?;
        let antes = nombres().map(|n| id(format!("a{n}"))).collect::<Result<Vec<_>, _>>()?;
        // Lo que recuerda cada capa de lo ya escrito. Crece con cada pieza.
        let mut memoria: Vec<Value> = antes.iter().map(|_| Tensor::<f32>::zeros(&[1, 8, 0, 32]).into()).collect();
        let mut ids = vec![1i32];
        let mut suma = 0.0f32;
        while ids.len() < TOPE {
            let ultima = ids.last().copied().unwrap_or(1);
            let (p, n) = (Tensor::from_data(&[1, 1], vec![ultima]), Tensor::from_data(&[1, 1], vec![ids.len() as i32 - 1]));
            let mut entra: Vec<(NodeId, ValueOrView<'_>)> = vec![(pieza, p.view().into()), (sitio, n.view().into())];
            entra.extend(fijo.iter().zip(&de_imagen).map(|(i, v)| (*i, v.into())));
            entra.extend(antes.iter().copied().zip(std::mem::take(&mut memoria).into_iter().map(ValueOrView::Value)));
            let mut r = self.escribe.run(entra, self.escribe.output_ids(), None)?.into_iter();
            let nota: Tensor<f32> = r.next().and_then(Value::into_tensor).ok_or("salida rara")?;
            memoria = r.collect();
            let fila = nota.to_vec();
            let Some((k, max)) = fila.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1)) else { break };
            suma -= fila.iter().map(|x| (x - max).exp()).sum::<f32>().ln();
            if k == 2 {
                break;
            }
            ids.push(k as i32);
            if !sigue(ids.len()) {
                return Ok(None);
            }
        }
        let bytes: Vec<u8> = ids.iter().skip(1).filter_map(|i| self.piezas.get(*i as usize)).flatten().copied().collect();
        Ok(Some(Leido { tex: limpia(&String::from_utf8_lossy(&bytes)), seguro: (suma / ids.len() as f32).exp() }))
    }
}
/// La fórmula en negro sobre blanco, sin márgenes de sobra. `None` si la imagen está vacía.
fn encuadra(img: &RgbaImage) -> Option<image::GrayImage> {
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 || w > GRANDE || h > GRANDE {
        return None;
    }
    let mut g = image::GrayImage::from_fn(w, h, |x, y| {
        let [r, g, b, a] = img.get_pixel(x, y).0.map(f32::from);
        let luz = 0.299 * r + 0.587 * g + 0.114 * b;
        image::Luma([(luz * a / 255.0 + 255.0 - a).round() as u8])
    });
    let mut borde: Vec<u8> = (0..w).flat_map(|x| [(x, 0), (x, h - 1)]).chain((0..h).flat_map(|y| [(0, y), (w - 1, y)])).map(|(x, y)| g.get_pixel(x, y)[0]).collect();
    borde.sort_unstable();
    let mut fondo = borde[borde.len() / 2];
    if fondo < 110 {
        g.pixels_mut().for_each(|p| p[0] = 255 - p[0]);
        fondo = 255 - fondo;
    }
    let hay = |p: &image::Luma<u8>| p[0].abs_diff(fondo) > 40;
    let (mut a, mut b, mut c, mut d) = (w, 0, h, 0);
    for (x, y, p) in g.enumerate_pixels() {
        if hay(p) {
            (a, b, c, d) = (a.min(x), b.max(x), c.min(y), d.max(y));
        }
    }
    if a > b || c > d {
        return None;
    }
    let m = ((d - c) * 6 / 100).max(4);
    let (nw, nh) = (b - a + 1 + 2 * m, d - c + 1 + 2 * m);
    Some(image::GrayImage::from_fn(nw, nh, |x, y| {
        let (x, y) = (i64::from(x + a) - i64::from(m), i64::from(y + c) - i64::from(m));
        if x >= 0 && y >= 0 && x < i64::from(w) && y < i64::from(h) { *g.get_pixel(x as u32, y as u32) } else { image::Luma([fondo]) }
    }))
}
