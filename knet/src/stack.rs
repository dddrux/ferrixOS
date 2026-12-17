use crate::{be16, be32, csum, put16, put32};
pub type Tx<'a> = &'a mut dyn FnMut(&[u8]);
const BC: [u8; 6] = [255; 6];
const Z4: [u8; 4] = [0; 4];

#[derive(Clone, Copy, PartialEq, Debug)] pub enum DhcpSt { Idle, Discover, Request, Bound }
#[derive(Clone, Copy, PartialEq, Debug)] pub enum TcpState { Closed, Connecting, Open }

struct Dhcp { st: DhcpSt, xid: u32, t0: u32, server: [u8; 4], offer: [u8; 4], first: bool, lease_ms: u32, t_bound: u32 }
struct DnsQ { active: bool, id: u16, name: [u8; 64], n: usize, t0: u32, res: Option<[u8; 4]>, tries: u8 }
pub struct Tcp {
    state: TcpState, lport: u16, rip: [u8; 4], rport: u16, una: u32, nxt: u32, rcv: u32,
    txb: [u8; 2048], txn: usize, txs: usize, sent: bool, t_last: u32, tries: u8,
    rxb: [u8; 8192], rxh: usize, rxn: usize, fin_rx: bool, fin_want: bool, fin_sent: bool, fin_acked: bool, err: bool,
}
pub struct Stack {
    pub mac: [u8; 6], pub ip: [u8; 4], pub mask: [u8; 4], pub gw: [u8; 4], pub dns: [u8; 4],
    now: u32, arp: [([u8; 4], [u8; 6]); 8], arp_i: usize, ipid: u16, dhcp: Dhcp, dnsq: DnsQ, pub ping_ok: bool, pub tcp: Tcp, ntp_id: u64, ntp_srv: [u8; 4], ntp_res: Option<u32>,
    cache: [Cached; 8], cache_i: usize,
}
#[derive(Clone, Copy)] struct Cached { name: [u8; 64], n: usize, ip: [u8; 4], t0: u32, ttl_ms: u32 }

impl Stack {
    pub fn new(mac: [u8; 6]) -> Stack {
        Stack { mac, ip: Z4, mask: Z4, gw: Z4, dns: Z4, now: 0, arp: [(Z4, [0; 6]); 8], arp_i: 0, ipid: 1,
            dhcp: Dhcp { st: DhcpSt::Idle, xid: 0, t0: 0, server: Z4, offer: Z4, first: true, lease_ms: 0, t_bound: 0 },
            cache: [Cached { name: [0; 64], n: 0, ip: Z4, t0: 0, ttl_ms: 0 }; 8], cache_i: 0,
            dnsq: DnsQ { active: false, id: 0, name: [0; 64], n: 0, t0: 0, res: None, tries: 0 }, ping_ok: false, ntp_id: 0, ntp_srv: Z4, ntp_res: None,
            tcp: Tcp { state: TcpState::Closed, lport: 0, rip: Z4, rport: 0, una: 0, nxt: 0, rcv: 0, txb: [0; 2048], txn: 0, txs: 0, sent: false, t_last: 0, tries: 0,
                rxb: [0; 8192], rxh: 0, rxn: 0, fin_rx: false, fin_want: false, fin_sent: false, fin_acked: false, err: false } }
    }
    pub fn dhcp_state(&self) -> DhcpSt { self.dhcp.st }
    pub fn configured(&self) -> bool { self.ip != Z4 }

