//! Calcula las fórmulas dadas como argumentos y enseña lo que devuelve el motor.
fn main() {
    let v: Vec<String> = std::env::args().skip(1).collect();
    for (s, r) in v.iter().zip(nucleo::Hoja::new().calcula_todo(&v)) {
        println!("{s}\n   {:?} tex={:?} err={:?} aviso={:?}\n   pasos={:?} nombre={:?}", r.tipo, r.tex, r.error, r.aviso, r.pasos, r.nombre);
    }
}
