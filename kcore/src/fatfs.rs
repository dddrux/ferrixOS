//! Leitor FAT16/FAT32 somente leitura (particao ROMS em /roms e pendrives em /mnt): BPB, cadeia de clusters em extents, diretorios com nomes longos (LFN). Logica pura:
//! o kernel le os setores (`rd`) e a FAT; aqui so se interpreta. Setores sao sempre relativos ao inicio da particao.
use crate::homefs::Ext;
use alloc::{format, string::String, vec, vec::Vec};

fn u16le(b: &[u8]) -> u16 { u16::from_le_bytes([b[0], b[1]]) }
fn u32le(b: &[u8]) -> u32 { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) }

#[derive(Clone, Copy, Debug)]
pub struct Vol { pub spc: u32, pub fat_start: u32, pub fat_sectors: u32, pub root_start: u32, pub root_sectors: u32, pub data_start: u32, pub clusters: u32, pub fat32: bool, pub root_cluster: u32 }

impl Vol {
    /// Setor de boot de um FAT16 (4085..65524 clusters) ou FAT32 (>= 65525) de 512 B/setor; qualquer outra coisa e `None`.
    pub fn parse(s: &[u8]) -> Option<Vol> {
        if s.len() < 512 || s[510] != 0x55 || s[511] != 0xAA || u16le(&s[11..]) != 512 { return None }
        let (spc, res, nf, re) = (s[13] as u32, u16le(&s[14..]) as u32, s[16] as u32, u16le(&s[17..]) as u32);
        let fs16 = u16le(&s[22..]) as u32;
        let fat32 = fs16 == 0;
        let fs = if fat32 { u32le(&s[36..]) } else { fs16 };
        let tot = if u16le(&s[19..]) != 0 { u16le(&s[19..]) as u32 } else { u32le(&s[32..]) };
        if spc == 0 || !spc.is_power_of_two() || res == 0 || nf == 0 || fs == 0 || (!fat32 && re == 0) || (fat32 && re != 0) { return None }
        let root_cluster = if fat32 { u32le(&s[44..]) } else { 0 };
        let root_sectors = (re * 32 + 511) / 512;
        let root_start = res + nf * fs;
        let data_start = root_start + root_sectors;
        if tot <= data_start { return None }
        let clusters = (tot - data_start) / spc;
        if fat32 != (clusters >= 65525) || clusters < 4085 { return None }
        if fat32 && !(2..clusters + 2).contains(&root_cluster) { return None }
        Some(Vol { spc, fat_start: res, fat_sectors: fs, root_start, root_sectors, data_start, clusters, fat32, root_cluster })
    }
    /// Extents (juntando clusters vizinhos) da cadeia que comeca em `first`. `None` se a cadeia for quebrada ou tiver laco.
    /// Entrada `c` da FAT dentro de uma FAT inteira em memoria (0 = fora da FAT).
    pub fn entry(&self, fat: &[u8], c: u32) -> u32 {
        if self.fat32 { let o = c as usize * 4; if o + 4 <= fat.len() { u32le(&fat[o..]) & 0x0FFF_FFFF } else { 0 } }
        else { let o = c as usize * 2; if o + 2 <= fat.len() { u16le(&fat[o..]) as u32 } else { 0 } }
    }
    /// Offset em bytes da entrada `c` dentro da FAT (para ler so o setor necessario) e tamanho da entrada.
    pub fn entry_pos(&self, c: u32) -> (u64, usize) { let w = if self.fat32 { 4 } else { 2 }; (c as u64 * w as u64, w) }
    /// Decodifica a entrada a partir de `w` bytes lidos (ver `entry_pos`).
    pub fn entry_of(&self, b: &[u8]) -> u32 { if self.fat32 { u32le(b) & 0x0FFF_FFFF } else { u16le(b) as u32 } }
    /// Extents (juntando clusters vizinhos) da cadeia que comeca em `first`, com a FAT inteira em memoria.
    pub fn chain(&self, fat: &[u8], first: u32) -> Option<Vec<Ext>> { self.chain_fn(&mut |c| self.entry(fat, c), first) }
    /// Igual a `chain`, mas a FAT e consultada sob demanda por `next(cluster) -> proximo` (0 = erro de leitura): FAT de qualquer tamanho.
    pub fn chain_fn(&self, next: &mut dyn FnMut(u32) -> u32, first: u32) -> Option<Vec<Ext>> {
        let (mut v, mut c, mut n): (Vec<Ext>, u32, u32) = (Vec::new(), first, 0);
        while (2..self.clusters + 2).contains(&c) {
            n += 1;
            if n > self.clusters { return None }
            let s = self.data_start + (c - 2) * self.spc;
            match v.last_mut() { Some(l) if l.start + l.n == s => l.n += self.spc, _ => v.push(Ext { start: s, n: self.spc }) }
            c = next(c);
        }
        if c >= if self.fat32 { 0x0FFF_FFF8 } else { 0xFFF8 } { Some(v) } else { None }
    }
}

