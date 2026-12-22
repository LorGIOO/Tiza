//! GridCraft formula syntax, library functions and A1 addresses connected to Strix quantities.
use crate::{Worksheet, Value, Quantity as Q, Dim, CalcError, TableResult};
use gridcraft_core::{Array, Value as V};
pub use gridcraft_core::{CellRef,col_to_letters};
use gridcraft_formula::{Expr as E, BinOp as B, UnOp, FormulaLocale, SheetSel, RefKind};
use gridcraft_functions as fx;
use std::collections::{BTreeMap,HashMap,HashSet};
pub type Cells=BTreeMap<String,String>;
type R<T>=Result<T,&'static str>;
const UNIT:&str="#UNITS!";
const BAD:&str="#VALUE!";
const LIMIT:&str="#LIMIT!";
const REF:&str="#REF!";
const NUM:&str="#NUM!";
const NAME:&str="#NAME?";
const CYCLE:&str="#CYCLE!";
const DIV:&str="#DIV/0!";
const SEP:&str="  →  ";
#[derive(Clone,Debug,Default)]
struct Cell(V,Dim);
impl Cell{
 fn val(v:V)->Self{Self(v,Dim::NONE)}
 fn num(n:f64)->R<Self>{Self::quantity(Q::number(n))}
 fn quantity(q:Q)->R<Self>{
    if q.unc.is_some(){return Err("#UNC!")}
    if !q.value.is_finite(){return Err(NUM)}
    Ok(Self(V::Number(q.value),q.dim))
 }
 fn q(&self)->R<Q>{if matches!(self.0,V::Array(_)){return Err(BAD)}
   Ok(Q::new(self.0.to_number().map_err(|_|BAD)?,self.1))}
 fn logical(&self)->R<bool>{if self.1!=Dim::NONE{return Err(UNIT)} self.0.to_bool().map_err(|_|BAD)}
 fn display(&self,ws:&Worksheet)->String{
   if self.1==Dim::NONE{return self.0.display()}
   self.q().map(|q|crate::format_value(&Value::Scalar(q),ws.options())).unwrap_or_else(|_|BAD.into())
 }
}
struct Context;
impl fx::Ctx for Context{
 fn date_system(&self)->gridcraft_core::DateSystem{Default::default()}
 fn now_serial(&self)->f64{f64::NAN}
 fn random(&mut self)->f64{f64::NAN}
}
// The evaluator only exposes deterministic scalar functions. No file, network,
// random or clock inputs. Formulas use the values, never the displayed strings.
struct Grid<'a>{
 ws:&'a Worksheet, src:&'a Cells, seen:HashMap<CellRef,R<Cell>>, active:HashSet<CellRef>, remaining:usize,
}
/// Una fórmula con funciones en español (SUMA, SI, PROMEDIO…), escrita como la espera el
/// analizador: «;» entre argumentos y coma decimal. `None` si no lleva ninguna.
fn castellano(s:&str)->Option<String>{
 let es=FormulaLocale::Es;
 let chars:Vec<char>=s.chars().collect();
 let mut quoted=false;let mut word=String::new();let mut any=false;
 for &c in &chars{
   if c=='"'{quoted=!quoted;}
   if !quoted&&(c.is_alphanumeric()||c=='.'||c=='_'){word.push(c)}
   else{
     if c=='('&&!quoted&&!word.is_empty()&&!es.canonical_name(&word).eq_ignore_ascii_case(&word){any=true}
     word.clear();
   }
 }
 if !any{return None}
 let semi=s.contains(';');quoted=false;
 Some(chars.iter().enumerate().map(|(i,&c)|{
   if c=='"'{quoted=!quoted;}
   let digits=i>0&&chars[i-1].is_ascii_digit()&&chars.get(i+1).is_some_and(char::is_ascii_digit);
   match c{_ if quoted=>c,'.' if digits=>',',',' if !semi&&!digits=>';',_=>c}
 }).collect())
}
fn formula(s:&str)->R<E>{
 if s.len()>2048{return Err(LIMIT)}
 if let Some(t)=castellano(s){return gridcraft_formula::parse_input(&t,FormulaLocale::Es,|_|false).map_err(|_|"#SYNTAX!")}
 let mut text=String::new();let mut quoted=false;let spanish=s.contains(';');
 let chars:Vec<_>=s.chars().collect();
 for (i,&c)in chars.iter().enumerate(){
    if c=='"'{quoted=!quoted;}
    text.push(match c{
      ';' if !quoted=>',',
      ',' if spanish && !quoted && i>0 && chars[i-1].is_ascii_digit()&&chars.get(i+1).is_some_and(char::is_ascii_digit)=>'.',
      _=>c,
    });
 }
 gridcraft_formula::parse_input(&text,FormulaLocale::En,|_|false).map_err(|_|"#SYNTAX!")
}
fn binary(op:B,a:Cell,b:Cell)->R<Cell>{
 if matches!(op,B::Eq|B::Ne|B::Gt|B::Lt|B::Le|B::Ge){
    if a.1!=b.1{return Err(UNIT)}
    let ord=if a.0.is_empty()||b.0.is_empty(){gridcraft_core::compare_numbers(a.q()?.value,b.q()?.value)}
        else{gridcraft_core::compare(&a.0,&b.0)};
    return Ok(Cell::val(V::Bool(match op{B::Eq=>ord.is_eq(),B::Ne=>ord.is_ne(),B::Gt=>ord.is_gt(),B::Lt=>ord.is_lt(),B::Ge=>ord.is_ge(),_=>ord.is_le()})))
 }
 if op==B::Concat{
    if a.1!=Dim::NONE||b.1!=Dim::NONE{return Err(UNIT)}
    let s=a.0.to_text().map_err(|_|BAD)?+&b.0.to_text().map_err(|_|BAD)?;
    if s.len()>4096{return Err(LIMIT)}
    return Ok(Cell::val(V::text(s)))
 }
 let (x,y)=(a.q()?,b.q()?);
 let q=match op{
   B::Add|B::Sub=>{if x.dim!=y.dim{return Err(UNIT)}
      Q::new(gridcraft_core::arith::snap_add(x.value,if op==B::Add{y.value}else{-y.value}),x.dim)},
   B::Mul=>x.try_mul(y).map_err(|_|NUM)?,
   B::Div=>{if y.value==0.{return Err(DIV)} x.try_div(y).map_err(|_|NUM)?},
   B::Pow=>x.try_pow(y).map_err(|_|NUM)?,
   _=>return Err(BAD)
 };
 Cell::quantity(q)
}
impl Grid<'_>{
 fn cell(&mut self,addr:CellRef,d:usize)->R<Cell>{
    if let Some(v)=self.seen.get(&addr){return v.clone()}
    if d>96||self.remaining==0{return Err(LIMIT)}
    if !self.active.insert(addr){return Err(CYCLE)}
    self.remaining-=1;
    let v=self.src.get(&addr.a1()).map(|x|x.trim()).unwrap_or("");
    let res=if let Some(f)=v.strip_prefix('='){
       formula(f.trim()).and_then(|e|self.expr(&e,d+1)).and_then(|c|match c.0{
          V::Array(_)=>Err("#SPILL!"),V::Empty=>Cell::num(0.),_=>Ok(c)
       })
    }else if v.is_empty(){Ok(Cell::default())}
    else if let Some(t)=v.strip_prefix('\''){Ok(Cell::val(V::text(t)))}
    else if let Ok(n)=v.parse::<f64>(){Cell::num(n)}
    else if let Ok(n)=v.replace(',',".").parse::<f64>(){Cell::num(n)}
    else if v.starts_with(|c:char|c.is_ascii_digit()||matches!(c,'-'|'+'|'.')) && let Ok(Value::Scalar(q))=self.ws.eval_expr(v){Cell::quantity(q)}
    else{Ok(Cell::val(V::text(v)))};
    self.active.remove(&addr);
    if self.src.contains_key(&addr.a1()){self.seen.insert(addr,res.clone());}
    res
 }
 fn expr(&mut self,e:&E,d:usize)->R<Cell>{
    if d>96||self.remaining==0{return Err(LIMIT)}
    self.remaining-=1;
    let n=d+1;
    match e{
      E::Number(v)=>Cell::num(*v),E::Bool(v)=>Ok(Cell::val(V::Bool(*v))),
      E::Text(s)=>Ok(Cell::val(V::Text(s.clone()))),E::Missing=>Ok(Cell::default()),
      E::Name(s)=>{
         let scope=self.ws.scope();
         if let Some(q)=scope.get(s).or_else(||scope.iter().find(|(k,_)|k.eq_ignore_ascii_case(s)).map(|(_,x)|x)).and_then(Value::scalar){Cell::quantity(q)}
         else if let Ok(Value::Scalar(q))=self.ws.eval_expr(s){Cell::quantity(q)}
         else{Err(NAME)}
      },
      E::Paren(x)=>self.expr(x,n),
      E::Ref(r) if r.sheet==SheetSel::Current=>match r.kind{
          RefKind::Cell(a)=>self.cell(a.cell(),n),
          RefKind::Range(a,b)=>{
              let nr=(a.row.abs_diff(b.row)+1)as usize;let nc=(a.col.abs_diff(b.col)+1)as usize;
              if nr*nc>50000||nr*nc>self.remaining{return Err(LIMIT)}
              self.remaining-=nr*nc;
              let mut data=Vec::with_capacity(nr*nc);let mut dim=None;
              for row in a.row.min(b.row)..=a.row.max(b.row){for col in a.col.min(b.col)..=a.col.max(b.col){
                let c=self.cell(CellRef::new(row,col),n)?;
                if c.0.is_number()&&dim.replace(c.1).is_some_and(|x|x!=c.1){return Err(UNIT)}
                data.push(c.0);
              }}
              Ok(Cell(V::Array(Array::new(nr,nc,data).ok_or(BAD)?.into()),dim.unwrap_or_default()))
          }
          _=>Err(REF)
      },
      E::Unary(op,x)=>{let a=self.expr(x,n)?;match op{
         UnOp::Plus=>Cell::quantity(a.q()?),UnOp::Neg=>Cell::quantity(a.q()?.negate()),
         UnOp::Percent=>binary(B::Div,a,Cell::num(100.)?),_=>Err(BAD)
      }},
      E::Binary(op,x,y)=>binary(*op,self.expr(x,n)?,self.expr(y,n)?),
      E::Call(name,args)=>{
         let upper=name.to_ascii_uppercase();let name=match upper.as_str(){
             "SUMAR.SI"=>"SUMIF","CONTAR.SI"=>"COUNTIF","BUSCARV"=>"VLOOKUP","SI"=>"IF","SI.ERROR"=>"IFERROR","SUMA"=>"SUM","PROMEDIO"=>"AVERAGE",
             "REDONDEAR"=>"ROUND","RAIZ"=>"SQRT","POTENCIA"=>"POWER","CONTAR"=>"COUNT",
             "Y"=>"AND","O"=>"OR","NO"=>"NOT","MEDIANA"=>"MEDIAN","PRODUCTO"=>"PRODUCT",s=>s};
         if name=="IF"&&(2..=3).contains(&args.len()){
            return if self.expr(&args[0],n)?.logical()?{self.expr(&args[1],n)}else if args.len()==3{self.expr(&args[2],n)}else{Ok(Cell::val(V::Bool(false)))}
         }
         if name=="IFERROR"&&args.len()==2{return match self.expr(&args[0],n){Err(CYCLE)=>Err(CYCLE),Err(LIMIT)=>Err(LIMIT),Err(_)=>self.expr(&args[1],n),a=>a}}
         if name=="POWER"&&args.len()==2{return binary(B::Pow,self.expr(&args[0],n)?,self.expr(&args[1],n)?)}
         let mut vs=Vec::new();let mut dim=None;
         for (i,x)in args.iter().enumerate(){
           let a=self.expr(x,n)?;
           if a.0.is_number()||matches!(a.0,V::Array(_)){
             if i>0 && matches!(name,"ROUND"|"ROUNDDOWN"|"ROUNDUP"){if a.1!=Dim::NONE{return Err(UNIT)}}
             else if dim.replace(a.1).is_some_and(|z|z!=a.1){return Err(UNIT)}
           }
           if !matches!(name,"SUM"|"AVERAGE"|"COUNT"|"COUNTA"|"MIN"|"MAX"|"AND"|"OR"|"PRODUCT"|"SUMPRODUCT"|"MEDIAN"|"STDEV"|"STDEV.S"|"STDEV.P"|"VAR.S"|"VAR.P"|"COUNTIF"|"SUMIF"|"AVERAGEIF"|"LARGE"|"SMALL"|"VLOOKUP"|"MATCH"|"INDEX") && matches!(a.0,V::Array(_)){return Err(BAD)}
           vs.push(if matches!(x,E::Ref(_)){fx::Arg::reference(a.0)}else{fx::Arg::val(a.0)});
         }
         let mut dim=dim.unwrap_or_default();
         match name{
             "SUM"|"AVERAGE"|"MIN"|"MAX"|"ABS"|"ROUND"|"ROUNDUP"|"ROUNDDOWN"|"MEDIAN"|"STDEV"|"STDEV.S"|"STDEV.P"=>{},
             "COUNT"|"COUNTA"=>dim=Dim::NONE,
             "SQRT"=>dim=dim.try_root(2).map_err(|_|UNIT)?,
             _ if dim!=Dim::NONE=>return Err(UNIT),
             "NOT"|"AND"|"OR"|"PRODUCT"|"SUMPRODUCT"|"SIN"|"COS"|"TAN"|"PI"|"RADIANS"|"DEGREES"|"ASIN"|"ACOS"|"ATAN"|"ATAN2"|"LN"|"LOG"|"LOG10"|"EXP"|"MOD"|"INT"|"TRUNC"|"SIGN"|"CEILING"|"FLOOR"|"VAR.S"|"VAR.P"|"COUNTIF"|"SUMIF"|"AVERAGEIF"|"LARGE"|"SMALL"|"PMT"|"PV"|"FV"|"VLOOKUP"|"MATCH"|"INDEX"|"LEN"|"LEFT"|"RIGHT"|"MID"|"UPPER"|"LOWER"=>{},
             _=>return Err(NAME)
         }
         let spec=fx::lookup(name).ok_or(NAME)?;
         match fx::call(spec,&vs,&mut Context){V::Error(e)=>Err(e.as_str()),V::Array(_)=>Err("#SPILL!"),v=>Ok(Cell(v,dim))}
      }
      _=>Err(REF)
    }
 }
}