    // ---------- camada 2 / ARP ----------
    fn eth(&self, dst: [u8; 6], ty: u16, body: &[u8], tx: Tx) {
        let mut f = [0u8; 1600]; let n = 14 + body.len(); if n > f.len() { return }
        f[..6].copy_from_slice(&dst); f[6..12].copy_from_slice(&self.mac); put16(&mut f, 12, ty); f[14..n].copy_from_slice(body); tx(&f[..n.max(60)]);
    }
    fn arp_pkt(&self, op: u16, tmac: [u8; 6], tip: [u8; 4], tx: Tx) {
        let mut b = [0u8; 28]; put16(&mut b, 0, 1); put16(&mut b, 2, 0x0800); b[4] = 6; b[5] = 4; put16(&mut b, 6, op);
        b[8..14].copy_from_slice(&self.mac); b[14..18].copy_from_slice(&self.ip); b[18..24].copy_from_slice(&tmac); b[24..28].copy_from_slice(&tip);
        self.eth(if op == 1 { BC } else { tmac }, 0x0806, &b, tx);
    }
    fn arp_learn(&mut self, ip: [u8; 4], mac: [u8; 6]) {
        for e in self.arp.iter_mut() { if e.0 == ip { e.1 = mac; return } }
        self.arp[self.arp_i % 8] = (ip, mac); self.arp_i += 1;
    }
    fn arp_get(&self, ip: [u8; 4]) -> Option<[u8; 6]> { self.arp.iter().find(|e| e.0 == ip && e.1 != [0; 6]).map(|e| e.1) }
    fn next_hop(&self, dst: [u8; 4]) -> [u8; 4] {
        if (0..4).all(|i| dst[i] & self.mask[i] == self.ip[i] & self.mask[i]) { dst } else { self.gw }
    }
    /// Envia um datagrama IPv4. Sem MAC do proximo salto: dispara ARP e devolve false (quem chama repete no timer).
    fn ip_send(&mut self, proto: u8, dst: [u8; 4], l4: &[u8], tx: Tx) -> bool {
        let hop = self.next_hop(dst);
        let mac = if dst == [255; 4] { BC } else { match self.arp_get(hop) { Some(m) => m, None => { self.arp_pkt(1, [0; 6], hop, tx); return false } } };
        self.ip_raw(mac, self.ip, dst, proto, l4, tx); true
    }
    fn ip_raw(&mut self, mac: [u8; 6], src: [u8; 4], dst: [u8; 4], proto: u8, l4: &[u8], tx: Tx) {
        let mut p = [0u8; 1580]; let n = 20 + l4.len(); if n > p.len() { return }
        p[0] = 0x45; put16(&mut p, 2, n as u16); self.ipid = self.ipid.wrapping_add(1); put16(&mut p, 4, self.ipid); p[8] = 64; p[9] = proto;
        p[12..16].copy_from_slice(&src); p[16..20].copy_from_slice(&dst); let c = csum(&[&p[..20]]); put16(&mut p, 10, c);
        p[20..n].copy_from_slice(l4); self.eth(mac, 0x0800, &p[..n], tx);
    }
    fn udp_send(&mut self, dst: [u8; 4], sp: u16, dp: u16, data: &[u8], tx: Tx) -> bool {
        let mut u = [0u8; 600]; let n = 8 + data.len(); if n > u.len() { return false }
        put16(&mut u, 0, sp); put16(&mut u, 2, dp); put16(&mut u, 4, n as u16); u[8..n].copy_from_slice(data);
        if self.ip == Z4 { self.ip_raw(BC, Z4, dst, 17, &u[..n], tx); return true } // so DHCP (UDP checksum 0 = opcional)
        let c = csum(&[&self.ip, &dst, &[0, 17], &(n as u16).to_be_bytes(), &u[..n]]); put16(&mut u, 6, if c == 0 { 0xFFFF } else { c });
        self.ip_send(17, dst, &u[..n], tx)
    }

