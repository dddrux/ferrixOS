//! Escritor FAT16/FAT32 (P19): criar/gravar, apagar, renomear, mkdir, listar, com nomes longos (LFN) e alias 8.3 unico.
//! Logica pura sobre o trait `Blk` (setores de 512 B relativos ao inicio da particao); o kernel liga isso ao pendrive USB.
//! A FAT fica em cache de setores sujos (`sync` grava em todas as copias). Nao mexe no FSInfo do FAT32 (o SO que montar recalcula).
use crate::fatfs::{Item, Vol};
use alloc::{collections::BTreeMap, string::String, vec, vec::Vec};

pub trait Blk {
    fn rd(&mut self, sector: u32, buf: &mut [u8]) -> bool;
    fn wr(&mut self, sector: u32, buf: &[u8]) -> bool;
}
pub type R<T> = Result<T, &'static str>;
const EIO: &str = "Input/output error";
const ENOENT: &str = "No such file or directory";
const EEXIST: &str = "File exists";
const ENOSPC: &str = "No space left on device";

fn u16le(b: &[u8]) -> u16 { u16::from_le_bytes([b[0], b[1]]) }
fn u32le(b: &[u8]) -> u32 { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) }

#[derive(Clone, Debug)]
struct Ent { name: String, short: [u8; 11], attr: u8, first: u32, size: u32, off: usize, lfn_n: usize }

pub struct Fs<B: Blk> {
    pub v: Vol, pub b: B, pub date: u16, pub time: u16,
    fat: BTreeMap<u32, (Vec<u8>, bool)>, hint: u32, nf: u32,
}

fn lfn_sum(s: &[u8; 11]) -> u8 { let mut c = 0u8; for &b in s { c = c.rotate_right(1).wrapping_add(b) } c }
fn same(a: &str, b: &str) -> bool { a.len() == b.len() && a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase() }
fn bad_name(n: &str) -> bool {
    n.is_empty() || n.chars().count() > 255 || n == "." || n == ".." || n.ends_with(' ') || n.ends_with('.')
        || n.chars().any(|c| (c as u32) < 32 || "\\/:*?\"<>|".contains(c))
}

/// Parse das entradas de um diretorio (bytes crus) com deslocamentos; ignora `.`/`..`, apagadas e rotulo.
fn scan(raw: &[u8]) -> Vec<Ent> {
    let (mut out, mut parts): (Vec<Ent>, Vec<(u8, [u16; 13], u8)>) = (Vec::new(), Vec::new());
    for (i, e) in raw.chunks_exact(32).enumerate() {
        match e[0] { 0 => break, 0xE5 => { parts.clear(); continue } _ => {} }
        if e[11] == 0x0F {
            let mut ch = [0u16; 13];
            for (k, o) in [1usize, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30].iter().enumerate() { ch[k] = u16le(&e[*o..]) }
            if e[0] & 0x40 != 0 { parts.clear() }
            parts.push((e[0] & 0x1F, ch, e[13]));
            continue;
        }
        if e[11] & 0x08 != 0 || e[0] == b'.' && (e[1] == b' ' || e[1] == b'.') { parts.clear(); continue }
        let mut short = [0u8; 11]; short.copy_from_slice(&e[..11]);
        if short[0] == 0x05 { short[0] = 0xE5 }
        let sum = lfn_sum(&short);
        let mut name = None; let mut lfn_n = 0;
        if !parts.is_empty() && parts.iter().all(|p| p.2 == sum) {
            let mut p = parts.clone(); p.sort_by_key(|x| x.0);
            if p.iter().enumerate().all(|(k, x)| x.0 as usize == k + 1) {
                let mut u: Vec<u16> = Vec::new();
                for x in &p { u.extend_from_slice(&x.1) }
                if let Some(z) = u.iter().position(|&c| c == 0) { u.truncate(z) }
                name = Some(String::from_utf16_lossy(&u)); lfn_n = p.len();
            }
        }
        parts.clear();
        let name = name.unwrap_or_else(|| {
            let lc = |s: &[u8], low: bool| -> String { s.iter().map(|&c| { let c = c as char; if low { c.to_ascii_lowercase() } else { c } }).collect() };
            let base = lc(&short[..8], e[12] & 8 != 0); let ext = lc(&short[8..], e[12] & 16 != 0);
            let (b, x) = (base.trim_end(), ext.trim_end());
            if x.is_empty() { b.into() } else { alloc::format!("{}.{}", b, x) }
        });
        let first = u16le(&e[26..]) as u32 | (u16le(&e[20..]) as u32) << 16;
        out.push(Ent { name, short, attr: e[11], first, size: u32le(&e[28..]), off: i * 32, lfn_n });
    }
    out
}

