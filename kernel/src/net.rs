#![allow(dead_code)]
//! Rede do Ferrix (parte 1/4): estado do Wi-Fi `wlan0` e pedidos da GUI via /proc/wifi.
//! Leitura: "state nodev|down|scan|conn|up", "ssid X", "ip a.b.c.d" e uma linha "ap <barras 0-4> <protegida 0/1> <ssid>" por rede.
//! Escrita (campos separados por TAB): "scan", "connect\t<ssid>\t<senha>", "disconnect". O driver de radio usa set_state/set_aps/take_request.
use crate::{kmodule, kmod::{Kind, Module}, sync::IrqLock};
use alloc::{format, string::{String, ToString}, vec::Vec};

#[derive(Clone, Copy, PartialEq, Eq)] pub enum St { NoDev, Down, Scan, Conn, Up }
pub struct Ap { pub ssid: String, pub dbm: i8, pub secure: bool }
pub enum Req { Scan, Connect(String, String), Disconnect }
struct Wifi { st: St, ssid: String, ip: [u8; 4], aps: Vec<Ap>, req: Option<Req> }
static WIFI: IrqLock<Wifi> = IrqLock::new(Wifi { st: St::NoDev, ssid: String::new(), ip: [0; 4], aps: Vec::new(), req: None });

fn bars(dbm: i8) -> u8 { match dbm { 0 | i8::MIN => 0, d if d >= -55 => 4, d if d >= -65 => 3, d if d >= -75 => 2, d if d >= -85 => 1, _ => 0 } }
pub fn text() -> String {
    WIFI.lock(|w| {
        let st = match w.st { St::NoDev => "nodev", St::Down => "down", St::Scan => "scan", St::Conn => "conn", St::Up => "up" };
        let mut o = format!("state {}\nssid {}\nip {}.{}.{}.{}\n", st, w.ssid, w.ip[0], w.ip[1], w.ip[2], w.ip[3]);
        for a in &w.aps { o += &format!("ap {} {} {}\n", bars(a.dbm), a.secure as u8, a.ssid); }
        o
    })
}
/// Pedido vindo de escrever em /proc/wifi. Sem adaptador, e ignorado.
pub fn command(s: &str) {
    let mut it = s.lines().next().unwrap_or("").split('\t');
    let r = match it.next() {
        Some("scan") => Req::Scan, Some("disconnect") => Req::Disconnect,
        Some("connect") => { let id = it.next().unwrap_or(""); if id.is_empty() { return } Req::Connect(id.to_string(), it.next().unwrap_or("").to_string()) }
        _ => return,
    };
    WIFI.lock(|w| if w.st != St::NoDev { w.req = Some(r) });
}
// ---- API do driver de radio ----
pub fn take_request() -> Option<Req> { WIFI.lock(|w| w.req.take()) }
pub fn set_state(st: St, ssid: &str, ip: [u8; 4]) { WIFI.lock(|w| { w.st = st; w.ssid = ssid.to_string(); w.ip = ip; }) }
pub fn set_aps(v: Vec<Ap>) { WIFI.lock(|w| w.aps = v) }

fn init(_: Option<crate::kapi::PciDev>) -> Result<String, String> { Ok("wlan0 sem driver de radio ainda (partes 3-4)".to_string()) }
kmodule!(NET_MOD, Module { name: "net", kind: Kind::Misc, prio: 30, pci: &[], init, test: None });

// ---- knet ligado ao kernel (parte 2/4): qualquer driver de placa (cabo ou Wi-Fi) implementa `Nic` e chama `attach` ----
use alloc::boxed::Box;
pub trait Nic: Send { fn mac(&self) -> [u8; 6]; fn send(&mut self, f: &[u8]); fn recv(&mut self, buf: &mut [u8]) -> Option<usize>;
    /// Placas Wi-Fi devolvem `Some(self)`; placas de cabo mantem o padrao.
    fn wifi(&mut self) -> Option<&mut dyn Radio> { None }
    /// Placas de cabo devolvem `Some(enlace ativo)`; a pilha refaz o DHCP quando o cabo volta.
    fn link(&mut self) -> Option<bool> { None } }
