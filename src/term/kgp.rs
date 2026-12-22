use super::{Term, Image, Placement};
#[derive(Clone, Copy, Debug)]
pub struct Sizing { pub w: u32, pub h: u32, pub wu: u8, pub hu: u8, pub center: bool, pub fit: u8 }
impl Sizing {
    pub fn size(self, iw:u32, ih:u32, aw:f32, ah:f32, cw:f32, ch:f32) -> (f32,f32) {
        let dim = |n:u32,u:u8,a:f32,c:f32| match u { 1=>n as f32*c, 2=>n as f32*a/100., _=>n as f32 };
        let (w,h)=(dim(self.w,self.wu,aw,cw),dim(self.h,self.hu,ah,ch));
        let (iw,ih)=(iw.max(1) as f32,ih.max(1) as f32);
        let (mut x,mut y)=match (self.w>0,self.h>0) { (true,true) if self.fit==1=>(w,h), (true,true)=>{let s=(w/iw).min(h/ih);(iw*s,ih*s)}, (true,false)=>(w,w*ih/iw), (false,true)=>(h*iw/ih,h), _=>(iw,ih) };
        let s=(aw.max(1.)/x.max(1.)).min(ah.max(1.)/y.max(1.)).min(1.); x*=s;y*=s;(x.max(1.),y.max(1.))
    }
}
pub struct Transfer { sizing:Sizing, data:Vec<u8> }
impl Term {
    // Keep blank rows owned by inline KGP images in sync with rendered size.
    // Text following the image (including the prompt) moves together with that space.
    pub(super) fn resize_image_space(&mut self, lines: &mut Vec<Vec<super::Cell>>, cursor: &mut usize, cols: usize, rows: usize) {
        let (cw, ch) = (self.cell_px.0.max(1) as f32, self.cell_px.1.max(1) as f32);
        let mut order: Vec<usize> = self.placements.iter().enumerate()
            .filter(|(_, p)| !p.alt && p.reserved_rows > 0).map(|(i, _)| i).collect();
        order.sort_by_key(|&i| self.placements[i].abs);
        for i in order {
            let p = &self.placements[i];
            let (_, w, h) = p.geometry(cols, rows, self.cell_px);
            let new_rows = (h/ch).ceil() as usize;
            let old_end = p.abs + p.reserved_rows as isize;
            let new_end = p.abs + new_rows as isize;
            self.placements[i].cols = (w/cw).ceil() as usize;
            self.placements[i].rows = new_rows;
            if old_end <= 0 || old_end as usize > lines.len() || new_end < 0 { continue; }
            let end = old_end as usize;
            let delta = new_end - old_end;
            if delta < 0 {
                let start = new_end as usize;
                // Never erase text written over the image's reserved area.
                if !lines[start..end].iter().all(|r| r.iter().all(|c|
                    c.ch == ' ' && c.bg == super::Color::Default && c.attrs == 0)) { continue; }
                lines.drain(start..end);
            } else if delta > 0 {
                lines.splice(end..end, std::iter::repeat(vec![super::Cell::blank(super::Color::Default); self.cols])
                    .take(delta as usize));
            }
            self.placements[i].reserved_rows = new_rows;
            self.shift_layout_rows(end, delta);
            if *cursor >= end { *cursor = (*cursor as isize + delta).max(0) as usize; }
            else if delta < 0 && *cursor as isize >= new_end {
                *cursor = new_end.saturating_sub(1).max(0) as usize;
            }
            for (j, other) in self.placements.iter_mut().enumerate() {
                if j != i && !other.alt && other.abs >= old_end { other.abs += delta; }
            }
        }
    }

    pub(super) fn kgp_command(&mut self,p:&[u8]) {
        let Ok(s)=std::str::from_utf8(p) else {return};
        let parts:Vec<_>=s.split(';').collect();
        match parts.as_slice() {
            ["clear"]=>{
                self.kgp_pending=None;
                let alt=self.alt;
                let ids:Vec<_>=self.placements.iter().filter(|p| p.alt==alt).map(|p|p.image).collect();
                self.placements.retain(|p| p.alt!=alt);
                for id in ids {
                    if !self.placements.iter().any(|p|p.image==id) {
                        if let Some(image)=self.images.remove(&id) { self.img_bytes-=image.rgba.len(); }
                    }
                }
            },
            ["begin",w,wu,h,hu,center,fit]=>{
                self.kgp_pending=None;
                let (Ok(w),Ok(wu),Ok(h),Ok(hu),Ok(center),Ok(fit))=(w.parse::<u32>(),wu.parse::<u8>(),h.parse::<u32>(),hu.parse::<u8>(),center.parse::<u8>(),fit.parse::<u8>()) else{return};
                if w>16384||h>16384||wu>2||hu>2||center>1||fit>1{return}
                self.kgp_pending=Some(Transfer{sizing:Sizing{w,h,wu,hu,center:center==1,fit},data:vec![]});
            },
            ["data",data]=>{if let Some(t)=self.kgp_pending.as_mut(){if t.data.len()+data.len()<=self.max_image_bytes.min(32*1024*1024) {t.data.extend_from_slice(data.as_bytes());}else{self.kgp_pending=None;}}},
            ["end"]=>{
                let Some(t)=self.kgp_pending.take() else{return};
                let Some(bytes)=crate::b64::decode(&t.data) else{return};
                drop(t.data);
                let Ok(reader)=image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format() else{return};
                let mut reader=reader; let mut limits=image::Limits::default(); limits.max_image_width=Some(4096);limits.max_image_height=Some(4096);limits.max_alloc=Some(self.max_image_bytes.min(128*1024*1024) as u64);reader.limits(limits);
                let Ok(im)=reader.decode() else{return};let im=im.into_rgba8();let(w,h)=im.dimensions();
                let(cw,ch)=(self.cell_px.0.max(1) as f32,self.cell_px.1.max(1) as f32);
                let(x,y)=t.sizing.size(w,h,self.cols as f32*cw,self.rows.saturating_sub(1).max(1) as f32*ch,cw,ch);
                let(cols,rows)=((x/cw).ceil() as usize,(y/ch).ceil() as usize);
                self.next_img_id=self.next_img_id.wrapping_add(1);let id=self.next_img_id;
                if !self.k_store(id,Image{w,h,rgba:im.into_raw(),gen:0}) {
                    eprintln!("kyot: imagem excede o limite de memoria do painel");
                    return;
                }
                self.cx=0;self.wrap_pending=false;
                self.placements.push(Placement{image:id,abs:(self.sb_len()+self.cy) as isize,col:0,cols,rows,z:0,src:(0,0,w,h),alt:self.alt,sizing:t.sizing,reserved_rows:rows});
                for _ in 0..rows {self.linefeed();}
            },_=>{}
        }
    }
}
#[cfg(test)]
mod tests {
 use super::*;

