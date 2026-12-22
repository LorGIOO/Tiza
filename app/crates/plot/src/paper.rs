//! Technical plots in native paper coordinates. One sampling path for SVG,
//! the document, the board and PGFPlots export.
use crate::{Plot,PlotPrim as P, PlotAnchor as A, PlotRendered};
use strix_calc::{Worksheet,Value,Quantity,grid::CellRef};
use serde::{Deserialize,Serialize};
use std::fmt::Write;
type Pt=(f64,f64);
type C=[u8;3];
#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub struct Paper {
 pub kind:u8,pub expr:String,pub horizontal:String,pub vertical:String,
 pub line:C,pub axes:C,pub guides:C,pub background:C,pub shade:C,
 pub weight:f64,pub size:f64,pub marks:bool,pub dashed:bool,pub boxed:bool,
 pub samples:usize,pub azimuth:f64,pub elevation:f64,pub z_label:String,
}
impl Default for Paper{
 fn default()->Self{Self{kind:0,expr:"sin(x)".into(),horizontal:"A1:A12".into(),vertical:"B1:B12".into(),
 line:[32;3],axes:[39;3],guides:[222;3],background:[255;3],shade:[232;3],weight:0.46,size:2.55,marks:false,dashed:false,boxed:true,
 samples:36,azimuth:36.,elevation:28.,z_label:"z".into()}}
}
impl Paper{
 pub fn plot(kind:u8)->Plot{
   let mut sty=Self{kind,..Self::default()};
   if kind>=4{sty.expr="sin(x)*cos(y)".into();}
   Plot{auto_range:true,width:142.,height:89.,paper:Some(sty),series:vec![],..Default::default()}
 }
 fn clean(&self)->Self{
    let mut t=self.clone();t.samples=t.samples.clamp(6,64);
    t.size=t.size.clamp(1.5,4.2);t.weight=t.weight.clamp(0.1,2.4);
    t.azimuth=t.azimuth.clamp(-180.,180.);t.elevation=t.elevation.clamp(5.,85.);
    t.z_label=t.z_label.chars().take(32).collect();t
 }
}
fn range(s:&str)->Option<Vec<String>>{
 let (a,b)=s.trim().split_once(':').unwrap_or((s,s));
 let (a,b)=(CellRef::parse(&a.trim().to_ascii_uppercase())?,CellRef::parse(&b.trim().to_ascii_uppercase())?);
 if a.row!=b.row&&a.col!=b.col{return None}
 let n=a.row.abs_diff(b.row)+a.col.abs_diff(b.col);
 if n>4095{return None}
 Some((0..=n).map(|i|{
    let f=|u:u32,v:u32|if u<v{u+i}else if u>v{u-i}else{u};
    CellRef::new(f(a.row,b.row),f(a.col,b.col)).a1()
 }).collect())
}
type Sample=(f64,f64,f64);
fn data(p:&Plot,t:&Paper,ws:Option<&Worksheet>)->Result<Vec<Sample>,String>{
 let mut samples=Vec::new();
 if matches!(t.kind,1..=3){
    let ws=ws.ok_or("Selecciona dos rangos con datos numéricos.")?;
    let x=range(&t.horizontal).ok_or("Rango X incorrecto")?;
    let y=range(&t.vertical).ok_or("Rango Y incorrecto")?;
    if x.len()!=y.len(){return Err("Los rangos deben tener igual longitud.".into())}
    let mut dims=None;
    for (a,b)in x.iter().zip(&y){
      let get=|s:&str|ws.scope().get(s).and_then(Value::scalar);
      if let(Some(u),Some(v))=(get(a),get(b)){
        if dims.replace((u.dim,v.dim)).is_some_and(|d|d!=(u.dim,v.dim)){return Err("Unidades incompatibles entre puntos.".into())}
        samples.push((u.value,v.value,0.));
      }else if !samples.is_empty(){samples.push((f64::NAN,f64::NAN,0.));}
    }
 }else{
    if t.expr.len()>512{return Err("Expresión demasiado larga".into())}
    let mut ws=ws.cloned().unwrap_or_default();
    let surface=t.kind>=4;
    let n=if surface{t.samples}else{t.samples*12};
    let expr=t.expr.replace("**","^");
    for j in 0..=if surface{n}else{0}{
      let y=p.y_min+(p.y_max-p.y_min)*j as f64/n as f64;
      if surface{ws.define("y",Value::Scalar(Quantity::number(y)));}
      for i in 0..=n{
       let x=p.x_min+(p.x_max-p.x_min)*i as f64/n as f64;
       ws.define("x",Value::Scalar(Quantity::number(x)));
       let v=ws.eval_expr(&expr).ok().and_then(|v|v.scalar()).map_or(f64::NAN,|q|q.value);
       samples.push(if surface{(x,y,v)}else{(x,v,0.)});
      }
    }
 }
 if !samples.iter().any(|&(x,y,z)|x.is_finite()&&y.is_finite()&&z.is_finite()){return Err("Sin valores. Revisa la expresión, las variables o el rango.".into())}
 Ok(samples)
}
fn path(pts:Vec<Pt>,width:f64,color:C,fill:Option<C>,dashed:bool)->P{
 P::Path{pts,closed:fill.is_some(),stroke:Some((color,width)),fill,dash:if dashed{vec![1.9,1.2]}else{vec![]}}
}
fn line(v:&mut Vec<P>,a:Pt,b:Pt,w:f64,c:C){v.push(path(vec![a,b],w,c,None,false));}
fn label(v:&mut Vec<P>,pt:Pt,text:&str,anchor:A,t:&Paper){
 v.push(P::Text{at:pt,text:text.to_owned(),height:t.size,bold:false,anchor,color:t.axes});
}
fn limits(it:impl Iterator<Item=f64>)->Pt{
 let (mut a,mut b)=(f64::INFINITY,f64::NEG_INFINITY);
 for v in it.filter(|x|x.is_finite()){a=a.min(v);b=b.max(v)}
 if (b-a).abs()<1e-14{(a-1.,b+1.)}else{(a,b)}
}
fn tick(x:f64)->String{
 if x.abs()<1e-12{"0".into()}else if x.abs()<0.001||x.abs()>=10000.{format!("{x:.1e}")}else{format!("{x:.4}").trim_end_matches('0').trim_end_matches('.').into()}
}
fn ticks(a:f64,b:f64,n:f64)->Vec<f64>{
 let raw=(b-a)/n;let pow=10f64.powf(raw.log10().floor());
 let step=pow*[1.,2.,2.5,5.,10.].into_iter().find(|f|pow*f>=raw).unwrap_or(10.);
 (0..32).map(|i|((a/step).ceil()+i as f64)*step).take_while(|&x|x<=b+step*1e-9).collect()
}
pub fn render(p:&Plot,ws:Option<&Worksheet>,style:&Paper)->PlotRendered{
 let t=&style.clean();
 let (w,h)=(p.width.max(70.),p.height.max(46.));
 let mut out=PlotRendered{size:(w,h),..Default::default()};let v=&mut out.prims;
 v.push(P::Rect{rect:[0.,0.,w,h],fill:Some(t.background),stroke:None});
 let data=match data(p,t,ws){Ok(d)=>d,Err(msg)=>{label(v,(w/2.,h/2.),&msg,A::Center,t);out.errors.push(msg);return out}};
 let top=if p.title.is_empty(){6.}else{11.};
 if !p.title.is_empty(){label(v,(w/2.,5.),&p.title,A::Center,t);}
 if t.kind==4{
   let (z0,z1)=limits(data.iter().map(|p|p.2));
   let a=t.azimuth.to_radians();let e=t.elevation.to_radians();
   let project=|x:f64,y:f64,z:f64|{
      let (x,y,z)=(x-0.5,y-0.5,z-0.5);
      let front=x*a.sin()+y*a.cos();
      (w*0.5+(x*a.cos()-y*a.sin())*(w-26.)/1.45,(h+top-6.)/2.+(front*e.sin()-z*e.cos()*0.72)*(h-top-13.)/1.62,front)
   };
   let to=|x,y,z|{let(u,v,_)=project(x,y,z);(u,v)};
   if p.grid{for i in 0..=5{let s=i as f64/5.;line(v,to(s,0.,0.),to(s,1.,0.),0.15,t.guides);line(v,to(0.,s,0.),to(1.,s,0.),0.15,t.guides);}}
   let mut faces=Vec::new();let n=t.samples;
   for i in 0..n{for j in 0..n{
      let mut pts=vec![];let(mut depth,mut val)=(0.,0.);
      for(k,l)in [(i,j),(i+1,j),(i+1,j+1),(i,j+1)]{
         let z=(data[l*(n+1)+k].2-z0)/(z1-z0);if !z.is_finite(){break}
         let(x,y,d)=project(k as f64/n as f64,l as f64/n as f64,z);pts.push((x,y));depth+=d;val+=z/4.;
      }
      if pts.len()==4{
        let fill=std::array::from_fn(|k|(t.shade[k]as f64*val+t.line[k]as f64*(1.-val))as u8);
        faces.push((depth,path(pts,t.weight*0.28,t.line,Some(fill),false)));
      }
   }}
   faces.sort_by(|x,y|x.0.total_cmp(&y.0));v.extend(faces.into_iter().map(|p|p.1));
   for (u,s)in [(0.,tick(p.x_min)),(1.,tick(p.x_max))]{let(x,y)=to(u,1.,0.);label(v,(x,y+4.),&s,A::Center,t);}
   for (u,s)in [(0.,tick(p.y_min)),(1.,tick(p.y_max))]{let(x,y)=to(1.,u,0.);label(v,(x+4.,y+1.),&s,A::Left,t);}
   let a=to(0.,1.,0.);line(v,a,to(1.,1.,0.),0.24,t.axes);line(v,to(1.,0.,0.),to(1.,1.,0.),0.24,t.axes);
   line(v,a,to(0.,1.,1.),0.24,t.axes);
   for j in 0..=2{let u=j as f64/2.;let(x,y)=to(0.,1.,u);label(v,(x-1.6,y),&tick(z0+u*(z1-z0)),A::Right,t);}
   let(x,y)=to(0.,1.,1.);label(v,(x,y-4.),&t.z_label,A::Center,t);
   let(x,y)=to(0.5,1.,0.);label(v,(x,y+6.),&p.x_label,A::Center,t);
   let(x,y)=to(1.,0.5,0.);label(v,(x+5.,y+3.),&p.y_label,A::Center,t);
   out.range=[p.x_min,p.x_max,p.y_min,p.y_max];out.viewport=[0.,0.,w,h];return out
 }

 let (mut x0,mut x1)=limits(data.iter().map(|d|d.0));
 let (mut y0,mut y1)=limits(data.iter().map(|d|d.1));
 if matches!(t.kind,1..=3){
    let pad=(x1-x0)*if t.kind==3{(0.65/(data.len().max(2)-1)as f64).max(0.03)}else{0.04};
    x0-=pad;x1+=pad;
 }
 if t.kind==3{y0=y0.min(0.);y1=y1.max(0.);}
 let pad=(y1-y0)*0.07;
 if t.kind<4{y0-=pad;y1+=pad;}
 if t.kind==0&&!p.auto_range{y0=p.y_min;y1=p.y_max}
 if !(x1-x0).is_finite()||!(y1-y0).is_finite()||x1<=x0||y1<=y0{
   out.errors.push("Escala no válida".into());return out
 }
 let (left,right,bottom)=(18.,w-6.,h-14.);
 let xx=|x:f64|left+(x-x0)/(x1-x0)*(right-left);
 let yy=|y:f64|bottom-(y-y0)/(y1-y0)*(bottom-top);
 out.range=[x0,x1,y0,y1];out.viewport=[left,top,right-left,bottom-top];
 if t.kind==5||t.kind==6{
   let (z0,z1)=limits(data.iter().map(|v|v.2));let n=t.samples;
   for i in 0..n{for j in 0..n{
      let k=j*(n+1)+i;
      let q=[data[k],data[k+1],data[k+n+2],data[k+n+1]];
      if q.iter().any(|d|!d.2.is_finite()){continue}
      if t.kind==5{
        let val=((q.iter().map(|d|d.2).sum::<f64>()/4.-z0)/(z1-z0)).clamp(0.,1.);
        let fill=std::array::from_fn(|k|(t.shade[k]as f64*(1.-val)+t.line[k]as f64*val)as u8);
        v.push(P::Rect{rect:[xx(q[0].0),yy(q[2].1),(right-left)/n as f64+0.02,(bottom-top)/n as f64+0.02],fill:Some(fill),stroke:None});
      }else{
        for j in 1..10{
          let level=z0+(z1-z0)*j as f64/10.;
          let mut cuts=Vec::new();
          for k in 0..4{
            let(a,b)=(q[k],q[(k+1)%4]);
            if (a.2<level)!=(b.2<level){
               let f=(level-a.2)/(b.2-a.2);
               cuts.push((xx(a.0+f*(b.0-a.0)),yy(a.1+f*(b.1-a.1))));
            }
          }
          for edge in cuts.chunks_exact(2){line(v,edge[0],edge[1],t.weight*0.68,t.line)}
        }
      }
   }}
   label(v,(right,h-3.),&format!("{}  {} … {}",t.z_label,tick(z0),tick(z1)),A::Right,t);
 }
 for x in ticks(x0,x1,7.){
   let u=xx(x);
   if p.grid&&t.kind!=5{line(v,(u,top),(u,bottom),0.14,t.guides)}
   line(v,(u,bottom),(u,bottom-1.6),0.22,t.axes);
   if t.boxed{line(v,(u,top),(u,top+1.6),0.22,t.axes)}
   label(v,(u,bottom+4.),&tick(x),A::Center,t);
 }
 for y in ticks(y0,y1,5.){
   let u=yy(y);
   if p.grid&&t.kind!=5{line(v,(left,u),(right,u),0.14,t.guides)}
   line(v,(left,u),(left+1.6,u),0.22,t.axes);
   if t.boxed{line(v,(right,u),(right-1.6,u),0.22,t.axes)}
   label(v,(left-2.,u),&tick(y),A::Right,t);
 }
 label(v,((left+right)*0.5,h-3.5),&p.x_label,A::Center,t);
 label(v,(left-3.,top-3.),&p.y_label,A::Right,t);
 line(v,(left,top),(left,bottom),0.26,t.axes);line(v,(left,bottom),(right,bottom),0.26,t.axes);
 if t.boxed{line(v,(left,top),(right,top),0.26,t.axes);line(v,(right,top),(right,bottom),0.26,t.axes)}
 if t.kind>=4{return out}
 let mut prev:Option<Pt>=None;let mut segment=vec![];
 let flush=|seg:&mut Vec<Pt>,v:&mut Vec<P>|{
   if seg.len()>1{v.push(path(std::mem::take(seg),t.weight,t.line,None,t.dashed))}else{seg.clear()}
 };
 let count=data.iter().filter(|d|d.0.is_finite()).count();
 for (i,&(x,y,_))in data.iter().enumerate(){
    if !x.is_finite()||!y.is_finite()||y<y0||y>y1{flush(&mut segment,v);prev=None;continue}
    let pt=(xx(x),yy(y));
    if t.kind==3{
       let bw=((right-left)*0.62/count.max(1)as f64).clamp(0.07,15.);
       v.push(P::Rect{rect:[pt.0-bw*0.5,pt.1.min(yy(0.)),bw,(pt.1-yy(0.)).abs()],fill:Some(t.shade),stroke:Some((t.line,t.weight*0.6))});
    }else{
       if t.kind!=2{
         if t.kind==0&&prev.is_some_and(|a|(pt.1-a.1).abs()>(bottom-top)*0.65){flush(&mut segment,v)}
         segment.push(pt);
       }
       if t.kind==2 || t.marks && (t.kind!=0||i%12==0)||count==1{
         v.push(P::Dot{at:pt,r:t.weight+0.38,fill:t.line,stroke:None});
       }
    }
    prev=Some(pt);
 }
 flush(&mut segment,v);out
}
fn tex_text(s:&str)->String{
 s.chars().filter(|c|c.is_alphanumeric()||" ().,+-=/".contains(*c)).take(80).collect()
}
pub fn pgf(p:&Plot,ws:&Worksheet)->Result<String,String>{
 let p=&p.clone().sanitized();let t=&p.paper.as_ref().ok_or("Estilo")?.clean();
 let list=data(p,t,Some(ws))?;
 let mut s=String::from("\\documentclass[tikz,border=2mm]{standalone}\n\\usepackage{pgfplots}\n\\pgfplotsset{compat=1.18}\n\\begin{document}\n\\begin{tikzpicture}\n");
 for(name,c)in [("trazo",t.line),("ejes",t.axes),("relleno",t.shade),("guia",t.guides),("fondo",t.background)]{
   let _=writeln!(s,"\\definecolor{{{name}}}{{RGB}}{{{},{},{}}}",c[0],c[1],c[2]);
 }
 let _=write!(s,"\\begin{{axis}}[width={}mm,height={}mm,title={{{}}},xlabel={{{}}},ylabel={{{}}},axis background/.style={{fill=fondo}},axis line style={{ejes}},grid style={{guia}},tick align=inside,unbounded coords=jump",p.width,p.height,tex_text(&p.title),tex_text(&p.x_label),tex_text(&p.y_label));
 if p.grid{s.push_str(",grid=major");}
 if t.kind>=4{let _=write!(s,",zlabel={{{}}},view={{{}}}{{{}}},colormap={{gris}}{{color=(trazo) color=(relleno)}}",tex_text(&t.z_label),if t.kind==4{t.azimuth}else{0.},if t.kind==4{t.elevation}else{90.});}
 if t.kind==0 && !p.auto_range{let _=write!(s,",ymin={},ymax={}",p.y_min,p.y_max);}
 s.push_str("]\n");
 if t.kind>=4{let _=write!(s,"\\addplot3[surf,mesh/cols={},shader=faceted",t.samples+1);}
 else{
    let _=write!(s,"\\addplot[trazo,line width={}mm,mark={}",t.weight,if t.kind==2||t.marks{"*"}else{"none"});
    if t.dashed{s.push_str(",dashed");}if t.kind==2{s.push_str(",only marks");}if t.kind==3{s.push_str(",ybar,fill=relleno");}
 }
 s.push_str("] coordinates {\n");
 for (x,y,z) in list{
  if t.kind>=4{let _=writeln!(s,"({x},{y},{z})");}else if x.is_finite()&&y.is_finite(){let _=writeln!(s,"({x},{y})");}else{s.push_str("(nan,nan)\n");}
 }
 s.push_str("};\n\\end{axis}\n\\end{tikzpicture}\n\\end{document}\n");Ok(s)
}