/// A sparse sheet is evaluated once per edit, resolving forward references recursively.
/// Only successful numeric values are made available to subsequent calculations.
pub fn calculate(ws:&mut Worksheet,src:&Cells)->Cells{
    let mut grid=Grid{ws,src,seen:HashMap::new(),active:HashSet::new(),remaining:500000};
    let mut shown=Cells::new();
    let mut exports=Vec::new();
    for (addr,raw)in src{
       let Some(a)=CellRef::parse(addr)else{continue};
       let v=grid.cell(a,0);
       let show=match v{
         Ok(c)=>{
           if matches!(c.0,V::Number(_)|V::Bool(_)) && let Ok(q)=c.q(){exports.push((a.a1(),q));}
           if raw.trim().starts_with('='){c.display(ws)}else{raw.clone()}
         },
         Err(e)=>e.to_string()
       };
       shown.insert(a.a1(),show);
    }
    let old:Vec<String>=ws.scope().iter().filter(|(k,_)|CellRef::parse(k).is_some_and(|a|a.a1()==*k)).map(|(k,_)|k.into()).collect();
    for name in old{ws.scope.remove(&name);}
    for (name,q) in exports{ws.define(&name,Value::Scalar(q));}
    shown
}
pub fn table(ws:&mut Worksheet,cells:&[Vec<String>])->TableResult{
   let mut src=Cells::new();
   for (r,row)in cells.iter().enumerate(){for(c,t)in row.iter().enumerate(){
      let t=t.trim();
      let raw=if t.starts_with('='){t.split_once(SEP).map_or(t,|(x,_)|x)}else{t};
      if !raw.is_empty(){src.insert(CellRef::new(r as u32,c as u32).a1(),raw.into());}
   }}
   let mut out=TableResult::default();
   for (addr,val) in calculate(ws,&src){
      let Some(p)=CellRef::parse(&addr)else{continue};
      let (r,c)=(p.row as usize,p.col as usize);
      let raw=&src[&addr];out.cells.push(addr);
      if raw.starts_with('='){
         if val.starts_with('#'){out.errors.push((r,c,CalcError::Syntax{pos:1,message:val.clone()}));}
         let new=format!("{raw}{SEP}{val}");
         if new!=cells[r][c]{out.updates.push((r,c,new));}
      }
   }
   out
}
