//! Janela do J2ME no rdesk (como a do GBA, mas o jogo roda DENTRO da janela): "Abrir JAR..." (ou a tecla O) abre o Arquivos; duplo clique numa `.jar`
//! inicia `j2me -w JAR (procurado em /bin, /usr/bin, /home/live)` em segundo plano. O processo grava o quadro em /tmp/j2me.fb ([u32 contador][240*320 pixels 0x00RRGGBB], contador por ultimo)
//! e le o estado das teclas de /tmp/j2me.keys (256 bytes, 1 = pressionada, indice = scancode; byte 0 != 0 = sair). Fechar a janela mata o processo (Drop).
#![cfg_attr(not(test), no_std)]
#[cfg(target_arch = "x86")]
use libferrix::{app::{Aplicativo, Area, Ctx, Efeito}, icones::ids as ic, sys, tela::Tela};

#[cfg(target_arch = "x86")]
const TB: usize = 30;
#[cfg(target_arch = "x86")]
const FW: usize = 240;
#[cfg(target_arch = "x86")]
const FH: usize = 320;
#[cfg(target_arch = "x86")]
const FB: &[u8] = b"/tmp/j2me.fb\0";
#[cfg(target_arch = "x86")]
const KEYS: &[u8] = b"/tmp/j2me.keys\0";
#[cfg(target_arch = "x86")]
const MAXW: usize = 640;
#[cfg(target_arch = "x86")]
const MAXH: usize = 360;
#[cfg(target_arch = "x86")]
const BYTES: usize = (MAXW * MAXH + 3) * 4; // arquivo do quadro: [contador][w][h][w*h pixels]
#[cfg(target_arch = "x86")]
const SIZE: &[u8] = b"/tmp/j2me.size\0"; // [u32 w][u32 h] pedido ao j2me: 240x320 normal, 568x320 (16:9) com a janela grande
#[cfg(target_arch = "x86")]
const WIDE: (u32, u32) = (568, 320);

