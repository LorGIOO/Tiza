//! El cursor dentro de una fórmula y los cambios que hace: moverse, insertar, envolver y borrar.
use super::arbol::{Clase, Fila, Nodo, Pieza, Tabla};

/// Un paso hacia dentro del árbol: nodo de la fila y hueco de ese nodo.
pub(crate) type Paso = (usize, usize);

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Cursor {
    pub camino: Vec<Paso>,
    /// Entre qué nodos de la fila está: 0 es delante de todos.
    pub pos: usize,
    /// El otro extremo de la selección.
    pub ancla: Option<usize>,
}
/// Qué se mete dentro de una pieza nueva.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Toma {
    Nada,
    Seleccion,
    /// La selección o, si no la hay, lo que se acaba de escribir.
    Operando,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Celdas {
    MasFila,
    MasColumna,
    MenosFila,
    MenosColumna,
}
pub(crate) fn fila<'a>(raiz: &'a Fila, camino: &[Paso]) -> Option<&'a Fila> {
    camino.iter().try_fold(raiz, |f, (i, h)| f.get(*i)?.huecos.get(*h))
}
pub(crate) fn fila_mut<'a>(raiz: &'a mut Fila, camino: &[Paso]) -> Option<&'a mut Fila> {
    camino.iter().try_fold(raiz, |f, (i, h)| f.get_mut(*i)?.huecos.get_mut(*h))
}
fn largo(raiz: &Fila, camino: &[Paso]) -> usize {
    fila(raiz, camino).map_or(0, Vec::len)
}

