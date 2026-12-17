use knet::*;
const PM: [u8; 6] = [2, 0, 0, 0, 0, 1]; const PIP: [u8; 4] = [10, 0, 0, 1]; const SM: [u8; 6] = [2, 0, 0, 0, 0, 9];
fn cap(s: &mut Stack, now: u32) -> Vec<Vec<u8>> { let mut v = vec![]; s.poll(now, &mut |f| v.push(f.to_vec())); v }
fn be16(b: &[u8], o: usize) -> u16 { (b[o] as u16) << 8 | b[o + 1] as u16 }
fn eth(dst: [u8; 6], ty: u16, body: &[u8]) -> Vec<u8> { let mut f = dst.to_vec(); f.extend(PM); f.extend(ty.to_be_bytes()); f.extend(body); f }
fn ip4(dst: [u8; 4], proto: u8, l4: &[u8]) -> Vec<u8> { let mut p = vec![0x45, 0, 0, 0, 0, 0, 0, 0, 64, proto, 0, 0]; p.extend(PIP); p.extend(dst); let n = (20 + l4.len()) as u16; p[2..4].copy_from_slice(&n.to_be_bytes());
    let c = csum(&[&p]); p[10..12].copy_from_slice(&c.to_be_bytes()); p.extend(l4); p }
