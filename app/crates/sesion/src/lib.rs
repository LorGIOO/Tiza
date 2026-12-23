//! Sesiones compartidas por enlace.
//!
//! Quien comparte es el centro: los demás se conectan a él y a nadie más. Cada sesión tiene unas claves
//! nuevas, que sólo existen mientras dura. El enlace lleva la clave pública de quien comparte, que
//! impide que nadie se haga pasar por él, y un secreto de 128 bits que da el permiso.
//!
//! No se abre ningún puerto: todos salen hacia un repetidor público por una conexión segura normal, y
//! lo que se dicen va cifrado de extremo a extremo (QUIC con TLS 1.3), así que el repetidor no lo puede
//! leer. Tampoco se anuncia nada en ninguna parte: sin el enlace no se sabe ni que la sesión existe.
#![cfg_attr(not(test), warn(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use bytes::Bytes;
use iroh::endpoint::{Connection, RecvStream, SendStream, presets};
use iroh::{Endpoint, EndpointAddr, EndpointId, RelayMode, RelayUrl, SecretKey};
use n0_future::{task, time};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::Duration;
use tokio::sync::{Mutex, mpsc};

const PROTOCOLO: &[u8] = b"tiza/sesion/1";
/// Lo primero que manda quien entra: su secreto y su nombre.
const TOPE_SALUDO: usize = 512;
/// Lo que se acepta de quien sólo mira: poco más que dónde tiene el puntero.
const TOPE_MIRA: usize = 4 << 10;
/// Un mensaje, comprimido y sin comprimir.
const TOPE: usize = 80 << 20;
const TOPE_SUELTO: u64 = 200 << 20;
/// Lo que puede esperar sin entregar a alguien antes de dar su conexión por perdida.
const ATASCO: usize = 300 << 20;
const ESPERA: Duration = Duration::from_secs(20);
/// Conexiones a la vez, y cuántas de ellas pueden estar sin admitir.
const GENTE: usize = 64;
const LLAMAN: usize = 16;
/// Mensajes de uno solo en cinco segundos.
const RITMO: u32 = 1500;

type Secreto = [u8; 16];
fn iguales(a: &Secreto, b: &Secreto) -> bool {
    a.iter().zip(b).fold(0, |s, (x, y)| s | (x ^ y)) == 0
}
/// Un número al azar que nadie más va a sacar.
pub fn azar() -> u64 {
    secreto()[..8].iter().fold(0, |n, b| n << 8 | u64::from(*b))
}
fn secreto() -> Secreto {
    let k = SecretKey::generate().to_bytes();
    std::array::from_fn(|i| k[i] ^ k[i + 16])
}