fn short_ok(c: char) -> bool { c.is_ascii_uppercase() || c.is_ascii_digit() || "$%'-_@~!(){}^#&".contains(c) }

/// (alias 8.3, precisa de LFN?). `used` = aliases ja existentes no diretorio.
fn alias(name: &str, used: &[[u8; 11]]) -> ([u8; 11], bool) {
    let up = name.to_uppercase();
    let (b0, x0) = match up.rfind('.') { Some(i) if i > 0 => (&up[..i], &up[i + 1..]), _ => (&up[..], "") };
    let mut lossy = false;
    let mut conv = |s: &str| -> Vec<u8> { s.chars().filter_map(|c| if c == ' ' || c == '.' { lossy = true; None } else if short_ok(c) { Some(c as u8) } else { lossy = true; Some(b'_') }).collect() };
    let (base, ext) = (conv(b0), conv(x0));
    let exact = !lossy && up == name && base.len() <= 8 && ext.len() <= 3 && !base.is_empty() && name.matches('.').count() <= 1;
    let mk = |b: &[u8], x: &[u8]| { let mut s = [b' '; 11]; s[..b.len().min(8)].copy_from_slice(&b[..b.len().min(8)]); s[8..8 + x.len().min(3)].copy_from_slice(&x[..x.len().min(3)]); s };
    if exact { return (mk(&base, &ext), false) }
    let base = if base.is_empty() { b"FILE".to_vec() } else { base };
    for n in 1..1_000_000u32 {
        let t = alloc::format!("~{}", n); let keep = 8usize.saturating_sub(t.len()).min(base.len());
        let mut b = base[..keep].to_vec(); b.extend_from_slice(t.as_bytes());
        let s = mk(&b, &ext);
        if !used.contains(&s) { return (s, true) }
    }
    (mk(&base, &ext), true)
}

impl<B: Blk> Fs<B> {
    pub fn open(mut b: B) -> Option<Fs<B>> {
        let mut s = [0u8; 512];
        if !b.rd(0, &mut s) { return None }
        let v = Vol::parse(&s)?;
        let nf = (v.root_start - v.fat_start) / v.fat_sectors;
        Some(Fs { v, b, date: 0x4A21, time: 0, fat: BTreeMap::new(), hint: 2, nf })
    }
    /// Data/hora gravadas nas entradas novas (ano >= 1980).
    pub fn set_time(&mut self, y: u32, mo: u32, d: u32, h: u32, mi: u32, s: u32) {
        self.date = ((y.max(1980) - 1980) << 9 | mo.clamp(1, 12) << 5 | d.clamp(1, 31)) as u16;
        self.time = (h.min(23) << 11 | mi.min(59) << 5 | s.min(59) / 2) as u16;
    }
    fn cb(&self) -> usize { self.v.spc as usize * 512 }
    fn eoc(&self) -> u32 { if self.v.fat32 { 0x0FFF_FFFF } else { 0xFFFF } }
    fn is_eoc(&self, x: u32) -> bool { x >= if self.v.fat32 { 0x0FFF_FFF8 } else { 0xFFF8 } }
    fn root(&self) -> u32 { if self.v.fat32 { self.v.root_cluster } else { 0 } }