fn udp(dst: [u8; 4], mac: [u8; 6], sp: u16, dp: u16, d: &[u8]) -> Vec<u8> { let mut u = vec![]; u.extend(sp.to_be_bytes()); u.extend(dp.to_be_bytes()); u.extend(((8 + d.len()) as u16).to_be_bytes()); u.extend([0, 0]); u.extend(d); eth(mac, 0x0800, &ip4(dst, 17, &u)) }
fn feed(s: &mut Stack, f: &[u8], now: u32) -> Vec<Vec<u8>> { let mut v = vec![]; s.rx(f, now, &mut |x| v.push(x.to_vec())); v }
/// payload IPv4 de um quadro de saida
fn l4(f: &[u8]) -> &[u8] { let n = be16(f, 16) as usize; &f[34..14 + n] }
fn csum_ok(f: &[u8]) -> bool { csum(&[&f[14..34]]) == 0 }
#[test] fn full_flow() {
    let mut s = Stack::new(SM); s.dhcp_start(100);
    // DISCOVER
    let out = cap(&mut s, 100); assert_eq!(out.len(), 1); let d = &out[0]; assert!(csum_ok(d)); assert_eq!(&d[0..6], &[255; 6]); let u = l4(d); assert_eq!((be16(u, 0), be16(u, 2)), (68, 67));
    let xid = &u[8 + 4..8 + 8]; assert_eq!(u[8 + 240], 53); assert_eq!(u[8 + 242], 1);
    let reply = |kind: u8| { let mut b = vec![0u8; 240]; b[0] = 2; b[1] = 1; b[2] = 6; b[4..8].copy_from_slice(xid); b[16..20].copy_from_slice(&[10, 0, 0, 50]); b[236..240].copy_from_slice(&[99, 130, 83, 99]);
        b.extend([53, 1, kind, 54, 4, 10, 0, 0, 1, 1, 4, 255, 255, 255, 0, 3, 4, 10, 0, 0, 1, 6, 4, 10, 0, 0, 1, 255]); udp([255; 4], [255; 6], 67, 68, &b) };
    let o = feed(&mut s, &reply(2), 110); assert_eq!(o.len(), 1); assert_eq!(l4(&o[0])[8 + 242], 3); assert_eq!(s.dhcp_state(), DhcpSt::Request);
    let o = feed(&mut s, &reply(5), 120); assert_eq!(s.dhcp_state(), DhcpSt::Bound); assert_eq!(s.ip, [10, 0, 0, 50]); assert_eq!(s.gw, PIP); assert_eq!(s.dns, PIP);
    assert_eq!(be16(&o[0], 12), 0x0806); // pediu ARP do gateway
    let mut a = vec![0, 1, 8, 0, 6, 4, 0, 2]; a.extend(PM); a.extend(PIP); a.extend(SM); a.extend([10, 0, 0, 50]); feed(&mut s, &eth(SM, 0x0806, &a), 130);
    // ARP request para nos
    let mut a = vec![0, 1, 8, 0, 6, 4, 0, 1]; a.extend(PM); a.extend(PIP); a.extend([0; 6]); a.extend([10, 0, 0, 50]); let o = feed(&mut s, &eth([255; 6], 0x0806, &a), 131); assert_eq!(be16(&o[0][14..], 6), 2);
    // ping
    let mut v = vec![]; assert!(s.ping(PIP, &mut |f| v.push(f.to_vec()))); let e = l4(&v[0]); assert_eq!(e[0], 8); assert_eq!(csum(&[e]), 0);
    let mut r = e.to_vec(); r[0] = 0; r[2] = 0; r[3] = 0; let c = csum(&[&r]); r[2..4].copy_from_slice(&c.to_be_bytes()); feed(&mut s, &eth(SM, 0x0800, &ip4([10, 0, 0, 50], 1, &r)), 140); assert!(s.ping_ok);
    // eco para nos
    let mut e = vec![8, 0, 0, 0, 0, 1, 0, 1, 9, 9]; let c = csum(&[&e]); e[2..4].copy_from_slice(&c.to_be_bytes()); let o = feed(&mut s, &eth(SM, 0x0800, &ip4([10, 0, 0, 50], 1, &e)), 141); assert_eq!(l4(&o[0])[0], 0); assert_eq!(csum(&[l4(&o[0])]), 0);
    // DNS
    let mut v = vec![]; assert!(s.dns_query("www.example.com", 200, &mut |f| v.push(f.to_vec()))); let q = &l4(&v[0])[8..]; assert_eq!(be16(l4(&v[0]), 2), 53);
    let mut a = q[..2].to_vec(); a.extend([0x81, 0x80, 0, 1, 0, 2, 0, 0, 0, 0]); a.extend(&q[12..]); // pergunta copiada
    a.extend([0xC0, 12, 0, 5, 0, 1, 0, 0, 0, 60, 0, 2, 0xC0, 12]); a.extend([0xC0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 93, 184, 216, 34]);
    feed(&mut s, &udp([10, 0, 0, 50], SM, 53, 40053, &a), 210); assert_eq!(s.dns_result(), Some([93, 184, 216, 34]));
    // TCP
    let mut v = vec![]; s.tcp_connect(PIP, 80, 300, &mut |f| v.push(f.to_vec())); let syn = l4(&v[0]).to_vec(); assert_eq!(syn[13], 2); assert_eq!(csum(&[&[10, 0, 0, 50], &PIP, &[0, 6], &(syn.len() as u16).to_be_bytes(), &syn]), 0);
    let iss = u32::from_be_bytes([syn[4], syn[5], syn[6], syn[7]]);
    let seg = |seq: u32, ack: u32, fl: u8, d: &[u8]| { let mut t = vec![0, 80]; t.extend(&syn[0..2]); t.extend(seq.to_be_bytes()); t.extend(ack.to_be_bytes()); t.extend([0x50, fl, 0x20, 0, 0, 0, 0, 0]); t.extend(d);
        let c = csum(&[&PIP, &[10, 0, 0, 50], &[0, 6], &(t.len() as u16).to_be_bytes(), &t]); t[16..18].copy_from_slice(&c.to_be_bytes()); eth(SM, 0x0800, &ip4([10, 0, 0, 50], 6, &t)) };
    let o = feed(&mut s, &seg(5000, iss + 1, 0x12, &[]), 310); assert_eq!(s.tcp_state(), TcpState::Open); assert_eq!(l4(&o[0])[13], 0x10);
    assert_eq!(s.tcp_send(b"GET /"), 5); let o = cap(&mut s, 320); assert_eq!(&l4(&o[0])[20..], b"GET /");
    // sem ACK, retransmite depois de 1 s
    assert!(cap(&mut s, 900).is_empty()); assert_eq!(&l4(&cap(&mut s, 1400)[0])[20..], b"GET /");
    feed(&mut s, &seg(5001, iss + 6, 0x18, b"hello"), 1500); let mut b = [0u8; 16]; assert_eq!(s.tcp_recv(&mut b), 5); assert_eq!(&b[..5], b"hello");
    assert!(cap(&mut s, 1600).is_empty()); // dados ja confirmados
    s.tcp_close(); let o = cap(&mut s, 1700); assert_eq!(l4(&o[0])[13], 0x11);
    feed(&mut s, &seg(5006, iss + 7, 0x11, &[]), 1800); assert!(s.tcp_eof()); assert_eq!(s.tcp_state(), TcpState::Closed);
}

