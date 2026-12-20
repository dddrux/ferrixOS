//! Tabela hash minima (enderecamento aberto) para os caches da VM: `BTreeMap` custava ~190 instrucoes por busca.
use alloc::vec::Vec;
pub trait Chave: Copy + PartialEq { fn hash(&self) -> usize; }
fn mix(x: usize) -> usize { let h = x.wrapping_mul(0x9E37_79B1); h ^ (h >> 15) }
impl Chave for usize { fn hash(&self) -> usize { mix(*self) } }
impl Chave for (usize, usize) { fn hash(&self) -> usize { mix(self.0 ^ mix(self.1)) } }
impl Chave for (usize, usize, usize) { fn hash(&self) -> usize { mix(self.0 ^ mix(self.1 ^ mix(self.2))) } }
pub struct Tab<K: Chave, V> { s: Vec<Option<(K, V)>>, n: usize }
impl<K: Chave, V> Tab<K, V> {
    pub fn new() -> Self { Tab { s: Vec::new(), n: 0 } }
    pub fn get(&self, k: &K) -> Option<&V> {
        if self.s.is_empty() { return None }
        let m = self.s.len() - 1; let mut i = k.hash() & m;
        loop { match unsafe { self.s.get_unchecked(i) } { None => return None, Some((kk, v)) => if kk == k { return Some(v) } } i = (i + 1) & m }
    }
    pub fn insert(&mut self, k: K, v: V) {
        if (self.n + 1) * 2 > self.s.len() { self.crescer() }
        let m = self.s.len() - 1; let mut i = k.hash() & m;
        loop { match &self.s[i] { None => break, Some((kk, _)) if *kk == k => break, _ => {} } i = (i + 1) & m }
        if self.s[i].is_none() { self.n += 1 } self.s[i] = Some((k, v));
    }
    fn crescer(&mut self) {
        let novo = (self.s.len() * 2).max(64); let mut s: Vec<Option<(K, V)>> = Vec::with_capacity(novo); for _ in 0..novo { s.push(None) }
        let velho = core::mem::replace(&mut self.s, s); let m = novo - 1;
        for e in velho { if let Some((k, v)) = e { let mut i = k.hash() & m; while self.s[i].is_some() { i = (i + 1) & m } self.s[i] = Some((k, v)) } }
    }
}