/// Lo que ocurre en la sesión.
#[derive(Debug, PartialEq, Eq)]
pub enum Suceso {
    /// Ya se puede entrar. Los enlaces, sin la dirección de la página: para mirar y para editar.
    Lista { ver: String, editar: String },
    /// Alguien con un enlace bueno pide entrar.
    Llama { quien: u32, nombre: String, edita: bool },
    /// Se ha marchado o se ha perdido su conexión.
    Sale { quien: u32 },
    /// Un mensaje. Para quien ha entrado con un enlace, todos vienen de 0.
    Dice { quien: u32, bytes: Vec<u8> },
    /// Se está a la espera de que le abran.
    Espera,
    /// Ya está dentro.
    Dentro { yo: u32 },
    /// La sesión se ha acabado, y por qué.
    Fin(Motivo),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motivo {
    /// El enlace no vale o ya no hay nadie al otro lado.
    Enlace,
    /// No hay conexión.
    Red,
    /// Quien comparte no le ha dejado entrar o le ha echado.
    Echado,
    /// Quien comparte ha terminado la sesión.
    Cerrada,
    /// La conexión se ha cortado.
    Corte,
    /// Hay demasiada gente.
    Llena,
}
impl Motivo {
    fn codigo(self) -> u32 {
        match self {
            Motivo::Enlace => 1,
            Motivo::Echado => 2,
            Motivo::Cerrada => 3,
            Motivo::Llena => 4,
            Motivo::Red | Motivo::Corte => 5,
        }
    }
    fn de(c: &Connection, si_no: Motivo) -> Motivo {
        match c.close_reason() {
            Some(iroh::endpoint::ConnectionError::ApplicationClosed(x)) => match x.error_code.into_inner() {
                1 => Motivo::Enlace,
                2 => Motivo::Echado,
                3 => Motivo::Cerrada,
                4 => Motivo::Llena,
                _ => si_no,
            },
            _ => si_no,
        }
    }
}
fn cierra(c: &Connection, m: Motivo) {
    c.close(m.codigo().into(), b"");
}

pub enum A {
    Todos,
    Menos(u32),
    Uno(u32),
}
enum Orden {
    Manda(A, Bytes),
    /// Por un canal aparte, para que un archivo grande no haga esperar a lo demás.
    Pesado(A, Bytes),
    /// Sin garantía de llegada: el puntero, que enseguida tendrá otra posición.
    Ligero(A, Bytes),
    Admite(u32, bool),
    Edita(u32, bool),
}
type Avisa = Arc<dyn Fn() + Send + Sync>;
#[derive(Clone)]
struct Sale {
    canal: std::sync::mpsc::Sender<Suceso>,
    avisa: Avisa,
}
impl Sale {
    fn di(&self, s: Suceso) -> bool {
        let bien = self.canal.send(s).is_ok();
        (self.avisa)();
        bien
    }
}
/// Una sesión en marcha. Al soltarla se cierra.
pub struct Sesion {
    orden: mpsc::UnboundedSender<Orden>,
    sucesos: std::sync::mpsc::Receiver<Suceso>,
}
impl Sesion {
    /// Comparte. `avisa` se llama cada vez que hay algo que leer.
    pub fn abre(avisa: impl Fn() + Send + Sync + 'static) -> Sesion {
        Self::arranca(avisa, |sale, orden| async move {
            if let Err(m) = comparte(&sale, orden).await {
                sale.di(Suceso::Fin(m));
            }
        })
    }
    /// Entra con un enlace.
    pub fn entra(enlace: &str, nombre: &str, avisa: impl Fn() + Send + Sync + 'static) -> Sesion {
        let (e, nombre) = (Enlace::lee(enlace), corto(nombre));
        Self::arranca(avisa, move |sale, orden| async move {
            let m = match e {
                Some(e) => visita(&sale, orden, e, nombre).await,
                None => Motivo::Enlace,
            };
            sale.di(Suceso::Fin(m));
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn arranca<F: Future<Output = ()>>(avisa: impl Fn() + Send + Sync + 'static, f: impl FnOnce(Sale, mpsc::UnboundedReceiver<Orden>) -> F + Send + 'static) -> Sesion {
        let ((canal, sucesos), (orden, rx)) = (std::sync::mpsc::channel(), mpsc::unbounded_channel());
        let sale = Sale { canal, avisa: Arc::new(avisa) };
        let otro = sale.clone();
        let hilo = std::thread::Builder::new().name("sesion".into()).spawn(move || match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(rt) => rt.block_on(f(sale, rx)),
            Err(_) => {
                sale.di(Suceso::Fin(Motivo::Red));
            }
        });
        if hilo.is_err() {
            otro.di(Suceso::Fin(Motivo::Red));
        }
        Sesion { orden, sucesos }
    }
    #[cfg(target_arch = "wasm32")]
    fn arranca<F: Future<Output = ()> + 'static>(avisa: impl Fn() + Send + Sync + 'static, f: impl FnOnce(Sale, mpsc::UnboundedReceiver<Orden>) -> F + 'static) -> Sesion {
        let ((canal, sucesos), (orden, rx)) = (std::sync::mpsc::channel(), mpsc::unbounded_channel());
        wasm_bindgen_futures::spawn_local(f(Sale { canal, avisa: Arc::new(avisa) }, rx));
        Sesion { orden, sucesos }
    }
    pub fn sucesos(&self) -> Vec<Suceso> {
        // Con un límite, para que una avalancha no pare la pantalla.
        self.sucesos.try_iter().take(400).collect()
    }
    pub fn manda(&self, a: A, b: &[u8]) {
        let _ = self.orden.send(Orden::Manda(a, envuelve(b)));
    }
    pub fn pesado(&self, a: A, b: &[u8]) {
        let _ = self.orden.send(Orden::Pesado(a, envuelve(b)));
    }
    pub fn ligero(&self, a: A, b: &[u8]) {
        let _ = self.orden.send(Orden::Ligero(a, Bytes::copy_from_slice(b)));
    }
    /// Deja entrar a quien llama, o le echa aunque ya esté dentro.
    pub fn admite(&self, quien: u32, si: bool) {
        let _ = self.orden.send(Orden::Admite(quien, si));
    }
    /// Cambia lo que se acepta de alguien.
    pub fn edita(&self, quien: u32, si: bool) {
        let _ = self.orden.send(Orden::Edita(quien, si));
    }
}
fn corto(s: &str) -> String {
    s.trim().chars().filter(|c| !c.is_control()).take(40).collect()
}

/// Lo que lleva un enlace.
struct Enlace {
    id: EndpointId,
    secreto: Secreto,
    repetidor: RelayUrl,
}
impl Enlace {
    fn escribe(id: EndpointId, secreto: &Secreto, repetidor: &RelayUrl) -> String {
        let mut b = vec![1];
        b.extend(id.as_bytes());
        b.extend(secreto);
        b.extend(repetidor.host_str().unwrap_or_default().trim_end_matches('.').as_bytes());
        B64.encode(b)
    }
    fn lee(s: &str) -> Option<Enlace> {
        let s = s.trim();
        let s = s.rsplit_once('#').map_or(s, |x| x.1);
        let b = B64.decode(s).ok().filter(|b| b.len() > 49 && b.len() < 200 && b[0] == 1)?;
        let host = std::str::from_utf8(&b[49..]).ok()?;
        // Sólo los repetidores conocidos: un enlace no puede llevar a nadie a otro servidor.
        let bueno = host.ends_with(".relay.n0.iroh.link") && host.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'-'));
        Some(Enlace { id: EndpointId::from_bytes(b[1..33].try_into().ok()?).ok()?, secreto: b[33..49].try_into().ok()?, repetidor: format!("https://{host}.").parse().ok().filter(|_| bueno)? })
    }
}
/// `true` si el texto parece un enlace a una sesión.
pub fn es_enlace(s: &str) -> bool {
    Enlace::lee(s).is_some()
}