#[test] fn lease_renova_e_dns_em_cache() {
    let mut s = Stack::new(SM); s.dhcp_start(0); let out = cap(&mut s, 0); let xid = l4(&out[0])[12..16].to_vec();
    let reply = |kind: u8| { let mut b = vec![0u8; 240]; b[0] = 2; b[1] = 1; b[2] = 6; b[4..8].copy_from_slice(&xid); b[16..20].copy_from_slice(&[10, 0, 0, 50]); b[236..240].copy_from_slice(&[99, 130, 83, 99]);
        b.extend([53, 1, kind, 54, 4, 10, 0, 0, 1, 51, 4, 0, 0, 0, 100, 3, 4, 10, 0, 0, 1, 255]); udp([255; 4], [255; 6], 67, 68, &b) };
    feed(&mut s, &reply(2), 1); feed(&mut s, &reply(5), 2); assert_eq!(s.dhcp_state(), DhcpSt::Bound);
    let mut a = vec![0, 1, 8, 0, 6, 4, 0, 2]; a.extend(PM); a.extend(PIP); a.extend(SM); a.extend([10, 0, 0, 50]); feed(&mut s, &eth(SM, 0x0806, &a), 3);
    assert!(cap(&mut s, 40_000).is_empty());
    let o = cap(&mut s, 50_100); assert_eq!(o.len(), 1); assert_eq!(&l4(&o[0])[8 + 12..8 + 16], &[10, 0, 0, 50]);   // renovacao em T1
    let mut v = vec![]; assert!(s.dns_query("a.br", 60_000, &mut |f| v.push(f.to_vec()))); let q = l4(&v[0])[8..].to_vec();
    let mut r = q[..2].to_vec(); r.extend([0x81, 0x80, 0, 1, 0, 1, 0, 0, 0, 0]); r.extend(&q[12..]); r.extend([0xC0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 1, 2, 3, 4]);
    feed(&mut s, &udp([10, 0, 0, 50], SM, 53, 40053, &r), 60_010);
    let mut v = vec![]; s.dns_query("A.BR", 61_000, &mut |f| v.push(f.to_vec())); assert!(v.is_empty()); assert_eq!(s.dns_result(), Some([1, 2, 3, 4]));
    let mut v = vec![]; s.dns_query("a.br", 130_000, &mut |f| v.push(f.to_vec())); assert_eq!(v.len(), 1);            // TTL venceu
    cap(&mut s, 200_000); assert_eq!(s.dhcp_state(), DhcpSt::Discover);                                             // lease venceu
}
#[test] fn ntp_aceita_so_a_resposta_certa() {
    let mut s = Stack::new(SM); s.ip = [10, 0, 0, 2];
    s.ntp_query(PIP, 0x1122334455, &mut |_| {});
    let mut r = vec![0u8; 48]; r[0] = 0x24; r[1] = 2; r[24..32].copy_from_slice(&0x1122334455u64.to_be_bytes()); r[40..44].copy_from_slice(&(2_208_988_800u32 + 1_800_000_000).to_be_bytes());
    let mut bad = r.clone(); bad[31] ^= 1;
    let f = udp(s.ip, SM, 123, 40123, &bad); feed(&mut s, &f, 1); assert_eq!(s.ntp_result(), None);
    let f = udp(s.ip, SM, 123, 40123, &r); feed(&mut s, &f, 2); assert_eq!(s.ntp_result(), Some(1_800_000_000));
}