/// Controle do radio Wi-Fi (parte 3). Nao pode bloquear (roda no IRQ0). `scan`/`connect` devem mudar `state()` na hora (Scan/Conn);
/// no fim: Up (associado e com chaves), ou Down (falhou/desconectou). `take_aps` devolve a lista uma vez ao fim do scan.
pub trait Radio { fn scan(&mut self); fn connect(&mut self, ssid: &str, pass: &str); fn disconnect(&mut self);
    fn state(&self) -> St; fn ssid(&self) -> String; fn take_aps(&mut self) -> Option<Vec<Ap>>; }
struct Net { nic: Box<dyn Nic>, st: Box<knet::Stack>, buf: [u8; 1600], last: (St, [u8; 4]), link: bool, t_link: u32 }
static NET: IrqLock<Vec<Box<Net>>> = IrqLock::new(Vec::new());
static SELECTED: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(usize::MAX);

pub fn select(name: &str) -> String {
    let index = if name == "auto" { usize::MAX }
        else if let Some(i) = name.strip_prefix("eth").and_then(|s| s.parse::<usize>().ok()).filter(|&i| NET.lock(|v| i < v.len())) { i }
        else { return "uso: ifconfig [auto|ethN]\n".into() };
    SELECTED.store(index, core::sync::atomic::Ordering::Relaxed);
    info()
}