// ---------------------------------------------------------------- mensajes
/// Un mensaje lleva delante lo que ocupa y si va comprimido.
fn envuelve(b: &[u8]) -> Bytes {
    use std::io::Write as _;
    let mut o = vec![0; 5];
    let mut bien = false;
    if b.len() > 600 {
        let mut z = flate2::write::DeflateEncoder::new(o, flate2::Compression::fast());
        bien = z.write_all(b).is_ok();
        o = z.finish().unwrap_or_default();
    }
    if !bien || o.len() < 5 {
        o = vec![0; 5];
        o.extend(b);
    }
    let n = (o.len() - 5) as u32;
    o[..4].copy_from_slice(&n.to_le_bytes());
    o[4] = u8::from(bien);
    o.into()
}
async fn recibe(r: &mut RecvStream, tope: usize) -> Option<Vec<u8>> {
    use std::io::Read as _;
    let mut c = [0; 5];
    r.read_exact(&mut c).await.ok()?;
    let n = u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as usize;
    if n > tope.min(TOPE) || c[4] > 1 {
        return None;
    }
    // La memoria se va pidiendo según llega: quien anuncia mucho y no lo manda no ocupa nada.
    let mut b = vec![];
    while b.len() < n {
        let trozo = r.read_chunk((n - b.len()).min(1 << 16)).await.ok()??;
        b.extend_from_slice(&trozo);
    }
    if c[4] == 0 {
        return Some(b);
    }
    let mut o = vec![];
    let tope = if tope < TOPE { tope as u64 * 4 } else { TOPE_SUELTO };
    flate2::read::DeflateDecoder::new(&b[..]).take(tope + 1).read_to_end(&mut o).ok()?;
    (o.len() as u64 <= tope).then_some(o)
}
/// Cuánto habla alguien.
struct Ritmo {
    desde: time::Instant,
    n: u32,
}
impl Ritmo {
    fn nuevo() -> Ritmo {
        Ritmo { desde: time::Instant::now(), n: 0 }
    }
    fn cabe(&mut self) -> bool {
        if self.desde.elapsed() > Duration::from_secs(5) {
            *self = Ritmo::nuevo();
        }
        self.n += 1;
        self.n <= RITMO
    }
}
async fn punto(clave: SecretKey, escucha: bool) -> Option<Endpoint> {
    let b = Endpoint::builder(presets::N0)
        .secret_key(clave)
        .relay_mode(RelayMode::Default)
        // Ni se publica ni se busca en ninguna guía: todo lo que hace falta va en el enlace.
        .clear_address_lookup();
    // Sin puertos propios: sólo se sale, y nadie llega a saber la dirección de los demás.
    #[cfg(not(target_arch = "wasm32"))]
    let b = b.clear_ip_transports();
    let b = if escucha { b.alpns(vec![PROTOCOLO.to_vec()]) } else { b };
    b.bind().await.ok()
}

