//! Evaluación numérica compleja, cuadratura, raíces y mínimos.
use crate::expr::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct C {
    pub re: f64,
    pub im: f64,
}
impl C {
    pub const fn new(re: f64, im: f64) -> C {
        C { re, im }
    }
    pub const fn r(re: f64) -> C {
        C { re, im: 0.0 }
    }
    pub fn abs(self) -> f64 {
        self.re.hypot(self.im)
    }
    pub fn arg(self) -> f64 {
        self.im.atan2(self.re)
    }
    pub fn real(self) -> bool {
        self.im == 0.0 || self.im.abs() <= 1e-13 * self.re.abs()
    }
    pub fn finito(self) -> bool {
        self.re.is_finite() && self.im.is_finite()
    }
    pub fn exp(self) -> C {
        let m = self.re.exp();
        if self.im == 0.0 { C::r(m) } else { C::new(m * self.im.cos(), m * self.im.sin()) }
    }
    pub fn ln(self) -> C {
        if self.im == 0.0 && self.re >= 0.0 { C::r(self.re.ln()) } else { C::new(self.abs().ln(), self.arg()) }
    }
    pub fn sqrt(self) -> C {
        if self.im == 0.0 {
            return if self.re >= 0.0 { C::r(self.re.sqrt()) } else { C::new(0.0, (-self.re).sqrt()) };
        }
        let m = self.abs();
        let a = ((m + self.re) / 2.0).max(0.0).sqrt();
        C::new(a, ((m - self.re) / 2.0).max(0.0).sqrt().copysign(self.im))
    }
    pub fn pow(self, k: C) -> C {
        if self.re == 0.0 && self.im == 0.0 {
            return if k.re > 0.0 { C::r(0.0) } else if k.re == 0.0 && k.im == 0.0 { C::r(1.0) } else { C::r(f64::NAN) };
        }
        if k.im == 0.0 {
            if self.im == 0.0 && (self.re > 0.0 || k.re.fract() == 0.0) {
                return C::r(self.re.powf(k.re));
            }
            if k.re == 0.5 {
                return self.sqrt();
            }
            if k.re.fract() == 0.0 && k.re.abs() <= 64.0 {
                let mut r = C::r(1.0);
                for _ in 0..k.re.abs() as u32 {
                    r = r * self;
                }
                return if k.re < 0.0 { C::r(1.0) / r } else { r };
            }
        }
        (self.ln() * k).exp()
    }
}
impl std::ops::Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
}
impl std::ops::Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        C::new(self.re - o.re, self.im - o.im)
    }
}
impl std::ops::Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        if self.im == 0.0 && o.im == 0.0 { C::r(self.re * o.re) } else { C::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re) }
    }
}
impl std::ops::Div for C {
    type Output = C;
    fn div(self, o: C) -> C {
        if o.im == 0.0 {
            return C::new(self.re / o.re, if self.im == 0.0 { 0.0 } else { self.im / o.re });
        }
        let d = o.re * o.re + o.im * o.im;
        C::new((self.re * o.re + self.im * o.im) / d, (self.im * o.re - self.re * o.im) / d)
    }
}

pub fn de_c(z: C) -> E {
    if !z.finito() {
        return E::Undef;
    }
    if z.real() {
        return E::Flt(z.re);
    }
    let im = mul(vec![E::Flt(z.im), E::I]);
    if z.re.abs() <= 1e-15 * z.im.abs() { im } else { add(vec![E::Flt(z.re), im]) }
}