fn primary(v: &[Box<Net>]) -> usize {
    let selected = SELECTED.load(core::sync::atomic::Ordering::Relaxed);
    if selected < v.len() { return selected }
    v.iter().position(|n| n.st.configured() && (n.link || n.last.0 == St::Up))
        .or_else(|| v.iter().position(|n| n.link || n.last.0 == St::Up)).unwrap_or(0)
}
fn now_ms() -> u32 { crate::pit::ticks().wrapping_mul(1000 / crate::pit::HZ) }
pub fn attach(mut nic: Box<dyn Nic>) { if nic.wifi().is_some() { set_state(St::Down, "", [0; 4]) } let st = Box::new(knet::Stack::new(nic.mac())); NET.lock(|n| n.push(Box::new(Net { nic, st, buf: [0; 1600], last: (St::Down, [0; 4]), link: false, t_link: 0 }))) }
pub fn present() -> bool { NET.lock(|n| !n.is_empty()) }
/// Chamada pelo timer (IRQ0, a cada 20 ms): drena a placa para a pilha e roda os temporizadores (DHCP, ARP, TCP, DNS).
pub fn poll() {
    NET.lock(|n| {
        for n in n.iter_mut() { poll_one(n); }
    })
}
fn poll_one(n: &mut Net) {
        let Net { nic, st, buf, last, link, t_link } = n; let now = now_ms();
        if now.wrapping_sub(*t_link) >= 1000 {
            *t_link = now;
            if let Some(up) = nic.link() { if up && !*link { st.dhcp_start(now) } *link = up; }
        }
        // Limite por interface para uma fila cheia não bloquear as demais no IRQ0.
        for _ in 0..32 {
            let Some(len) = nic.recv(buf) else { break };
            if len <= buf.len() { st.rx(&buf[..len], now, &mut |f: &[u8]| nic.send(f)); }
        }
        st.poll(now, &mut |f: &[u8]| nic.send(f));
        if let Some(r) = nic.wifi() { radio_step(r, st, last, now); }
}
/// Pedidos de /proc/wifi -> radio; ao subir o enlace dispara o DHCP; so mexe no estado publico quando algo muda (sem alocar a cada tick).
fn radio_step(r: &mut dyn Radio, st: &mut knet::Stack, last: &mut (St, [u8; 4]), now: u32) {
    match take_request() { Some(Req::Scan) => r.scan(), Some(Req::Connect(s, p)) => r.connect(&s, &p), Some(Req::Disconnect) => r.disconnect(), None => {} }
    if let Some(v) = r.take_aps() { set_aps(v) }
    let s = r.state(); let ip = if s == St::Up { st.ip } else { [0; 4] };
    if s == St::Up && last.0 != St::Up { st.dhcp_start(now) }
    if (s, ip) != *last { *last = (s, ip); set_state(s, &r.ssid(), ip); }
}
fn wst() -> St { WIFI.lock(|w| w.st) }
pub fn pending() -> bool { WIFI.lock(|w| w.req.is_some()) }
fn aplist() -> String {
    WIFI.lock(|w| { let mut o = String::new();
        for a in &w.aps { o += &format!("{} {}/4 {}dBm {}\n", if a.secure { '*' } else { ' ' }, bars(a.dbm), a.dbm, a.ssid); }
        if o.is_empty() { o = "(nenhuma rede)\n".to_string() } o })
}
/// `wifi [status]`, `wifi scan`, `wifi connect <ssid> [senha]`, `wifi disconnect`.
pub fn cmd_wifi(a: &[&str]) -> String {
    if wst() == St::NoDev {
        if a.first() == Some(&"scan") {
            if let Some(report) = crate::drv::b43_scan() { return report }
        }
        let mut out = String::new();
        crate::kmod::rows(|rows| {
            for row in rows.iter().filter(|r| r.name == "tplink_wifi" && r.st != crate::kmod::St::Absent) {
                out += &format!("wifi: {}\n", row.info.lines().next().unwrap_or(""));
            }
        });
        if let Some(w) = crate::usb::wifi_cu() {
            out += &format!("wifi: {} (sem TX/RX)\n", w);
        }
        if let Some(w) = crate::usb::wifi() { let fw = match crate::usb::wifi_iniciar() { Ok(()) => "firmware carregado e rodando", Err(e) => e };
            out += &alloc::format!("wifi: {} detectado; {}; radio ainda sem driver\n", w, fw)
        }
        if crate::pci::all().iter().any(|d| d.class == 0x0c0330) {
            out += "wifi: portas xHCI sem suporte Wi-Fi nativo (requer EHCI)\n";
        }
        if !out.is_empty() {
            out += "wifi: wlan0 indisponivel; sem associacao nativa\n";
            return out
        }
        let dica = if crate::usb::ativo() { "" } else { " (USB desligado: escolha USB nativo no menu de boot)" };
        return alloc::format!("wifi: nenhum adaptador Wi-Fi (wlan0) carregou{}\n", dica)
    }
    match a.first().copied() {
        None | Some("status") => text(),
        Some("scan") => { command("scan"); wait(500, || !pending()); wait(12_000, || wst() != St::Scan); aplist() }
        Some("disconnect") => { command("disconnect"); "wifi: desconectado\n".to_string() }
        Some("connect") if a.len() >= 2 => {
            command(&format!("connect\t{}\t{}", a[1], a[2..].join(" ")));
            wait(500, || !pending());
            wait(25_000, || matches!(wst(), St::Up | St::Down));
            if wst() != St::Up { return "wifi: falha ao conectar (senha errada ou rede fora de alcance)\n".to_string() }
            wait(10_000, || with(|s, _| s.configured()).unwrap_or(false));
            format!("wifi: conectado a {}\n{}", a[1], info())
        }
        _ => "uso: wifi [status|scan|disconnect] | wifi connect <ssid> [senha]\n".to_string(),
    }
}
fn with<R>(f: impl FnOnce(&mut knet::Stack, &mut dyn Nic) -> R) -> Option<R> {
    NET.lock(|v| {
        let index = primary(v);
        v.get_mut(index).map(|n| f(&mut n.st, &mut *n.nic))
    })
}
/// A syscall 503 entra com IF=0. O timer precisa rodar para receber os
/// pacotes e avançar os prazos. Só esperar fora de NET/WIFI e demais locks.
fn wait_irq() {
    use crate::arch;
    let enabled = arch::eflags() & 0x200 != 0;
    if !enabled { arch::sti(); }
    arch::hlt();
    if !enabled { arch::cli(); }
}