// ---------------------------------------------------------------- quien comparte
struct Visita {
    con: Connection,
    cola: mpsc::UnboundedSender<Bytes>,
    pendiente: Arc<AtomicUsize>,
    dentro: bool,
    edita: Arc<std::sync::atomic::AtomicBool>,
}
impl Visita {
    fn manda(&self, b: Bytes) {
        if self.pendiente.fetch_add(b.len(), Ordering::Relaxed) > ATASCO {
            cierra(&self.con, Motivo::Corte);
        }
        let _ = self.cola.send(b);
    }
}
fn pesado(con: &Connection, b: Bytes) {
    let con = con.clone();
    task::spawn(async move {
        if let Ok(mut tx) = con.open_uni().await
            && tx.write_all(&b).await.is_ok()
        {
            let _ = tx.finish();
            // Si se soltara el canal antes de tiempo, lo que falta no llegaría.
            let _ = tx.stopped().await;
        }
    });
}
type Gente = Arc<Mutex<HashMap<u32, Visita>>>;

async fn comparte(sale: &Sale, mut orden: mpsc::UnboundedReceiver<Orden>) -> Result<(), Motivo> {
    let ep = punto(SecretKey::generate(), true).await.ok_or(Motivo::Red)?;
    time::timeout(ESPERA, ep.online()).await.map_err(|_| Motivo::Red)?;
    let repetidor = ep.addr().relay_urls().next().cloned().ok_or(Motivo::Red)?;
    let (ver, editar) = (secreto(), secreto());
    sale.di(Suceso::Lista { ver: Enlace::escribe(ep.id(), &ver, &repetidor), editar: Enlace::escribe(ep.id(), &editar, &repetidor) });
    let gente: Gente = Arc::default();
    let cuenta = Arc::new(AtomicU32::new(0));
    let llaman = Arc::new(AtomicUsize::new(0));
    loop {
        tokio::select! {
            o = orden.recv() => {
                let Some(o) = o else { break };
                atiende(o, &gente).await;
            }
            i = ep.accept() => {
                let Some(i) = i else { return Err(Motivo::Red) };
                if llaman.load(Ordering::Relaxed) >= LLAMAN {
                    i.refuse();
                    continue;
                }
                llaman.fetch_add(1, Ordering::Relaxed);
                let (gente, sale, cuenta, llaman) = (gente.clone(), sale.clone(), cuenta.clone(), llaman.clone());
                task::spawn(async move {
                    let c = time::timeout(ESPERA, async {
                        let con = i.await.ok()?;
                        let (tx, mut rx) = con.accept_bi().await.ok()?;
                        let b = recibe(&mut rx, TOPE_SALUDO).await?;
                        Some((con, tx, rx, b))
                    }).await.ok().flatten();
                    llaman.fetch_sub(1, Ordering::Relaxed);
                    let Some((con, tx, rx, b)) = c else { return };
                    let suyo: Option<Secreto> = b.get(..16).and_then(|x| x.try_into().ok());
                    let (v, e) = suyo.map_or((false, false), |s| (iguales(&s, &ver), iguales(&s, &editar)));
                    if !v && !e {
                        return cierra(&con, Motivo::Enlace);
                    }
                    let nombre = corto(&String::from_utf8_lossy(&b[16..]));
                    let quien = cuenta.fetch_add(1, Ordering::Relaxed) + 1;
                    atiende_visita(quien, nombre, e, con, tx, rx, gente, sale).await;
                });
            }
        }
    }
    for v in gente.lock().await.values() {
        cierra(&v.con, Motivo::Cerrada);
    }
    let _ = time::timeout(Duration::from_secs(3), ep.close()).await;
    Ok(())
}
async fn atiende(o: Orden, gente: &Gente) {
    let mut g = gente.lock().await;
    let es = |a: &A, k: u32| match a {
        A::Todos => true,
        A::Menos(x) => *x != k,
        A::Uno(x) => *x == k,
    };
    match o {
        Orden::Manda(a, b) => g.iter().filter(|(k, v)| v.dentro && es(&a, **k)).for_each(|(_, v)| v.manda(b.clone())),
        Orden::Pesado(a, b) => g.iter().filter(|(k, v)| v.dentro && es(&a, **k)).for_each(|(_, v)| pesado(&v.con, b.clone())),
        Orden::Ligero(a, b) => g.iter().filter(|(k, v)| v.dentro && es(&a, **k)).for_each(|(_, v)| {
            let _ = v.con.send_datagram(b.clone());
        }),
        Orden::Edita(q, si) => {
            if let Some(v) = g.get(&q) {
                v.edita.store(si, Ordering::Relaxed);
            }
        }
        Orden::Admite(q, true) => {
            if let Some(v) = g.get_mut(&q).filter(|v| !v.dentro) {
                v.dentro = true;
                v.manda(envuelve(&q.to_le_bytes()));
            }
        }
        Orden::Admite(q, false) => {
            if let Some(v) = g.get(&q) {
                cierra(&v.con, Motivo::Echado);
            }
        }
    }
}
#[expect(clippy::too_many_arguments)]
async fn atiende_visita(quien: u32, nombre: String, edita: bool, con: Connection, mut tx: SendStream, mut rx: RecvStream, gente: Gente, sale: Sale) {
    let (cola, mut pend) = mpsc::unbounded_channel::<Bytes>();
    let (pendiente, puede) = (Arc::new(AtomicUsize::new(0)), Arc::new(std::sync::atomic::AtomicBool::new(edita)));
    {
        let mut g = gente.lock().await;
        if g.len() >= GENTE {
            return cierra(&con, Motivo::Llena);
        }
        g.insert(quien, Visita { con: con.clone(), cola, pendiente: pendiente.clone(), dentro: false, edita: puede.clone() });
    }
    sale.di(Suceso::Llama { quien, nombre, edita });
    let escribe = async {
        while let Some(b) = pend.recv().await {
            if tx.write_all(&b).await.is_err() {
                break;
            }
            pendiente.fetch_sub(b.len(), Ordering::Relaxed);
        }
    };
    let ritmo = std::sync::Mutex::new(Ritmo::nuevo());
    let cabe = || ritmo.lock().is_ok_and(|mut r| r.cabe());
    let dentro = async || gente.lock().await.get(&quien).is_some_and(|v| v.dentro);
    let lee = async {
        loop {
            let Some(bytes) = recibe(&mut rx, if puede.load(Ordering::Relaxed) { TOPE } else { TOPE_MIRA }).await else { break };
            // Antes de que le abran no tiene nada que decir.
            if !dentro().await || !cabe() || !sale.di(Suceso::Dice { quien, bytes }) {
                break;
            }
        }
    };
    let ligeros = async {
        while let Ok(b) = con.read_datagram().await {
            if b.len() <= TOPE_MIRA && dentro().await && !(cabe() && sale.di(Suceso::Dice { quien, bytes: b.to_vec() })) {
                break;
            }
        }
    };
    let pesados = async {
        while let Ok(mut rx) = con.accept_uni().await {
            if !dentro().await || !puede.load(Ordering::Relaxed) {
                break;
            }
            let Some(bytes) = recibe(&mut rx, TOPE).await else { break };
            if !sale.di(Suceso::Dice { quien, bytes }) {
                break;
            }
        }
    };
    tokio::select! {
        () = escribe => {}
        () = lee => {}
        () = pesados => {}
        () = ligeros => {}
        _ = con.closed() => {}
    }
    cierra(&con, Motivo::Corte);
    gente.lock().await.remove(&quien);
    sale.di(Suceso::Sale { quien });
}

