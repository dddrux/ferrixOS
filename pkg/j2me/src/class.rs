//! Parser de arquivos .class (JVMS cap. 4). Guarda referencias aos bytes originais (sem copiar).
use crate::Erro;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Const<'a> {
    Nulo, Utf8(&'a [u8]), Int(i32), Float(f32), Long(i64), Double(f64),
    Classe(u16), Str(u16), Campo(u16, u16), Metodo(u16, u16), IMetodo(u16, u16), NomeTipo(u16, u16),
    Handle(u8, u16), MTipo(u16), Dinamico(u16, u16), InvokeDyn(u16, u16),
}

#[derive(Debug, Clone)]
pub struct Attr<'a> { pub nome: u16, pub dados: &'a [u8] }

#[derive(Debug, Clone)]
pub struct Membro<'a> { pub acesso: u16, pub nome: u16, pub desc: u16, pub attrs: Vec<Attr<'a>> }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Excecao { pub ini: u16, pub fim: u16, pub handler: u16, pub tipo: u16 }

#[derive(Debug, Clone)]
pub struct Codigo<'a> { pub max_pilha: u16, pub max_locais: u16, pub codigo: &'a [u8], pub excecoes: Vec<Excecao> }

#[derive(Debug, Clone)]
pub struct Class<'a> {
    pub menor: u16, pub maior: u16, pub pool: Vec<Const<'a>>, pub acesso: u16, pub esta: u16, pub super_: u16,
    pub interfaces: Vec<u16>, pub campos: Vec<Membro<'a>>, pub metodos: Vec<Membro<'a>>, pub attrs: Vec<Attr<'a>>,
}

struct R<'a> { d: &'a [u8], p: usize }
impl<'a> R<'a> {
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], Erro> {
        let e = self.p.checked_add(n).ok_or(Erro::Truncado)?;
        let s = self.d.get(self.p..e).ok_or(Erro::Truncado)?;
        self.p = e; Ok(s)
    }
    fn u1(&mut self) -> Result<u8, Erro> { Ok(self.bytes(1)?[0]) }
    fn u2(&mut self) -> Result<u16, Erro> { let b = self.bytes(2)?; Ok((b[0] as u16) << 8 | b[1] as u16) }
    fn u4(&mut self) -> Result<u32, Erro> { let b = self.bytes(4)?; Ok((b[0] as u32) << 24 | (b[1] as u32) << 16 | (b[2] as u32) << 8 | b[3] as u32) }
}

fn attrs<'a>(r: &mut R<'a>) -> Result<Vec<Attr<'a>>, Erro> {
    let n = r.u2()? as usize; let mut v = Vec::with_capacity(n);
    for _ in 0..n { let nome = r.u2()?; let l = r.u4()? as usize; v.push(Attr { nome, dados: r.bytes(l)? }); }
    Ok(v)
}

fn membros<'a>(r: &mut R<'a>) -> Result<Vec<Membro<'a>>, Erro> {
    let n = r.u2()? as usize; let mut v = Vec::with_capacity(n);
    for _ in 0..n { let (acesso, nome, desc) = (r.u2()?, r.u2()?, r.u2()?); v.push(Membro { acesso, nome, desc, attrs: attrs(r)? }); }
    Ok(v)
}

/// Decodifica "modified UTF-8" (NUL como C0 80, pares substitutos em 3 bytes) para String.
pub fn mutf8(b: &[u8]) -> Result<String, Erro> {
    let mut u: Vec<u16> = Vec::with_capacity(b.len()); let mut i = 0;
    while i < b.len() {
        let c = b[i] as u16;
        if c < 0x80 { u.push(c); i += 1; }
        else if c & 0xe0 == 0xc0 { let c2 = *b.get(i + 1).ok_or(Erro::Utf8)? as u16; if c2 & 0xc0 != 0x80 { return Err(Erro::Utf8) } u.push((c & 0x1f) << 6 | (c2 & 0x3f)); i += 2; }
        else if c & 0xf0 == 0xe0 {
            let (c2, c3) = (*b.get(i + 1).ok_or(Erro::Utf8)? as u16, *b.get(i + 2).ok_or(Erro::Utf8)? as u16);
            if c2 & 0xc0 != 0x80 || c3 & 0xc0 != 0x80 { return Err(Erro::Utf8) }
            u.push((c & 0x0f) << 12 | (c2 & 0x3f) << 6 | (c3 & 0x3f)); i += 3;
        } else { return Err(Erro::Utf8) }
    }
    Ok(String::from_utf16_lossy(&u))
}