    // ---------- entrada ----------
    pub fn rx(&mut self, f: &[u8], now: u32, tx: Tx) {
        self.now = now; if f.len() < 14 { return }
        let ty = be16(f, 12); let b = &f[14..];
        if ty == 0x0806 && b.len() >= 28 && be16(b, 0) == 1 && be16(b, 2) == 0x0800 {
            let (smac, sip, tip) = ([b[8], b[9], b[10], b[11], b[12], b[13]], [b[14], b[15], b[16], b[17]], [b[24], b[25], b[26], b[27]]);
            if sip != Z4 { self.arp_learn(sip, smac) }
            if be16(b, 6) == 1 && tip == self.ip && self.ip != Z4 { self.arp_pkt(2, smac, sip, tx) }
        } else if ty == 0x0800 && b.len() >= 20 && b[0] >> 4 == 4 { self.rx_ip(b, tx) }
    }
    fn rx_ip(&mut self, b: &[u8], tx: Tx) {
        let ihl = ((b[0] & 15) as usize) * 4; let tl = be16(b, 2) as usize; if ihl < 20 || tl > b.len() || tl < ihl { return }
        if csum(&[&b[..ihl]]) != 0 { return }
        let (src, dst) = ([b[12], b[13], b[14], b[15]], [b[16], b[17], b[18], b[19]]);
        if !(dst == self.ip || dst == [255; 4] || (self.ip == Z4 && self.dhcp.st != DhcpSt::Idle)) { return }
        let p = &b[ihl..tl];
        match b[9] {
            1 if p.len() >= 8 => { if p[0] == 8 { // echo
                    let mut r = [0u8; 600]; if p.len() <= r.len() { r[..p.len()].copy_from_slice(p); r[0] = 0; r[2] = 0; r[3] = 0; let c = csum(&[&r[..p.len()]]); put16(&mut r, 2, c);
                        let rr = r; self.ip_send(1, src, &rr[..p.len()], tx); } }
                else if p[0] == 0 && be16(p, 4) == 0x4658 { self.ping_ok = true } }
            17 if p.len() >= 8 => { let (sp, dp) = (be16(p, 0), be16(p, 2)); let d = &p[8..p.len().min(be16(p, 4) as usize).max(8)];
                if dp == 68 { self.dhcp_rx(d, tx) } else if sp == 53 && dp == 40053 { self.dns_rx(d) } else if sp == 123 && dp == 40123 { self.ntp_rx(src, d) } }
            6 if p.len() >= 20 => self.tcp_rx(src, p, tx),
            _ => {}
        }
    }

    // ---------- timers ----------
    pub fn poll(&mut self, now: u32, tx: Tx) {
        self.now = now;
        if matches!(self.dhcp.st, DhcpSt::Discover | DhcpSt::Request) && (self.dhcp.first || now.wrapping_sub(self.dhcp.t0) >= 2500) {
            self.dhcp.first = false; self.dhcp.t0 = now; self.dhcp_send(if self.dhcp.st == DhcpSt::Discover { 1 } else { 3 }, tx) }
        if self.dhcp.st == DhcpSt::Bound && self.dhcp.lease_ms > 0 {
            let age = now.wrapping_sub(self.dhcp.t_bound);
            if age >= self.dhcp.lease_ms { self.dhcp_start(now) }                       // venceu: comeca de novo
            else if age >= self.dhcp.lease_ms / 2 && now.wrapping_sub(self.dhcp.t0) >= 30_000 { self.dhcp.t0 = now; self.dhcp_send(3, tx) }   // renova (T1)
        }
        if self.dnsq.active && self.dnsq.res.is_none() && now.wrapping_sub(self.dnsq.t0) >= 1000 { if self.dnsq.tries >= 5 { self.dnsq.active = false } else { self.dnsq.tries += 1; self.dnsq.t0 = now; self.dns_send(tx) } }
        self.tcp_poll(tx);
    }