fn lgamma(x: f64) -> f64 {
    const G: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin().abs()).ln() - lgamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = G[0];
    let t = x + 7.5;
    for (i, g) in G.iter().enumerate().skip(1) {
        a += g / (x + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}
pub fn gamma(x: f64) -> f64 {
    if x.fract() == 0.0 && x > 0.0 && x < 171.0 {
        return (2..x as u64).fold(1.0, |a, b| a * b as f64);
    }
    if x < 0.5 {
        return std::f64::consts::PI / ((std::f64::consts::PI * x).sin() * gamma(1.0 - x));
    }
    lgamma(x).exp()
}
/// Gamma incompleta regularizada P(a, x).
pub fn gamma_p(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x < a + 1.0 {
        let (mut s, mut t) = (1.0 / a, 1.0 / a);
        for k in 1..1000 {
            t *= x / (a + k as f64);
            s += t;
            if t < s * 1e-17 {
                break;
            }
        }
        s * (-x + a * x.ln() - lgamma(a)).exp()
    } else {
        let mut b = x + 1.0 - a;
        let mut c = 1e300;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..1000 {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = 1.0 / (an * d + b);
            c = b + an / c;
            let e = d * c;
            h *= e;
            if (e - 1.0).abs() < 1e-16 {
                break;
            }
        }
        1.0 - (-x + a * x.ln() - lgamma(a)).exp() * h
    }
}
/// Beta incompleta regularizada I_x(a, b).
pub fn beta_i(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    if x > (a + 1.0) / (a + b + 2.0) {
        return 1.0 - beta_i(1.0 - x, b, a);
    }
    let lb = lgamma(a) + lgamma(b) - lgamma(a + b);
    let fr = (a * x.ln() + b * (1.0 - x).ln() - lb).exp() / a;
    let (mut f, mut c, mut d) = (1.0, 1.0, 0.0);
    for i in 0..400 {
        let m = (i / 2) as f64;
        let nn = if i == 0 {
            1.0
        } else if i % 2 == 0 {
            m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m))
        } else {
            -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0))
        };
        d = 1.0 / nz(1.0 + nn * d);
        c = nz(1.0 + nn / c);
        let k = c * d;
        f *= k;
        if (1.0 - k).abs() < 1e-15 && i > 0 {
            break;
        }
    }
    fr * (f - 1.0)
}
fn nz(x: f64) -> f64 {
    if x.abs() < 1e-300 { 1e-300 } else { x }
}
pub fn erf(x: f64) -> f64 {
    if x == 0.0 { 0.0 } else { x.signum() * gamma_p(0.5, x * x) }
}

pub fn funcion(f: &str, z: C) -> Option<C> {
    let r = z.im == 0.0;
    let x = z.re;
    let i = C::new(0.0, 1.0);
    let uno = C::r(1.0);
    Some(match f {
        "sin" if r => C::r(x.sin()),
        "cos" if r => C::r(x.cos()),
        "tan" if r => C::r(x.tan()),
        "sin" => ((i * z).exp() - (C::r(0.0) - i * z).exp()) / C::new(0.0, 2.0),
        "cos" => ((i * z).exp() + (C::r(0.0) - i * z).exp()) / C::r(2.0),
        "tan" => funcion("sin", z)? / funcion("cos", z)?,
        "asin" if r && x.abs() <= 1.0 => C::r(x.asin()),
        "acos" if r && x.abs() <= 1.0 => C::r(x.acos()),
        "atan" if r => C::r(x.atan()),
        "asin" => (C::r(0.0) - i) * (i * z + (uno - z * z).sqrt()).ln(),
        "acos" => C::r(std::f64::consts::FRAC_PI_2) - funcion("asin", z)?,
        "atan" => C::new(0.0, 0.5) * ((uno - i * z).ln() - (uno + i * z).ln()),
        "sinh" if r => C::r(x.sinh()),
        "cosh" if r => C::r(x.cosh()),
        "tanh" if r => C::r(x.tanh()),
        "sinh" => (z.exp() - (C::r(0.0) - z).exp()) / C::r(2.0),
        "cosh" => (z.exp() + (C::r(0.0) - z).exp()) / C::r(2.0),
        "tanh" => funcion("sinh", z)? / funcion("cosh", z)?,
        "asinh" if r => C::r(x.asinh()),
        "acosh" if r && x >= 1.0 => C::r(x.acosh()),
        "atanh" if r && x.abs() < 1.0 => C::r(x.atanh()),
        "asinh" => (z + (z * z + uno).sqrt()).ln(),
        "acosh" => (z + (z + uno).sqrt() * (z - uno).sqrt()).ln(),
        "atanh" => C::r(0.5) * ((uno + z) / (uno - z)).ln(),
        "ln" => z.ln(),
        "abs" => C::r(z.abs()),
        "arg" => C::r(z.arg()),
        "Re" => C::r(z.re),
        "Im" => C::r(z.im),
        "conj" => C::new(z.re, -z.im),
        "sign" if r => C::r(if x > 0.0 { 1.0 } else if x < 0.0 { -1.0 } else { 0.0 }),
        "floor" if r => C::r(x.floor()),
        "ceil" if r => C::r(x.ceil()),
        "round" if r => C::r(x.round()),
        "trunc" if r => C::r(x.trunc()),
        "factorial" if r => C::r(gamma(x + 1.0)),
        "gamma" if r => C::r(gamma(x)),
        "erf" if r => C::r(erf(x)),
        "heaviside" if r => C::r(if x >= 0.0 { 1.0 } else { 0.0 }),
        _ => return None,
    })
}

