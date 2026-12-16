use kwifi::crypto::*;
use kwifi::eapol::*;
fn hx(b: &[u8]) -> String { b.iter().map(|x| format!("{:02x}", x)).collect() }

#[test] fn sha1_abc() { assert_eq!(hx(&sha1(&[b"a", b"bc"])), "a9993e364706816aba3e25717850c26c9cd0d89d"); }
#[test] fn hmac_longkey() { assert_eq!(hx(&hmac_sha1(&[b'k'; 70], &[b"hel", b"lo"])), "aa83dba290b6b16d3f656a2fe69eb3a0d466b358"); }
#[test] fn pbkdf2_ieee() { assert_eq!(hx(&pbkdf2_psk(b"password", b"IEEE")), "f42c6fc52df0ebef9ebb4b90b38a5f902e83fe1b135a70e23aed762e9710a12e"); }
#[test] fn aes_fips197() {
    let k: [u8; 16] = core::array::from_fn(|i| i as u8);
    let p: [u8; 16] = core::array::from_fn(|i| (i * 0x11) as u8);
    let a = Aes::new(&k); let c = a.encrypt(&p);
    assert_eq!(hx(&c), "69c4e0d86a7b0430d8cdb78070b4c55a");
    assert_eq!(a.decrypt(&c), p);
}
#[test] fn keywrap_py() {
    let kek: [u8; 16] = core::array::from_fn(|i| i as u8);
    let d: Vec<u8> = (16u8..48).collect();
    let mut w = [0u8; 40]; key_wrap(&kek, &d, &mut w);
    assert_eq!(hx(&w), "68480d1c56ee44ad2d7177280102b967b5956c3e2746433ce95eef87fce88b5ebc5d0c04f52d2a8a");
    let mut o = [0u8; 32]; assert!(key_unwrap(&kek, &w, &mut o)); assert_eq!(&o[..], &d[..]);
    w[3] ^= 1; assert!(!key_unwrap(&kek, &w, &mut o));
}
#[test] fn ccm_py() {
    let k: [u8; 16] = core::array::from_fn(|i| i as u8);
    let n: [u8; 13] = core::array::from_fn(|i| i as u8);
    let aad: Vec<u8> = (0u8..22).collect();
    let pt: Vec<u8> = (100u8..130).collect();
    let a = Aes::new(&k);
    let mut d = pt.clone(); let mic = ccm_seal(&a, &n, &aad, &mut d);
    let mut all = d.clone(); all.extend_from_slice(&mic);
    assert_eq!(hx(&all), "7251d2ef3b6090e936fa5dc8ed456cab977572550e540b9d508280250cd310556bde98b86bee");
    assert!(ccm_open(&a, &n, &aad, &mut d, &mic)); assert_eq!(d, pt);
}
fn frame(info: u16, rc: u64, nonce: &[u8; 32], data: &[u8], kck: Option<&[u8]>) -> Vec<u8> {
    let mut f = vec![0u8; 99 + data.len()];
    f[0] = 2; f[1] = 3; let l = (f.len() - 4) as u16; f[2..4].copy_from_slice(&l.to_be_bytes()); f[4] = 2;
    f[5..7].copy_from_slice(&info.to_be_bytes()); f[9..17].copy_from_slice(&rc.to_be_bytes()); f[17..49].copy_from_slice(nonce);
    f[97..99].copy_from_slice(&(data.len() as u16).to_be_bytes()); f[99..].copy_from_slice(data);
    if let Some(k) = kck { let m = hmac_sha1(k, &[&f]); f[81..97].copy_from_slice(&m[..16]); }
    f
}
#[test] fn handshake() {
    let pmk = pbkdf2_psk(b"senha1234", b"casa");
    let (aa, spa) = ([2, 0, 0, 0, 0, 1], [2, 0, 0, 0, 0, 9]);
    let (an, sn) = ([0xAAu8; 32], [0x55u8; 32]);
    let rsn = [0x30u8, 2, 1, 0];
    let mut s = Supp::new(pmk, aa, spa, sn);
    let mut out = [0u8; 300];
    let m1 = frame(0x008a, 1, &an, &[], None);
    let n = s.rx(&m1, &rsn, &mut out).unwrap();
    let ptk = derive_ptk(&pmk, &aa, &spa, &an, &sn);
    let r2 = out[..n].to_vec();
    assert_eq!(&r2[17..49], &sn[..]); assert_eq!(&r2[99..], &rsn[..]);
    let mut z = r2.clone(); z[81..97].fill(0);
    assert_eq!(&hmac_sha1(&ptk[..16], &[&z])[..16], &r2[81..97]);
    // mensagem 3: GTK KDE + padding, cifrado com a KEK
    let mut kde = vec![0xDD, 22, 0x00, 0x0F, 0xAC, 1, 2, 0]; kde.extend_from_slice(&[0x77u8; 16]); kde.extend_from_slice(&[0xDD, 0, 0, 0, 0, 0]);
    while kde.len() % 8 != 0 { kde.push(0); }
    let mut kek = [0u8; 16]; kek.copy_from_slice(&ptk[16..32]);
    let mut w = vec![0u8; kde.len() + 8]; key_wrap(&kek, &kde, &mut w);
    let m3 = frame(0x13ca, 2, &an, &w, Some(&ptk[..16]));
    let n = s.rx(&m3, &rsn, &mut out).unwrap();
    assert_eq!(s.st, St::Done); assert_eq!(s.gtk_id, 2); assert_eq!(s.gtk_len, 16); assert_eq!(&s.gtk[..16], &[0x77u8; 16]);
    assert_eq!(n, 99); assert_eq!(s.tk(), &ptk[32..48]);
    // MIC errado e repeticao sao rejeitados
    let mut bad = m3.clone(); bad[81] ^= 1;
    let mut s2 = Supp::new(pmk, aa, spa, sn); s2.rx(&m1, &rsn, &mut out).unwrap();
    assert_eq!(s2.rx(&bad, &rsn, &mut out), Err(Err::Mic));
}