    // ---------- DHCP ----------
    pub fn dhcp_start(&mut self, now: u32) {
        self.ip = Z4; self.mask = Z4; self.gw = Z4; self.dns = Z4; self.dhcp.st = DhcpSt::Discover; self.dhcp.first = true; self.dhcp.t0 = now; self.dhcp.lease_ms = 0; for c in self.cache.iter_mut() { c.n = 0 }
        self.dhcp.xid = now ^ u32::from_be_bytes([self.mac[2], self.mac[3], self.mac[4], self.mac[5]]) ^ 0x4658_0000;
    }
    fn dhcp_send(&mut self, kind: u8, tx: Tx) {
        let mut d = [0u8; 300]; d[0] = 1; d[1] = 1; d[2] = 6; put32(&mut d, 4, self.dhcp.xid); put16(&mut d, 10, 0x8000); d[28..34].copy_from_slice(&self.mac);
        d[236..240].copy_from_slice(&[99, 130, 83, 99]); let mut o = 240;
        d[o..o + 3].copy_from_slice(&[53, 1, kind]); o += 3;
        if self.ip != Z4 { d[12..16].copy_from_slice(&self.ip) }        // renovacao: ciaddr, sem opcoes 50/54
        else if kind == 3 { d[o] = 50; d[o + 1] = 4; d[o + 2..o + 6].copy_from_slice(&self.dhcp.offer); o += 6; d[o] = 54; d[o + 1] = 4; d[o + 2..o + 6].copy_from_slice(&self.dhcp.server); o += 6 }
        d[o..o + 5].copy_from_slice(&[55, 3, 1, 3, 6]); o += 5; d[o] = 255; o += 1;
        let dd = d; self.udp_send([255; 4], 68, 67, &dd[..o.max(300)], tx);
    }
    fn dhcp_rx(&mut self, d: &[u8], tx: Tx) {
        if d.len() < 241 || d[0] != 2 || be32(d, 4) != self.dhcp.xid || d[236..240] != [99, 130, 83, 99] { return }
        let (mut kind, mut srv, mut mask, mut gw, mut dns) = (0u8, Z4, Z4, Z4, Z4); let mut i = 240;
        while i + 1 < d.len() && d[i] != 255 { if d[i] == 0 { i += 1; continue } let (c, l) = (d[i], d[i + 1] as usize); if i + 2 + l > d.len() { break } let v = &d[i + 2..i + 2 + l];
            match c { 53 if l == 1 => kind = v[0], 54 if l == 4 => srv.copy_from_slice(v), 1 if l == 4 => mask.copy_from_slice(v), 3 if l >= 4 => gw.copy_from_slice(&v[..4]), 6 if l >= 4 => dns.copy_from_slice(&v[..4]), _ => {} } i += 2 + l }
        let yi = [d[16], d[17], d[18], d[19]];
        let mut lease = 0u32; let mut i = 240;
        while i + 1 < d.len() && d[i] != 255 { if d[i] == 0 { i += 1; continue } let l = d[i + 1] as usize; if i + 2 + l > d.len() { break } if d[i] == 51 && l == 4 { lease = be32(d, i + 2) } i += 2 + l }
        let lease_ms = lease.min(1_000_000) * 1000;
        match (self.dhcp.st, kind) {
            (DhcpSt::Discover, 2) => { self.dhcp.offer = yi; self.dhcp.server = srv; self.dhcp.st = DhcpSt::Request; self.dhcp.t0 = self.now; self.dhcp_send(3, tx) }
            (DhcpSt::Request, 5) => { self.ip = yi; self.mask = if mask == Z4 { [255, 255, 255, 0] } else { mask }; self.gw = gw; self.dns = if dns == Z4 { gw } else { dns }; self.dhcp.st = DhcpSt::Bound; self.dhcp.lease_ms = lease_ms; self.dhcp.t_bound = self.now;
                if gw != Z4 { self.arp_pkt(1, [0; 6], gw, tx) } }
            (DhcpSt::Bound, 5) => { self.dhcp.t_bound = self.now; if lease_ms > 0 { self.dhcp.lease_ms = lease_ms } }
            (DhcpSt::Bound, 6) => { let now = self.now; self.dhcp_start(now) }
            (DhcpSt::Request, 6) => { self.dhcp.st = DhcpSt::Discover; self.dhcp.first = true }
            _ => {}
        }
    }

