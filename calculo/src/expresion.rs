//! Interfaz local en español. Las órdenes avanzadas no ejecutan código externo.
use crate::{parser::Parser,eval::{Context,eval},expr::Expr,matrix::Matrix};
use anyhow::{bail,ensure,Result,Context as _};
use num_bigint::BigInt;
use num_rational::BigRational as Q;
use num_traits::{Zero,ToPrimitive};

struct Exacto { s:Vec<u8>, i:usize }
impl Exacto {
 fn tomar(&mut self,c:u8)->bool {
  while self.s.get(self.i)==Some(&b' '){self.i+=1}
  if self.s.get(self.i)==Some(&c){self.i+=1;true}else{false}
 }
 fn expr(&mut self,p:u8,depth:usize)->Result<Q>{
  ensure!(depth<48,"Demasiados paréntesis o potencias");
  let mut v=if self.tomar(b'-'){-self.expr(3,depth+1)?}
  else if self.tomar(b'+'){self.expr(3,depth+1)?}
  else if self.tomar(b'('){let x=self.expr(1,depth+1)?; ensure!(self.tomar(b')'),"Falta )");x}
  else{
   let ini=self.i;
   while self.s.get(self.i).is_some_and(u8::is_ascii_digit){self.i+=1}
   let mut n=self.s[ini..self.i].to_vec();
   let mut dec=0;
   if matches!(self.s.get(self.i),Some(b'.'|b',')){
    self.i+=1; let frac=self.i;
    while self.s.get(self.i).is_some_and(u8::is_ascii_digit){self.i+=1}
    dec=self.i-frac;n.extend_from_slice(&self.s[frac..self.i]);
   }
   Q::new(BigInt::parse_bytes(&n,10).context("Falta un número")?,BigInt::from(10).pow(dec as u32))
  };
  loop{
   while self.s.get(self.i)==Some(&b' '){self.i+=1}
   let Some(&op)=self.s.get(self.i) else{break};
   let rank=match op{b'+'|b'-'=>1,b'*'|b'/'=>2,b'^'=>4,_=>break};
   if rank<p{break}
   self.i+=1;
   let r=self.expr(if rank==4{rank}else{rank+1},depth+1)?;
   match op{
    b'+'=>v+=r,b'-'=>v-=r,b'*'=>v*=r,
    b'/'=>{ensure!(!r.is_zero(),"División por cero");v/=r},
    _=>{let k=r.to_integer().to_i32().context("Exponente excesivo")?;
    ensure!(r.is_integer() && k.unsigned_abs()<=4096 && (v.numer().bits()+v.denom().bits())*u64::from(k.unsigned_abs())<=24000,"Se requiere un exponente entero de tamaño moderado");
    ensure!(!v.is_zero()|| k>0,"Potencia indefinida");v=v.pow(k)}
   }
   ensure!(v.numer().bits()+v.denom().bits()<=24000,"Resultado demasiado largo")
  }
  Ok(v)
 }
}
fn real(s:&str)->Result<f64>{let x=s.trim().replace(',',".").parse::<f64>().context("Se esperaba un número")?; fin(x)}
fn fin(x:f64)->Result<f64>{ensure!(x.is_finite(),"Resultado no finito o fuera de dominio");Ok(x)}
fn num(x:f64)->Result<String>{fin(x)?;Ok(if x!=0.0 && !(1e-6..1e12).contains(&x.abs()){format!("{x:.11e}")}else{format!("{x:.12}").trim_end_matches('0').trim_end_matches('.').to_owned()})}
fn serie(v:&[f64])->Result<String>{Ok(format!("[{}]",v.iter().copied().map(num).collect::<Result<Vec<_>>>()?.join(", ")))}
fn matriz(m:&Matrix)->Result<String>{Ok((0..m.rows).map(|i|serie(m.row(i))).collect::<Result<Vec<_>>>()?.join(" "))}
fn fila(s:&str)->Result<Vec<f64>>{s.split_whitespace().map(real).collect()}
fn tridiag(n:usize,a:f64,b:f64,c:f64,d:f64)->Result<String>{
 ensure!((2..=1_000_000).contains(&n),"El orden debe estar entre 2 y 1 000 000");
 let mut u=vec![0.;n];let mut x=vec![0.;n];
 let tol=32.*f64::EPSILON*a.abs().max(b.abs()).max(c.abs());
 for i in 0..n{
  let piv=if i==0{b}else{b-a*u[i-1]};
  ensure!(piv.is_finite()&&piv.abs()>tol,"Pivote nulo o inestable en la fila {}",i+1);
  u[i]=c/piv;x[i]=(if i==0{d}else{d-a*x[i-1]})/piv;
 }
 for i in (0..n-1).rev(){x[i]-=u[i]*x[i+1];}
 let mut err=0f64;let mut norm=0f64;
 for i in 0..n{
  let r=b*x[i]+if i==0{0.}else{a*x[i-1]}+if i+1==n{0.}else{c*x[i+1]}-d;
  norm=norm.max(x[i].abs());err=err.max(fin(r)?.abs())
 }
 let denom=fin((a.abs()+b.abs()+c.abs())*norm+d.abs())?;
 ensure!(err<=1e-10*denom,"Residuo excesivo");
 Ok(format!("n = {n}, x[1] ≈ {}, x[{}] ≈ {}, x[{n}] ≈ {}, residuo máx. {err:.3e}",num(x[0])?,n/2+1,num(x[n/2])?,num(x[n-1])?))
}
fn acotar(e:&Expr)->Result<usize>{
 use Expr::*;
 let cost=match e{
  Num(x)=>{fin(*x)?;1},Var(_)=>1,Neg(a)=>acotar(a)?,
  Add(a,b)|Sub(a,b)=>acotar(a)?+acotar(b)?,
  Mul(a,b)|Div(a,b)=>acotar(a)?*acotar(b)?,
  Pow(a,b)=>{let base=acotar(a)?;acotar(b)?;
    if let Num(p)=**b{ensure!(p.abs()<=128.,"Potencia fuera del intervalo simbólico");base.saturating_pow(p.abs().ceil() as u32)}else{base}},
  Func(_,v)=>{for a in v{acotar(a)?;}1}
 };
 ensure!(cost<=2048,"Expansión simbólica demasiado grande");Ok(cost)
}
pub const ORDENES:&[&str]=&["exacto","decimal","derivar","integrar","resolver","limite","taylor","expandir","simplificar","raiz","integral","edo","tridiag","lineal","inversa","singulares","cholesky","rango","determinante","qr","espectro","media","mediana","desviacion","suma","producto","gradiente","parciales","fracciones","sistema","evaluar"];