    // ---- FAT em cache ----
    fn load(&mut self, i: u32) -> R<()> {
        if self.fat.contains_key(&i) { return Ok(()) }
        if self.fat.len() >= 1024 { self.flush()?; self.fat.clear() }
        let mut s = vec![0u8; 512];
        if !self.b.rd(self.v.fat_start + i, &mut s) { return Err(EIO) }
        self.fat.insert(i, (s, false)); Ok(())
    }
    fn get(&mut self, c: u32) -> R<u32> {
        let (o, w) = self.v.entry_pos(c); let i = (o / 512) as u32;
        if i >= self.v.fat_sectors { return Err("Invalid argument") }
        self.load(i)?; let off = (o % 512) as usize;
        Ok(self.v.entry_of(&self.fat[&i].0[off..off + w]))
    }
    fn set(&mut self, c: u32, val: u32) -> R<()> {
        let (o, _) = self.v.entry_pos(c); let i = (o / 512) as u32;
        if i >= self.v.fat_sectors { return Err("Invalid argument") }
        self.load(i)?; let off = (o % 512) as usize; let fat32 = self.v.fat32;
        let e = self.fat.get_mut(&i).unwrap();
        if fat32 { let n = (u32le(&e.0[off..]) & 0xF000_0000) | (val & 0x0FFF_FFFF); e.0[off..off + 4].copy_from_slice(&n.to_le_bytes()) }
        else { e.0[off..off + 2].copy_from_slice(&(val as u16).to_le_bytes()) }
        e.1 = true; Ok(())
    }
    /// Grava os setores sujos da FAT em todas as copias.
    pub fn flush(&mut self) -> R<()> {
        let dirty: Vec<u32> = self.fat.iter().filter(|(_, e)| e.1).map(|(k, _)| *k).collect();
        for i in dirty {
            for k in 0..self.nf { let s = self.v.fat_start + k * self.v.fat_sectors + i; if !self.b.wr(s, &self.fat[&i].0) { return Err(EIO) } }
            self.fat.get_mut(&i).unwrap().1 = false;
        }
        Ok(())
    }
    pub fn sync(&mut self) -> R<()> { self.flush() }

    fn alloc(&mut self, prev: u32) -> R<u32> {
        let n = self.v.clusters + 2;
        let mut c = if self.hint >= 2 && self.hint < n { self.hint } else { 2 };
        for _ in 0..self.v.clusters {
            if self.get(c)? == 0 {
                let e = self.eoc(); self.set(c, e)?; if prev >= 2 { self.set(prev, c)? }
                self.hint = c + 1; return Ok(c);
            }
            c += 1; if c >= n { c = 2 }
        }
        Err(ENOSPC)
    }
    fn free_chain(&mut self, first: u32) -> R<()> {
        let (mut c, mut n) = (first, 0u32);
        while (2..self.v.clusters + 2).contains(&c) && n <= self.v.clusters { let nx = self.get(c)?; self.set(c, 0)?; if c < self.hint { self.hint = c } c = nx; n += 1 }
        Ok(())
    }
    fn chain(&mut self, first: u32) -> R<Vec<u32>> {
        let (mut v, mut c) = (Vec::new(), first);
        while (2..self.v.clusters + 2).contains(&c) {
            if v.len() as u32 > self.v.clusters { return Err(EIO) }
            v.push(c); c = self.get(c)?;
        }
        if first >= 2 && !self.is_eoc(c) { return Err(EIO) }
        Ok(v)
    }
    pub fn free_clusters(&mut self) -> R<u32> { let mut n = 0; for c in 2..self.v.clusters + 2 { if self.get(c)? == 0 { n += 1 } } Ok(n) }

    // ---- setores ----
    fn csec(&self, c: u32) -> u32 { self.v.data_start + (c - 2) * self.v.spc }
    fn cl_secs(&self, cl: &[u32]) -> Vec<u32> { let mut v = Vec::with_capacity(cl.len() * self.v.spc as usize); for &c in cl { let s = self.csec(c); for k in 0..self.v.spc { v.push(s + k) } } v }
    fn rd_secs(&mut self, secs: &[u32]) -> R<Vec<u8>> {
        let mut out = vec![0u8; secs.len() * 512]; let mut i = 0;
        while i < secs.len() {
            let mut j = i + 1; while j < secs.len() && secs[j] == secs[j - 1] + 1 { j += 1 }
            if !self.b.rd(secs[i], &mut out[i * 512..j * 512]) { return Err(EIO) }
            i = j;
        }
        Ok(out)
    }
    /// Grava `data` nos setores `secs` (so ceil(len/512) setores; o resto do ultimo setor vai zerado).
    fn wr_secs(&mut self, secs: &[u32], data: &[u8]) -> R<()> {
        let n = (data.len() + 511) / 512; let mut i = 0;
        while i < n {
            let mut j = i + 1; while j < n && secs[j] == secs[j - 1] + 1 { j += 1 }
            let (a, b) = (i * 512, (j * 512).min(data.len()));
            let ok = if b - a == (j - i) * 512 { self.b.wr(secs[i], &data[a..b]) } else { let mut t = data[a..b].to_vec(); t.resize((j - i) * 512, 0); self.b.wr(secs[i], &t) };
            if !ok { return Err(EIO) }
            i = j;
        }
        Ok(())
    }
    fn dir_secs(&mut self, dir: u32) -> R<Vec<u32>> {
        if dir == 0 && !self.v.fat32 { return Ok((0..self.v.root_sectors).map(|k| self.v.root_start + k).collect()) }
        let d = if dir == 0 { self.v.root_cluster } else { dir };
        let ch = self.chain(d)?; Ok(self.cl_secs(&ch))
    }
    /// Grava de volta so os setores de `raw` que cobrem os bytes [a, b).
    fn put_range(&mut self, secs: &[u32], raw: &[u8], a: usize, b: usize) -> R<()> {
        let (s0, s1) = (a / 512, (b + 511) / 512);
        self.wr_secs(&secs[s0..s1], &raw[s0 * 512..s1 * 512])
    }

