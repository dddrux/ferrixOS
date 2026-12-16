//! HOME em disco (particao MBR 0xDA): [indice A][indice B][area de dados]. So o indice (metadados) vai para a RAM; o conteudo
//! dos arquivos fica em extents na area de dados, gravado sempre em espaco livre (copy-on-write) e lido sob demanda.
//! O indice novo e gravado no slot mais antigo com o cabecalho por ultimo: queda de energia preserva o anterior.
use alloc::vec::Vec;

pub const MAGIC: &[u8; 12] = b"FERRIXFS1\n\0\0";
/// Trecho de setores consecutivos, relativo ao inicio da area de dados.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ext { pub start: u32, pub n: u32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout { pub idx: u32, pub data: u32, pub data_sectors: u32 }
/// Divisao da particao: 2 slots de indice (1/128 cada, de 2 a 32 MiB) e o resto para dados. `None` se for pequena demais.
pub fn layout(part_sectors: u32) -> Option<Layout> {
    let idx = (part_sectors / 128).clamp(4096, 65536) & !7;
    if part_sectors < 2 * idx + 2048 { return None }
    Some(Layout { idx, data: 2 * idx, data_sectors: part_sectors - 2 * idx })
}
pub fn max_index(idx_sectors: u32) -> usize { (idx_sectors as usize).saturating_sub(1) * 512 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head { pub seq: u32, pub len: u32, pub sum: u32 }
pub fn head_format(h: Head) -> [u8; 512] {
    let mut s = [0u8; 512];
    s[..12].copy_from_slice(MAGIC);
    for (i, v) in [h.seq, h.len, h.sum].iter().enumerate() { s[12 + i * 4..16 + i * 4].copy_from_slice(&v.to_le_bytes()) }
    s
}
pub fn head_parse(s: &[u8], max: usize) -> Option<Head> {
    if s.len() < 24 || &s[..12] != MAGIC { return None }
    let w = |o: usize| u32::from_le_bytes([s[o], s[o + 1], s[o + 2], s[o + 3]]);
    let h = Head { seq: w(12), len: w(16), sum: w(20) };
    if h.len as usize <= max { Some(h) } else { None }
}

/// Entrada do indice: tipo b'5' pasta, b'0' arquivo; `path` com a barra inicial.
#[derive(Debug, PartialEq)]
pub struct Entry<'a> { pub path: &'a str, pub kind: u8, pub len: u32, pub ext: Vec<Ext> }
pub fn put(out: &mut Vec<u8>, path: &str, kind: u8, len: u32, ext: &[Ext]) -> Result<(), &'static str> {
    if path.len() > 255 || ext.len() > 0xFFFF { return Err("nome de arquivo longo demais") }
    out.try_reserve(8 + path.len() + 4 + ext.len() * 8).map_err(|_| "sem memoria")?;
    out.push(kind); out.push(path.len() as u8); out.extend_from_slice(path.as_bytes());
    out.extend_from_slice(&len.to_le_bytes()); out.extend_from_slice(&(ext.len() as u16).to_le_bytes());
    for e in ext { out.extend_from_slice(&e.start.to_le_bytes()); out.extend_from_slice(&e.n.to_le_bytes()) }
    Ok(())
}
pub struct Iter<'a> { b: &'a [u8], pos: usize }
pub fn entries(b: &[u8]) -> Iter<'_> { Iter { b, pos: 0 } }
impl<'a> Iterator for Iter<'a> {
    type Item = Result<Entry<'a>, &'static str>;
    fn next(&mut self) -> Option<Self::Item> {
        let b = self.b;
        if self.pos >= b.len() || b[self.pos] == 0 { return None }
        let r = (|| {
            let kind = b[self.pos]; let pl = *b.get(self.pos + 1).ok_or("indice truncado")? as usize;
            let p0 = self.pos + 2;
            let path = core::str::from_utf8(b.get(p0..p0 + pl).ok_or("indice truncado")?).map_err(|_| "indice invalido")?;
            let m = b.get(p0 + pl..p0 + pl + 6).ok_or("indice truncado")?;
            let len = u32::from_le_bytes([m[0], m[1], m[2], m[3]]); let ne = u16::from_le_bytes([m[4], m[5]]) as usize;
            let e0 = p0 + pl + 6;
            let raw = b.get(e0..e0 + ne * 8).ok_or("indice truncado")?;
            let w = |o: usize| u32::from_le_bytes([raw[o], raw[o + 1], raw[o + 2], raw[o + 3]]);
            let mut ext = Vec::new(); ext.try_reserve_exact(ne).map_err(|_| "sem memoria")?;
            for i in 0..ne { ext.push(Ext { start: w(i * 8), n: w(i * 8 + 4) }) }
            self.pos = e0 + ne * 8;
            Ok(Entry { path, kind, len, ext })
        })();
        if r.is_err() { self.pos = b.len() }
        Some(r)
    }
}
/// Alocador de setores livres da area de dados (lista ordenada e sem sobreposicao).
pub struct Alloc { free: Vec<Ext> }
impl Alloc {
    pub fn new(total: u32) -> Alloc { Alloc { free: if total > 0 { alloc::vec![Ext { start: 0, n: total }] } else { Vec::new() } } }
    pub fn free_sectors(&self) -> u32 { self.free.iter().map(|e| e.n).sum() }
    /// Marca `e` como usado (ao ler o indice). `false` se ja estava usado/fora da area: indice inconsistente.
    pub fn take(&mut self, e: Ext) -> bool {
        if e.n == 0 { return true }
        let Some(i) = self.free.iter().position(|f| f.start <= e.start && e.start + e.n <= f.start + f.n) else { return false };
        let f = self.free[i]; let (left, right) = (e.start - f.start, f.start + f.n - (e.start + e.n));
        match (left > 0, right > 0) {
            (false, false) => { self.free.remove(i); }
            (true, false) => self.free[i].n = left,
            (false, true) => self.free[i] = Ext { start: e.start + e.n, n: right },
            (true, true) => { self.free[i].n = left; self.free.insert(i + 1, Ext { start: e.start + e.n, n: right }) }
        }
        true
    }
    /// Devolve `e` (junta com vizinhos).
    pub fn free(&mut self, e: Ext) {
        if e.n == 0 { return }
        let i = self.free.partition_point(|f| f.start < e.start);
        self.free.insert(i, e);
        if i + 1 < self.free.len() && self.free[i].start + self.free[i].n == self.free[i + 1].start { self.free[i].n += self.free[i + 1].n; self.free.remove(i + 1); }
        if i > 0 && self.free[i - 1].start + self.free[i - 1].n == self.free[i].start { self.free[i - 1].n += self.free[i].n; self.free.remove(i); }
    }
    /// `n` setores: um trecho so se houver, senao varios. `None` (sem alterar nada) se nao couber.
    pub fn alloc(&mut self, n: u32) -> Option<Vec<Ext>> {
        if n == 0 { return Some(Vec::new()) }
        if self.free_sectors() < n { return None }
        let mut out = Vec::new();
        if let Some(i) = self.free.iter().position(|f| f.n >= n) {
            out.push(Ext { start: self.free[i].start, n });
            if self.free[i].n == n { self.free.remove(i); } else { self.free[i].start += n; self.free[i].n -= n }
            return Some(out);
        }
        let mut left = n;
        while left > 0 {
            let f = self.free[0]; let k = f.n.min(left);
            out.push(Ext { start: f.start, n: k }); left -= k;
            if k == f.n { self.free.remove(0); } else { self.free[0] = Ext { start: f.start + k, n: f.n - k } }
        }
        Some(out)
    }
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn layout_e_cabecalho() {
        assert_eq!(layout(100), None);
        let l = layout(131072).unwrap(); assert_eq!((l.idx, l.data, l.data_sectors), (4096, 8192, 122880));
        assert_eq!(layout(15_000_000).unwrap().idx, 65536);
        let h = Head { seq: 3, len: 40, sum: 9 };
        assert_eq!(head_parse(&head_format(h), 100), Some(h)); assert_eq!(head_parse(&head_format(h), 10), None);
    }
    #[test] fn indice_ida_e_volta() {
        let mut b = Vec::new();
        put(&mut b, "/home/live", b'5', 0, &[]).unwrap();
        put(&mut b, "/home/live/a.gba", b'0', 777, &[Ext { start: 5, n: 2 }, Ext { start: 40, n: 1 }]).unwrap();
        b.resize(b.len() + 4, 0);
        let v: Vec<_> = entries(&b).collect::<Result<_, _>>().unwrap();
        assert_eq!(v.len(), 2); assert_eq!(v[1].path, "/home/live/a.gba"); assert_eq!(v[1].ext[1], Ext { start: 40, n: 1 }); assert_eq!(v[1].len, 777);
        b.truncate(20); assert!(entries(&b).any(|e| e.is_err()));
    }
    #[test] fn alocador() {
        let mut a = Alloc::new(100);
        let x = a.alloc(30).unwrap(); let y = a.alloc(30).unwrap(); let z = a.alloc(30).unwrap();
        assert_eq!((x[0].start, y[0].start, z[0].start, a.free_sectors()), (0, 30, 60, 10));
        a.free(y[0]); assert_eq!(a.alloc(30).unwrap()[0].start, 30);
        let mut a = Alloc::new(100);
        assert!(a.take(Ext { start: 10, n: 10 }) && a.take(Ext { start: 50, n: 10 }) && !a.take(Ext { start: 15, n: 2 }));
        let big = a.alloc(70).unwrap(); assert!(big.len() > 1 && big.iter().map(|e| e.n).sum::<u32>() == 70);
        assert!(a.alloc(11).is_none()); assert_eq!(a.free_sectors(), 10);
        for e in big { a.free(e) } a.free(Ext { start: 10, n: 10 }); a.free(Ext { start: 50, n: 10 });
        assert_eq!(a.free_sectors(), 100); assert_eq!(a.alloc(100).unwrap(), alloc::vec![Ext { start: 0, n: 100 }]);
    }
}