/// Valor complejo con las variables dadas. Las unidades valen 1 (magnitud en el SI).
pub fn cev(e: &E, v: &dyn Fn(&str) -> Option<C>) -> Option<C> {
    Some(match e {
        E::Num(x) => C::r(qf(x)),
        E::Flt(x) => C::r(*x),
        E::Pi => C::r(std::f64::consts::PI),
        E::Eul => C::r(std::f64::consts::E),
        E::I => C::new(0.0, 1.0),
        E::Inf => C::r(f64::INFINITY),
        E::Base(_) => C::r(1.0),
        E::Sym(s) => v(s)?,
        E::Add(t) => {
            let mut r = C::r(0.0);
            for x in t {
                r = r + cev(x, v)?;
            }
            r
        }
        E::Mul(t) => {
            let mut r = C::r(1.0);
            for x in t {
                r = r * cev(x, v)?;
            }
            r
        }
        E::Pow(a, b) => {
            if **a == E::Eul {
                return Some(cev(b, v)?.exp());
            }
            cev(a, v)?.pow(cev(b, v)?)
        }
        E::Fn(f, a) => match (f.as_str(), a.len()) {
            (_, 1) => funcion(f, cev(&a[0], v)?)?,
            ("atan2", 2) => C::r(cev(&a[0], v)?.re.atan2(cev(&a[1], v)?.re)),
            ("mod", 2) => {
                let (x, y) = (cev(&a[0], v)?.re, cev(&a[1], v)?.re);
                C::r(x - y * (x / y).floor())
            }
            ("min" | "max", _) => {
                let mut r: Option<f64> = None;
                for x in a {
                    let x = cev(x, v)?.re;
                    r = Some(r.map_or(x, |y| if f == "min" { y.min(x) } else { y.max(x) }));
                }
                C::r(r?)
            }
            ("Int", 4) => {
                let E::Sym(x) = &a[1] else { return None };
                let (p, q) = (cev(&a[2], v)?.re, cev(&a[3], v)?.re);
                C::r(cuadratura(&|t| cev(&a[0], &|s| if s == x { Some(C::r(t)) } else { v(s) }).filter(|z| z.real()).map_or(f64::NAN, |z| z.re), p, q)?.0)
            }
            ("Sum" | "Prod", 4) => {
                let E::Sym(x) = &a[1] else { return None };
                let (p, q) = (cev(&a[2], v)?.re, cev(&a[3], v)?.re);
                if !(q - p).is_finite() || q - p > 2e6 {
                    return None;
                }
                let mut r = C::r(if f == "Sum" { 0.0 } else { 1.0 });
                let mut k = p;
                while k <= q + 1e-9 {
                    let t = cev(&a[0], &|s| if s == x { Some(C::r(k)) } else { v(s) })?;
                    r = if f == "Sum" { r + t } else { r * t };
                    k += 1.0;
                }
                r
            }
            _ => return None,
        },
        E::Cases(t) => {
            for (x, c) in t {
                if verdad(c, v)? {
                    return cev(x, v);
                }
            }
            return None;
        }
        E::Bool(b) => C::r(f64::from(u8::from(*b))),
        E::Rel(..) | E::And(_) | E::Or(_) | E::Not(_) => C::r(f64::from(u8::from(verdad(e, v)?))),
        _ => return None,
    })
}
pub fn verdad(e: &E, v: &dyn Fn(&str) -> Option<C>) -> Option<bool> {
    Some(match e {
        E::Bool(b) => *b,
        E::Rel(o, a, b) => {
            let (x, y) = (cev(a, v)?, cev(b, v)?);
            if matches!(o, Op::Ig | Op::Dist) {
                return Some(((x - y).abs() <= 1e-12 * x.abs().max(y.abs())) == (*o == Op::Ig));
            }
            o.cumple(x.re.partial_cmp(&y.re)?)
        }
        E::And(t) => {
            for x in t {
                if !verdad(x, v)? {
                    return Some(false);
                }
            }
            true
        }
        E::Or(t) => {
            for x in t {
                if verdad(x, v)? {
                    return Some(true);
                }
            }
            false
        }
        E::Not(a) => !verdad(a, v)?,
        e => cev(e, v)?.abs() != 0.0,
    })
}
pub fn complejo(e: &E) -> Option<C> {
    cev(e, &|_| None).filter(|z| !z.re.is_nan() && !z.im.is_nan())
}
pub fn real_si(e: &E) -> Option<f64> {
    complejo(e).filter(|z| z.real()).map(|z| z.re)
}