// ---------------------------------------------------------------- quien entra
async fn visita(sale: &Sale, mut orden: mpsc::UnboundedReceiver<Orden>, e: Enlace, nombre: String) -> Motivo {
    let Some(ep) = punto(SecretKey::generate(), false).await else { return Motivo::Red };
    let m = conversa(sale, &mut orden, &ep, e, nombre).await;
    let _ = time::timeout(Duration::from_secs(3), ep.close()).await;
    m
}
async fn conversa(sale: &Sale, orden: &mut mpsc::UnboundedReceiver<Orden>, ep: &Endpoint, e: Enlace, nombre: String) -> Motivo {
    if time::timeout(ESPERA, ep.online()).await.is_err() {
        return Motivo::Red;
    }
    let donde = EndpointAddr::new(e.id).with_relay_url(e.repetidor);
    let Ok(Ok(con)) = time::timeout(ESPERA, ep.connect(donde, PROTOCOLO)).await else { return Motivo::Enlace };
    let Ok((mut tx, mut rx)) = con.open_bi().await else { return Motivo::de(&con, Motivo::Corte) };
    let mut saludo = e.secreto.to_vec();
    saludo.extend(nombre.as_bytes());
    if tx.write_all(&envuelve(&saludo)).await.is_err() {
        return Motivo::de(&con, Motivo::Corte);
    }
    sale.di(Suceso::Espera);
    // Se espera a que abran lo que haga falta, salvo que se renuncie.
    let abren = tokio::select! {
        b = recibe(&mut rx, 64) => b,
        () = async { while orden.recv().await.is_some() {} } => None,
    };
    let Some(yo) = abren.and_then(|b| b.try_into().ok()).map(u32::from_le_bytes) else {
        let m = Motivo::de(&con, Motivo::Corte);
        cierra(&con, Motivo::Cerrada);
        return m;
    };
    sale.di(Suceso::Dentro { yo });
    let escribe = async {
        while let Some(o) = orden.recv().await {
            match o {
                Orden::Manda(_, b) if tx.write_all(&b).await.is_err() => return Motivo::Corte,
                Orden::Ligero(_, b) => {
                    let _ = con.send_datagram(b);
                }
                Orden::Pesado(_, b) => pesado(&con, b),
                _ => {}
            }
        }
        // Se ha soltado la sesión: que lo último llegue antes de colgar.
        let _ = tx.finish();
        let _ = time::timeout(Duration::from_secs(2), tx.stopped()).await;
        Motivo::Cerrada
    };
    let lee = async {
        while let Some(bytes) = recibe(&mut rx, TOPE).await {
            if !sale.di(Suceso::Dice { quien: 0, bytes }) {
                break;
            }
        }
        Motivo::Corte
    };
    let ligeros = async {
        while let Ok(b) = con.read_datagram().await {
            sale.di(Suceso::Dice { quien: 0, bytes: b.to_vec() });
        }
        Motivo::Corte
    };
    let pesados = async {
        while let Ok(mut rx) = con.accept_uni().await {
            let Some(bytes) = recibe(&mut rx, TOPE).await else { break };
            sale.di(Suceso::Dice { quien: 0, bytes });
        }
        Motivo::Corte
    };
    let m = tokio::select! {
        m = escribe => m,
        m = lee => m,
        m = pesados => m,
        m = ligeros => m,
    };
    let m = Motivo::de(&con, m);
    cierra(&con, Motivo::Cerrada);
    m
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn un_enlace_se_lee_y_uno_malo_no() {
        let k = SecretKey::generate().public();
        let s = secreto();
        let r: RelayUrl = "https://euc1-1.relay.n0.iroh.link.".parse().unwrap();
        let t = format!("https://lorgioo.github.io/Tiza/#{}", Enlace::escribe(k, &s, &r));
        let e = Enlace::lee(&t).unwrap();
        assert!(e.id == k && e.secreto == s && e.repetidor == r);
        let otro: RelayUrl = "https://malo.example.com".parse().unwrap();
        assert!(Enlace::lee(&Enlace::escribe(k, &s, &otro)).is_none());
        let otro: RelayUrl = "https://x.relay.n0.iroh.link.malo.com".parse().unwrap();
        assert!(Enlace::lee(&Enlace::escribe(k, &s, &otro)).is_none());
        assert!(Enlace::lee("hola").is_none() && Enlace::lee("").is_none() && Enlace::lee(&t[..t.len() - 40]).is_none());
        assert_ne!(secreto(), secreto());
    }
}