/// A printable expression. The editable source and the visible equation are paired by the document engine.
pub fn formula_latex(line:&str)->Option<String>{
 let (command,result)=line.split_once('⇒')?;
 if result.contains('⚠') || command.len()>800 || result.len()>900{return None}
 let (name,args)=command.trim().trim_end_matches('=').trim_end().strip_suffix(')')?.split_once('(')?;
 let args=args.replace("**","^").replace('−',"-").replace('·',"*");
 let p:Vec<_>=args.split(if args.contains(';'){';'}else{','}).map(str::trim).collect();
 let first=*p.first()?;
 let arg=|i:usize|p.get(i).copied();
 let tex=|s:&str|crate::parser::Parser::parse(s.trim()).ok().map(|e|e.to_tex());
 let r=result.trim();
 let rhs=||tex(r).unwrap_or_else(||r.replace('*',r"\cdot "));
 match name.trim(){
 "solve"|"resolver"=>{
  let(l,r0)=first.split_once('=').unwrap_or((first,"0"));
  let roots=r.split(',').map(|s|{
    let(v,x)=s.split_once('=')?;
    Some(format!("{}={}",v.trim(),tex(x)?))
  }).collect::<Option<Vec<_>>>()?;
  Some(format!(r"{} = {} \Rightarrow {}",tex(l)?,tex(r0)?,roots.join(r",\quad ")))
 }
 "diff"|"derivar"=>Some(format!(r"\frac{{d}}{{d{}}}\left({}\right) = {}",arg(1)?,tex(first)?,rhs())),
 "integrate"|"integrar" if p.len()==2=>Some(format!(r"\int {}\,d{} = {}",tex(first)?,arg(1)?,rhs())),
 "integrate"|"integrar"|"quad"|"integral"=>Some(format!(r"\int_{{{}}}^{{{}}} {}\,d{} \approx {}",arg(2)?,arg(3)?,tex(first)?,arg(1)?,r)),
 "exact"|"exacto"=>{
    if first.len()>60||first.split(|c:char|!c.is_numeric()).any(|x|x.len()>14){return None}
    let right=if let Some((a,b))=r.split_once('/'){format!(r"\frac{{{a}}}{{{b}}}")}else{r.to_owned()};
    Some(format!("{} = {right}",tex(first)?))
 }
 "simplify"|"simplificar"|"expand"|"expandir"|"apart"|"fracciones"=>Some(format!("{} = {}",tex(first)?,rhs())),
 "limit"|"limite"=>Some(format!(r"\lim_{{{}\to {}}} {} = {}",arg(1)?,arg(2)?,tex(first)?,r)),
 "summation"|"suma"|"prod"|"producto"=>{let op=if matches!(name,"summation"|"suma"){"sum"}else{"prod"};
 Some(format!(r"\{op}_{{{}={}}}^{{{}}} {} \approx {}",arg(1)?,arg(2)?,arg(3)?,tex(first)?,r))},
 "decimal" if r.len()<=65=>Some(format!(r"{} \approx {r}",tex(first)?)),
 _=>None,
 }
}