impl Cursor {
    pub fn al_final(raiz: &Fila) -> Cursor {
        Cursor { pos: raiz.len(), ..Cursor::default() }
    }
    pub fn seleccion(&self) -> Option<(usize, usize)> {
        self.ancla.filter(|a| *a != self.pos).map(|a| (a.min(self.pos), a.max(self.pos)))
    }
    /// Lo devuelve a un sitio que exista.
    pub fn ajusta(&mut self, raiz: &Fila) {
        while fila(raiz, &self.camino).is_none() {
            self.pos = self.camino.pop().map_or(0, |p| p.0);
            self.ancla = None;
        }
        let n = largo(raiz, &self.camino);
        self.pos = self.pos.min(n);
        self.ancla = self.ancla.map(|a| a.min(n));
    }
    fn entra(&mut self, nodo: usize, hueco: usize, pos: usize) {
        self.camino.push((nodo, hueco));
        self.pos = pos;
    }
    /// Nodo que contiene el hueco donde está el cursor.
    fn padre<'a>(&self, raiz: &'a Fila) -> Option<&'a Nodo> {
        let ((i, _), antes) = self.camino.split_last()?;
        fila(raiz, antes)?.get(*i)
    }
    /// Pasa a otro hueco de la misma pieza o, si no hay más, sale por ese lado.
    fn otro_hueco(&mut self, raiz: &Fila, adelante: bool, al_final: bool) {
        let huecos = self.padre(raiz).map_or(0, |n| n.huecos.len());
        let Some((i, h)) = self.camino.pop() else { return };
        let nuevo = if adelante { Some(h + 1).filter(|h| *h < huecos) } else { h.checked_sub(1) };
        match nuevo {
            Some(h) => {
                self.entra(i, h, 0);
                self.pos = if al_final { largo(raiz, &self.camino) } else { 0 };
            }
            None => self.pos = i + usize::from(adelante),
        }
    }
    pub fn derecha(&mut self, raiz: &Fila) {
        match fila(raiz, &self.camino).and_then(|f| f.get(self.pos)) {
            Some(n) if n.huecos.is_empty() => self.pos += 1,
            Some(_) => self.entra(self.pos, 0, 0),
            None => self.otro_hueco(raiz, true, false),
        }
    }
    pub fn izquierda(&mut self, raiz: &Fila) {
        let Some(antes) = self.pos.checked_sub(1) else { return self.otro_hueco(raiz, false, true) };
        match fila(raiz, &self.camino).and_then(|f| f.get(antes)).map(|n| n.huecos.as_slice()) {
            Some([.., ultimo]) => {
                let h = fila(raiz, &self.camino).and_then(|f| f.get(antes)).map_or(0, |n| n.huecos.len() - 1);
                self.entra(antes, h, ultimo.len());
            }
            _ => self.pos = antes,
        }
    }
    /// Tabulador: el hueco siguiente (o el anterior) de la pieza.
    pub fn tabula(&mut self, raiz: &Fila, adelante: bool) {
        self.otro_hueco(raiz, adelante, false);
    }
    /// Al hueco de arriba o de abajo, el más cercano que haya hacia fuera.
    pub fn vertical(&mut self, raiz: &Fila, sube: bool) {
        for k in (0..self.camino.len()).rev() {
            let (i, h) = self.camino[k];
            let Some(v) = fila(raiz, &self.camino[..k]).and_then(|f| f.get(i)).and_then(|n| n.pieza.vecino(h, sube)) else { continue };
            self.camino.truncate(k);
            self.entra(i, v, self.pos);
            self.pos = self.pos.min(largo(raiz, &self.camino));
            return;
        }
    }
    pub fn fin(&mut self, raiz: &Fila) {
        self.pos = largo(raiz, &self.camino);
    }
    /// La pieza más interior de las que rodean al cursor que cumple `que`: su fila y su sitio.
    pub fn dentro_de(&self, raiz: &Fila, que: impl Fn(&Nodo) -> bool) -> Option<(Vec<Paso>, usize)> {
        (0..self.camino.len()).rev().find_map(|k| {
            let antes = &self.camino[..k];
            let i = self.camino[k].0;
            fila(raiz, antes)?.get(i).filter(|n| que(n)).map(|_| (antes.to_vec(), i))
        })
    }
    /// Tabla donde está el cursor, con el camino hasta ella y la celda.
    pub fn tabla(&self, raiz: &Fila) -> Option<(Vec<Paso>, Tabla, Paso)> {
        let (c, i) = self.dentro_de(raiz, |n| matches!(n.pieza, Pieza::Tabla(_)))?;
        let Pieza::Tabla(t) = fila(raiz, &c)?.get(i)?.pieza else { return None };
        let celda = self.camino.get(c.len())?.1;
        Some((c, t, (i, celda)))
    }

    // ------------------------------------------------------------ cambios
    pub fn borra_seleccion(&mut self, raiz: &mut Fila) -> Fila {
        let sel = self.seleccion();
        self.ancla = None;
        let (Some((a, b)), Some(f)) = (sel, fila_mut(raiz, &self.camino)) else { return vec![] };
        self.pos = a.min(f.len());
        f.drain(self.pos..b.min(f.len())).collect()
    }
    /// Pone nodos en el cursor, en lugar de lo seleccionado.
    pub fn pon(&mut self, raiz: &mut Fila, nodos: Fila) {
        self.borra_seleccion(raiz);
        if let Some(f) = fila_mut(raiz, &self.camino) {
            let (p, n) = (self.pos.min(f.len()), nodos.len());
            f.splice(p..p, nodos);
            self.pos = p + n;
        }
    }
    /// Pone una pieza con huecos alrededor de lo que diga `toma` y deja el cursor en el primer
    /// hueco que quede por rellenar.
    pub fn envuelve(&mut self, raiz: &mut Fila, mut n: Nodo, toma: Toma) {
        if toma == Toma::Operando && self.seleccion().is_none() {
            self.ancla = fila(raiz, &self.camino).map(|f| operando(&f[..self.pos.min(f.len())]));
        }
        let dentro = if toma == Toma::Nada {
            self.ancla = None;
            vec![]
        } else {
            self.borra_seleccion(raiz)
        };
        if let Some(h) = n.pieza.cuerpo().and_then(|c| n.huecos.get_mut(c)) {
            h.extend(dentro);
        }
        let h = n.huecos.iter().position(Vec::is_empty).or(n.pieza.cuerpo());
        self.pon(raiz, vec![n]);
        if let Some(h) = h {
            self.entra(self.pos - 1, h, 0);
        }
    }
    pub fn borra_atras(&mut self, raiz: &mut Fila) {
        if self.seleccion().is_some() {
            self.borra_seleccion(raiz);
            return;
        }
        self.ancla = None;
        if let Some(antes) = self.pos.checked_sub(1) {
            let Some(f) = fila_mut(raiz, &self.camino) else { return };
            // Una pieza con algo dentro no se borra de golpe: primero se entra en ella.
            if f.get(antes).is_some_and(|n| n.huecos.is_empty() || n.vacio()) {
                f.remove(antes);
                self.pos = antes;
            } else {
                self.izquierda(raiz);
            }
            return;
        }
        let Some((i, _)) = self.camino.last().copied() else { return };
        let envoltorio = self.padre(raiz).is_some_and(|n| n.huecos.len() == 1 && !matches!(n.pieza, Pieza::Indices { .. } | Pieza::Raiz { .. }));
        if !envoltorio && !self.padre(raiz).is_some_and(Nodo::vacio) {
            return self.otro_hueco(raiz, false, true);
        }
        // Al principio de un paréntesis o de un acento se quita y se deja lo de dentro.
        self.camino.pop();
        self.pos = i;
        if let Some(f) = fila_mut(raiz, &self.camino) {
            let dentro = f.remove(i).huecos.into_iter().next().unwrap_or_default();
            f.splice(i..i, dentro);
        }
    }
    pub fn borra_delante(&mut self, raiz: &mut Fila) {
        if self.seleccion().is_some() {
            self.borra_seleccion(raiz);
            return;
        }
        self.ancla = None;
        let Some(f) = fila_mut(raiz, &self.camino) else { return };
        match f.get(self.pos) {
            Some(n) if n.huecos.is_empty() || n.vacio() => {
                f.remove(self.pos);
            }
            Some(_) => self.entra(self.pos, 0, 0),
            None => {}
        }
    }
    /// Añade o quita filas y columnas de la tabla donde está el cursor.
    pub fn celdas(&mut self, raiz: &mut Fila, que: Celdas) -> bool {
        let Some((camino, t, (i, celda))) = self.tabla(raiz) else { return false };
        let (mut f, mut c) = (celda / t.cols.max(1), celda % t.cols.max(1));
        let Some(n) = fila_mut(raiz, &camino).and_then(|r| r.get_mut(i)) else { return false };
        let mut v: Vec<Vec<Fila>> = n.huecos.chunks(t.cols.max(1)).map(<[Fila]>::to_vec).collect();
        match que {
            Celdas::MasFila => {
                f += 1;
                v.insert(f.min(v.len()), vec![vec![]; t.cols]);
            }
            Celdas::MasColumna => {
                c += 1;
                v.iter_mut().for_each(|r| r.insert(c.min(r.len()), vec![]));
            }
            Celdas::MenosFila if v.len() > 1 => {
                v.remove(f);
                f = f.min(v.len() - 1);
            }
            Celdas::MenosColumna if t.cols > 1 => {
                v.iter_mut().for_each(|r| {
                    r.remove(c);
                });
                c = c.min(t.cols - 2);
            }
            _ => return false,
        }
        let (filas, cols) = (v.len(), v.first().map_or(1, Vec::len));
        n.pieza = Pieza::Tabla(Tabla { filas, cols, ..t });
        n.huecos = v.into_iter().flatten().collect();
        *self = Cursor { camino, pos: 0, ancla: None };
        self.entra(i, f * cols + c, 0);
        true
    }
}
/// Dónde empieza lo último que se ha escrito: un número, una palabra, un paréntesis con su
/// función… con sus índices.
fn operando(f: &[Nodo]) -> usize {
    let palabra = |n: &Nodo| matches!(n.clase(), Some(Clase::Letra | Clase::Cifra | Clase::Unidad));
    let indices = |mut i: usize| {
        while i > 0 && matches!(f[i - 1].pieza, Pieza::Indices { delante: false, .. }) {
            i -= 1;
        }
        i
    };
    // Primas y factoriales: `f'`, `n!`.
    let mut i = f.len();
    while i > 0 && (f[i - 1].es("′") || f[i - 1].es("!")) {
        i -= 1;
    }
    let sin_indices = i;
    let mut i = indices(i);
    // Unos índices que no cuelgan de nada van solos.
    let suelto = if i < sin_indices { i } else { f.len() };
    let Some(n) = i.checked_sub(1).map(|k| &f[k]) else { return suelto };
    if palabra(n) {
        while i > 0 && palabra(&f[i - 1]) {
            i -= 1;
        }
        return i;
    }
    if n.huecos.is_empty() || matches!(n.pieza, Pieza::Indices { .. } | Pieza::Flecha(_)) {
        return suelto;
    }
    i -= 1;
    if matches!(n.pieza, Pieza::Cerco(..)) {
        // `sen²(x)` y `f'(x)`: el nombre va con el paréntesis.
        let mut k = i;
        while k > 0 && f[k - 1].es("′") {
            k -= 1;
        }
        k = indices(k);
        match k.checked_sub(1).and_then(|k| f[k].clase()) {
            Some(Clase::Funcion) => i = k - 1,
            Some(Clase::Letra) => {
                i = k;
                while i > 0 && palabra(&f[i - 1]) {
                    i -= 1;
                }
            }
            _ => {}
        }
    }
    i
}