pub struct Item { pub name: String, pub dir: bool, pub size: u32, pub first: u32 }

/// Entradas de um diretorio (bytes crus). Junta o nome longo (se o checksum bater), ignora apagadas, rotulo, `.` e `..`.
pub fn items(raw: &[u8]) -> Vec<Item> {
    let (mut out, mut parts): (Vec<Item>, Vec<(u8, u8, [u16; 13])>) = (Vec::new(), Vec::new());
    for e in raw.chunks_exact(32) {
        match e[0] { 0 => break, 0xE5 => { parts.clear(); continue } _ => {} }
        let attr = e[11];
        if attr == 0x0F {
            let mut ch = [0u16; 13];
            for (i, o) in [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30].iter().enumerate() { ch[i] = u16le(&e[*o..]) }
            if e[0] & 0x40 != 0 { parts.clear() }
            parts.push((e[0] & 0x1F, e[13], ch));
            continue;
        }
        if attr & 0x08 != 0 { parts.clear(); continue }
        let sum = e[..11].iter().fold(0u8, |s, &c| ((s & 1) << 7).wrapping_add(s >> 1).wrapping_add(c));
        let name = if !parts.is_empty() && parts.iter().all(|p| p.1 == sum) {
            parts.sort_by_key(|p| p.0);
            let u: Vec<u16> = parts.iter().flat_map(|p| p.2).take_while(|&c| c != 0 && c != 0xFFFF).collect();
            char::decode_utf16(u).map(|r| r.unwrap_or('?')).collect()
        } else {
            let (mut b, x) = (e[..8].to_vec(), &e[8..11]);
            if b[0] == 0x05 { b[0] = 0xE5 }
            let t = |s: &[u8], low: bool| -> String { s.iter().take_while(|&&c| c != b' ').map(|&c| if low { c.to_ascii_lowercase() as char } else { c as char }).collect() };
            let (nm, ex) = (t(&b, e[12] & 8 != 0), t(x, e[12] & 16 != 0));
            if ex.is_empty() { nm } else { format!("{}.{}", nm, ex) }
        };
        parts.clear();
        if name == "." || name == ".." || name.is_empty() { continue }
        out.push(Item { name, dir: attr & 0x10 != 0, size: u32le(&e[28..]), first: u16le(&e[26..]) as u32 | (u16le(&e[20..]) as u32) << 16 });
    }
    out
}

/// Maximo de itens devolvidos por `scan` (o resto e ignorado).
pub const MAX_NODES: usize = 4096;
pub struct Node { pub path: String, pub dir: bool, pub size: u32, pub ext: Vec<Ext> }