pub fn es_comando(name:&str)->bool{
 let s=name.trim().to_ascii_lowercase();ORDENES.contains(&s.as_str()) || ["exact","diff","integrate","solve","limit","expand","simplify","root","quad","ode","linsolve","inv","svd","rank","det","spectrum","mean","median","std","summation","prod","gradient","implicit_diff","apart","system","evalf"].contains(&s.as_str())
}
pub fn calcular(text:&str)->Option<Result<String,String>>{
 let (name,args)=text.trim().trim_end_matches('=').trim_end().split_once('(')?;
 let name=name.trim().to_lowercase();
 let canonical=match name.as_str(){"exact"=>"exacto","diff"=>"derivar","integrate"=>"integrar","solve"=>"resolver","limit"=>"limite","expand"=>"expandir","simplify"=>"simplificar","root"=>"raiz","quad"=>"integral","ode"=>"edo","linsolve"=>"lineal","inv"=>"inversa","svd"=>"singulares","rank"=>"rango","det"=>"determinante","spectrum"=>"espectro","mean"=>"media","median"=>"mediana","std"=>"desviacion","summation"=>"suma","prod"=>"producto","gradient"=>"gradiente","implicit_diff"=>"parciales","apart"=>"fracciones","system"=>"sistema","evalf"=>"evaluar",_=>&name};
 let name=canonical;
 if !ORDENES.contains(&name){return None}
 // Dejar las operaciones de vectores con nombre a la hoja dimensional.
 // Un producto indexado sí contiene una variable y cuatro argumentos.
 if matches!(name,"media"|"mediana"|"desviacion"|"determinante"|"producto")
    && !args.contains([',',';']) && (args.contains('[') || args.trim().starts_with(char::is_alphabetic)){return None}
 Some(std::panic::catch_unwind(||{
 let args=args.strip_suffix(')').ok_or("Falta cerrar el paréntesis")?;
 let args=args.replace("**","^");
 let args=if !args.contains(';'){args.replace(',',";")}else{args};
 let name=if name=="integrar" && args.matches(';').count()==3{"integral"}else{name};
 let res=procesar(name,&args).map_err(|e|e.to_string())?;
 if res.len()>4000 || res.contains("NaN")||res.contains("inf"){return Err("Resultado no finito o demasiado largo".into())}
 Ok(res)
 }).unwrap_or_else(|_|Err("Operación no admitida. Revisa los datos.".into())))
}
fn procesar(name:&str,args:&str)->Result<String>{
 ensure!(args.len()<=1024,"Entrada muy larga");
 let fixed=args.replace('−',"-").replace(['×','·'],"*").replace('÷',"/").replace('²',"^2").replace('³',"^3");
 let p:Vec<_>=fixed.split(';').map(str::trim).collect();
 let arg=|i:usize|p.get(i).copied().filter(|s|!s.is_empty()).context("Faltan argumentos. Sepáralos con punto y coma");
 let val=|i|real(arg(i)?);
 let entero=|i|arg(i)?.parse::<usize>().context("Se requiere un entero positivo");
 let s=arg(0)?;
 let n=match name{
 "exacto"|"simplificar"|"expandir"|"gradiente"|"evaluar"=>1,
 "decimal"|"resolver"|"integrar"|"derivar"|"fracciones"=>2,
 "limite"|"parciales"=>3,"taylor"|"raiz"|"integral"|"suma"|"producto"|"sistema"=>4,
 "tridiag"|"edo"=>5,_=>p.len()};
 ensure!(p.len()==n,"Se esperaban {n} argumentos");
 match name{
  "exacto"=>{let mut ex=Exacto{s:s.as_bytes().to_vec(),i:0};let ans=ex.expr(1,0)?;
   ensure!(ex.i==s.len(),"Revisa los números y los operadores");return Ok(ans.to_string())}
  "tridiag"=>return tridiag(entero(0)?,val(1)?,val(2)?,val(3)?,val(4)?),
  "lineal"|"inversa"|"singulares"|"cholesky"|"determinante"|"rango"|"qr"=>{
    let rows=p.iter().map(|r|fila(r)).collect::<Result<Vec<_>>>()?;
    let (a,b)=if name=="lineal"{let (b,a)=rows.split_last().context("Falta el vector")?;(a,Some(b))}else{(&rows[..],None)};
    ensure!(!a.is_empty()&&a.len()<=64&&(1..=64).contains(&a[0].len()),"Usa entre 1 y 64 filas y columnas");
    let m=Matrix::from_rows(a)?;
    let res=match name{
      "lineal"=>{let rhs=b.context("Falta el vector")?;ensure!(rhs.len()==m.rows&&m.is_square(),"Dimensiones incompatibles");
       let x=m.lu()?.solve(rhs)?;let mut err=0f64;
       for (a,b) in m.mul_vec(&x)?.iter().zip(rhs){err=err.max(fin(a-b)?.abs());}
       format!("x ≈ {}, residuo máx. {err:.2e}",serie(&x)?)},
      "determinante"=>num(m.determinant()?)?,"rango"=>m.rank(1e-12).to_string(),"inversa"=>matriz(&m.inverse()?)?,
      "singulares"=>serie(&m.svd()?.singular_values)?,"qr"=>{let q=m.qr()?;format!("Q ≈ {}, R ≈ {}",matriz(&q.q())?,matriz(&q.r())?)},
      _=>{ensure!(m.is_square()&&(0..m.rows).all(|i|(0..i).all(|j|m.get(i,j)==m.get(j,i))),"Se requiere una matriz simétrica");matriz(&m.cholesky()?.l_factor())?}
    };return Ok(res)
  }
  "espectro"|"media"|"mediana"|"desviacion"=>{
    let data=p.iter().map(|x|real(x)).collect::<Result<Vec<_>>>()?;
    return match name{"espectro"=>serie(&crate::fft::magnitude_spectrum(&data)?),"media"=>num(crate::stats::mean(&data)?),"mediana"=>num(crate::stats::median(&data)?),_=>num(crate::stats::stddev(&data)?)}
  }
  _=>{}
 }
 let parse=|s:&str|->Result<Expr>{
   ensure!(s.len()<=192 && s.matches('(').count()<20 && s.matches('^').count()<10,"Expresión demasiado compleja para este comando");
   let e=if let Some((l,r))=s.split_once('='){Expr::sub(Parser::parse(l)?,Parser::parse(r)?)}else{Parser::parse(s)?};
   acotar(&e)?;Ok(e)
 };
 let e=parse(s)?;let var=p.get(1).copied().unwrap_or("x");
 let f=|x|eval(&e,&Context::standard().with(var,x)).unwrap_or(f64::NAN);
 let simp=|e:Expr|crate::simplify::simplify(&e).to_string();
 use crate::symbolic as sym;
 Ok(match name{
 "evaluar"=>num(eval(&e,&Context::standard())?)?,
 "decimal"=>{let digits=entero(1)?;ensure!((2..=100).contains(&digits)&&s.len()<=70&&s.matches('^').count()<=1,"Usa 2 a 100 cifras y una expresión breve");
 crate::bigdec::eval_decimal_rounded(&e,&Default::default(),digits)?.to_string()},
 "derivar"=>simp(sym::differentiate(&e,var)?),
 "integrar"=>format!("{} + C",simp(sym::integrate(&e,var)?)),
 "simplificar"=>simp(e),"expandir"=>simp(crate::poly::expand(&e)),
 "fracciones"=>simp(crate::apart::apart(&e,var)?),
 "gradiente"=>sym::gradient(&e)?.into_iter().map(|(v,r)|format!("{v} → {}",simp(r))).collect::<Vec<_>>().join(", "),
 "parciales"=>simp(sym::implicit_diff(&e,var,arg(2)?)?),
 "resolver"=>{let roots=crate::qsolve::solve_symbolic(&e,var)?;ensure!(!roots.is_empty(),"Sin raíces en el dominio admitido");
 roots.iter().map(|r|format!("{var} = {r}")).collect::<Vec<_>>().join(", ")},
 "limite"=>crate::limit::limit(&e,var,val(2)?)?.to_string(),
 "taylor"=>{let k=entero(3)?;ensure!(k<=10 && s.len()<=48,"Orden máximo 10 para funciones breves");simp(crate::taylor::taylor_series(&e,var,val(2)?,k)?)},
 "suma"|"producto"=>{let a=entero(2)?;let b=entero(3)?;ensure!(b>=a && b-a<=10000 && b<=1000000000,"Intervalo de índices no válido");
 let mut v=if name=="suma"{0.}else{1.};for i in a..=b{let y=fin(f(i as f64))?;v=if name=="suma"{v+y}else{v*y}}num(v)?},
 "raiz"=>{let (x,_)=crate::solver::brent(f,val(2)?,val(3)?,Default::default())?;let r=fin(f(x))?.abs();ensure!(r<1e-7,"No se ha podido validar la raíz");format!("{var} ≈ {}, residuo {r:.2e}",num(x)?)},
 "integral"=>{let a=val(2)?;let b=val(3)?;if a==b{"0".into()}else{num((b-a).signum()*crate::calculus::integrate_adaptive(f,a.min(b),a.max(b),1e-10,15)?)?}},
 "edo"=>{let k=entero(4)?;ensure!((1..=100000).contains(&k),"Usa de 1 a 100 000 pasos");let g=|t,y|eval(&e,&Context::standard().with("t",t).with("y",y)).unwrap_or(f64::NAN);
 num(crate::ode::rk4(g,val(1)?,val(2)?,val(3)?,k)?)?},
 "sistema"=>{let e2=parse(arg(1)?)?;let g=|v:&[f64]|{let c=Context::standard().with("x",v[0]).with("y",v[1]);vec![eval(&e,&c).unwrap_or(f64::NAN),eval(&e2,&c).unwrap_or(f64::NAN)]};
 let v=crate::solver::newton_system(g,&[val(2)?,val(3)?],Default::default())?;
 ensure!(g(&v).iter().all(|z|z.abs()<1e-7),"Sistema sin convergencia");format!("x ≈ {}, y ≈ {}",num(v[0])?,num(v[1])?)},
 _=>bail!("Orden desconocida")
 })
}