#[cfg(target_arch = "x86")]
pub struct JanelaJ2me { pid: i32, rodando: bool, buf: *mut u32, cont: u32, teclas: [u8; 256], msg: [u8; 160], msg_n: usize, fw: usize, fh: usize, area: core::cell::Cell<[usize; 4]>, pedido: (u32, u32) }
#[cfg(target_arch = "x86")]
impl JanelaJ2me {
    pub fn novo() -> Self { JanelaJ2me { pid: 0, rodando: false, buf: core::ptr::null_mut(), cont: 0, teclas: [0; 256], msg: [0; 160], msg_n: 0, fw: FW, fh: FH, area: core::cell::Cell::new([0; 4]), pedido: (0, 0) } }
    fn aviso(&mut self, s: &str) { let b = s.as_bytes(); let n = b.len().min(160); self.msg[..n].copy_from_slice(&b[..n]); self.msg_n = n }
    /// Inicia (ou reinicia) o jogo; `caminho` termina em 0.
    pub fn abrir(&mut self, caminho: &[u8]) {
        self.parar();
        if self.buf.is_null() { self.buf = sys::mmap_anon(BYTES).unwrap_or(core::ptr::null_mut()) }
        if self.buf.is_null() { return }
        unsafe { core::ptr::write_bytes(self.buf, 0, BYTES / 4) } // o jogo ja nasce no tamanho certo da janela (muitos jogos fixam a largura no inicio e ignoram sizeChanged)
        let [aw, ah, sw, sh] = self.area.get(); let grande = sw > 0 && aw * 100 >= sw * 90 && ah * 100 >= sh * 75;
        let (iw, ih) = if grande { WIDE } else { (FW as u32, FH as u32) }; self.fw = iw as usize; self.fh = ih as usize; self.pedido = (iw, ih);
        self.teclas = [0; 256]; self.cont = 0; self.msg_n = 0;
        sys::apagar(b"/tmp/j2me.log\0");
        sys::gravar(KEYS, &self.teclas, 0x241); sys::gravar(FB, &[0u8; 4], 0x241); self.pedir(iw, ih); // o j2me abre os dois sem criar
        let pid = sys::spawn(&[b"j2me\0", b"-w\0", caminho]);
        if pid > 0 { self.pid = pid; self.rodando = true } else { self.aviso("Falha ao iniciar /usr/bin/j2me (fork/execve)") }
    }
    fn pedir(&mut self, w: u32, h: u32) {
        self.pedido = (w, h); let mut b = [0u8; 8]; b[..4].copy_from_slice(&w.to_le_bytes()); b[4..].copy_from_slice(&h.to_le_bytes()); sys::gravar(SIZE, &b, 0x241);
    }
    fn parar(&mut self) { if self.rodando { sys::matar(self.pid); self.rodando = false; self.pid = 0 } }
    fn tecla_estado(&mut self, cd: u16, v: u8) {
        let k = cd as usize; if k == 0 || k >= 256 || self.teclas[k] == v { return }
        self.teclas[k] = v; sys::gravar(KEYS, &self.teclas, 0x241);
    }
}
#[cfg(target_arch = "x86")]
impl Drop for JanelaJ2me { fn drop(&mut self) { self.parar(); if !self.buf.is_null() { sys::munmap(self.buf, BYTES); self.buf = core::ptr::null_mut() } } }
#[cfg(target_arch = "x86")]
impl Aplicativo for JanelaJ2me {
    fn titulo(&self) -> &'static str { "J2ME" }
    fn tamanho(&self) -> (i32, i32) { (FW as i32, (TB + FH) as i32) }
    fn desenhar(&self, t: &mut Tela, a: Area, _c: &Ctx) {
        let Area { x, y, w, h } = a; t.rect(x, y, w, h, 0x000000);
        t.degrade(x, y, w, TB, 0x2a3544, 0x1c2530); t.rect(x, y + TB - 1, w, 1, 0x0c1016);
        t.icone(ic::ABRIR, 22, x + 6, y + 4); t.texto(x + 34, y + 7, "Abrir JAR...", 0xdde3ea);
        self.area.set([a.w, a.h, t.w, t.h]);
        if self.rodando && !self.buf.is_null() {
            let (aw, ah) = (w, h.saturating_sub(TB)); let (fw, fh) = (self.fw, self.fh);
            let src = unsafe { self.buf.add(3) as *const u32 };
            if aw >= 16 && ah >= 16 {
                if fw * 3 > fh * 4 { // canvas largo (16:9): preenche a janela toda (sem tarjas)
                    t.copiar_esc(x, y + TB, aw, ah, fw, fh, src);
                } else { // canvas normal (240x320): escala mantendo a proporcao, no maior tamanho que cabe
                    let (dw, dh) = if aw * fh <= ah * fw { (aw, (aw * fh / fw).max(1)) } else { ((ah * fw / fh).max(1), ah) };
                    if (dw, dh) == (fw, fh) { t.copiar(x + (aw - fw) / 2, y + TB + (ah - fh) / 2, fw, fh, src) } else { t.copiar_esc(x + (aw - dw) / 2, y + TB + (ah - dh) / 2, dw, dh, fw, fh, src) }
                }
            }
        } else if self.msg_n > 0 {
            let mut ly = y + TB + 10;
            for l in core::str::from_utf8(&self.msg[..self.msg_n]).unwrap_or("?").split('\n').filter(|l| !l.is_empty()).take(8) {
                let l = if l.len() > 32 { &l[..32] } else { l }; t.texto(x + 8, ly, l, 0xdde3ea); ly += 16;
            }
        } else {
            let cy = y + TB + h.saturating_sub(TB) / 2;
            t.icone(ic::J2ME, 128, x + w.saturating_sub(128) / 2, cy.saturating_sub(64));
        }
    }
    fn tecla(&mut self, cd: u16, _shift: bool, _ctrl: bool) -> Efeito {
        if self.rodando { self.tecla_estado(cd, 1); Efeito::Nada } else if cd == 24 { Efeito::AbrirArquivos } else { Efeito::Nada } // O
    }
    fn tecla_solta(&mut self, cd: u16) { if self.rodando { self.tecla_estado(cd, 0) } }
    fn clique(&mut self, rx: i32, ry: i32, _cw: i32, _ch: i32) -> Efeito { if ry < TB as i32 && rx < 132 { Efeito::AbrirArquivos } else { Efeito::Nada } }
    fn tick(&mut self) -> Efeito {
        if !self.rodando || self.buf.is_null() { return Efeito::Nada }
        if let Some(cod) = sys::terminou(self.pid) {
            self.rodando = false; self.pid = 0;
            let mut b = [0u8; 120]; let n = sys::ler(b"/tmp/j2me.log\0", &mut b);
            let mut m = [0u8; 160]; let ini = b"Terminou (codigo "; m[..ini.len()].copy_from_slice(ini); let mut k = ini.len();
            let c = cod.clamp(-1, 999); if c < 0 { m[k] = b'-'; k += 1 } else { for d in [100, 10, 1] { if c >= d || d == 1 { m[k] = b'0' + ((c / d) % 10) as u8; k += 1 } } }
            m[k] = b')'; m[k + 1] = b'\n'; k += 2;
            if n == 0 { let e = b"sem log: atualize o j2me\n(make pkg-j2me) e reinicie"; m[k..k + e.len()].copy_from_slice(e); k += e.len() } else { let n = n.min(160 - k); m[k..k + n].copy_from_slice(&b[..n]); k += n }
            self.msg = m; self.msg_n = k; return Efeito::Mudou
        }
        // janela grande (quase a tela toda) -> canvas 16:9 de verdade; janela pequena -> 240x320 normal
        let [aw, ah, sw, sh] = self.area.get();
        if sw > 0 { let grande = aw * 100 >= sw * 90 && ah * 100 >= sh * 75; let (pw, ph) = if grande { WIDE } else { (FW as u32, FH as u32) }; if (pw, ph) != self.pedido { self.pedir(pw, ph) } }
        let mut h = [0u8; 4]; if sys::ler(FB, &mut h) < 4 { return Efeito::Nada }
        let c = u32::from_le_bytes(h); if c == self.cont { return Efeito::Nada }
        let bytes = unsafe { core::slice::from_raw_parts_mut(self.buf as *mut u8, BYTES) };
        let n = sys::ler(FB, bytes); if n < 12 { return Efeito::Nada }
        if unsafe { *self.buf } != c { return Efeito::Nada } // quadro rasgado (frontend gravando durante a leitura): ignora
        let (w, hh) = (unsafe { *self.buf.add(1) } as usize, unsafe { *self.buf.add(2) } as usize);
        if w < 16 || hh < 16 || w > MAXW || hh > MAXH || n < (3 + w * hh) * 4 { return Efeito::Nada }
        self.fw = w; self.fh = hh; self.cont = c; Efeito::Mudou
    }
    fn ativo(&self) -> bool { self.rodando }
}