fn read_all(ext: &[Ext], rd: &mut dyn FnMut(u32, &mut [u8]) -> bool) -> Result<Vec<u8>, &'static str> {
    let n: u32 = ext.iter().map(|e| e.n).sum();
    if n > 4096 { return Err("diretorio grande demais") }
    let mut b = vec![0u8; n as usize * 512];
    let mut o = 0;
    for e in ext { let l = e.n as usize * 512; if !rd(e.start, &mut b[o..o + l]) { return Err("erro de leitura") } o += l }
    Ok(b)
}

fn walk(v: &Vol, next: &mut dyn FnMut(u32) -> u32, rd: &mut dyn FnMut(u32, &mut [u8]) -> bool, raw: &[u8], pre: &str, depth: u32, out: &mut Vec<Node>) -> Result<(), &'static str> {
    for it in items(raw) {
        if out.len() >= MAX_NODES { return Ok(()) } // lista parcial em vez de falhar o volume todo
        let path = format!("{}/{}", pre, it.name);
        let ext = if it.first < 2 || (!it.dir && it.size == 0) { Some(Vec::new()) } else { v.chain_fn(next, it.first) };
        let Some(ext) = ext else { continue }; // cadeia quebrada: pula so este item
        if it.dir {
            if depth >= 6 || ext.is_empty() { continue }
            let sub = read_all(&ext, rd)?;
            out.push(Node { path: path.clone(), dir: true, size: 0, ext: Vec::new() });
            walk(v, next, rd, &sub, &path, depth + 1, out)?;
        } else if ext.iter().map(|e| e.n as u64 * 512).sum::<u64>() >= it.size as u64 {
            out.push(Node { path, dir: false, size: it.size, ext });
        }
    }
    Ok(())
}

/// Percorre a particao toda (ate 6 niveis, `MAX_NODES` itens). `fat` = a primeira FAT inteira; `rd(setor, buf)` le setores.
pub fn scan(v: &Vol, fat: &[u8], rd: &mut dyn FnMut(u32, &mut [u8]) -> bool) -> Result<Vec<Node>, &'static str> { scan_with(v, &mut |c| v.entry(fat, c), rd) }
/// `scan` com a FAT lida sob demanda (`next`, ver `Vol::chain_fn`).
pub fn scan_with(v: &Vol, next: &mut dyn FnMut(u32) -> u32, rd: &mut dyn FnMut(u32, &mut [u8]) -> bool) -> Result<Vec<Node>, &'static str> {
    let root = if v.fat32 { read_all(&v.chain_fn(next, v.root_cluster).ok_or("raiz FAT32 quebrada")?, rd).map_err(|_| "erro de leitura da raiz")? }
        else { let mut r = vec![0u8; v.root_sectors as usize * 512]; if !rd(v.root_start, &mut r) { return Err("erro de leitura da raiz") } r };
    let mut out = Vec::new();
    walk(v, next, rd, &root, "", 0, &mut out)?;
    Ok(out)
}

