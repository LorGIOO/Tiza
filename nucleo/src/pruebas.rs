use crate::*;

thread_local!(static MAL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

fn h(v: &[&str]) -> Vec<Salida> {
    Hoja::new().calcula_todo(&v.iter().map(|s| (*s).to_string()).collect::<Vec<_>>())
}
/// Última salida, sin espacios de LaTeX.
fn u(v: &[&str]) -> String {
    let s = h(v).pop().unwrap();
    if let Some(e) = s.error {
        return limpia(&format!("ERROR {e}"));
    }
    limpia(&s.tex)
}
fn limpia(s: &str) -> String {
    s.replace("\\,", " ").replace("\\;", " ").replace("\\mathrm", "").replace("\\left", "").replace("\\right", "").replace("\\operatorname", "").replace(['{', '}'], "").split_whitespace().collect::<Vec<_>>().join("")
}
#[track_caller]
fn es(v: &[&str], r: &str) {
    let x = u(v);
    if x != limpia(r) {
        println!("✗ {v:?}\n    sale    {x}\n    espera  {}", limpia(r));
        MAL.with(|m| m.set(true));
    }
}
/// Valor real de la última fórmula.
#[track_caller]
fn va(v: &[&str], r: f64) {
    let s = h(v).pop().unwrap();
    let x = s.valor.as_ref().and_then(numerico::real_si).unwrap_or(f64::NAN);
    assert!((x - r).abs() <= 1e-7 * (1.0 + r.abs()), "{v:?}: {x} ≠ {r}  {:?} {}", s.error, s.tex);
}

#[test]
fn aritmetica() {
    es(&["2+3\\cdot 4="], "=14");
    es(&["\\frac{1}{3}+\\frac{1}{6}="], "=0{,}5");
    es(&["\\frac{1}{3}+\\frac{1}{6}\\to "], "=\\frac{1}{2}".trim_start_matches('='));
    es(&["2^{10}="], "=1024");
    es(&["\\sqrt{50}\\to "], "5\\sqrt{2}");
    es(&["3,5+1,25="], "=4{,}75");
    es(&["-2^{2}="], "=-4");
    es(&["5!="], "=120");
    es(&["\\frac{5}{0}="], "ERROR División entre cero");
    es(&["\\left|-3\\right|="], "=3");
    es(&["1/2+1="], "=1{,}5");
    es(&["\\log 1000="], "=3");
    es(&["\\log _{2}8="], "=3");
    es(&["\\sqrt[3]{27}="], "=3");
    es(&["\\binom{5}{2}="], "=10");
    es(&["1.5e3="], "=1500");
    va(&["\\sin \\frac{\\pi }{6}="], 0.5);
    va(&["\\sin 30°="], 0.5);
    va(&["\\sin ^{2}0{,}3+\\cos ^{2}0{,}3="], 1.0);
    va(&["e^{2}="], std::f64::consts::E.powi(2));
    assert!(!MAL.with(std::cell::Cell::get));
}
#[test]
fn variables() {
    es(&["a=3", "b=4", "a\\cdot b="], "=12");
    es(&["a=3", "b=4", "ab="], "=12");
    es(&["x_{1}=3", "x_1+1="], "=4");
    es(&["f\\left(x\\right)=x^{2}+1", "f\\left(3\\right)="], "=10");
    es(&["f(x)=x^2+1", "f(3)="], "=10");
    es(&["g(x,y)=x+2y", "g(1,2)="], "=5");
    es(&["f(x)=x^{3}", "f'(2)="], "=12");
    es(&["a+1="], "=a+1");
    es(&["área=6", "área/2="], "=3");
    es(&["\\alpha =2", "2\\alpha ="], "=4");
    es(&["b=2", "c=b\\cdot 3="], "=6");
    assert!(!MAL.with(std::cell::Cell::get));
}
#[test]
fn con_unidades() {
    es(&["3 m+20 cm="], "=3{,}2 m");
    es(&["b=30 cm", "h=50 cm", "b\\cdot h="], "=1500{cm}^{2}");
    es(&["F=10 kN", "L=4 m", "M=\\frac{F\\cdot L}{4}"], "=10{kN}\\cdot{m}");
    es(&["72 km/h=m/s"], "=20\\frac{{m}}{{s}}");
    es(&["v=72 \\frac{km}{h}", "v=\\frac{m}{s}"], "=20\\frac{{m}}{{s}}");
    es(&["3 m+2 s="], "ERROR Unidades incompatibles: no se puede sumar un número sin unidades con m".replace("un número sin unidades con m", "m con s").as_str());
    es(&["\\sigma=\\frac{100 kN}{200 mm^{2}}", "\\sigma =MPa"], "=500{MPa}");
    es(&["25 °C="], "=298{,}15 K");
    es(&["25 °C=°F"], "=77 ^{\\circ}{F}");
    es(&["5 kg\\cdot 9,81 \\frac{m}{s^{2}}="], "=49{,}05 N");
    es(&["I=2 A", "R=5 Ω", "I\\cdot R="], "=10 V");
    es(&["1 kWh=MJ"], "=3{,}6 MJ");
    es(&["m=5 kg", "L=3 m", "m\\cdot 2="], "=10 kg");
    es(&["m=5 kg", "L=3 m="], "=3 m");
    es(&["5 m=s"], "ERROR No se puede convertir m a s");
    es(&["\\left(3 m\\right)^{2}="], "=9 m^{2}");
    es(&["\\sqrt{16 m^{2}}="], "=4 m");
    assert!(!MAL.with(std::cell::Cell::get));
}
#[test]
fn condicionales() {
    let f = "f(x)=\\begin{cases}x^{2}&\\text{if }x<0\\\\2x&\\text{if }0\\leq x\\leq 5\\\\10&\\text{else}\\end{cases}";
    es(&[f, "f(-3)="], "=9");
    es(&[f, "f(2)="], "=4");
    es(&[f, "f(50)="], "=10");
    es(&["3<5"], "\\text{True}");
    es(&["3<5\\land 2>7"], "\\text{False}");
    es(&["3<5\\lor 2>7"], "\\text{True}");
    es(&["\\neg \\left(3<5\\right)"], "\\text{False}");
    es(&["a=4", "b=\\begin{cases}1&\\text{if }a>3\\text{ and }a<10\\\\0&\\text{otherwise}\\end{cases}"], "=1");
    es(&["fact(n)=\\begin{cases}1&n\\leq 1\\\\n\\cdot fact(n-1)&\\text{else}\\end{cases}", "fact(6)="], "=720");
    es(&["if(2>1;5;6)="], "=5");
    assert!(!MAL.with(std::cell::Cell::get));
}
#[test]
fn programas() {
    let p = "S(n)=\\left|\\begin{matrix}s=0\\\\\\text{for }i\\in 1..n:\\left|\\begin{matrix}\\text{if }mod(i;2)=0:s=s+i\\\\\\text{else}:s=s-1\\end{matrix}\\right.\\\\\\text{return }s\\end{matrix}\\right.";
    es(&[p, "S(10)="], "=25");
    let w = "r=\\left|\\begin{matrix}x=1\\\\\\text{while }x<100:x=2x\\\\x\\end{matrix}\\right.";
    es(&[w], "=128");
    let v = "v=\\left|\\begin{matrix}\\text{for }i\\in 1..4:v_{i}=i^{2}\\\\v\\end{matrix}\\right.";
    es(&[v, "v_{3}="], "=9");
    assert!(u(&["\\left|\\begin{matrix}x=1\\\\\\text{while }x>0:x=x+1\\\\x\\end{matrix}\\right.="]).contains("tardademasiado"));
    assert!(!MAL.with(std::cell::Cell::get));
}
#[test]
fn matrices() {
    let a = "A=\\begin{pmatrix}1&2\\\\3&4\\end{pmatrix}";
    es(&[a, "\\left|A\\right|="], "=-2");
    es(&[a, "A^{-1}="], "=\\begin{bmatrix}-2&1\\\\1{,}5&-0{,}5\\end{bmatrix}");
    es(&[a, "A^{T}\\cdot A="], "=\\begin{bmatrix}10&14\\\\14&20\\end{bmatrix}");
    es(&[a, "A_{2,1}="], "=3");
    es(&[a, "A_{12}="], "=2");
    es(&["\\begin{bmatrix}a&b\\\\c&d\\end{bmatrix}^{-1}\\cdot \\begin{bmatrix}a&b\\\\c&d\\end{bmatrix}\\to "], "\\begin{bmatrix}1&0\\\\0&1\\end{bmatrix}");
    es(&["\\begin{bmatrix}1\\\\2\\\\3\\end{bmatrix}\\times \\begin{bmatrix}4\\\\5\\\\6\\end{bmatrix}="], "=\\begin{bmatrix}-3\\\\6\\\\-3\\end{bmatrix}");
    es(&["autovalores(\\begin{bmatrix}2&1\\\\1&2\\end{bmatrix})="], "=\\begin{bmatrix}1\\\\3\\end{bmatrix}");
    es(&[a, "B=\\begin{pmatrix}1\\\\2\\\\3\\end{pmatrix}", "A\\cdot B="], "ERROR Dimensiones incompatibles para multiplicar: 2×2 por 3×1");
    es(&["\\begin{vmatrix}1&2\\\\3&4\\end{vmatrix}="], "=-2");
    assert!(!MAL.with(std::cell::Cell::get));
}
#[test]
fn calculo() {
    es(&["\\frac{d}{dx}x^{3}\\to "], "3x^{2}");
    es(&["\\frac{d}{dx}\\left(x\\cdot \\sin x\\right)\\to "], "x\\cos (x)+sen(x)");
    es(&["\\frac{d^{2}}{dx^{2}}x^{4}\\to "], "12x^{2}");
    es(&["\\int x^{2}dx\\to "], "\\frac{x^{3}}{3}");
    es(&["\\int _{0}^{1}x^{2}dx\\to "], "\\frac{1}{3}");
    va(&["\\int _{0}^{\\pi }\\sin xdx="], 2.0);
    va(&["\\int _{0}^{\\infty }e^{-x^{2}}dx="], std::f64::consts::PI.sqrt() / 2.0);
    va(&["\\int _{1}^{2}\\frac{dx}{x}="], 2f64.ln());
    va(&["\\int _{0}^{1}\\int _{0}^{2}x\\cdot ydxdy="], 1.0);
    es(&["\\lim _{x\\to 0}\\frac{\\sin x}{x}="], "=1");
    es(&["\\lim _{x\\to \\infty }\\left(1+\\frac{1}{x}\\right)^{x}\\to "], "e");
    es(&["\\lim _{x\\to 0^{+}}\\frac{1}{x}="], "=\\infty");
    es(&["\\sum _{i=1}^{n}i\\to "], "\\frac{n(n+1)}{2}");
    es(&["\\sum _{k=1}^{100}k="], "=5050");
    es(&["\\prod _{k=1}^{5}k="], "=120");
    va(&["\\sum _{k=1}^{\\infty }\\frac{1}{k^{2}}="], std::f64::consts::PI.powi(2) / 6.0);
    es(&["taylor(e^{x};x;0;3)\\to "], "1+x+\\frac{x^{2}}{2}+\\frac{x^{3}}{6}");
    es(&["q=5 kN/m", "L=4 m", "\\int _{0}^{L}q\\cdot xdx="], "=40{kN}\\cdot{m}");
    assert!(!MAL.with(std::cell::Cell::get));
}
#[test]
fn algebra() {
    es(&["\\left(x+1\\right)^{2}\\to expandir"], "x^{2}+2x+1");
    es(&["x^{2}-5x+6\\to factorizar"], "(x-2)(x-3)");
    es(&["\\frac{x^{2}-1}{x-1}\\to "], "x+1");
    es(&["\\frac{1}{x^{2}-1}\\to parciales"], "\\frac{1}{2(x-1)}-\\frac{1}{2(x+1)}");
    assert!(!MAL.with(std::cell::Cell::get));
}
#[test]
fn ecuaciones() {
    es(&["x^{2}-5x+6=0"], "\\Rightarrow x_{1}=2,x_{2}=3");
    es(&["2x+1=7"], "\\Rightarrow x=3");
    es(&["resolver(a\\cdot x^{2}=b;x)\\to "], "\\{-\\frac{\\sqrt{ab}}{a};\\frac{\\sqrt{ab}}{a}\\}");
    es(&["x+y=5", "x-y=1", "hallar(x;y)="], "=\\begin{bmatrix}3\\\\2\\end{bmatrix}");
    es(&["x^{2}<4"], "\\Rightarrow -2<x<2");
    va(&["raiz(\\cos x-x;x;1)="], 0.739_085_133_215_160_6);
    es(&["F=10 kN", "k=2 kN/mm", "resolver(F=k\\cdot x;x)="], "=5 mm");
    es(&["minimizar((x-3)^{2}+1;x)="], "=3");
    es(&["edo(y''+y=0;y;x;y(0)=1;y'(0)=0)\\to "], "\\cos(x)");
    es(&["edo(y'=2y;y;x;y(0)=3)\\to "], "3e^{2x}");
    assert!(!MAL.with(std::cell::Cell::get));
}
#[test]
fn estadistica() {
    es(&["media({1;2;3;4})="], "=2{,}5");
    va(&["desv({2;4;4;4;5;5;7;9})="], 2.138_089_935_299_395);
    va(&["pnorm(1.96)="], 0.975_002_104_851_780);
    es(&["mcd(12;18)="], "=6");
    es(&["v=\\begin{bmatrix}3\\\\1\\\\2\\end{bmatrix}", "ordena(v)="], "=\\begin{bmatrix}1\\\\2\\\\3\\end{bmatrix}");
    es(&["max(3;8;5)="], "=8");
    va(&["interp({0;10};{0;5};4)="], 2.0);
    assert!(!MAL.with(std::cell::Cell::get));
}
#[test]
fn se_ensena_el_desarrollo() {
    let s = h(&["b=3 m", "a=2 m", "A=a\\cdot b"]).pop().unwrap();
    assert_eq!(s.pasos.iter().map(|s| limpia(s)).collect::<Vec<_>>(), [limpia("2 m\\cdot 3 m"), limpia("6{m}^{2}")]);
    assert!(!MAL.with(std::cell::Cell::get));
}
/// Escrituras habituales que no deben confundirse.
#[test]
fn escritura() {
    es(&["2m+m\\to "], "3m");
    es(&["f(t)=\\cos(2t)", "f(0)="], "=1");
    es(&["g(m)=2m^{2}", "g(3)="], "=18");
    es(&["m=4", "2\\cdot m="], "=8");
    es(&["m=4", "2\\frac{m}{n}\\to "], "\\frac{8}{n}");
    es(&["10\\frac{kN}{m^{2}}\\cdot 3 m\\cdot 2 m="], "=60 kN");
    es(&["10 kN/m^{2}\\cdot 3 m="], "=30\\frac{kN}{m}");
    es(&["f(x)=2x+1", "f(x)\\to "], "2x+1");
    es(&["x=3", "\\frac{d}{dx}x^{2}="], "=6");
    es(&["2\\pi r\\to "], "2\\pi r");
    es(&["r=2", "\\pi r^{2}="], "=12{,}5664");
    es(&["\\sin 2x\\cos x\\to "], "sen(2x)\\cos(x)");
    es(&["i^{2}="], "=-1");
    es(&["(1+2i)(3-i)="], "=5+5i");
    es(&["a=1", "a=a+1="], "=2");
    es(&["\\begin{cases}1&\\text{if }x>0\\\\2&\\text{else}\\end{cases}\\to "], "\\begin{cases}1&\\text{if }x>0\\\\2&\\text{else}\\end{cases}");
    es(&["10 %="], "=0{,}1");
    es(&["200\\cdot 15\\%="], "=30");
    es(&["10 °="], "=0{,}1745");
    es(&["2+="], "ERROR Falta un término");
    es(&["(2+3="], "ERROR Falta cerrar «(»");
    es(&["\\sqrt{}="], "ERROR Hay un hueco vacío");
    es(&["x\\cdot 0="], "=0");
    es(&["0 m+3 m="], "=3 m");
    es(&["|x|\\to "], "|x|");
    es(&["a_{\\text{máx}}=5", "a_{\\text{máx}}\\cdot 2="], "=10");
    es(&["\\text{Un título}"], "");
    es(&["x+y=3", "x-y=1", "x=2"], "");
    es(&["10 kN+5="], "ERROR Unidades incompatibles: no se puede sumar kg·m·s^-2 con un número sin unidades");
}
#[test]
fn curvas() {
    let mut s = Hoja::new();
    s.calcula("f(x)=x^{2}");
    assert!((s.curva("f", "x").unwrap().en(3.0) - 9.0).abs() < 1e-12);
    assert!((s.curva("y=\\sin x", "x").unwrap().en(1.0) - 1f64.sin()).abs() < 1e-12);
    assert!((s.superficie("z=x\\cdot y", "x", "y").unwrap()(2.0, 3.0) - 6.0).abs() < 1e-12);
    assert!(!MAL.with(std::cell::Cell::get));
}

#[test]
fn unidad_mayor_y_formatos() {
    es(&["x=12\\cdot cm+12\\cdot m"], "=12{,}12 m");
    es(&["1 h+30 min="], "=1{,}5 h");
    es(&["2 kN+500 N="], "=2{,}5 kN");
    es(&["a=2 in", "a+1 ft="], "=1{,}1667 ft");
    let mut s = Hoja::new();
    let mut p = |t: &str, u: &str, m: Modo, d: usize| limpia(&s.calcula_con(&[Pide { tex: t.into(), unidad: u.into(), formato: Some(Formato { modo: m, dec: d, ..Formato::default() }) }])[0].tex);
    assert_eq!(p("x=12\\cdot cm+12\\cdot m", "cm", Modo::Normal, 2), "=1212cm");
    assert_eq!(p("12345,678=", "", Modo::Cientifico, 2), "=1{,}23\\cdot10^4".replace(['{', '}'], ""));
    assert_eq!(p("12345=", "", Modo::Ingenieria, 3), "=12,345\\cdot10^3");
    assert_eq!(p("0,125=", "", Modo::Porcentaje, 2), "=12,5\\%");
    assert_eq!(p("0,125=", "", Modo::Fraccion, 2), "=\\frac18");
    assert_eq!(p("7/3=", "", Modo::Mixta, 2), "=2\\frac13");
    assert_eq!(p("\\sqrt{8}=", "", Modo::Exacto, 2), "=2\\sqrt2");
    assert_eq!(p("255=", "", Modo::Hex, 2), "=FF_16");
    assert_eq!(p("12,5=", "", Modo::Gms, 0), "=12^\\circ30'0''");
    assert!(!MAL.with(std::cell::Cell::get));
}
#[test]
fn python() {
    es(&["s = 0\nfor i in 1..4:\n    s = s + i"], "s=10");
    es(&["s = 0\nfor i in range(1, 5):\n    if i == 2:\n        continue\n    s += i", "2\\cdot s="], "=16");
    es(&["x = 7", "if x > 10:\n    y = 1\nelif x > 5:\n    y = 2\nelse:\n    y = 3", "y="], "=2");
    es(&["def f(n):\n    if n <= 1:\n        return 1\n    return n \\cdot f(n-1)", "f(5)="], "=120");
    es(&["x = 100\nn = 0\nwhile x > 1:\n    x = \\frac{x}{2}\n    n += 1", "n="], "=7");
    es(&["a = 3", "5 if a > 2 else 1"], "=5");
    es(&["v = [4, 5, 6]", "s = 0\nfor x in v:\n    s += x\ns"], "s=15");
    es(&["for i in 1..3:\n    v[i] = i^2", "v[3]="], "=9");
    es(&["L = 3 m", "if L > 200 cm:\n    q = 5 kN/m\nelse:\n    q = 2 kN/m", "q\\cdot L="], "=15 kN");
    es(&["if 1 > 2:\nx = 1"], "ERROR Línea 2: falta la sangría tras «:»");
    es(&["a := 5"], "ERROR Para definir se escribe sólo «=»: a = 5");
    assert!(!MAL.with(std::cell::Cell::get));
}
#[test]
fn desarrollo_por_partes() {
    let s = h(&["a=2", "b=3", "c=a\\cdot b+\\frac{8}{4}"]).pop().unwrap();
    assert_eq!(s.pasos.iter().map(|s| limpia(s)).collect::<Vec<_>>(), ["2\\cdot3+\\frac84", "2+6", "8"]);
    let s = h(&["x=12 cm+12 m"]).pop().unwrap();
    assert_eq!(s.pasos.iter().map(|s| limpia(s)).collect::<Vec<_>>(), ["0,12m+12m", "12,12m"]);
}

#[test]
fn entradas_libres() {
    let h = Hoja::new();
    assert_eq!(h.libres("A = b\\cdot h_{1} + 12\\cdot cm"), ["b", "h_1"]);
    assert_eq!(h.libres("a if x > 2 else b"), ["a", "x", "b"]);
    assert_eq!(h.libres("\\sum_{i=1}^{n} i"), ["n"]);
    let mut v = h.libres("s = 0\nfor i in 1..n:\n    s += i*k\ns");
    v.sort();
    assert_eq!(v, ["k", "n"]);
}
#[test]
fn matriz_por_filas_y_ecuacion_con_nombre_usado() {
    let mut h = Hoja::new();
    let t = |h: &mut Hoja, s: &str| { let r = h.calcula(s); r.error.unwrap_or(r.tex) };
    t(&mut h, "A = [1, 2; 3, 4]");
    assert_eq!(t(&mut h, "\\det(A)="), "=-2");
    assert!(t(&mut h, "[1,2;3]=").contains("filas"));
    t(&mut h, "x = 12 m");
    assert!(t(&mut h, "x^2-5x+6=0").contains('3'));
    assert!(t(&mut h, "x=").contains("12"));
    assert!(t(&mut h, "(2+3) m =").contains("mathrm{m}"));
}