fn wait(ms: u32, mut done: impl FnMut() -> bool) -> bool {
    let t0 = crate::pit::ticks(); let lim = ms / (1000 / crate::pit::HZ);
    while crate::pit::ticks().wrapping_sub(t0) < lim { if done() { return true } wait_irq(); }
    done()
}
fn ip4(a: [u8; 4]) -> String { format!("{}.{}.{}.{}", a[0], a[1], a[2], a[3]) }
fn parse_ip(s: &str) -> Option<[u8; 4]> {
    let mut o = [0u8; 4]; let mut it = s.split('.');
    for b in o.iter_mut() { *b = it.next()?.parse().ok()? }
    if it.next().is_some() { None } else { Some(o) }
}
const NONE: &str = "sem interface de rede (nenhum driver de placa carregou)\n";
/// Texto de `ifconfig` e de /proc/net.
pub fn info() -> String {
    NET.lock(|v| {
        if v.is_empty() { return NONE.to_string() }
        let mut out = String::new();
        let active = primary(v);
        for (i, n) in v.iter().enumerate() {
            let s = &n.st;
            let m = s.mac;
            out += &format!("eth{}: mac {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}{}\n  ip {}  mascara {}\n  gw {}  dns {}\n  dhcp {:?}\n",
                i, m[0], m[1], m[2], m[3], m[4], m[5], if i == active { " (padrao)" } else { "" },
                ip4(s.ip), ip4(s.mask), ip4(s.gw), ip4(s.dns), s.dhcp_state());
        }
        out
    })
}
pub fn cmd_dhcp() -> String {
    // A interface padrão pode mudar quando dhcp_start zera o IP.
    let index = NET.lock(|v| {
        let index = primary(v);
        v.get_mut(index)?.st.dhcp_start(now_ms());
        Some(index)
    });
    let Some(index) = index else { return NONE.to_string() };
    // O desktop roda o terminal de forma síncrona. O IRQ0 continua tentando
    // obter a concessão mesmo depois de devolver o controle à janela.
    if wait(500, || NET.lock(|v| v[index].st.configured())) { info() }
    else { "dhcp: solicitacao em andamento. Consulte ifconfig.\n".to_string() }
}
fn resolve(name: &str) -> Result<[u8; 4], &'static str> {
    if let Some(ip) = parse_ip(name) { return Ok(ip) }
    if with(|s, n| s.dns_query(name, now_ms(), &mut |f: &[u8]| n.send(f))) != Some(true) { return Err("dns: sem rede ou nome invalido") }
    wait(5_000, || with(|s, _| s.dns_result().is_some() || !s.dns_pending()).unwrap_or(true));
    with(|s, _| s.dns_result()).flatten().ok_or("dns: sem resposta")
}
pub fn cmd_nslookup(name: &str) -> String {
    if name.is_empty() { return "uso: nslookup <nome>\n".to_string() }
    match resolve(name) { Ok(ip) => format!("{} -> {}\n", name, ip4(ip)), Err(e) => format!("{}\n", e) }
}

/// Decodifica Transfer-Encoding: chunked sem alocacoes ilimitadas. Retorna None em entrada malformada.
fn http_decode_chunked(src: &[u8], limit: usize, truncated: bool) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    loop {
        let Some(rel) = src.get(pos..)?.windows(2).position(|w| w == b"\r\n") else { return if truncated { Some(out) } else { None } };
        let line_end = pos.checked_add(rel)?;
        let line = core::str::from_utf8(src.get(pos..line_end)?).ok()?;
        let size_text = line.split(';').next()?.trim();
        if size_text.is_empty() || size_text.len() > 8 { return None }
        let size = usize::from_str_radix(size_text, 16).ok()?;
        pos = line_end.checked_add(2)?;
        if size == 0 {
            // Trailer fields end with an empty CRLF line. A bare CRLF is valid too.
            if src.get(pos..pos + 2) == Some(&b"\r\n"[..]) { return Some(out) }
            let trailer_end = src.get(pos..)?.windows(4).position(|w| w == b"\r\n\r\n")?;
            let trailers = &src[pos..pos + trailer_end];
            if trailers.len() > 1024 { return None }
            return Some(out)
        }
        let next_len = out.len().checked_add(size)?;
        if next_len > limit { return None }
        let end = pos.checked_add(size)?;
        if truncated && end.checked_add(2)? > src.len() { out.extend_from_slice(&src[pos..end.min(src.len())]); return Some(out) }
        let data = src.get(pos..end)?;
        if src.get(end..end + 2)? != b"\r\n" { return None }
        out.extend_from_slice(data);
        pos = end.checked_add(2)?;
    }
}

#[path = "webtext.rs"]
mod webtext;

