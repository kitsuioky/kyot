use std::io::{self,Write};
fn dim(s:&str)->Result<(u32,u8),String>{let (n,u)=if let Some(n)=s.strip_suffix("px"){(n,0)}else if let Some(n)=s.strip_suffix('c'){(n,1)}else if let Some(n)=s.strip_suffix('%'){(n,2)}else{(s,0)};let n=n.parse::<u32>().map_err(|_|format!("dimensão inválida: {s}"))?;if n==0||n>16384||(u==2&&n>100){return Err(format!("dimensão inválida: {s}"))}Ok((n,u))}
pub fn run(args:&[String])->Result<(),String>{
 let(mut w,mut h,mut center,mut fit,mut clear,mut demo)=((0,0),(0,0),0,0,false,false);let mut files=vec![];let mut it=args.iter();
 while let Some(a)=it.next(){match a.as_str(){"-w"|"--width"=>w=dim(it.next().ok_or("falta largura")?)?,"-h"|"--height"=>h=dim(it.next().ok_or("falta altura")?)?,"--center"=>center=1,"--responsive"=>{},"--fullscreen"=>{w=(100,2);h=(100,2)},"--fit"=>fit=match it.next().map(String::as_str){Some("contain")=>0,Some("stretch")=>1,_=>return Err("use contain ou stretch".into())},"--clear"=>clear=true,"--demo"=>demo=true,"--help"=>{println!("kyot img FOTO [-w 400px|50%|30c] [-h TAM] [--center] [--fit contain|stretch] [--clear] [--demo]");return Ok(())},_ if a.starts_with('-')=>return Err(format!("opção desconhecida: {a}")),_=>files.push(a)}}
 let mut out=io::stdout().lock();let mut send=|s:&str|write!(out,"\x1b_KGP1;{s}\x1b\\").map_err(|e|e.to_string());
 if clear {send("clear")?;return Ok(())}if files.is_empty()&&!demo{return Err("use kyot img --help".into())}
 let mut items=vec![];if demo{items.push(super::demo_png());}for f in files{let meta=std::fs::metadata(f).map_err(|e|e.to_string())?;if meta.len()>24*1024*1024{return Err("arquivo grande demais".into())}items.push(std::fs::read(f).map_err(|e|e.to_string())?);}
 for bytes in items {send(&format!("begin;{};{};{};{};{center};{fit}",w.0,w.1,h.0,h.1))?;let b=crate::b64::encode(&bytes);for c in b.as_bytes().chunks(4096){send(&format!("data;{}",std::str::from_utf8(c).unwrap()))?;}send("end")?;}drop(send);out.flush().map_err(|e|e.to_string())
}