 #[test]
 fn image_cache_budget_evicts_old_data_and_rejects_oversized_images() {
     let mut t = Term::new(80, 24, 100);
     t.max_image_bytes = 8;
     for id in 1..=3 {
         assert!(t.k_store(id, Image { w: 2, h: 1, rgba: vec![255; 8], gen: 0 }));
         assert_eq!(t.images.len(), 1);
         assert_eq!(t.img_bytes, 8);
     }
     assert!(!t.k_store(4, Image { w: 2, h: 2, rgba: vec![255; 16], gen: 0 }));
     assert_eq!(t.img_bytes, 8);
 }

 #[test]
 fn clear_releases_the_decoded_image_not_only_the_placement() {
     let mut t = Term::new(80, 24, 100);
     t.set_low_memory();
     let data = crate::b64::encode(&crate::demo_png());
     t.advance(b"\x1b_KGP1;begin;80;0;40;0;0;0\x1b\\");
     for c in data.as_bytes().chunks(4096) {
         t.advance(format!("\x1b_KGP1;data;{}\x1b\\", std::str::from_utf8(c).unwrap()).as_bytes());
     }
     t.advance(b"\x1b_KGP1;end\x1b\\");
     assert!(!t.images.is_empty());
     t.advance(b"\x1b_KGP1;clear\x1b\\");
     assert!(t.images.is_empty());
     assert!(t.placements.is_empty());
     assert_eq!(t.img_bytes, 0);
 }
 #[test] fn percentage_preserves_ratio(){let s=Sizing{w:50,h:0,wu:2,hu:0,center:true,fit:0};assert_eq!(s.size(400,200,800.,600.,10.,20.),(400.,200.));assert_eq!(s.size(400,200,400.,600.,10.,20.),(200.,100.));}
 #[test] fn protocol_draw_and_clear(){let mut t=Term::new(80,24,100);let png=crate::demo_png();let data=crate::b64::encode(&png);t.advance(b"\x1b_KGP1;begin;50;2;0;0;1;0\x1b\\");for c in data.as_bytes().chunks(4096){t.advance(format!("\x1b_KGP1;data;{}\x1b\\",std::str::from_utf8(c).unwrap()).as_bytes());}t.advance(b"\x1b_KGP1;end\x1b\\");assert_eq!(t.placements.len(),1);t.resize(40,24);assert_eq!(t.placements.len(),1);t.advance(b"\x1b_KGP1;clear\x1b\\");assert!(t.placements.is_empty());}

 #[test]
 fn image_reservation_tracks_tiling_zoom_and_prompt() {
     let mut t = Term::new(80, 24, 1000);
     t.cell_px = (10, 20);
     let data = crate::b64::encode(&crate::demo_png());
     for _ in 0..2 {
         t.advance(b"\x1b_KGP1;begin;100;2;100;2;0;1\x1b\\");
         for chunk in data.as_bytes().chunks(4096) {
             t.advance(format!("\x1b_KGP1;data;{}\x1b\\", std::str::from_utf8(chunk).unwrap()).as_bytes());
         }
         t.advance(b"\x1b_KGP1;end\x1b\\");
     }
     t.advance(b"$ ");
     for (cols, rows, cell) in [(40, 12, (8, 16)), (80, 40, (10, 20)),
         (80, 40, (8, 12)), (120, 24, (12, 24)), (80, 24, (10, 20))] {
         t.resize_with_cell(cols, rows, cell);
         for p in &t.placements {
             let img = &t.images[&p.image];
             let (_, h) = p.sizing.size(img.w, img.h, cols as f32 * cell.0 as f32,
                 (rows - 1) as f32 * cell.1 as f32, cell.0 as f32, cell.1 as f32);
             assert_eq!(p.rows, (h / cell.1 as f32).ceil() as usize);
         }
         let first = &t.placements[0];
         let last = &t.placements[1];
         assert!(last.abs >= first.abs + first.rows as isize);
         assert_eq!((t.sb_len() + t.cy) as isize, last.abs + last.rows as isize);
         assert_eq!(t.grid[t.cy][0].ch, '$');
     }
 }
}