/// Pasa a coma flotante los números de una expresión que se va a evaluar muchas veces.
pub fn flotante(e: &E) -> E {
    match e {
        E::Num(x) => E::Flt(qf(x)),
        E::Pi => E::Flt(std::f64::consts::PI),
        E::Pow(a, b) => E::Pow(flotante(a).into(), flotante(b).into()),
        E::Mul(v) => E::Mul(v.iter().map(flotante).collect()),
        E::Add(v) => E::Add(v.iter().map(flotante).collect()),
        E::Fn(f, v) => E::Fn(f.clone(), v.iter().map(flotante).collect()),
        E::Rel(o, a, b) => E::Rel(*o, flotante(a).into(), flotante(b).into()),
        E::And(v) => E::And(v.iter().map(flotante).collect()),
        E::Or(v) => E::Or(v.iter().map(flotante).collect()),
        E::Not(a) => E::Not(flotante(a).into()),
        E::Cases(v) => E::Cases(v.iter().map(|(a, b)| (flotante(a), flotante(b))).collect()),
        e => e.clone(),
    }
}
/// Función real de una variable lista para evaluar. NaN fuera del dominio real.
pub fn real_en<'a>(e: &E, x: &'a str) -> impl Fn(f64) -> f64 + use<'a> {
    let e = flotante(e);
    move |t| cev(&e, &|s| (s == x).then_some(C::r(t))).filter(|z| z.im.abs() <= 1e-10 * (1.0 + z.re.abs())).map_or(f64::NAN, |z| z.re)
}

