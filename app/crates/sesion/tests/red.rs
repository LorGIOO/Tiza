//! Una sesión de verdad, por los repetidores públicos. Necesita conexión:
//! `cargo test -p sesion -- --ignored`.
use sesion::{A, Motivo, Sesion, Suceso};
use std::time::{Duration, Instant};

fn hasta<T>(s: &Sesion, mut f: impl FnMut(Suceso) -> Option<T>) -> T {
    let t = Instant::now();
    loop {
        for x in s.sucesos() {
            if let Some(v) = f(x) {
                return v;
            }
        }
        assert!(t.elapsed() < Duration::from_secs(60), "no ha llegado");
        std::thread::sleep(Duration::from_millis(5));
    }
}
#[test]
#[ignore = "necesita conexión"]
fn se_entra_se_habla_y_se_echa() {
    let a = Sesion::abre(|| {});
    let (ver, editar) = hasta(&a, |s| if let Suceso::Lista { ver, editar } = s { Some((ver, editar)) } else { None });
    let b = Sesion::entra(&format!("https://x/#{editar}"), "Ana", || {});
    let q = hasta(&a, |s| if let Suceso::Llama { quien, nombre, edita: true } = s { assert_eq!(nombre, "Ana"); Some(quien) } else { None });
    // Hasta que le abren no recibe nada.
    a.manda(A::Todos, b"antes");
    a.admite(q, true);
    let yo = hasta(&b, |s| match s { Suceso::Dentro { yo } => Some(yo), Suceso::Dice { .. } => panic!("lo ha leído sin entrar"), _ => None });
    assert_eq!(yo, q);
    // Un mensaje grande, de ida y de vuelta.
    let grande: Vec<u8> = (0..3_000_000u32).map(|i| (i.wrapping_mul(i) >> 7) as u8).collect();
    a.manda(A::Todos, &grande);
    let t = Instant::now();
    assert!(hasta(&b, |s| if let Suceso::Dice { bytes, .. } = s { Some(bytes) } else { None }) == grande);
    println!("3 MB en {:?}", t.elapsed());
    b.pesado(A::Todos, &grande);
    assert!(hasta(&a, |s| if let Suceso::Dice { quien, bytes } = s { assert_eq!(quien, q); Some(bytes) } else { None }) == grande);
    let t = Instant::now();
    b.ligero(A::Todos, b"x");
    hasta(&a, |s| matches!(s, Suceso::Dice { .. }).then_some(()));
    println!("puntero en {:?}", t.elapsed());
    // Quien sólo mira no puede mandar nada grande: se le corta.
    let c = Sesion::entra(&ver, "Luis", || {});
    let l = hasta(&a, |s| if let Suceso::Llama { quien, edita: false, .. } = s { Some(quien) } else { None });
    a.admite(l, true);
    hasta(&c, |s| matches!(s, Suceso::Dentro { .. }).then_some(()));
    c.manda(A::Todos, &grande);
    hasta(&a, |s| (s == Suceso::Sale { quien: l }).then_some(()));
    // Un secreto cambiado no abre.
    let mut malo = editar.into_bytes();
    malo[50] = if malo[50] == b'A' { b'B' } else { b'A' };
    let d = Sesion::entra(&String::from_utf8(malo).unwrap(), "X", || {});
    assert_eq!(hasta(&d, |s| if let Suceso::Fin(m) = s { Some(m) } else { None }), Motivo::Enlace);
    a.admite(q, false);
    assert_eq!(hasta(&b, |s| if let Suceso::Fin(m) = s { Some(m) } else { None }), Motivo::Echado);
    // Al terminar, los que quedan se enteran.
    let e = Sesion::entra(&ver, "Eva", || {});
    let l = hasta(&a, |s| if let Suceso::Llama { quien, .. } = s { Some(quien) } else { None });
    a.admite(l, true);
    hasta(&e, |s| matches!(s, Suceso::Dentro { .. }).then_some(()));
    drop(a);
    assert_eq!(hasta(&e, |s| if let Suceso::Fin(m) = s { Some(m) } else { None }), Motivo::Cerrada);
}