    // ---- nomes ----
    fn lookup_in(&mut self, dir: u32, name: &str) -> R<Option<Ent>> {
        let secs = self.dir_secs(dir)?; let raw = self.rd_secs(&secs)?;
        Ok(scan(&raw).into_iter().find(|e| same(&e.name, name)))
    }
    fn split(path: &str) -> Vec<&str> { path.split('/').filter(|s| !s.is_empty()).collect() }
    /// Resolve um diretorio (cluster; 0 = raiz FAT16). `path` vazio = raiz.
    fn dir_of(&mut self, comps: &[&str]) -> R<u32> {
        let mut d = self.root();
        for c in comps {
            let e = self.lookup_in(d, c)?.ok_or(ENOENT)?;
            if e.attr & 0x10 == 0 { return Err("Not a directory") }
            d = e.first;
        }
        Ok(d)
    }
    fn find(&mut self, path: &str) -> R<(u32, Option<Ent>, String)> {
        let c = Self::split(path); let (last, par) = c.split_last().ok_or("Invalid argument")?;
        let d = self.dir_of(par)?; let e = self.lookup_in(d, last)?; Ok((d, e, (*last).into()))
    }
    fn entry_bytes(&self, short: &[u8; 11], attr: u8, first: u32, size: u32) -> [u8; 32] {
        let mut e = [0u8; 32]; e[..11].copy_from_slice(short); e[11] = attr;
        for (o, v) in [(14usize, self.time), (16, self.date), (18, self.date), (22, self.time), (24, self.date)] { e[o..o + 2].copy_from_slice(&v.to_le_bytes()) }
        e[20..22].copy_from_slice(&((first >> 16) as u16).to_le_bytes()); e[26..28].copy_from_slice(&(first as u16).to_le_bytes());
        e[28..32].copy_from_slice(&size.to_le_bytes()); e
    }
    /// Cria a entrada (LFN + curta) em `dir`; devolve o deslocamento da entrada curta.
    fn create_entry(&mut self, dir: u32, name: &str, attr: u8, first: u32, size: u32) -> R<usize> {
        if bad_name(name) { return Err("Invalid argument") }
        for _ in 0..2 {
            let secs = self.dir_secs(dir)?; let mut raw = self.rd_secs(&secs)?;
            let ents = scan(&raw);
            let used: Vec<[u8; 11]> = ents.iter().map(|e| e.short).collect();
            let (short, lfn) = alias(name, &used);
            let u: Vec<u16> = name.encode_utf16().collect();
            let need = if lfn { (u.len() + 12) / 13 + 1 } else { 1 };
            let (mut run, mut start, mut found) = (0usize, 0usize, None);
            for i in 0..raw.len() / 32 {
                if raw[i * 32] == 0 || raw[i * 32] == 0xE5 { if run == 0 { start = i } run += 1; if run >= need { found = Some(start); break } } else { run = 0 }
            }
            let Some(st) = found else {
                if dir == 0 && !self.v.fat32 { return Err("No space left on device") }
                let d = if dir == 0 { self.v.root_cluster } else { dir };
                let ch = self.chain(d)?; let nc = self.alloc(*ch.last().ok_or(EIO)?)?;
                let z = vec![0u8; self.cb()]; let s = self.cl_secs(&[nc]); self.wr_secs(&s, &z)?; continue;
            };
            if lfn {
                let sum = lfn_sum(&short); let n = need - 1;
                for k in 0..n {
                    let ord = n - k; let mut e = [0u8; 32];
                    e[0] = ord as u8 | if k == 0 { 0x40 } else { 0 }; e[11] = 0x0F; e[13] = sum;
                    for (j, o) in [1usize, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30].iter().enumerate() {
                        let idx = (ord - 1) * 13 + j;
                        let ch = if idx < u.len() { u[idx] } else if idx == u.len() { 0 } else { 0xFFFF };
                        e[*o..*o + 2].copy_from_slice(&ch.to_le_bytes());
                    }
                    raw[(st + k) * 32..(st + k + 1) * 32].copy_from_slice(&e);
                }
            }
            let so = (st + need - 1) * 32;
            let eb = self.entry_bytes(&short, attr, first, size); raw[so..so + 32].copy_from_slice(&eb);
            self.put_range(&secs, &raw, st * 32, so + 32)?;
            return Ok(so);
        }
        Err(ENOSPC)
    }
    /// Marca como apagadas as entradas de `e` (LFN + curta) em `dir`.
    fn kill_entry(&mut self, dir: u32, e: &Ent) -> R<()> {
        let secs = self.dir_secs(dir)?; let mut raw = self.rd_secs(&secs)?;
        let a = e.off - e.lfn_n * 32;
        for o in (a..=e.off).step_by(32) { raw[o] = 0xE5 }
        self.put_range(&secs, &raw, a, e.off + 32)
    }
    fn update_entry(&mut self, dir: u32, e: &Ent, first: u32, size: u32) -> R<()> {
        let secs = self.dir_secs(dir)?; let mut raw = self.rd_secs(&secs)?;
        let o = e.off;
        raw[o + 20..o + 22].copy_from_slice(&((first >> 16) as u16).to_le_bytes()); raw[o + 26..o + 28].copy_from_slice(&(first as u16).to_le_bytes());
        raw[o + 28..o + 32].copy_from_slice(&size.to_le_bytes());
        raw[o + 22..o + 24].copy_from_slice(&self.time.to_le_bytes()); raw[o + 24..o + 26].copy_from_slice(&self.date.to_le_bytes());
        raw[o + 18..o + 20].copy_from_slice(&self.date.to_le_bytes());
        self.put_range(&secs, &raw, o, o + 32)
    }