/// Navegador textual experimental: HTTP/1.x sem TLS, limitado a 8 KiB por resposta.
/// Suporta corpo Content-Length e Transfer-Encoding: chunked; redirects e HTTPS nao sao suportados.
pub fn cmd_browse(url: &str) -> String { http(url, false, false) }
/// `get`/`curl`: igual ao browse, mas devolve o corpo cru (da para redirecionar para um arquivo).
pub fn cmd_get(url: &str) -> String { http(url, true, false) }
pub fn cmd_route() -> String {
    with(|s, _| {
        if !s.configured() { return "sem rota (sem IP; tente dhcp)\n".to_string() }
        let net = [s.ip[0] & s.mask[0], s.ip[1] & s.mask[1], s.ip[2] & s.mask[2], s.ip[3] & s.mask[3]];
        format!("destino          via              mascara\n{:<16} direto           {}\ndefault          {:<16} 0.0.0.0\n", ip4(net), ip4(s.mask), ip4(s.gw))
    }).unwrap_or_else(|| NONE.to_string())
}
pub fn page(url: &str) -> String { http(url, false, true) }
fn http(url: &str, raw_body: bool, graphical: bool) -> String {
    let url_owned; let url = if url.contains("://") { url } else { url_owned = format!("http://{}", url); &url_owned };
    if url.len() > 512 { return "browse: URL excede 512 bytes\n".to_string() }
    let raw = match url.strip_prefix("http://") { Some(v) => v, None => return "browse: somente http:// e suportado (HTTPS ainda nao implementado)\n".to_string() };
    let (authority, path) = webtext::target(raw);
    if authority.is_empty() || authority.contains('@') || authority.bytes().any(|b| !(b.is_ascii_alphanumeric() || b == b'.' || b == b'-' || b == b':' )) {
        return "browse: host invalido\n".to_string()
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.contains(']') => match p.parse::<u16>() { Ok(n) if n != 0 => (h, n), _ => return "browse: porta invalida\n".to_string() },
        _ => (authority, 80),
    };
    if host.is_empty() || host.contains(':') || path.bytes().any(|b| b.is_ascii_control() || b == 32) { return "browse: URL invalida\n".to_string() }
    let ip = match resolve(host) { Ok(v) => v, Err(e) => return format!("browse: {}\n", e) };
    let now = now_ms();
    if with(|st, nic| { st.tcp_connect(ip, port, now, &mut |f| nic.send(f)); }).is_none() { return NONE.to_string() }
    if !wait(8_000, || with(|st, _| st.tcp_state() == knet::TcpState::Open || st.tcp_error()).unwrap_or(true)) {
        let _ = with(|st, _| st.tcp_close()); return "browse: tempo esgotado ao conectar\n".to_string()
    }
    if with(|st, _| st.tcp_error()).unwrap_or(true) { return "browse: conexao TCP recusada/falhou\n".to_string() }
    let req = format!("GET {} HTTP/1.0\r\nHost: {}\r\nUser-Agent: FerrixText/0.2\r\nConnection: close\r\nAccept: text/html,text/plain\r\n\r\n", path, authority);
    let sent = with(|st, _| st.tcp_send(req.as_bytes())).unwrap_or(0);
    if sent != req.len() { let _ = with(|st, _| st.tcp_close()); return "browse: requisicao excede buffer TCP\n".to_string() }
    let mut response = Vec::new();
    let start = crate::pit::ticks();
    let limit = 10_000 / (1000 / crate::pit::HZ);
    let mut chunk = [0u8; 512];
    while crate::pit::ticks().wrapping_sub(start) < limit && response.len() < 8192 {
        let n = with(|st, _| st.tcp_recv(&mut chunk)).unwrap_or(0);
        if n > 0 { let take = n.min(8192 - response.len()); response.extend_from_slice(&chunk[..take]); }
        let done = with(|st, _| st.tcp_eof() || st.tcp_error()).unwrap_or(true);
        if done { break }
        if n == 0 { wait_irq(); }
    }
    let truncated = response.len() >= 8192;
    let _ = with(|st, _| st.tcp_close());
    if response.is_empty() { return "browse: servidor nao enviou dados (ou TCP expirou)\n".to_string() }
    let header_end = response.windows(4).position(|w| w == b"\r\n\r\n");
    let body_at = match header_end { Some(i) => i + 4, None => return "browse: resposta HTTP sem cabecalho completo\n".to_string() };
    let headers = match core::str::from_utf8(&response[..body_at]) { Ok(v) => v, Err(_) => return "browse: cabecalho HTTP invalido\n".to_string() };
    let status = headers.lines().next().unwrap_or("");
    if headers.contains('\0') || !status.starts_with("HTTP/1.") { return "browse: resposta nao parece HTTP/1.x\n".to_string() }
    let code = status.split_ascii_whitespace().nth(1).and_then(|v| v.parse::<u16>().ok()).unwrap_or(0);
    if (300..400).contains(&code) {
        let dest = headers.lines().filter_map(|l| l.split_once(':')).find(|(k,_)| k.eq_ignore_ascii_case("location"))
            .map(|(_,v)| v.trim()).filter(|v| !v.chars().any(char::is_control)).unwrap_or("sem destino");
        if graphical && dest != "sem destino" {
            if let Some(link) = webtext::resolve_link(raw, dest) {
                return format!("HTTP {code}  Redirecionamento. Abra o link para continuar.\0{link}")
            }
        }
        return format!("browse: HTTP {} -> {}{}\n", code, dest, if dest.starts_with("https://") { " (HTTPS indisponivel)" } else { "" })
    }
    if code == 0 { return "browse: codigo HTTP invalido\n".to_string() }
    let lower = headers.to_ascii_lowercase();
    if !raw_body && (lower.contains("content-type: image/") || lower.contains("content-type: application/octet-stream")) {
        return format!("browse: conteudo binario nao exibivel ({})\n", status)
    }
    let mut body = response[body_at..].to_vec();
    if lower.lines().any(|l| l.trim() == "transfer-encoding: chunked") {
        body = match http_decode_chunked(&body, 8192, truncated) { Some(v) => v, None => return "browse: corpo chunked malformado ou excede 8 KiB\n".to_string() };
    } else if let Some(line) = lower.lines().find(|l| l.starts_with("content-length:")) {
        if let Ok(n) = line[15..].trim().parse::<usize>() { if n > body.len() && !truncated { return "browse: resposta HTTP incompleta\n".to_string() } body.truncate(n); }
    }
    if raw_body { return format!("{}{}", String::from_utf8_lossy(&body), if truncated { "\n[cortado em 8 KiB]\n" } else { "" }) }
    if graphical {
        let page = webtext::render(&body, 6000, raw, true);
        return format!("HTTP {code}{}\n{}", if truncated { "  (resposta limitada a 8 KiB)" } else { "" }, page)
    }
    let text = webtext::render(&body, 6000, raw, false);
    if text.is_empty() { format!("{}\nbrowse: pagina sem texto legivel\n", status) }
    else { format!("{}\n{}\n", status, text) }
}

