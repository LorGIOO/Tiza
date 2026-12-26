//! `LEER=<carpeta> cargo test -p lector --release -- --ignored --nocapture`: lee todas las imágenes de una carpeta.
#[test]
#[ignore = "necesita imágenes"]
fn lee_una_carpeta() {
    let t = std::time::Instant::now();
    let l = lector::Lector::propio().unwrap();
    println!("carga {:?}", t.elapsed());
    let mut v: Vec<_> = std::fs::read_dir(std::env::var("LEER").unwrap()).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "png" || e == "jpg")).collect();
    v.sort();
    for p in v {
        let i = image::open(&p).unwrap().to_rgba8();
        let t = std::time::Instant::now();
        let r = l.lee(&i, |_| true).unwrap().unwrap_or_default();
        println!("{} {:.2} {:.2?} {}", p.file_name().unwrap().to_string_lossy(), r.seguro, t.elapsed(), r.tex);
    }
}
/// De punta a punta, con letra clara sobre fondo oscuro.
#[test]
fn lee_una_formula() {
    let l = lector::Lector::propio().unwrap();
    let i = image::open("tests/formula.png").unwrap().into_rgba8();
    assert_eq!(l.lee(&i, |_| true).unwrap().unwrap().tex, r"\delta_{max} = \frac{5q L^4}{384E I}");
    // Se puede dejar a medias, y una imagen lisa no tiene nada.
    assert!(l.lee(&i, |n| n < 3).unwrap().is_none());
    assert!(l.lee(&image::RgbaImage::from_pixel(50, 40, image::Rgba([255; 4])), |_| true).unwrap().is_none());
}
