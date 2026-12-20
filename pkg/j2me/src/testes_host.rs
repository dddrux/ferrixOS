//! Host (loop, teclado, softkeys, RMS em disco) com um `Sis` simulado.
use crate::host::{self, Sis};
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

const JAR_G: &[u8] = include_bytes!("../tests/midlet.jar");
const JAR_R: &[u8] = include_bytes!("../tests/recursos.jar");

#[derive(Default)]
struct Fake { arq: BTreeMap<String, Vec<u8>>, roteiro: Vec<Vec<(u16, u8)>>, t: i64, quadros: Vec<Vec<u32>>, log: String, gravacoes: usize }
impl Sis for Fake {
    fn ler(&mut self, c: &str) -> Option<Vec<u8>> { self.arq.get(c).cloned() }
    fn gravar(&mut self, c: &str, d: &[u8]) -> bool { self.arq.insert(c.into(), d.to_vec()); self.gravacoes += 1; true }
    fn agora(&mut self) -> i64 { self.t }
    fn dormir(&mut self, ms: u32) { self.t += ms as i64 }
    fn teclas(&mut self, s: &mut Vec<(u16, u8)>) { self.t += 1; if !self.roteiro.is_empty() { s.extend(self.roteiro.remove(0)) } else { s.push((1, 1)) } } // acabou o roteiro: Esc
    fn mostrar(&mut self, px: &[u32], w: i32, h: i32) { assert_eq!((w, h), (40, 30)); self.quadros.push(px.to_vec()) }
    fn log(&mut self, m: &str) { self.log.push_str(m) }
}
fn fake(jar: &[u8]) -> Fake { let mut f = Fake::default(); f.arq.insert("/h/jogo.jar".into(), jar.to_vec()); f }

#[test]
fn mapa_de_teclas() {
    assert_eq!([103, 108, 105, 106, 28].map(|c| host::tecla_midp(c).unwrap()), [-1, -2, -3, -4, -5]);
    assert_eq!([2, 5, 10, 11].map(|c| host::tecla_midp(c).unwrap()), [49, 52, 57, 48]); // 1 4 9 0
    assert_eq!([79, 77, 71, 82].map(|c| host::tecla_midp(c).unwrap()), [49, 54, 55, 48]); // numerico KP1 KP6 KP7 KP0
    assert_eq!((host::tecla_midp(59), host::tecla_midp(60), host::tecla_midp(55), host::tecla_midp(30)), (Some(-6), Some(-7), Some(42), None));
}

#[test]
fn escolha_das_softkeys() {
    let c = |r: &str, t: i32, p: i32| (0u32, String::from(r), t, p);
    assert_eq!(host::softkeys(&[]), (None, None));
    assert_eq!(host::softkeys(&[c("Sair", 7, 1)]), (None, Some(0))); // so saida: direita
    assert_eq!(host::softkeys(&[c("Menu", 1, 2), c("Sair", 7, 1)]), (Some(0), Some(1)));
    assert_eq!(host::softkeys(&[c("B", 4, 5), c("A", 4, 1), c("C", 8, 9)]), (Some(1), Some(0))); // sem saida: 2 mais prioritarios
    assert_eq!(host::softkeys(&[c("Voltar", 2, 1), c("Ok", 4, 1), c("Ajuda", 5, 3)]), (Some(1), Some(0)));
}

#[test]
fn pinta_com_barra_de_comandos_e_sai_no_esc() {
    let mut f = fake(JAR_G); f.roteiro = alloc::vec![alloc::vec![], alloc::vec![], alloc::vec![(60, 1), (60, 0), (3, 1), (3, 0)], alloc::vec![]];
    assert_eq!(host::executar(&mut f, "/h/jogo.jar", 1, 40, 30), 0, "{}", f.log);
    assert!(f.quadros.len() >= 2, "so {} quadros", f.quadros.len()); // primeiro + repaint causado pelo digito '2'
    let q = &f.quadros[0]; let p = |x: i32, y: i32| q[(y * 40 + x) as usize];
    assert_eq!(p(2, 2), 0xFFFF0000); // o paint do Canvas
    let barra_branca = (16..30).flat_map(|y| (0..16).map(move |x| (x, y))).filter(|&(x, y)| p(x, y) == 0xFFFFFFFF).count();
    let barra_direita = (16..30).flat_map(|y| (16..40).map(move |x| (x, y))).filter(|&(x, y)| p(x, y) == 0xFFFFFFFF).count();
    assert!(barra_branca == 0 && barra_direita > 5, "rotulo 'Sair' deveria estar so na direita ({} / {})", barra_branca, barra_direita);
}

#[test]
fn rms_e_gravado_ao_sair_e_relido() {
    let mut f = fake(JAR_R); f.roteiro = alloc::vec![alloc::vec![], alloc::vec![]];
    assert_eq!(host::executar(&mut f, "/h/jogo.jar", 0, 40, 30), 0, "{}", f.log);
    let rms = f.arq.get("/h/jogo.jar.0.rms").expect("RMS nao gravado").clone(); assert_eq!(&rms[..4], b"J2RS");
    let mut g = fake(JAR_R); g.arq.insert("/h/jogo.jar.0.rms".into(), rms); g.roteiro = alloc::vec![alloc::vec![]];
    assert_eq!(host::executar(&mut g, "/h/jogo.jar", 0, 40, 30), 0, "{}", g.log);
    assert!(!g.log.contains("ilegivel"));
    let mut r = fake(JAR_R); r.arq.insert("/h/jogo.jar.0.rms".into(), b"lixo".to_vec());
    assert_eq!(host::executar(&mut r, "/h/jogo.jar", 0, 40, 30), 0); assert!(r.log.contains("ilegivel"));
}

#[test]
fn erros_de_abertura() {
    let mut f = Fake::default(); assert_eq!(host::executar(&mut f, "/nao.jar", 0, 40, 30), 1); assert!(f.log.contains("nao abriu"));
    let mut f = fake(b"nao e zip"); assert_eq!(host::executar(&mut f, "/h/jogo.jar", 0, 40, 30), 1); assert!(f.log.contains("invalido"));
    let mut f = fake(JAR_G); assert_eq!(host::executar(&mut f, "/h/jogo.jar", 9, 40, 30), 1);
}