    // ---------- DNS (registro A) ----------
    pub fn dns_query(&mut self, name: &str, now: u32, tx: Tx) -> bool {
        let n = name.len(); if n == 0 || n > 63 { return false }
        self.dnsq.name[..n].copy_from_slice(name.as_bytes()); self.dnsq.n = n; self.dnsq.id = (now as u16) ^ 0x4658; self.dnsq.res = None; self.dnsq.active = true; self.dnsq.tries = 0; self.dnsq.t0 = now;
        let hit = self.cache.iter().find(|c| c.n == n && c.name[..n].eq_ignore_ascii_case(name.as_bytes()) && now.wrapping_sub(c.t0) < c.ttl_ms).map(|c| c.ip);
        if let Some(ip) = hit { self.dnsq.res = Some(ip); self.dnsq.active = false; return true }
        self.dns_send(tx); true
    }
    pub fn dns_result(&self) -> Option<[u8; 4]> { self.dnsq.res }
    pub fn dns_pending(&self) -> bool { self.dnsq.active && self.dnsq.res.is_none() }
    fn dns_send(&mut self, tx: Tx) {
        let mut q = [0u8; 100]; put16(&mut q, 0, self.dnsq.id); put16(&mut q, 2, 0x0100); put16(&mut q, 4, 1); let mut o = 12;
        for lab in self.dnsq.name[..self.dnsq.n].split(|&c| c == b'.') { if lab.is_empty() || lab.len() > 63 { return } q[o] = lab.len() as u8; q[o + 1..o + 1 + lab.len()].copy_from_slice(lab); o += 1 + lab.len() }
        q[o] = 0; put16(&mut q, o + 1, 1); put16(&mut q, o + 3, 1); o += 5; let dns = self.dns; let qq = q; self.udp_send(dns, 40053, 53, &qq[..o], tx);
    }
    fn dns_rx(&mut self, d: &[u8]) {
        if d.len() < 12 || be16(d, 0) != self.dnsq.id || d[2] & 0x80 == 0 || d[3] & 15 != 0 { return }
        let skip = |mut i: usize| -> Option<usize> { loop { let l = *d.get(i)? as usize; if l == 0 { return Some(i + 1) } if l & 0xC0 == 0xC0 { return Some(i + 2) } i += 1 + l } };
        let mut i = 12; for _ in 0..be16(d, 4) { i = match skip(i) { Some(x) => x + 4, None => return } }
        for _ in 0..be16(d, 6) { i = match skip(i) { Some(x) => x, None => return }; if i + 10 > d.len() { return }
            let (t, l) = (be16(d, i), be16(d, i + 8) as usize); i += 10; if i + l > d.len() { return }
            if t == 1 && l == 4 {
                let ip = [d[i], d[i + 1], d[i + 2], d[i + 3]]; self.dnsq.res = Some(ip);
                let ttl_ms = be32(d, i - 6).min(3600) * 1000;
                self.cache[self.cache_i % 8] = Cached { name: self.dnsq.name, n: self.dnsq.n, ip, t0: self.now, ttl_ms }; self.cache_i += 1;
                return } i += l }
    }

    // ---------- NTP (SNTP, um pedido por vez) ----------
    /// `false` = sem rota/ARP ainda (tente de novo). `id` volta no campo "originate" e filtra respostas alheias.
    pub fn ntp_query(&mut self, server: [u8; 4], id: u64, tx: Tx) -> bool {
        let mut q = [0u8; 48]; q[0] = 0x23; q[40..48].copy_from_slice(&id.to_be_bytes());     // versao 4, modo cliente
        self.ntp_id = id; self.ntp_srv = server; self.ntp_res = None;
        self.udp_send(server, 40123, 123, &q, tx)
    }
    /// Segundos desde 1970 (UTC) da ultima resposta valida.
    pub fn ntp_result(&self) -> Option<u32> { self.ntp_res }
    fn ntp_rx(&mut self, src: [u8; 4], d: &[u8]) {
        if src != self.ntp_srv || d.len() < 48 || d[0] & 7 != 4 || d[0] >> 6 == 3 || d[1] == 0 || d[1] > 15 || d[24..32] != self.ntp_id.to_be_bytes() { return }
        let secs = be32(d, 40);
        if secs != 0 { self.ntp_res = Some(secs.wrapping_sub(2_208_988_800)) }          // a subtracao com volta cobre a era de 2036
    }