impl<'a> Class<'a> {
    pub fn parse(d: &'a [u8]) -> Result<Class<'a>, Erro> {
        let mut r = R { d, p: 0 };
        if r.u4()? != 0xCAFE_BABE { return Err(Erro::Magic) }
        let (menor, maior) = (r.u2()?, r.u2()?);
        if maior > 52 { return Err(Erro::Versao) }
        let n = r.u2()? as usize; let mut pool = Vec::with_capacity(n); pool.push(Const::Nulo); let mut i = 1;
        while i < n {
            let tag = r.u1()?;
            let c = match tag {
                1 => { let l = r.u2()? as usize; Const::Utf8(r.bytes(l)?) }
                3 => Const::Int(r.u4()? as i32),
                4 => Const::Float(f32::from_bits(r.u4()?)),
                5 | 6 => { let h = r.u4()? as u64; let l = r.u4()? as u64; let v = (h << 32) | l; if tag == 5 { Const::Long(v as i64) } else { Const::Double(f64::from_bits(v)) } }
                7 => Const::Classe(r.u2()?),
                8 => Const::Str(r.u2()?),
                9 => Const::Campo(r.u2()?, r.u2()?),
                10 => Const::Metodo(r.u2()?, r.u2()?),
                11 => Const::IMetodo(r.u2()?, r.u2()?),
                12 => Const::NomeTipo(r.u2()?, r.u2()?),
                15 => Const::Handle(r.u1()?, r.u2()?),
                16 => Const::MTipo(r.u2()?),
                17 => Const::Dinamico(r.u2()?, r.u2()?),
                18 => Const::InvokeDyn(r.u2()?, r.u2()?),
                19 | 20 => { r.u2()?; Const::Nulo }
                _ => return Err(Erro::Invalido),
            };
            pool.push(c); i += 1;
            if tag == 5 || tag == 6 { pool.push(Const::Nulo); i += 1; } // long/double ocupam 2 entradas
        }
        if i > n { return Err(Erro::Invalido) }
        let (acesso, esta, super_) = (r.u2()?, r.u2()?, r.u2()?);
        let ni = r.u2()? as usize; let mut interfaces = Vec::with_capacity(ni);
        for _ in 0..ni { interfaces.push(r.u2()?); }
        let campos = membros(&mut r)?; let metodos = membros(&mut r)?; let attrs = attrs(&mut r)?;
        let c = Class { menor, maior, pool, acesso, esta, super_, interfaces, campos, metodos, attrs };
        if c.nome_classe(esta).is_none() { return Err(Erro::Indice) }
        Ok(c)
    }

    pub fn utf8(&self, i: u16) -> Option<&'a [u8]> { match self.pool.get(i as usize) { Some(Const::Utf8(b)) => Some(*b), _ => None } }
    pub fn nome_classe(&self, i: u16) -> Option<&'a [u8]> { match self.pool.get(i as usize) { Some(Const::Classe(n)) => self.utf8(*n), _ => None } }
    /// Nome interno desta classe (ex.: b"Jogo" ou b"br/app/Jogo").
    pub fn nome(&self) -> &'a [u8] { self.nome_classe(self.esta).unwrap_or(b"") }
    /// Nome da superclasse; None so em java/lang/Object.
    pub fn nome_super(&self) -> Option<&'a [u8]> { if self.super_ == 0 { None } else { self.nome_classe(self.super_) } }

    pub fn achar_metodo(&self, nome: &[u8], desc: &[u8]) -> Option<&Membro<'a>> {
        self.metodos.iter().find(|m| self.utf8(m.nome) == Some(nome) && self.utf8(m.desc) == Some(desc))
    }
    pub fn achar_campo(&self, nome: &[u8], desc: &[u8]) -> Option<&Membro<'a>> {
        self.campos.iter().find(|m| self.utf8(m.nome) == Some(nome) && self.utf8(m.desc) == Some(desc))
    }

    /// Le o atributo Code de um metodo (None se abstrato/nativo).
    pub fn codigo(&self, m: &Membro<'a>) -> Result<Option<Codigo<'a>>, Erro> {
        for a in &m.attrs {
            if self.utf8(a.nome) != Some(&b"Code"[..]) { continue }
            let mut r = R { d: a.dados, p: 0 };
            let (max_pilha, max_locais) = (r.u2()?, r.u2()?);
            let l = r.u4()? as usize; let codigo = r.bytes(l)?;
            let ne = r.u2()? as usize; let mut excecoes = Vec::with_capacity(ne);
            for _ in 0..ne { excecoes.push(Excecao { ini: r.u2()?, fim: r.u2()?, handler: r.u2()?, tipo: r.u2()? }); }
            return Ok(Some(Codigo { max_pilha, max_locais, codigo, excecoes }));
        }
        Ok(None)
    }
}