    // ---- API ----
    pub fn list(&mut self, path: &str) -> R<Vec<Item>> {
        let d = self.dir_of(&Self::split(path))?; let secs = self.dir_secs(d)?; let raw = self.rd_secs(&secs)?;
        Ok(scan(&raw).into_iter().map(|e| Item { name: e.name, dir: e.attr & 0x10 != 0, size: e.size, first: e.first }).collect())
    }
    pub fn stat(&mut self, path: &str) -> R<(bool, u32)> {
        if Self::split(path).is_empty() { return Ok((true, 0)) }
        let (_, e, _) = self.find(path)?; let e = e.ok_or(ENOENT)?; Ok((e.attr & 0x10 != 0, e.size))
    }
    /// Trechos (setor relativo ao volume, quantidade) ocupados pelo arquivo.
    pub fn extents(&mut self, path: &str) -> R<Vec<(u32, u32)>> {
        let (_, e, _) = self.find(path)?; let e = e.ok_or(ENOENT)?;
        if e.size == 0 || e.first < 2 { return Ok(Vec::new()) }
        let ch = self.chain(e.first)?; let mut out: Vec<(u32, u32)> = Vec::new();
        for s in self.cl_secs(&ch) { let s = s as u32; match out.last_mut() { Some(x) if x.0 + x.1 == s => x.1 += 1, _ => out.push((s, 1)) } }
        Ok(out)
    }
    pub fn read_file(&mut self, path: &str) -> R<Vec<u8>> {
        let (_, e, _) = self.find(path)?; let e = e.ok_or(ENOENT)?;
        if e.attr & 0x10 != 0 { return Err("Is a directory") }
        if e.size == 0 { return Ok(Vec::new()) }
        let ch = self.chain(e.first)?; let mut secs = self.cl_secs(&ch); secs.truncate((e.size as usize + 511) / 512);
        if secs.len() < (e.size as usize + 511) / 512 { return Err(EIO) }
        let mut d = self.rd_secs(&secs)?; d.truncate(e.size as usize); Ok(d)
    }
    /// Cria ou substitui o arquivo. Aloca e grava os dados novos antes de liberar a cadeia antiga.
    pub fn write_file(&mut self, path: &str, data: &[u8]) -> R<()> {
        if data.len() > 0xFFFF_FFFF - 1 { return Err("File too large") }
        let (dir, old, name) = self.find(path)?;
        if let Some(e) = &old { if e.attr & 0x10 != 0 { return Err("Is a directory") } }
        let ncl = (data.len() + self.cb() - 1) / self.cb();
        if ncl as u32 > self.v.clusters { return Err(ENOSPC) }
        let mut cl: Vec<u32> = Vec::with_capacity(ncl); let mut prev = 0;
        for _ in 0..ncl { match self.alloc(prev) { Ok(c) => { cl.push(c); prev = c } Err(e) => { if let Some(&f) = cl.first() { let _ = self.free_chain(f); } return Err(e) } } }
        let first = cl.first().copied().unwrap_or(0);
        let secs = self.cl_secs(&cl);
        if let Err(e) = self.wr_secs(&secs, data) { if first != 0 { let _ = self.free_chain(first); } return Err(e) }
        match old {
            Some(e) => { self.update_entry(dir, &e, first, data.len() as u32)?; if e.first >= 2 { self.free_chain(e.first)?; } }
            None => { if let Err(e) = self.create_entry(dir, &name, 0x20, first, data.len() as u32) { if first != 0 { let _ = self.free_chain(first); } return Err(e) } }
        }
        self.flush()
    }
    pub fn mkdir(&mut self, path: &str) -> R<()> {
        let (dir, old, name) = self.find(path)?;
        if old.is_some() { return Err(EEXIST) }
        let c = self.alloc(0)?;
        let mut z = vec![0u8; self.cb()];
        let par = if dir == self.root() { 0 } else { dir };
        let d1 = self.entry_bytes(b".          ", 0x10, c, 0); let d2 = self.entry_bytes(b"..         ", 0x10, par, 0);
        z[..32].copy_from_slice(&d1); z[32..64].copy_from_slice(&d2);
        let s = self.cl_secs(&[c]);
        if let Err(e) = self.wr_secs(&s, &z).and_then(|_| self.create_entry(dir, &name, 0x10, c, 0).map(|_| ())) { let _ = self.free_chain(c); return Err(e) }
        self.flush()
    }
    pub fn remove(&mut self, path: &str) -> R<()> {
        let (dir, e, _) = self.find(path)?; let e = e.ok_or(ENOENT)?;
        if e.attr & 0x10 != 0 {
            let secs = self.dir_secs(e.first)?; let raw = self.rd_secs(&secs)?;
            if !scan(&raw).is_empty() { return Err("Directory not empty") }
        }
        self.kill_entry(dir, &e)?; if e.first >= 2 { self.free_chain(e.first)?; }
        self.flush()
    }
    pub fn rename(&mut self, from: &str, to: &str) -> R<()> {
        let (sd, se, _) = self.find(from)?; let se = se.ok_or(ENOENT)?;
        let (fc, tc) = (Self::split(from), Self::split(to));
        if tc.len() >= fc.len() && tc[..fc.len()].iter().zip(&fc).all(|(a, b)| same(a, b)) && tc.len() > fc.len() { return Err("Invalid argument") }
        let (dd, de, dname) = self.find(to)?;
        if let Some(d) = de {
            if d.off == se.off && dd == sd { return Ok(()) }
            if d.attr & 0x10 != 0 || se.attr & 0x10 != 0 { return Err(EEXIST) }
            self.kill_entry(dd, &d)?; if d.first >= 2 { self.free_chain(d.first)?; }
        }
        self.create_entry(dd, &dname, se.attr, se.first, se.size)?;
        // a entrada antiga pode ter mudado de lugar? nao: so se cria, nunca se move; recarrega mesmo assim
        let old = self.lookup_in(sd, &se.name)?.filter(|e| e.off == se.off).ok_or(EIO)?;
        self.kill_entry(sd, &old)?;
        if se.attr & 0x10 != 0 && dd != sd && se.first >= 2 {
            let par = if dd == self.root() { 0 } else { dd };
            let secs = self.cl_secs(&[se.first]); let mut raw = self.rd_secs(&secs)?;
            raw[32 + 20..32 + 22].copy_from_slice(&((par >> 16) as u16).to_le_bytes()); raw[32 + 26..32 + 28].copy_from_slice(&(par as u16).to_le_bytes());
            self.put_range(&secs, &raw, 32, 64)?;
        }
        self.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fatfs;
    struct Mem(Vec<u8>);
    impl Blk for Mem {
        fn rd(&mut self, s: u32, b: &mut [u8]) -> bool { let o = s as usize * 512; if o + b.len() > self.0.len() { return false } b.copy_from_slice(&self.0[o..o + b.len()]); true }
        fn wr(&mut self, s: u32, b: &[u8]) -> bool { let o = s as usize * 512; if o + b.len() > self.0.len() { return false } self.0[o..o + b.len()].copy_from_slice(b); true }
    }
    fn mkfs(fat32: bool) -> Mem {
        let (res, nf, spc, clusters, re) = if fat32 { (32u32, 2u32, 1u32, 66000u32, 0u32) } else { (1, 2, 1, 19000, 512) };
        let w = if fat32 { 4 } else { 2 }; let fs = ((clusters + 2) * w + 511) / 512; let rs = (re * 32 + 511) / 512;
        let tot = res + nf * fs + rs + clusters * spc; let mut m = vec![0u8; tot as usize * 512];
        m[11..13].copy_from_slice(&512u16.to_le_bytes()); m[13] = spc as u8; m[14..16].copy_from_slice(&(res as u16).to_le_bytes()); m[16] = nf as u8;
        m[17..19].copy_from_slice(&(re as u16).to_le_bytes());
        if tot < 65536 && !fat32 { m[19..21].copy_from_slice(&(tot as u16).to_le_bytes()) } else { m[32..36].copy_from_slice(&tot.to_le_bytes()) }
        if fat32 { m[36..40].copy_from_slice(&fs.to_le_bytes()); m[44..48].copy_from_slice(&2u32.to_le_bytes()) } else { m[22..24].copy_from_slice(&(fs as u16).to_le_bytes()) }
        m[510] = 0x55; m[511] = 0xAA;
        for k in 0..nf { let o = (res + k * fs) as usize * 512; if fat32 { m[o..o + 4].copy_from_slice(&0x0FFF_FFF8u32.to_le_bytes()); m[o + 4..o + 8].copy_from_slice(&0x0FFF_FFFFu32.to_le_bytes()); m[o + 8..o + 12].copy_from_slice(&0x0FFF_FFFFu32.to_le_bytes()) } else { m[o..o + 4].copy_from_slice(&[0xF8, 0xFF, 0xFF, 0xFF]) } }
        Mem(m)
    }
    fn pat(n: usize, k: u8) -> Vec<u8> { (0..n).map(|i| (i as u8).wrapping_mul(7).wrapping_add(k)).collect() }
    /// Confere com o leitor ja existente (`fatfs::scan`) e que as copias da FAT sao iguais.
    fn cross(fs: &mut Fs<Mem>) -> Vec<fatfs::Node> {
        fs.sync().unwrap();
        let v = fs.v; let img = &fs.b.0; let nf = (v.root_start - v.fat_start) / v.fat_sectors;
        let f0 = &img[v.fat_start as usize * 512..(v.fat_start + v.fat_sectors) as usize * 512];
        for k in 1..nf { let o = (v.fat_start + k * v.fat_sectors) as usize * 512; assert_eq!(f0, &img[o..o + f0.len()], "copias da FAT diferem") }
        let mut rd = |s: u32, b: &mut [u8]| { let o = s as usize * 512; b.copy_from_slice(&img[o..o + b.len()]); true };
        fatfs::scan(&v, f0, &mut rd).unwrap()
    }
    fn run(fat32: bool) {
        let mut fs = Fs::open(mkfs(fat32)).unwrap();
        for i in 0..12 { fs.write_file(&alloc::format!("/pre-aquecimento {:02}.txt", i), b"").unwrap() } // deixa a raiz FAT32 crescer antes de medir
        for i in 0..12 { fs.remove(&alloc::format!("/pre-aquecimento {:02}.txt", i)).unwrap() }
        let free0 = fs.free_clusters().unwrap();
        // arquivo curto 8.3, nome longo, vazio
        fs.write_file("/A.TXT", b"ola").unwrap();
        fs.write_file("/Relatorio Final 2026.txt", &pat(5000, 1)).unwrap();
        fs.write_file("/vazio.bin", b"").unwrap();
        assert_eq!(fs.read_file("/A.TXT").unwrap(), b"ola");
        assert_eq!(fs.read_file("/relatorio final 2026.TXT").unwrap(), pat(5000, 1));
        assert_eq!(fs.read_file("/vazio.bin").unwrap(), b"");
        // aliases unicos
        fs.write_file("/Documento longo 1.txt", b"1").unwrap(); fs.write_file("/Documento longo 2.txt", b"2").unwrap();
        let n = cross(&mut fs); let p: Vec<&str> = n.iter().map(|x| x.path.as_str()).collect();
        assert!(p.contains(&"/Documento longo 1.txt") && p.contains(&"/Documento longo 2.txt") && p.contains(&"/Relatorio Final 2026.txt") && p.contains(&"/A.TXT"), "{:?}", p);
        // sobrescrever com menor libera clusters
        fs.write_file("/Relatorio Final 2026.txt", b"x").unwrap();
        assert_eq!(fs.read_file("/Relatorio Final 2026.txt").unwrap(), b"x");
        // mkdir, aninhado, mover diretorio
        fs.mkdir("/pasta").unwrap(); fs.mkdir("/pasta/sub dir").unwrap();
        fs.write_file("/pasta/sub dir/dado.bin", &pat(70_000, 9)).unwrap();
        assert_eq!(fs.read_file("/pasta/sub dir/dado.bin").unwrap(), pat(70_000, 9));
        assert_eq!(fs.mkdir("/pasta"), Err(EEXIST));
        fs.rename("/pasta/sub dir", "/movido").unwrap();
        assert_eq!(fs.read_file("/movido/dado.bin").unwrap(), pat(70_000, 9));
        assert!(fs.read_file("/pasta/sub dir/dado.bin").is_err());
        let n = cross(&mut fs); assert!(n.iter().any(|x| x.path == "/movido/dado.bin" && x.size == 70_000));
        assert_eq!(fs.rename("/pasta", "/pasta/dentro"), Err("Invalid argument"));
        // rename de arquivo com sobrescrita
        fs.rename("/A.TXT", "/B longo.txt").unwrap(); assert_eq!(fs.read_file("/B longo.txt").unwrap(), b"ola");
        fs.write_file("/C.TXT", b"c").unwrap(); fs.rename("/C.TXT", "/B longo.txt").unwrap(); assert_eq!(fs.read_file("/B longo.txt").unwrap(), b"c");
        // apagar
        assert_eq!(fs.remove("/movido"), Err("Directory not empty"));
        fs.remove("/movido/dado.bin").unwrap(); fs.remove("/movido").unwrap(); fs.remove("/pasta").unwrap();
        assert_eq!(fs.remove("/nao existe"), Err(ENOENT));
        // diretorio que cresce (cluster de 512 B = 16 entradas) com nomes longos
        fs.mkdir("/cheia").unwrap();
        for i in 0..120 { fs.write_file(&alloc::format!("/cheia/arquivo numero {:03}.txt", i), &pat(i + 1, i as u8)).unwrap() }
        for i in (0..120).step_by(7) { assert_eq!(fs.read_file(&alloc::format!("/cheia/arquivo numero {:03}.txt", i)).unwrap(), pat(i + 1, i as u8)) }
        assert_eq!(fs.list("/cheia").unwrap().len(), 120);
        for i in 0..120 { fs.remove(&alloc::format!("/cheia/arquivo numero {:03}.txt", i)).unwrap() }
        fs.remove("/cheia").unwrap(); cross(&mut fs);
        for p in ["/Relatorio Final 2026.txt", "/vazio.bin", "/Documento longo 1.txt", "/Documento longo 2.txt", "/B longo.txt"] { fs.remove(p).unwrap() }
        assert_eq!(fs.free_clusters().unwrap(), free0, "vazamento de clusters");
        assert!(fs.list("/").unwrap().is_empty());
        // reabrir do zero (so o que foi gravado em disco)
        fs.write_file("/persist.txt", b"p").unwrap(); fs.sync().unwrap();
        let mut fs2 = Fs::open(Mem(fs.b.0.clone())).unwrap(); assert_eq!(fs2.read_file("/persist.txt").unwrap(), b"p");
    }
    #[test] fn fat16() { run(false) }
    #[test] fn fat32() { run(true) }
    #[test] fn nomes_invalidos_e_cheio() {
        let mut fs = Fs::open(mkfs(false)).unwrap();
        for n in ["/a:b", "/x*y", "/..", "/fim.", "/"] { assert!(fs.write_file(n, b"1").is_err(), "{}", n) }
        let big = vec![1u8; 19000 * 512 + 1]; assert_eq!(fs.write_file("/grande", &big), Err(ENOSPC));
        assert!(fs.list("/").unwrap().is_empty()); // falha nao deixa entrada nem cluster preso
        let f = fs.free_clusters().unwrap(); assert_eq!(f, 19000);
        // raiz FAT16 cheia (512 entradas)
        for i in 0..512 { if fs.write_file(&alloc::format!("/F{:05}", i), b"").is_err() { panic!("falhou cedo em {}", i) } }
        assert_eq!(fs.write_file("/ultimo", b""), Err(ENOSPC));
    }
}
