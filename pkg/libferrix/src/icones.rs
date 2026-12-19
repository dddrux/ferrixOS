//! Icones do tema Oxygen (KDE, LGPL-3.0) embutidos em `userland/oxygen.dat` (gerado por `tools/mkoxygen.py`).
//! Formato: "OXY1", n:u16, n x {id:u8, lado:u8, ncor:u16 (0 = 256), desl:u32}, e por imagem: paleta ARGB (u32 LE, indice 0 = transparente) + lado*lado indices.
//! Logica pura (testavel no PC); o desenho com transparencia esta em `Tela::icone`. Ids em `oxygen_ids` (ex.: `icones::ids::PASTA`).
pub use crate::oxygen_ids as ids;
static DADOS: &[u8] = include_bytes!("../../../userland/oxygen.dat");

#[derive(Clone, Copy)]
pub struct Icone { pub lado: usize, pal: &'static [u8], px: &'static [u8] }
fn u16_(d: &[u8], o: usize) -> usize { u16::from_le_bytes([d[o], d[o + 1]]) as usize }
fn u32_(d: &[u8], o: usize) -> usize { u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]]) as usize }
/// Procura o icone `id` no tamanho `lado`; se nao existir nesse tamanho, usa o mais proximo (prefere o maior).
pub fn achar(id: u8, lado: usize) -> Option<Icone> { achar_em(DADOS, id, lado) }
pub fn achar_em(d: &'static [u8], id: u8, lado: usize) -> Option<Icone> {
    if d.len() < 6 || &d[..4] != b"OXY1" { return None }
    let n = u16_(d, 4); let mut melhor: Option<(usize, usize)> = None; // (distancia, entrada)
    for k in 0..n {
        let e = 6 + 8 * k; if e + 8 > d.len() || d[e] != id { continue }
        let s = d[e + 1] as usize; let dist = if s >= lado { s - lado } else { (lado - s) * 2 + 1 };
        if melhor.map_or(true, |(m, _)| dist < m) { melhor = Some((dist, e)) }
    }
    let e = melhor?.1; let (s, nc, off) = (d[e + 1] as usize, u16_(d, e + 2), u32_(d, e + 4)); let nc = if nc == 0 { 256 } else { nc };
    let fim = off + nc * 4 + s * s; if fim > d.len() { return None }
    Some(Icone { lado: s, pal: &d[off..off + nc * 4], px: &d[off + nc * 4..fim] })
}
impl Icone {
    /// Cor ARGB do pixel (x, y).
    pub fn cor(&self, x: usize, y: usize) -> u32 { let o = self.px[y * self.lado + x] as usize * 4; u32_(self.pal, o) as u32 }
    /// Chama `f(x, y, argb)` para cada pixel nao transparente.
    pub fn para_cada(&self, mut f: impl FnMut(usize, usize, u32)) {
        for (i, &p) in self.px.iter().enumerate() { if p != 0 { let c = u32_(self.pal, p as usize * 4) as u32; if c >> 24 != 0 { f(i % self.lado, i / self.lado, c) } } }
    }
}
/// Mistura o pixel ARGB `c` por cima do pixel opaco `fundo` (0xRRGGBB).
pub fn sobre(fundo: u32, c: u32) -> u32 {
    let a = c >> 24; if a >= 255 { return c & 0xffffff } if a == 0 { return fundo }
    let m = |s: u32| (((c >> s & 255) * a + (fundo >> s & 255) * (255 - a) + 127) / 255) << s;
    m(16) | m(8) | m(0)
}
#[cfg(test)] mod t {
    use super::*;
    #[test] fn todos_os_ids_existem() {
        for id in 0..ids::N_ICONES { let i = achar(id, 16).unwrap_or_else(|| panic!("icone {id} faltando")); assert!(i.lado >= 16); let mut n = 0; i.para_cada(|_, _, _| n += 1); assert!(n > 20, "icone {id} vazio") }
        assert!(achar(ids::N_ICONES, 16).is_none());
    }
    #[test] fn tamanhos() {
        assert_eq!(achar(ids::PASTA, 48).unwrap().lado, 48); assert_eq!(achar(ids::PASTA, 32).unwrap().lado, 32); assert_eq!(achar(ids::PASTA, 16).unwrap().lado, 16);
        assert_eq!(achar(ids::TERMINAL, 40).unwrap().lado, 48); // sem 40: usa o maior mais proximo
        assert_eq!(achar(ids::TERMINAL, 16).unwrap().lado, 32); // sem 16: so ha 48 e 32 -> 32 (mais perto)
        assert_eq!(achar(ids::WIFI_ON, 22).unwrap().lado, 22); assert_eq!(achar(ids::FECHAR, 16).unwrap().lado, 16);
        for (id, l) in [(ids::TERMINAL, 48), (ids::LIXEIRA_CHEIA, 48), (ids::INICIAR, 32), (ids::VOL_MUDO, 22), (ids::ARQUIVO, 16)] { let i = achar(id, l).unwrap(); assert_eq!(i.lado, l); assert_eq!(i.cor(0, 0) >> 24, 0, "canto transparente") }
    }
    #[test] fn mistura_alfa() { assert_eq!(sobre(0x102030, 0xff112233), 0x112233); assert_eq!(sobre(0x102030, 0x00ffffff), 0x102030); assert_eq!(sobre(0x000000, 0x80ffffff), 0x808080); }
    #[test] fn dados_invalidos() { assert!(achar_em(b"", 0, 16).is_none()); assert!(achar_em(b"XXXX\0\0", 0, 16).is_none()); assert!(achar_em(b"OXY1\x01\x00\x00\x10\x00\x00\x00\x00\x00\x00", 0, 16).is_none()); }
}
