//! AP simulado: confere o caminho completo da estacao.
use kwifi::{crypto::*, sta::*};
const AP: [u8; 6] = [2, 0, 0, 0, 0, 1];
const ME: [u8; 6] = [2, 0, 0, 0, 0, 9];
const AN: [u8; 32] = [0xAA; 32];
const SN: [u8; 32] = [0x55; 32];
const GTK: [u8; 16] = [0x77; 16];

fn hdr(fc0: u8, fc1: u8, dst: [u8; 6], a3: [u8; 6]) -> Vec<u8> {
    let mut f = vec![fc0, fc1, 0, 0]; f.extend(dst); f.extend(AP); f.extend(a3); f.extend([0, 0]); f
}
fn eapol(info: u16, rc: u64, data: &[u8], kck: Option<&[u8]>) -> Vec<u8> {
    let mut e = vec![0u8; 99 + data.len()];
    e[0] = 2; e[1] = 3; let l = (e.len() - 4) as u16; e[2..4].copy_from_slice(&l.to_be_bytes()); e[4] = 2;
    e[5..7].copy_from_slice(&info.to_be_bytes()); e[9..17].copy_from_slice(&rc.to_be_bytes()); e[17..49].copy_from_slice(&AN);
    e[97..99].copy_from_slice(&(data.len() as u16).to_be_bytes()); e[99..].copy_from_slice(data);
    if let Some(k) = kck { let m = hmac_sha1(k, &[&e]); e[81..97].copy_from_slice(&m[..16]); }
    let mut f = hdr(8, 2, ME, AP); f.extend([0xAA, 0xAA, 3, 0, 0, 0, 0x88, 0x8E]); f.extend(e); f
}
fn aad(f: &[u8]) -> Vec<u8> { let mut a = vec![f[0] & 0x8F, (f[1] & 0xC7) | 0x40]; a.extend(&f[4..22]); a.extend([f[22] & 15, 0]); a }
fn cipher(key: &[u8], id: u8, pn: u8, dst: [u8; 6], body: &[u8]) -> Vec<u8> {
    let mut f = hdr(8, 0x42, dst, AP); f.extend([pn, 0, 0, 0x20 | id << 6, 0, 0, 0, 0]);
    let mut d = vec![0xAA, 0xAA, 3, 0, 0, 0, 8, 0]; d.extend(body);
    let k: [u8; 16] = key.try_into().unwrap();
    let mic = ccm_seal(&Aes::new(&k), &ccmp_nonce(0, &AP, &[0, 0, 0, 0, 0, pn]), &<[u8; 22]>::try_from(aad(&f)).unwrap(), &mut d);
    f.extend(d); f.extend(mic); f
}
/// Leva a estacao ate Up; `pass_ap` diferente simula senha errada.
fn join(pass_ap: &[u8]) -> (Sta, [u8; 48]) {
    let mut s = Sta::new(ME); let mut sent: Vec<Vec<u8>> = vec![]; let mut eth = [0u8; 1600];
    macro_rules! tx { () => { &mut |f: &[u8]| sent.push(f.to_vec()) } }
    s.connect(AP, b"casa", b"senha1234", SN, 0, tx!());
    assert_eq!((s.st, sent[0][0]), (State::Auth, 0xB0));
    let mut a = hdr(0xB0, 0, ME, AP); a.extend([0, 0, 2, 0, 0, 0]); s.rx(&a, 1, &mut eth, tx!());
    assert_eq!((s.st, sent[1][0]), (State::Assoc, 0));
    assert!(sent[1].ends_with(&RSN_IE));
    let mut r = hdr(0x10, 0, ME, AP); r.extend([0x11, 0, 0, 0, 1, 0xC0]); s.rx(&r, 2, &mut eth, tx!());
    assert_eq!(s.st, State::Key);
    let ptk = derive_ptk(&pbkdf2_psk(pass_ap, b"casa"), &AP, &ME, &AN, &SN);
    s.rx(&eapol(0x008a, 1, &[], None), 3, &mut eth, tx!());
    let mut kde = vec![0xDD, 22, 0, 0x0F, 0xAC, 1, 1, 0]; kde.extend(GTK); kde.extend([0xDD, 0, 0, 0, 0, 0, 0, 0]);
    let mut w = vec![0u8; kde.len() + 8]; key_wrap(ptk[16..32].try_into().unwrap(), &kde, &mut w);
    s.rx(&eapol(0x13ca, 2, &w, Some(&ptk[..16])), 4, &mut eth, tx!());
    (s, ptk)
}
#[test] fn conecta_e_troca_dados() {
    let (mut s, ptk) = join(b"senha1234"); let mut eth = [0u8; 1600];
    assert_eq!(s.st, State::Up);
    let mut sent = vec![];
    let mut out = [0xFFu8; 6].to_vec(); out.extend(ME); out.extend([8, 0]); out.extend(b"ola");
    s.send(&out, &mut |f| sent.extend_from_slice(f));
    let mut body = sent[32..sent.len() - 8].to_vec();
    let mic: [u8; 8] = sent[sent.len() - 8..].try_into().unwrap();
    let a: [u8; 22] = aad(&sent).try_into().unwrap();
    assert!(ccm_open(&Aes::new(ptk[32..48].try_into().unwrap()), &ccmp_nonce(0, &ME, &[0, 0, 0, 0, 0, 1]), &a, &mut body, &mic));
    assert!(body.ends_with(b"ola"));
    let no = &mut |_: &[u8]| {};
    let uni = cipher(&ptk[32..48], 0, 1, ME, b"resp");
    let n = s.rx(&uni, 5, &mut eth, no).unwrap();
    assert_eq!(&eth[14..n], b"resp");
    assert!(s.rx(&uni, 6, &mut eth, no).is_none(), "repeticao");
    assert!(s.rx(&cipher(&GTK, 1, 1, [0xFF; 6], b"todos"), 7, &mut eth, no).is_some());
    s.rx(&hdr(0xC0, 0, ME, AP).into_iter().chain([3, 0]).collect::<Vec<_>>(), 8, &mut eth, no);
    assert_eq!(s.st, State::Failed);
}
#[test] fn senha_errada_e_tempo_esgotado() {
    assert_eq!(join(b"outrasenha").0.st, State::Failed);
    let mut s = Sta::new(ME); s.connect(AP, b"casa", b"senha1234", SN, 0, &mut |_| {});
    s.tick(2999); assert_eq!(s.st, State::Auth); s.tick(3000); assert_eq!(s.st, State::Failed);
}
