//! Leitor de zip/.jar em memoria (diretorio central; metodos 0 = stored e 8 = deflate; confere o CRC-32).
use crate::{inflate::inflar, Erro};
use alloc::vec::Vec;

const LIMITE: usize = 16 * 1024 * 1024; // maximo por entrada (protege a RAM contra "zip bomb")

const fn tabela() -> [u32; 256] {
    let mut t = [0u32; 256]; let mut i = 0;
    while i < 256 {
        let mut c = i as u32; let mut k = 0;
        while k < 8 { c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 }; k += 1; }
        t[i] = c; i += 1;
    }
    t
}
static TAB: [u32; 256] = tabela();

pub fn crc32(d: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in d { c = TAB[((c ^ b as u32) & 0xff) as usize] ^ (c >> 8); }
    !c
}

fn u16le(d: &[u8], o: usize) -> Result<u16, Erro> { let b = d.get(o..o + 2).ok_or(Erro::Truncado)?; Ok(b[0] as u16 | (b[1] as u16) << 8) }
fn u32le(d: &[u8], o: usize) -> Result<u32, Erro> { let b = d.get(o..o + 4).ok_or(Erro::Truncado)?; Ok(b[0] as u32 | (b[1] as u32) << 8 | (b[2] as u32) << 16 | (b[3] as u32) << 24) }

#[derive(Debug, Clone, Copy)]
pub struct Entrada<'a> { pub nome: &'a str, pub metodo: u16, pub crc: u32, pub comprimido: usize, pub tamanho: usize, off: usize }

pub struct Zip<'a> { d: &'a [u8], pub entradas: Vec<Entrada<'a>> }

impl<'a> Zip<'a> {
    pub fn abrir(d: &'a [u8]) -> Result<Zip<'a>, Erro> {
        let fim = d.len();
        if fim < 22 { return Err(Erro::Truncado) }
        let min = fim.saturating_sub(22 + 65535);
        let mut p = fim - 22;
        let eocd = loop {
            if u32le(d, p)? == 0x0605_4b50 { break p }
            if p == min { return Err(Erro::Invalido) }
            p -= 1;
        };
        let n = u16le(d, eocd + 10)? as usize;
        let mut c = u32le(d, eocd + 16)? as usize;
        let mut entradas = Vec::with_capacity(n);
        for _ in 0..n {
            if u32le(d, c)? != 0x0201_4b50 { return Err(Erro::Invalido) }
            let (metodo, crc) = (u16le(d, c + 10)?, u32le(d, c + 16)?);
            let (comp, tam) = (u32le(d, c + 20)? as usize, u32le(d, c + 24)? as usize);
            let (nl, el, cl) = (u16le(d, c + 28)? as usize, u16le(d, c + 30)? as usize, u16le(d, c + 32)? as usize);
            let off = u32le(d, c + 42)? as usize;
            let nome = d.get(c + 46..c + 46 + nl).ok_or(Erro::Truncado)?;
            if let Ok(nome) = core::str::from_utf8(nome) { entradas.push(Entrada { nome, metodo, crc, comprimido: comp, tamanho: tam, off }) } // nome fora de UTF-8: ignora so essa entrada
            c += 46 + nl + el + cl;
        }
        Ok(Zip { d, entradas })
    }

    pub fn achar(&self, nome: &str) -> Option<&Entrada<'a>> { self.entradas.iter().find(|e| e.nome == nome) }

    pub fn extrair(&self, e: &Entrada<'a>) -> Result<Vec<u8>, Erro> {
        if e.tamanho > LIMITE { return Err(Erro::Grande) }
        if u32le(self.d, e.off)? != 0x0403_4b50 { return Err(Erro::Invalido) }
        let (nl, el) = (u16le(self.d, e.off + 26)? as usize, u16le(self.d, e.off + 28)? as usize);
        let ini = e.off + 30 + nl + el;
        let comp = self.d.get(ini..ini + e.comprimido).ok_or(Erro::Truncado)?;
        let out = match e.metodo {
            0 => { if e.comprimido != e.tamanho { return Err(Erro::Invalido) } comp.to_vec() }
            8 => inflar(comp, e.tamanho, LIMITE)?,
            _ => return Err(Erro::Metodo),
        };
        if out.len() != e.tamanho { return Err(Erro::Invalido) }
        if crc32(&out) != e.crc { return Err(Erro::Crc) }
        Ok(out)
    }

    /// Atalho: extrai a entrada pelo nome (ex.: "META-INF/MANIFEST.MF", "Jogo.class").
    pub fn ler(&self, nome: &str) -> Result<Vec<u8>, Erro> {
        let e = *self.achar(nome).ok_or(Erro::Indice)?;
        self.extrair(&e)
    }
}