#[cfg(test)]
mod t {
    use super::*;
    fn ent(name: &[u8; 11], attr: u8, first: u16, size: u32, nt: u8) -> [u8; 32] {
        let mut e = [0u8; 32]; e[..11].copy_from_slice(name); e[11] = attr; e[12] = nt; e[26..28].copy_from_slice(&first.to_le_bytes()); e[28..32].copy_from_slice(&size.to_le_bytes()); e
    }
    fn lfn(name: &str, short: &[u8; 11]) -> [u8; 32] { // um unico pedaco (nome <= 13 letras)
        let sum = short.iter().fold(0u8, |s, &c| ((s & 1) << 7).wrapping_add(s >> 1).wrapping_add(c));
        let mut u: Vec<u16> = name.encode_utf16().collect(); u.push(0); u.resize(13, 0xFFFF);
        let mut e = [0u8; 32]; e[0] = 0x41; e[11] = 0x0F; e[13] = sum;
        for (i, o) in [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30].iter().enumerate() { e[*o..*o + 2].copy_from_slice(&u[i].to_le_bytes()) }
        e
    }
    /// FAT16 de 1 setor/cluster: reservado 1, 2 FATs de 17, raiz 2 setores (data_start = 1+34+2 = 37), 4100 clusters.
    fn img() -> Vec<u8> {
        let ds = 37usize; let mut im = vec![0u8; (ds + 4100) * 512];
        im[11..13].copy_from_slice(&512u16.to_le_bytes()); im[13] = 1; im[14..16].copy_from_slice(&1u16.to_le_bytes()); im[16] = 2;
        im[17..19].copy_from_slice(&32u16.to_le_bytes()); im[22..24].copy_from_slice(&17u16.to_le_bytes()); im[32..36].copy_from_slice(&((ds + 4100) as u32).to_le_bytes());
        im[43..54].copy_from_slice(b"ROMS       "); im[510] = 0x55; im[511] = 0xAA;
        for (c, v) in [(0usize, 0xFFF8u16), (1, 0xFFFF), (2, 0xFFFF), (3, 6), (4, 0xFFFF), (6, 0xFFFF)] { im[512 + c * 2..514 + c * 2].copy_from_slice(&v.to_le_bytes()) }
        let short = b"POKEMO~1GBA";
        let root: Vec<[u8; 32]> = vec![ent(b"ROMS       ", 8, 0, 0, 0), ent(b"DELETED TXT", 0, 9, 5, 0), lfn("Pokemon.gba", short), ent(short, 0x20, 3, 700, 0), ent(b"SUB        ", 0x10, 2, 0, 0)];
        let mut r = root; r[1][0] = 0xE5;
        for (i, e) in r.iter().enumerate() { im[35 * 512 + i * 32..35 * 512 + i * 32 + 32].copy_from_slice(e) }
        let sub = [ent(b".          ", 0x10, 2, 0, 0), ent(b"..         ", 0x10, 0, 0, 0), ent(b"INNER   GBA", 0x20, 4, 512, 0x18)];
        for (i, e) in sub.iter().enumerate() { im[(ds) * 512 + i * 32..(ds) * 512 + i * 32 + 32].copy_from_slice(e) }
        im
    }
    #[test] fn le_arvore_com_nomes_longos_e_fragmentos() {
        let im = img(); let v = Vol::parse(&im).unwrap();
        assert_eq!((v.data_start, v.clusters), (37, 4100));
        let fat = &im[512..512 + 17 * 512];
        let mut rd = |s: u32, b: &mut [u8]| { let o = s as usize * 512; b.copy_from_slice(&im[o..o + b.len()]); true };
        let n = scan(&v, fat, &mut rd).unwrap();
        let p: Vec<&str> = n.iter().map(|x| x.path.as_str()).collect();
        assert_eq!(p, ["/Pokemon.gba", "/SUB", "/SUB/inner.gba"]);
        assert_eq!(n[0].ext, [Ext { start: 38, n: 1 }, Ext { start: 41, n: 1 }]); // clusters 3 e 6: fragmentado
        assert!(n[1].dir && n[2].size == 512 && n[2].ext == [Ext { start: 39, n: 1 }]);
    }
    #[test] fn rejeita_cadeia_com_laco_e_fat_invalido() {
        let v = Vol::parse(&img()).unwrap();
        let mut fat = vec![0u8; 512]; fat[6..8].copy_from_slice(&3u16.to_le_bytes()); // 3 -> 3
        assert!(v.chain(&fat, 3).is_none());
        assert!(Vol::parse(&[0u8; 512]).is_none());
    }

    /// FAT32 minimo: 1 setor/cluster, reservado 32, 1 FAT de 520 setores, raiz = cluster 2; 66000 clusters.
    fn img32() -> Vec<u8> {
        let (res, fs, n) = (32usize, 520usize, 66000usize); let ds = res + fs; let mut im = vec![0u8; (ds + n) * 512];
        im[11..13].copy_from_slice(&512u16.to_le_bytes()); im[13] = 1; im[14..16].copy_from_slice(&(res as u16).to_le_bytes()); im[16] = 1;
        im[32..36].copy_from_slice(&((ds + n) as u32).to_le_bytes()); im[36..40].copy_from_slice(&(fs as u32).to_le_bytes()); im[44..48].copy_from_slice(&2u32.to_le_bytes());
        im[510] = 0x55; im[511] = 0xAA;
        let set = |im: &mut Vec<u8>, c: usize, v: u32| im[res * 512 + c * 4..res * 512 + c * 4 + 4].copy_from_slice(&v.to_le_bytes());
        for (c, v) in [(0usize, 0x0FFF_FFF8u32), (1, 0x0FFF_FFFF), (2, 0x0FFF_FFFF), (3, 0x0FFF_FFFF), (4, 6), (6, 0x0FFF_FFFF), (7, 0x0FFF_FFFF)] { set(&mut im, c, v) }
        let mut put = |c: usize, i: usize, e: [u8; 32]| { let o = (ds + (c - 2)) * 512 + i * 32; im[o..o + 32].copy_from_slice(&e); };
        let mut sub = ent(b"SUB        ", 0x10, 0, 0, 0); sub[20..22].copy_from_slice(&0u16.to_le_bytes()); sub[26..28].copy_from_slice(&3u16.to_le_bytes());
        let mut f = ent(b"FOTO    JPG", 0x20, 0, 900, 0); f[20..22].copy_from_slice(&0u16.to_le_bytes()); f[26..28].copy_from_slice(&4u16.to_le_bytes());
        put(2, 0, ent(b"PENDRIVE   ", 8, 0, 0, 0)); put(2, 1, sub); put(2, 2, f);
        let mut in1 = ent(b"DENTRO  TXT", 0x20, 0, 10, 0); in1[26..28].copy_from_slice(&7u16.to_le_bytes()); put(3, 0, in1);
        im
    }
    #[test] fn le_fat32_raiz_em_cluster_e_subpasta() {
        let im = img32(); let v = Vol::parse(&im).unwrap();
        assert!(v.fat32 && v.root_cluster == 2 && v.clusters == 66000 && v.data_start == 552);
        let fat = &im[32 * 512..(32 + 520) * 512];
        let mut rd = |s: u32, b: &mut [u8]| { let o = s as usize * 512; b.copy_from_slice(&im[o..o + b.len()]); true };
        let n = scan(&v, fat, &mut rd).unwrap();
        let p: Vec<&str> = n.iter().map(|x| x.path.as_str()).collect();
        assert_eq!(p, ["/SUB", "/SUB/DENTRO.TXT", "/FOTO.JPG"]);
        assert_eq!(n[2].ext, [Ext { start: 554, n: 1 }, Ext { start: 556, n: 1 }]); // clusters 4 -> 6: fragmentado
    }
    #[test] fn fat32_rejeita_contagem_de_clusters_incoerente() {
        let mut im = img32(); im[32..36].copy_from_slice(&(552u32 + 5000).to_le_bytes()); // poucos clusters para FAT32
        assert!(Vol::parse(&im).is_none());
    }

    #[test] fn scan_com_fat_sob_demanda_igual_a_fat_inteira() {
        for (im, f0, fs) in [(img32(), 32usize, 520usize), (img(), 1, 17)] {
            let v = Vol::parse(&im).unwrap(); let fat = &im[f0 * 512..(f0 + fs) * 512];
            let mut rd = |s: u32, b: &mut [u8]| { let o = s as usize * 512; b.copy_from_slice(&im[o..o + b.len()]); true };
            let a = scan(&v, fat, &mut rd).unwrap();
            let mut lidas = 0;
            let mut next = |c: u32| { let (o, w) = v.entry_pos(c); lidas += 1; let o = f0 * 512 + o as usize; v.entry_of(&im[o..o + w]) };
            let b = scan_with(&v, &mut next, &mut rd).unwrap();
            assert!(lidas > 0 && a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| x.path == y.path && x.ext == y.ext && x.size == y.size));
        }
    }
}