    // ---------- ICMP ----------
    pub fn ping(&mut self, dst: [u8; 4], tx: Tx) -> bool {
        let mut e = [0u8; 40]; e[0] = 8; put16(&mut e, 4, 0x4658); put16(&mut e, 6, 1); for i in 8..40 { e[i] = i as u8 } let c = csum(&[&e]); put16(&mut e, 2, c);
        self.ping_ok = false; self.ip_send(1, dst, &e, tx)
    }

    // ---------- TCP (uma conexao cliente) ----------
    pub fn tcp_state(&self) -> TcpState { self.tcp.state }
    pub fn tcp_error(&self) -> bool { self.tcp.err }
    pub fn tcp_eof(&self) -> bool { self.tcp.fin_rx && self.tcp.rxn == 0 }
    pub fn tcp_connect(&mut self, dst: [u8; 4], port: u16, now: u32, tx: Tx) {
        let t = &mut self.tcp; *t = Tcp { state: TcpState::Connecting, lport: 49152 + (now as u16 & 0x0FFF), rip: dst, rport: port, una: now.wrapping_mul(2654435761), nxt: 0, rcv: 0, txb: [0; 2048], txn: 0, txs: 0, sent: false, t_last: now, tries: 0,
            rxb: [0; 8192], rxh: 0, rxn: 0, fin_rx: false, fin_want: false, fin_sent: false, fin_acked: false, err: false };
        t.nxt = t.una.wrapping_add(1); self.tcp_seg(0x02, self.tcp.una, 0, tx);
    }
    pub fn tcp_send(&mut self, data: &[u8]) -> usize { let t = &mut self.tcp; if t.state != TcpState::Open || t.fin_want { return 0 }
        let n = data.len().min(t.txb.len() - t.txn); let o = t.txn; t.txb[o..o + n].copy_from_slice(&data[..n]); t.txn += n; n }
    pub fn tcp_recv(&mut self, out: &mut [u8]) -> usize { let t = &mut self.tcp; let n = out.len().min(t.rxn);
        for i in 0..n { out[i] = t.rxb[(t.rxh + i) % 8192] } t.rxh = (t.rxh + n) % 8192; t.rxn -= n; n }
    pub fn tcp_close(&mut self) { if self.tcp.state == TcpState::Open { self.tcp.fin_want = true } }
    /// Monta e envia um segmento: `dlen` bytes de txb (a partir do inicio) como payload.
    fn tcp_seg(&mut self, flags: u8, seq: u32, dlen: usize, tx: Tx) {
        let t = &self.tcp; let syn = flags & 2 != 0; let hl = if syn { 24 } else { 20 }; let mut s = [0u8; 1100]; let n = hl + dlen;
        put16(&mut s, 0, t.lport); put16(&mut s, 2, t.rport); put32(&mut s, 4, seq); put32(&mut s, 8, if flags & 0x10 != 0 { t.rcv } else { 0 });
        s[12] = ((hl / 4) as u8) << 4; s[13] = flags; put16(&mut s, 14, (8192 - t.rxn) as u16);
        if syn { s[20..24].copy_from_slice(&[2, 4, 0x05, 0xB4]) } s[hl..n].copy_from_slice(&t.txb[..dlen]);
        let dst = t.rip; let c = csum(&[&self.ip, &dst, &[0, 6], &(n as u16).to_be_bytes(), &s[..n]]); put16(&mut s, 16, c);
        self.ip_send(6, dst, &s[..n], tx);
    }
    fn tcp_rx(&mut self, src: [u8; 4], p: &[u8], tx: Tx) {
        if self.tcp.state == TcpState::Closed || src != self.tcp.rip || be16(p, 0) != self.tcp.rport || be16(p, 2) != self.tcp.lport { return }
        let c = csum(&[&src, &self.ip, &[0, 6], &(p.len() as u16).to_be_bytes(), p]); if c != 0 { return }
        let (seq, ack, fl, hl) = (be32(p, 4), be32(p, 8), p[13], ((p[12] >> 4) as usize) * 4); if hl < 20 || hl > p.len() { return } let data = &p[hl..];
        if fl & 4 != 0 { self.tcp.state = TcpState::Closed; self.tcp.err = true; return }
        if self.tcp.state == TcpState::Connecting {
            if fl & 0x12 == 0x12 && ack == self.tcp.nxt { self.tcp.rcv = seq.wrapping_add(1); self.tcp.una = ack; self.tcp.state = TcpState::Open; self.tcp.t_last = self.now; let n = self.tcp.nxt; self.tcp_seg(0x10, n, 0, tx) }
            return }
        let t = &mut self.tcp;
        if fl & 0x10 != 0 { let acked = ack.wrapping_sub(t.una); let inflight = t.nxt.wrapping_sub(t.una);
            if acked > 0 && acked <= inflight { let mut dn = (acked as usize).min(t.txs);
                if t.fin_sent && ack == t.nxt { t.fin_acked = true }
                t.txb.copy_within(dn..t.txn.max(dn), 0); t.txn -= dn.min(t.txn); t.txs -= dn; dn = 0; let _ = dn; if t.txs == 0 { t.sent = false } t.una = ack; t.tries = 0 } }
        let mut need_ack = false;
        if !data.is_empty() { if seq == t.rcv { let n = data.len().min(8192 - t.rxn); for i in 0..n { t.rxb[(t.rxh + t.rxn + i) % 8192] = data[i] } t.rxn += n; t.rcv = t.rcv.wrapping_add(n as u32) } need_ack = true }
        if fl & 1 != 0 && seq.wrapping_add(data.len() as u32) == t.rcv { t.rcv = t.rcv.wrapping_add(1); t.fin_rx = true; need_ack = true }
        if t.fin_rx && t.fin_acked { t.state = TcpState::Closed }
        if need_ack { let n = t.nxt; self.tcp_seg(0x10, n, 0, tx) }
    }
    fn tcp_poll(&mut self, tx: Tx) {
        let now = self.now; let st = self.tcp.state;
        if st == TcpState::Connecting && now.wrapping_sub(self.tcp.t_last) >= 1000 { if self.tcp.tries >= 5 { self.tcp.state = TcpState::Closed; self.tcp.err = true } else { self.tcp.tries += 1; self.tcp.t_last = now; let s = self.tcp.una; self.tcp_seg(0x02, s, 0, tx) } }
        if st != TcpState::Open { return }
        let t = &mut self.tcp; let due = !t.sent || now.wrapping_sub(t.t_last) >= 1000u32 << t.tries.min(3);       // recuo exponencial
        if t.txn > 0 && t.sent && due { if t.tries >= 6 { t.state = TcpState::Closed; t.err = true; return } t.tries += 1 }
        if t.txn > 0 && due { let n = t.txn.min(1000); t.sent = true; t.txs = n; t.t_last = now; t.nxt = t.una.wrapping_add(n as u32); let s = t.una; self.tcp_seg(0x18, s, n, tx) }
        else if t.txn == 0 && t.fin_want && !t.fin_acked && (!t.fin_sent || now.wrapping_sub(t.t_last) >= 1000) { t.fin_sent = true; t.t_last = now; t.nxt = t.una.wrapping_add(1); let s = t.una; self.tcp_seg(0x11, s, 0, tx) }
        else if t.fin_rx && t.fin_acked { t.state = TcpState::Closed }
    }
}
