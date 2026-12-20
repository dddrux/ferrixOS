//! Manifesto (META-INF/MANIFEST.MF) e descritor (.jad) de MIDlets: linhas `Chave: valor`, continuacao com espaco inicial.
use alloc::{string::String, vec::Vec};

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Atributos { pub itens: Vec<(String, String)> }

/// Um `MIDlet-N: nome, icone, classe`.
#[derive(Debug, Clone, PartialEq)]
pub struct Entrada { pub nome: String, pub icone: String, pub classe: String }

impl Atributos {
    /// Le so a secao principal (ate a primeira linha em branco). Chaves sao comparadas sem diferenciar maiusculas.
    pub fn parse(txt: &str) -> Atributos {
        let mut itens: Vec<(String, String)> = Vec::new();
        for linha in txt.split('\n') {
            let l = linha.strip_suffix('\r').unwrap_or(linha);
            if l.is_empty() { if itens.is_empty() { continue } break }
            if let Some(resto) = l.strip_prefix(' ') { if let Some(u) = itens.last_mut() { u.1.push_str(resto) } continue }
            if let Some(p) = l.find(':') { itens.push((String::from(l[..p].trim()), String::from(l[p + 1..].trim()))) }
        }
        Atributos { itens }
    }
    pub fn get(&self, chave: &str) -> Option<&str> { self.itens.iter().find(|(k, _)| k.eq_ignore_ascii_case(chave)).map(|(_, v)| v.as_str()) }
    /// Acrescenta/substitui atributos de `outro` (o .jad tem precedencia sobre o manifesto).
    pub fn mesclar(&mut self, outro: &Atributos) {
        for (k, v) in &outro.itens {
            match self.itens.iter_mut().find(|(a, _)| a.eq_ignore_ascii_case(k)) { Some(e) => e.1 = v.clone(), None => self.itens.push((k.clone(), v.clone())) }
        }
    }
    /// MIDlet-1, MIDlet-2, ... em ordem.
    pub fn midlets(&self) -> Vec<Entrada> {
        let mut r = Vec::new();
        let mut n = 1;
        while let Some(v) = self.get(&alloc::format!("MIDlet-{}", n)) {
            let mut it = v.splitn(3, ',').map(|x| x.trim());
            let (nome, icone, classe) = (it.next().unwrap_or(""), it.next().unwrap_or(""), it.next().unwrap_or(""));
            if classe.is_empty() { break }
            r.push(Entrada { nome: String::from(nome), icone: String::from(icone), classe: String::from(classe) });
            n += 1;
        }
        r
    }
}
