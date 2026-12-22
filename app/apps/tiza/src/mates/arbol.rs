//! El árbol de una fórmula: filas de nodos, y nodos con huecos que son a su vez filas.
//!
//! Los huecos de cada pieza van en el orden en que se recorren con el cursor y sólo existen los
//! que se ven: una raíz cuadrada tiene uno y una raíz enésima, dos (índice y radicando).

pub(crate) type Fila = Vec<Nodo>;

/// Papel de un signo. Decide el aire que lleva a los lados.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Clase {
    Letra,
    Cifra,
    Texto,
    Funcion,
    Unidad,
    Operador,
    Relacion,
    Flecha,
    Puntuacion,
    Puntos,
    Abre,
    Cierra,
}
/// Dibujo de las letras.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Trazado {
    Recta,
    Cursiva,
    Negrita,
    Caligrafica,
    Gotica,
    Doble,
    Palo,
    Maquina,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Quebrado {
    Normal,
    /// En cuerpo pequeño, para no abrir el renglón.
    Chico,
    Inclinado,
    /// Coeficiente binomial: sin raya y entre paréntesis.
    Binomio,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Limites {
    Encima,
    Lado,
    Sin,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tapa {
    LlaveArriba,
    LlaveAbajo,
    RayaArriba,
    RayaAbajo,
    Flecha,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tachadura {
    Sube,
    Baja,
    Aspa,
    Raya,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Tabla {
    pub filas: usize,
    pub cols: usize,
    pub abre: Option<char>,
    pub cierra: Option<char>,
    /// Con todas las líneas dibujadas.
    pub rejilla: bool,
    /// Celdas pegadas a la izquierda en lugar de centradas.
    pub izquierda: bool,
}
#[derive(Clone, PartialEq, Debug)]
pub(crate) enum Pieza {
    Signo { texto: String, clase: Clase, trazado: Trazado },
    /// Numerador y denominador.
    Fraccion(Quebrado),
    /// Índice (si lo hay) y radicando.
    Raiz { indice: bool },
    /// Superíndice y subíndice de lo que va antes; `delante`, de lo que va después.
    Indices { arriba: bool, abajo: bool, delante: bool },
    /// Delimitadores que crecen con su contenido.
    Cerco(Option<char>, Option<char>),
    /// Sumatorio, integral… Límite inferior, superior (si los hay) y cuerpo.
    Grande(char, Limites),
    Acento(char),
    /// Cuerpo y, en las llaves, su nota.
    Tapa(Tapa),
    /// Flecha con texto encima y debajo.
    Flecha(char),
    /// Celdas por filas.
    Tabla(Tabla),
    /// Espacio en dieciochoavos de eme.
    Aire(i32),
    Recuadro,
    /// Ocupa sitio, pero no se ve.
    Invisible,
    Tachado(Tachadura),
}
impl Pieza {
    /// Cuántos huecos tiene.
    pub fn huecos(&self) -> usize {
        match self {
            Pieza::Signo { .. } | Pieza::Aire(_) => 0,
            Pieza::Fraccion(_) | Pieza::Flecha(_) => 2,
            Pieza::Raiz { indice } => 1 + usize::from(*indice),
            Pieza::Indices { arriba, abajo, .. } => usize::from(*arriba) + usize::from(*abajo),
            Pieza::Grande(_, l) => if *l == Limites::Sin { 1 } else { 3 },
            Pieza::Tapa(t) => if matches!(t, Tapa::LlaveArriba | Tapa::LlaveAbajo) { 2 } else { 1 },
            Pieza::Tabla(t) => t.filas * t.cols,
            Pieza::Cerco(..) | Pieza::Acento(_) | Pieza::Recuadro | Pieza::Invisible | Pieza::Tachado(_) => 1,
        }
    }
    /// Hueco que hace de cuerpo: ahí va lo que se envuelve.
    pub fn cuerpo(&self) -> Option<usize> {
        match self {
            Pieza::Signo { .. } | Pieza::Aire(_) | Pieza::Indices { .. } | Pieza::Flecha(_) => None,
            Pieza::Raiz { .. } | Pieza::Grande(..) => Some(self.huecos() - 1),
            _ => Some(0),
        }
    }
    /// Hueco vecino hacia arriba o hacia abajo.
    pub fn vecino(&self, hueco: usize, sube: bool) -> Option<usize> {
        // Huecos de arriba abajo; el del centro lleva a los dos.
        let columna: &[usize] = match self {
            Pieza::Fraccion(_) | Pieza::Raiz { indice: true } | Pieza::Flecha(_) | Pieza::Tapa(Tapa::LlaveAbajo) | Pieza::Indices { arriba: true, abajo: true, .. } => &[0, 1],
            Pieza::Tapa(Tapa::LlaveArriba) => &[1, 0],
            Pieza::Grande(_, Limites::Encima | Limites::Lado) => match (hueco, sube) {
                (2 | 0, true) => return Some(1),
                (2 | 1, false) => return Some(0),
                _ => return None,
            },
            Pieza::Tabla(t) => {
                let v = if sube { hueco.checked_sub(t.cols)? } else { hueco + t.cols };
                return (v < t.filas * t.cols).then_some(v);
            }
            _ => return None,
        };
        let i = columna.iter().position(|c| *c == hueco)?;
        let j = if sube { i.checked_sub(1)? } else { i + 1 };
        columna.get(j).copied()
    }
}
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Nodo {
    pub pieza: Pieza,
    pub huecos: Vec<Fila>,
}
impl Nodo {
    /// La pieza con todos sus huecos vacíos.
    pub fn new(pieza: Pieza) -> Nodo {
        let n = pieza.huecos();
        Nodo { pieza, huecos: vec![vec![]; n] }
    }
    /// La pieza con sus huecos llenos en orden. Los que falten quedan vacíos y sobra lo que sobre.
    pub fn con(pieza: Pieza, mut huecos: Vec<Fila>) -> Nodo {
        huecos.resize(pieza.huecos(), vec![]);
        Nodo { pieza, huecos }
    }
    pub fn signo(texto: impl Into<String>, clase: Clase, trazado: Trazado) -> Nodo {
        Nodo::new(Pieza::Signo { texto: texto.into(), clase, trazado })
    }
    /// Un carácter con la clase y el dibujo que le corresponden: las variables, en cursiva.
    pub fn de(c: char) -> Nodo {
        let clase = clase_de(c);
        let cursiva = clase == Clase::Letra && c.is_alphabetic() && !('Α'..='Ω').contains(&c) && !('\u{2100}'..='\u{214F}').contains(&c);
        Nodo::signo(c, clase, if cursiva { Trazado::Cursiva } else { Trazado::Recta })
    }
    pub fn cerco(abre: char, cierra: char) -> Nodo {
        Nodo::new(Pieza::Cerco(Some(abre), Some(cierra)))
    }
    /// Texto y clase, si es un signo.
    pub fn como_signo(&self) -> Option<(&str, Clase, Trazado)> {
        match &self.pieza {
            Pieza::Signo { texto, clase, trazado } => Some((texto, *clase, *trazado)),
            _ => None,
        }
    }
    pub fn es(&self, t: &str) -> bool {
        self.como_signo().is_some_and(|s| s.0 == t)
    }
    pub fn clase(&self) -> Option<Clase> {
        self.como_signo().map(|s| s.1)
    }
    /// Letra latina suelta escrita como variable.
    pub fn letra(&self) -> Option<char> {
        match self.como_signo() {
            Some((t, Clase::Letra, Trazado::Cursiva)) => {
                let mut c = t.chars();
                c.next().filter(|x| x.is_ascii_alphabetic() && c.next().is_none())
            }
            _ => None,
        }
    }
    pub fn vacio(&self) -> bool {
        !self.huecos.is_empty() && self.huecos.iter().all(Vec::is_empty)
    }
}
/// Clase de un carácter suelto.
pub(crate) fn clase_de(c: char) -> Clase {
    const OPERADORES: &str = "+-−±∓×÷*·∘∙∗⋆⊕⊖⊗⊘⊙∧∨∩∪⊓⊔⊎∖≀⋄⊞⊠⋉⋊⊛⨿";
    const RELACIONES: &str = "=<>:≠≤≥≪≫≈≉≡≢∼≃≅∝≺≻⪯⪰≐≜≔⊣⊢⊨∥∦≍≲≳⩽⩾≟∈∉∋∌⊂⊃⊆⊇⊄⊅⊊⊋⊏⊐⊑⊒";
    match c {
        '0'..='9' | '.' => Clase::Cifra,
        ',' | ';' => Clase::Puntuacion,
        '(' | '[' | '{' | '⟨' => Clase::Abre,
        ')' | ']' | '}' | '⟩' | '!' | '\'' | '′' => Clase::Cierra,
        '…' | '⋯' | '⋮' | '⋰' | '⋱' => Clase::Puntos,
        '←'..='⇿' | '⟰'..='⟿' => Clase::Flecha,
        c if OPERADORES.contains(c) => Clase::Operador,
        c if RELACIONES.contains(c) => Clase::Relacion,
        _ => Clase::Letra,
    }
}
/// Cambia el dibujo de todas las letras de una fila.
pub(crate) fn traza(f: &mut Fila, t: Trazado) {
    for n in f {
        if let Pieza::Signo { trazado, .. } = &mut n.pieza {
            *trazado = t;
        }
        n.huecos.iter_mut().for_each(|h| traza(h, t));
    }
}
/// Letra con el dibujo pedido, si Unicode la tiene como signo matemático.
pub(crate) fn dibujo(c: char, t: Trazado) -> char {
    // Las que Unicode ya tenía antes de los alfabetos matemáticos.
    let suelta = match (t, c) {
        (Trazado::Doble, 'C') => 'ℂ',
        (Trazado::Doble, 'H') => 'ℍ',
        (Trazado::Doble, 'N') => 'ℕ',
        (Trazado::Doble, 'P') => 'ℙ',
        (Trazado::Doble, 'Q') => 'ℚ',
        (Trazado::Doble, 'R') => 'ℝ',
        (Trazado::Doble, 'Z') => 'ℤ',
        (Trazado::Caligrafica, 'B') => 'ℬ',
        (Trazado::Caligrafica, 'E') => 'ℰ',
        (Trazado::Caligrafica, 'F') => 'ℱ',
        (Trazado::Caligrafica, 'H') => 'ℋ',
        (Trazado::Caligrafica, 'I') => 'ℐ',
        (Trazado::Caligrafica, 'L') => 'ℒ',
        (Trazado::Caligrafica, 'M') => 'ℳ',
        (Trazado::Caligrafica, 'R') => 'ℛ',
        (Trazado::Caligrafica, 'e') => 'ℯ',
        (Trazado::Caligrafica, 'g') => 'ℊ',
        (Trazado::Caligrafica, 'o') => 'ℴ',
        (Trazado::Gotica, 'C') => 'ℭ',
        (Trazado::Gotica, 'H') => 'ℌ',
        (Trazado::Gotica, 'I') => 'ℑ',
        (Trazado::Gotica, 'R') => 'ℜ',
        (Trazado::Gotica, 'Z') => 'ℨ',
        _ => '\0',
    };
    if suelta != '\0' {
        return suelta;
    }
    let (letras, cifras) = match t {
        Trazado::Doble => (0x1D538, Some(0x1D7D8)),
        Trazado::Caligrafica => (0x1D49C, None),
        Trazado::Gotica => (0x1D504, None),
        _ => return c,
    };
    let pos = |a: char| u32::from(c) - u32::from(a);
    let k = match c {
        'A'..='Z' => Some(letras + pos('A')),
        'a'..='z' => Some(letras + 26 + pos('a')),
        '0'..='9' => cifras.map(|k| k + pos('0')),
        _ => None,
    };
    k.and_then(char::from_u32).unwrap_or(c)
}