#[cfg(test)]
mod browser_tests {
    use super::http_decode_chunked;
    #[test]
    fn chunked_body_decodes_and_checks_limit() {
        assert_eq!(http_decode_chunked(b"4\r\nWiki\r\n5\r\npedia\r\n0\r\n\r\n", 16, false).unwrap(), b"Wikipedia");
        assert!(http_decode_chunked(b"4\r\nWiki\r\n0\r\n\r\n", 3, false).is_none());
        assert!(http_decode_chunked(b"Z\r\nno\r\n0\r\n\r\n", 16, false).is_none());
    }

}
/// `ntp [servidor]`: busca a hora (UTC) e devolve segundos desde 1970.
pub fn ntp(server: &str) -> Result<u32, &'static str> {
    let ip = resolve(if server.is_empty() { "pool.ntp.org" } else { server })?;
    let id = (crate::pit::micros() as u64) << 16 | 0x4658;
    for _ in 0..3 {
        if with(|s, n| s.ntp_query(ip, id, &mut |f: &[u8]| n.send(f))).is_none() { return Err("ntp: sem interface de rede") }
        if wait(2_000, || with(|s, _| s.ntp_result().is_some()).unwrap_or(false)) { break }
    }
    with(|s, _| s.ntp_result()).flatten().ok_or("ntp: sem resposta")
}
pub fn cmd_ping(name: &str) -> String {
    if name.is_empty() { return "uso: ping <ip|nome>\n".to_string() }
    let ip = match resolve(name) { Ok(i) => i, Err(e) => return format!("{}\n", e) };
    let mut out = String::new();
    for i in 1..=3 {
        let t0 = crate::pit::ticks();
        if with(|s, n| s.ping(ip, &mut |f: &[u8]| n.send(f))) != Some(true) { out += "ping: sem rede ou gateway sem ARP ainda\n"; continue }
        if wait(2_000, || with(|s, _| s.ping_ok).unwrap_or(false)) { out += &format!("{}: resposta de {} tempo={} ms\n", i, ip4(ip), crate::pit::ticks().wrapping_sub(t0) * (1000 / crate::pit::HZ)); }
        else { out += &format!("{}: sem resposta de {}\n", i, ip4(ip)); }
    }
    out
}