const XK: [f64; 8] = [
    0.991_455_371_120_812_6,
    0.949_107_912_342_758_5,
    0.864_864_423_359_769_1,
    0.741_531_185_599_394_4,
    0.586_087_235_467_691_1,
    0.405_845_151_377_397_2,
    0.207_784_955_007_898_47,
    0.0,
];
const WK: [f64; 8] = [
    0.022_935_322_010_529_224,
    0.063_092_092_629_978_55,
    0.104_790_010_322_250_18,
    0.140_653_259_715_525_92,
    0.169_004_726_639_267_9,
    0.190_350_578_064_785_4,
    0.204_432_940_075_298_9,
    0.209_482_141_084_727_82,
];
const WG: [f64; 4] = [0.129_484_966_168_869_7, 0.279_705_391_489_276_64, 0.381_830_050_505_118_93, 0.417_959_183_673_469_4];
fn gk15(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> (f64, f64) {
    let (c, h) = ((a + b) / 2.0, (b - a) / 2.0);
    let (mut k, mut g) = (0.0, 0.0);
    for i in 0..8 {
        let s = if i == 7 { f(c) } else { f(c - h * XK[i]) + f(c + h * XK[i]) };
        k += WK[i] * s;
        if i % 2 == 1 {
            g += WG[i / 2] * s;
        }
    }
    (k * h, ((k - g) * h).abs())
}
/// Gauss–Kronrod adaptativa, con cambio de variable en extremos infinitos. Devuelve valor y error.
pub fn cuadratura(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Option<(f64, f64)> {
    if a == b {
        return Some((0.0, 0.0));
    }
    if a > b {
        return cuadratura(f, b, a).map(|(v, e)| (-v, e));
    }
    if a.is_infinite() || b.is_infinite() {
        return match (a.is_infinite(), b.is_infinite()) {
            (true, true) => {
                let (p, e) = cuadratura(f, 0.0, f64::INFINITY)?;
                let (q, d) = cuadratura(f, f64::NEG_INFINITY, 0.0)?;
                Some((p + q, e + d))
            }
            (false, true) => adapta(&|t: f64| if t >= 1.0 { 0.0 } else { f(a + t / (1.0 - t)) / ((1.0 - t) * (1.0 - t)) }, 0.0, 1.0),
            _ => adapta(&|t: f64| if t >= 1.0 { 0.0 } else { f(b - t / (1.0 - t)) / ((1.0 - t) * (1.0 - t)) }, 0.0, 1.0),
        };
    }
    adapta(f, a, b)
}
fn adapta(f: &dyn Fn(f64) -> f64, a: f64, b: f64) -> Option<(f64, f64)> {
    let mut v = vec![];
    // Varios tramos de partida para no saltarse un pico estrecho.
    for i in 0..8 {
        let h = (b - a) / 8.0;
        let (p, q) = (a + h * i as f64, a + h * (i + 1) as f64);
        let (s, e) = gk15(f, p, q);
        v.push((p, q, s, e));
    }
    for _ in 0..1200 {
        let s: f64 = v.iter().map(|x| x.2).sum();
        let e: f64 = v.iter().map(|x| x.3).sum();
        if !s.is_finite() {
            return None;
        }
        if e <= 1e-12 * s.abs().max(1e-300) || e < 1e-15 {
            return Some((s, e));
        }
        let i = (0..v.len()).max_by(|&i, &j| v[i].3.total_cmp(&v[j].3))?;
        let (p, q, ..) = v.swap_remove(i);
        let m = (p + q) / 2.0;
        if m <= p || m >= q {
            let (s, e) = (v.iter().map(|x| x.2).sum::<f64>(), v.iter().map(|x| x.3).sum::<f64>());
            return (e < 1e-6 * (1.0 + s.abs())).then_some((s, e));
        }
        for (p, q) in [(p, m), (m, q)] {
            let (s, e) = gk15(f, p, q);
            v.push((p, q, s, e));
        }
    }
    let (s, e) = (v.iter().map(|x| x.2).sum::<f64>(), v.iter().map(|x| x.3).sum::<f64>());
    // Sin convergencia suficiente se avisa: la integral puede ser divergente.
    (e <= 1e-6 * s.abs().max(1e-9)).then_some((s, e))
}

/// Raíz por bisección e interpolación (Brent) en un intervalo con cambio de signo.
pub fn brent(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> Option<f64> {
    let (mut fa, mut fb) = (f(a), f(b));
    if fa == 0.0 {
        return Some(a);
    }
    if fb == 0.0 {
        return Some(b);
    }
    if !(fa * fb < 0.0) {
        return None;
    }
    let (mut c, mut fc) = (a, fa);
    let mut d = b - a;
    let mut e = d;
    for _ in 0..300 {
        if fb * fc > 0.0 {
            c = a;
            fc = fa;
            d = b - a;
            e = d;
        }
        if fc.abs() < fb.abs() {
            a = b;
            b = c;
            c = a;
            fa = fb;
            fb = fc;
            fc = fa;
        }
        let tol = 2.0 * f64::EPSILON * b.abs() + 1e-300;
        let m = (c - b) / 2.0;
        if m.abs() <= tol || fb == 0.0 {
            return Some(b);
        }
        if e.abs() >= tol && fa.abs() > fb.abs() {
            let s = fb / fa;
            let (mut p, mut q) = if a == c {
                (2.0 * m * s, 1.0 - s)
            } else {
                let (u, r) = (fa / fc, fb / fc);
                (s * (2.0 * m * u * (u - r) - (b - a) * (r - 1.0)), (u - 1.0) * (r - 1.0) * (s - 1.0))
            };
            if p > 0.0 {
                q = -q
            } else {
                p = -p
            }
            if 2.0 * p < (3.0 * m * q - (tol * q).abs()).min((e * q).abs()) {
                e = d;
                d = p / q;
            } else {
                d = m;
                e = m;
            }
        } else {
            d = m;
            e = m;
        }
        a = b;
        fa = fb;
        b += if d.abs() > tol { d } else { tol.copysign(m) };
        fb = f(b);
        if fb.is_nan() {
            return None;
        }
    }
    Some(b)
}
/// Todas las raíces reales que se detectan en un intervalo, con las de tangencia.
pub fn raices(f: &dyn Fn(f64) -> f64, a: f64, b: f64, partes: usize) -> Vec<f64> {
    let mut r: Vec<f64> = vec![];
    let h = (b - a) / partes as f64;
    let x: Vec<f64> = (0..=partes).map(|i| a + h * i as f64).collect();
    let v: Vec<f64> = x.iter().map(|t| f(*t)).collect();
    let mut mete = |t: f64| {
        let e = 1e-7 * (1.0 + t.abs());
        if !r.iter().any(|u| (u - t).abs() < e) {
            r.push(t);
        }
    };
    let escala = |i: usize| v[i.saturating_sub(1)].abs().max(v[(i + 1).min(partes)].abs()).max(1e-300);
    for i in 0..=partes {
        if v[i] == 0.0 {
            mete(x[i]);
            continue;
        }
        if i < partes && v[i] * v[i + 1] < 0.0 {
            if let Some(t) = brent(f, x[i], x[i + 1]) {
                // Un polo también cambia de signo: se descarta.
                if f(t).abs() < 1e-6 * escala(i).max(1.0) {
                    mete(t);
                }
            }
        } else if i > 0 && i < partes && v[i].abs() < v[i - 1].abs() && v[i].abs() < v[i + 1].abs() && v[i - 1] * v[i + 1] > 0.0 {
            let (t, m) = aureo(&|t| f(t).abs(), x[i - 1], x[i + 1]);
            if m < 1e-12 * escala(i).max(1.0) {
                // Un cero doble sólo se conoce a la mitad de cifras; se pule si es entero.
                let e = t.round();
                mete(if (e - t).abs() < 1e-6 && f(e).abs() <= m { e } else { t });
            }
        }
    }
    r.sort_by(f64::total_cmp);
    r
}
/// Mínimo unimodal por sección áurea.
pub fn aureo(f: &dyn Fn(f64) -> f64, mut a: f64, mut b: f64) -> (f64, f64) {
    let k = (5f64.sqrt() - 1.0) / 2.0;
    let (mut c, mut d) = (b - k * (b - a), a + k * (b - a));
    let (mut fc, mut fd) = (f(c), f(d));
    for _ in 0..200 {
        if (b - a).abs() < 1e-15 * (1.0 + a.abs()) {
            break;
        }
        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = b - k * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + k * (b - a);
            fd = f(d);
        }
    }
    let x = (a + b) / 2.0;
    (x, f(x))
}
/// Nelder–Mead con reinicios.
pub fn nelder(f: &dyn Fn(&[f64]) -> f64, x0: &[f64], paso: f64) -> (Vec<f64>, f64) {
    let n = x0.len();
    let g = |x: &[f64]| {
        let v = f(x);
        if v.is_nan() { f64::INFINITY } else { v }
    };
    let (mut mejor, mut fm) = (x0.to_vec(), g(x0));
    let mut h = paso;
    for _ in 0..6 {
        let mut s: Vec<(Vec<f64>, f64)> = vec![(mejor.clone(), fm)];
        for i in 0..n {
            let mut p = mejor.clone();
            p[i] += if p[i] != 0.0 { h * p[i].abs().max(0.1) } else { h };
            let v = g(&p);
            s.push((p, v));
        }
        for _ in 0..600 * n {
            s.sort_by(|a, b| a.1.total_cmp(&b.1));
            if (s[n].1 - s[0].1).abs() <= 1e-16 * (1e-300 + s[0].1.abs()) && (0..n).all(|i| (s[n].0[i] - s[0].0[i]).abs() < 1e-12 * (1.0 + s[0].0[i].abs())) {
                break;
            }
            let c: Vec<f64> = (0..n).map(|i| s[..n].iter().map(|p| p.0[i]).sum::<f64>() / n as f64).collect();
            let en = |t: f64| -> Vec<f64> { (0..n).map(|i| c[i] + t * (s[n].0[i] - c[i])).collect() };
            let r = en(-1.0);
            let fr = g(&r);
            if fr < s[0].1 {
                let e = en(-2.0);
                let fe = g(&e);
                s[n] = if fe < fr { (e, fe) } else { (r, fr) };
            } else if fr < s[n - 1].1 {
                s[n] = (r, fr);
            } else {
                let k = en(if fr < s[n].1 { -0.5 } else { 0.5 });
                let fk = g(&k);
                if fk < s[n].1.min(fr) {
                    s[n] = (k, fk);
                } else {
                    let b = s[0].0.clone();
                    for p in s.iter_mut().skip(1) {
                        for i in 0..n {
                            p.0[i] = b[i] + 0.5 * (p.0[i] - b[i]);
                        }
                        p.1 = g(&p.0);
                    }
                }
            }
        }
        s.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mejora = fm - s[0].1;
        mejor = s[0].0.clone();
        fm = s[0].1;
        h *= 0.3;
        if mejora.abs() < 1e-15 * (1.0 + fm.abs()) {
            break;
        }
    }
    (mejor, fm)
}
/// Eliminación gaussiana con pivote parcial sobre números reales.
pub fn lineal(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for k in 0..n {
        let p = (k..n).max_by(|&i, &j| a[i][k].abs().total_cmp(&a[j][k].abs()))?;
        if !(a[p][k].abs() > 1e-300) {
            return None;
        }
        a.swap(k, p);
        b.swap(k, p);
        for i in k + 1..n {
            let m = a[i][k] / a[k][k];
            if m != 0.0 {
                for j in k..n {
                    a[i][j] -= m * a[k][j];
                }
                b[i] -= m * b[k];
            }
        }
    }
    for k in (0..n).rev() {
        let s: f64 = (k + 1..n).map(|j| a[k][j] * b[j]).sum();
        b[k] = (b[k] - s) / a[k][k];
    }
    b.iter().all(|x| x.is_finite()).then_some(b)
}
/// Newton amortiguado (Levenberg–Marquardt) para sistemas de cualquier tamaño.
pub fn newton(f: &dyn Fn(&[f64]) -> Option<Vec<f64>>, x0: &[f64]) -> Option<Vec<f64>> {
    let n = x0.len();
    let mut x = x0.to_vec();
    let mut r = f(&x)?;
    let norma = |v: &[f64]| v.iter().map(|t| t * t).sum::<f64>();
    let mut lam = 1e-3;
    let inicial = norma(&r).sqrt();
    for _ in 0..200 {
        let nr = norma(&r);
        if nr.sqrt() <= 1e-13 * (1.0 + inicial) {
            break;
        }
        let m = r.len();
        let mut j = vec![vec![0.0; n]; m];
        for k in 0..n {
            let h = 1e-7 * x[k].abs().max(1e-4);
            let (mut p, mut q) = (x.clone(), x.clone());
            p[k] += h;
            q[k] -= h;
            let (a, b) = (f(&p)?, f(&q)?);
            for i in 0..m {
                j[i][k] = (a[i] - b[i]) / (2.0 * h);
            }
        }
        let mut ok = false;
        for _ in 0..12 {
            let mut a = vec![vec![0.0; n]; n];
            let mut b = vec![0.0; n];
            for p in 0..n {
                for q in 0..n {
                    a[p][q] = (0..m).map(|i| j[i][p] * j[i][q]).sum();
                }
                a[p][p] *= 1.0 + lam;
                a[p][p] += 1e-300;
                b[p] = -(0..m).map(|i| j[i][p] * r[i]).sum::<f64>();
            }
            let Some(d) = lineal(a, b) else {
                lam *= 10.0;
                continue;
            };
            let y: Vec<f64> = x.iter().zip(&d).map(|(a, b)| a + b).collect();
            if let Some(s) = f(&y).filter(|s| s.iter().all(|t| t.is_finite()))
                && norma(&s) < nr
            {
                x = y;
                r = s;
                lam = (lam * 0.1).max(1e-14);
                ok = true;
                break;
            }
            lam *= 10.0;
        }
        if !ok {
            break;
        }
    }
    (norma(&r).sqrt() <= 1e-9 * (1.0 + inicial)).then_some(x)
}
/// Runge–Kutta 4(5) de Dormand–Prince con paso adaptado. Devuelve `puntos`+1 filas (t, y…).
pub fn rk45(f: &dyn Fn(f64, &[f64]) -> Option<Vec<f64>>, t0: f64, t1: f64, y0: &[f64], puntos: usize) -> Option<Vec<Vec<f64>>> {
    const A: [[f64; 6]; 6] = [
        [1.0 / 5.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        [3.0 / 40.0, 9.0 / 40.0, 0.0, 0.0, 0.0, 0.0],
        [44.0 / 45.0, -56.0 / 15.0, 32.0 / 9.0, 0.0, 0.0, 0.0],
        [19372.0 / 6561.0, -25360.0 / 2187.0, 64448.0 / 6561.0, -212.0 / 729.0, 0.0, 0.0],
        [9017.0 / 3168.0, -355.0 / 33.0, 46732.0 / 5247.0, 49.0 / 176.0, -5103.0 / 18656.0, 0.0],
        [35.0 / 384.0, 0.0, 500.0 / 1113.0, 125.0 / 192.0, -2187.0 / 6784.0, 11.0 / 84.0],
    ];
    const CC: [f64; 6] = [0.2, 0.3, 0.8, 8.0 / 9.0, 1.0, 1.0];
    const ER: [f64; 7] = [71.0 / 57600.0, 0.0, -71.0 / 16695.0, 71.0 / 1920.0, -17253.0 / 339200.0, 22.0 / 525.0, -1.0 / 40.0];
    let n = y0.len();
    let mut y = y0.to_vec();
    let fila = |t: f64, y: &[f64]| std::iter::once(t).chain(y.iter().copied()).collect::<Vec<_>>();
    let mut out = vec![fila(t0, &y)];
    let salto = (t1 - t0) / puntos as f64;
    let mut h = salto / 10.0;
    let mut pasos = 0;
    for p in 1..=puntos {
        let (mut t, fin) = (t0 + salto * (p - 1) as f64, t0 + salto * p as f64);
        while (fin - t) * salto.signum() > 1e-14 * (1.0 + fin.abs()) {
            pasos += 1;
            if pasos > 400_000 {
                return None;
            }
            if (h * salto.signum()) > (fin - t) * salto.signum() {
                h = fin - t;
            }
            let mut k = vec![f(t, &y)?];
            for i in 0..6 {
                let z: Vec<f64> = (0..n).map(|j| y[j] + h * (0..=i).map(|m| A[i][m] * k[m][j]).sum::<f64>()).collect();
                k.push(f(t + CC[i] * h, &z)?);
            }
            let nuevo: Vec<f64> = (0..n).map(|j| y[j] + h * (0..6).map(|m| A[5][m] * k[m][j]).sum::<f64>()).collect();
            let mut err = 0f64;
            for j in 0..n {
                let e = h * (0..7).map(|m| ER[m] * k[m][j]).sum::<f64>();
                err = err.max(e.abs() / (1e-10 + 1e-10 * y[j].abs().max(nuevo[j].abs())));
            }
            if !err.is_finite() {
                h *= 0.2;
                if h.abs() < 1e-300 {
                    return None;
                }
                continue;
            }
            if err <= 1.0 {
                t += h;
                y = nuevo;
            }
            h *= (0.9 * err.max(1e-10).powf(-0.2)).clamp(0.2, 5.0);
        }
        out.push(fila(fin, &y));
    }
    Some(out)
}
