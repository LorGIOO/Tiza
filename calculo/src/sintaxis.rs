//! Syntax lowering only. No interpreter, file access or code execution.

/// A top-level conditional with an optional assignment and optional evaluation suffix.
pub fn ramas(s:&str)->Option<(&str,&str,&str,&str,&str)>{
 let i=*puntos(s," if ").first()?;let j=i+4+*puntos(&s[i+4..]," else ").first()?;
 let (mut start,mut end)=(0,s.len());
 for k in puntos(s,"="){
  if s[..k].ends_with(['!','=','<','>'])||s[k+1..].starts_with('='){continue}
  if k<i{start=k+1}else if k>j{end=k;break}
 }
 let vals=(&s[..start],s[start..i].trim(),s[i+4..j].trim(),s[j+6..end].trim(),&s[end..]);
 if [vals.1,vals.2,vals.3].iter().any(|v|v.is_empty()||v.contains(" if ")){None}else{Some(vals)}
}
pub fn comando_tex(s:&str)->Option<String>{
 let s=s.trim().trim_end_matches('=').trim_end();
 if s.len()>1024{return None}
 let plain=s.replace(r"\left","").replace(r"\right","").replace(r"\,"," ").replace(r"\cdot","*");
 let t=plain.trim();
 for (start,operator) in [(r"\frac{d}{d","diff"),(r"\dfrac{d}{d","diff"),(r"\frac{\partial}{\partial","diff")]{
    if let Some(after)=t.strip_prefix(start){
       let (var,f)=after.split_once('}')?;let var=var.trim();
       if !var.is_empty() && var.chars().all(char::is_alphabetic)&& !f.trim().is_empty(){return Some(format!("{operator}({}; {var})",f.trim()))}
    }
 }
 if let Some(rest)=t.strip_prefix(r"\int"){
    let f=rest.trim();
    if !f.starts_with(['_','^']) {let (body,var)=f.rsplit_once('d')?;
      let var=var.trim();
      if var.len()==1&&var.chars().all(char::is_alphabetic)&&!body.trim().is_empty(){return Some(format!("integrate({}; {var})",body.trim()))}
    }
 }
 if let Some(rest)=t.strip_prefix(r"\lim_{"){
    let (a,f)=rest.split_once('}')?;let (x,v)=a.split_once(r"\to")?;
    if v.trim().parse::<f64>().is_ok(){return Some(format!("limit({}; {}; {})",f.trim(),x.trim(),v.trim()))}
 }
 None
}
pub fn necesita_resultado(s:&str)->bool{
 let mut d=0i32;
 for ch in s.split(" if ").next().unwrap_or(s).chars(){
    match ch{'('| '['|'{'=>d+=1,')'|']'|'}'=>d-=1,'='|'<'|'>'|'≤'|'≥'|'≠' if d==0=>return false,_=>{}}
 }
 !s.ends_with('=')&&!s.is_empty()
}
pub fn por_tramos(s:&str,es:bool)->Option<String>{
 if !s.contains(" if ") || s.len()>900{return None}
 let mut start=0;let mut end=s.len();let first=*puntos(s," if ").first()?;let last=*puntos(s," else ").last()?;
 for i in puntos(s,"="){
    if s[..i].ends_with(['!','=','<','>'])||s[i+1..].starts_with('='){continue}
    if i<first{start=i+1}else if i>last{end=i;break}
 }
 let mut rest=&s[start..end];let mut rules=Vec::new();
 while let Some(i)=puntos(rest," if ").first().copied(){
    let tail=&rest[i+4..];let j=*puntos(tail," else ").first()?;
    let cond=tail[..j].trim().replace("==","=").replace("!=","≠").replace("<=","≤").replace(">=","≥")
       .replace(" and "," ∧ ").replace(" or "," ∨ ").replace("not ","¬");
    if rules.len()>=8||cond.is_empty(){return None}
    rules.push((rest[..i].trim(),cond));rest=tail[j+6..].trim();
 }
 if rest.is_empty()||rules.is_empty(){return None}
 let other=if es{"sino"}else{"otherwise"};
 let mut rows=Vec::new();
 let mut previous:Option<String>=None;
 for (value,cond) in &rules{
    let condition=match &previous{None=>cond.clone(),Some(prev)=>format!("({prev})∧({cond})")};
    rows.push(format!("{value},&{condition}"));
    let mut neg=format!("¬({cond})");
    if !cond.contains(['∧','∨','¬'])&&cond.matches(['<','>','=','≤','≥','≠']).count()==1{
     for (op,inverse) in [('<','≥'),('>','≤'),('≥','<'),('≤','>'),('=','≠'),('≠','=')]{
      if let Some((l,r))=cond.split_once(op){neg=format!("{}{inverse}{}",l.trim(),r.trim());break;}
     }
    }
    previous=Some(if let Some(prev)=previous{format!("({prev})∧({neg})")}else{neg});
 }
 let final_cond=previous.as_deref().filter(|v|v.len()<=38).unwrap_or(other);
 rows.push(format!("{rest},&{final_cond}"));
 Some(format!("{}├{{█({})┤{}",&s[..start],rows.join("@"),&s[end..]).replace("**","^").replace('*',"·"))
}
fn puntos(s:&str,pat:&str)->Vec<usize>{
 let mut d=0i32;
 let mut v=vec![];
 for(i,c) in s.char_indices(){
  if d==0&&s[i..].starts_with(pat){v.push(i);}
  match c{'('| '['=>d+=1,')'|']'=>d-=1,_=>{}}
 }
 v
}
fn bool_expr(s:&str,depth:usize)->Option<String>{
 if depth>40{return None}
 let s=s.trim();
 for (op,or) in [(" or ",true),(" and ",false)] {
  if let Some(i)=puntos(s,op).first().copied(){
   let a=bool_expr(&s[..i],depth+1)?;let b=bool_expr(&s[i+op.len()..],depth+1)?;
   return Some(if or{format!("si({a};1;si({b};1;0))=1")}else{format!("si({a};si({b};1;0);0)=1")})
  }
 }
 if let Some(rest)=s.strip_prefix("not "){return Some(format!("si({};0;1)=1",bool_expr(rest,depth+1)?))}
 if s.starts_with('(')&&s.ends_with(')')&&puntos(s,"(").len()==1{return bool_expr(&s[1..s.len()-1],depth+1)}
 if s=="True"{return Some("1=1".into())} if s=="False"{return Some("0=1".into())}
 let a=s.replace("==","=").replace("!=","≠");
 if !a.contains(['<','>','=','≤','≥','≠']){return Some(format!("{a}≠0"))}
 Some(a)
}
fn lower(s:&str,depth:usize)->Option<String>{
 if depth>40{return None}
 if let Some(i)=puntos(s," if ").first().copied(){
  let rest=&s[i+4..];let j=puntos(rest," else ").first().copied()?;
  let a=lower(s[..i].trim(),depth+1)?;
  let cond=bool_expr(&rest[..j],depth+1)?;
  let b=lower(rest[j+6..].trim(),depth+1)?;
  return Some(format!("si({cond};{a};{b})"))
 }
 let mut out=String::new();let mut d=0;let mut l=0;
 for(i,c)in s.char_indices(){
  if c=='(' {if d==0{out.push_str(&s[l..=i]);l=i+1;}d+=1}
  if c==')' {d-=1;if d==0{out.push_str(&lower(&s[l..i],depth+1)?);out.push(')');l=i+1;}}
 }
 out.push_str(&s[l..]);Some(out)
}
pub fn normalizar(s:&str)->Option<String>{
 if s.len()>4096 || (!s.contains(" if ")&&!s.contains("**")){return None}
 let s=s.replace("**","^");
 if !s.contains(" if "){return Some(s)}
 let mut out=String::new();let mut l=0;
 for i in puntos(&s,"="){
  if s[..i].ends_with(['!','=','<','>'])||s[i+1..].starts_with('='){continue}
  out.push_str(&lower(&s[l..i],0)?);out.push('=');l=i+1
 }
 out.push_str(&lower(&s[l..],0)?);Some(out)
}
