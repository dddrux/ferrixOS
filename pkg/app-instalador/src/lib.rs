//! App Instalador do rdesk: fluxo e layout do instalador do Windows 7 (Instalar agora > Onde instalar > Tipo > Instalando), visual do rdesk. Sem icones: so texto, retangulos e degrades.
//! Usa o syscall 500 do kernel (kernel/src/installer.rs): op 0 = tamanho do disco alvo (MiB), op 1 = copia um bloco (devolve 0..100), op 2 = 1 se a sessao e live.
#![cfg_attr(not(test), no_std)]
use core::cell::Cell;
use libferrix::{app::{Aplicativo, Area, Ctx, Efeito}, cor::mistura, sys, tela::Tela};

type R = (i32, i32, i32, i32);
/// Discos da BIOS consultados (0x80..0x87). So os que existirem (e servirem de destino) aparecem na lista.
const MAXD: usize = 8;
#[derive(Clone, Copy, PartialEq)]
enum Passo { Inicio, Saber, Disco, Tipo, Copiando, Fim, Erro }
pub struct Instalador { passo: Passo, disco: usize, mib: [i32; MAXD], live: bool, bloco: u32, pct: i32, erro: i32, bg: Cell<*mut u32>, bgd: Cell<(usize, usize)> }

fn u(v: i32) -> usize { v.max(0) as usize }
fn dentro(r: R, x: i32, y: i32) -> bool { x >= r.0 && x < r.0 + r.2 && y >= r.1 && y < r.1 + r.3 }
struct Buf { b: [u8; 96], n: usize }
impl Buf {
    fn novo() -> Buf { Buf { b: [0; 96], n: 0 } }
    fn s(&mut self, s: &str) -> &mut Buf { for &c in s.as_bytes() { if self.n < 96 { self.b[self.n] = c; self.n += 1 } } self }
    fn n(&mut self, v: i32) -> &mut Buf { let (mut t, mut k, mut v) = ([0u8; 11], 11, v.max(0) as u32); loop { k -= 1; t[k] = b'0' + (v % 10) as u8; v /= 10; if v == 0 { break } } for &c in &t[k..] { if self.n < 96 { self.b[self.n] = c; self.n += 1 } } self }
    fn txt(&self) -> &str { core::str::from_utf8(&self.b[..self.n]).unwrap_or("?") }
}
fn tam(b: &mut Buf, mib: i32) { if mib >= 1024 { b.n(mib / 1024).s(".").n((mib % 1024) * 10 / 1024).s(" GB"); } else { b.n(mib).s(" MB"); } }

// geometria (relativa a area cliente w x h) — a mesma para desenhar e clicar
fn r_prox(w: i32, h: i32) -> R { (w - 118, h - 46, 100, 30) }
fn r_canc(w: i32, h: i32) -> R { (w - 226, h - 46, 100, 30) }
fn r_volta() -> R { (14, 12, 28, 28) }
fn r_inst(w: i32, h: i32) -> R { (w / 2 - 100, h / 2 + 10, 200, 38) }
fn r_saber(h: i32) -> R { (36, h - 84, 320, 18) }
fn r_disco(k: usize, w: i32) -> R { (40, 112 + 30 * k as i32, w - 80, 28) }
fn r_tipo(k: usize, w: i32) -> R { (40, 84 + 104 * k as i32, w - 80, 92) }

impl Instalador {
    pub fn novo() -> Instalador {
        let mut i = Instalador { passo: Passo::Inicio, disco: 0, mib: [0; MAXD], live: sys::instalador(2, 0, 0) == 1, bloco: 0, pct: 0, erro: 0, bg: Cell::new(core::ptr::null_mut()), bgd: Cell::new((0, 0)) };
        i.atualizar(); i
    }
    fn atualizar(&mut self) {
        for k in 0..MAXD { self.mib[k] = sys::instalador(0, k as u32, 0).max(0) }
        if self.mib[self.disco] <= 0 { if let Some(k) = (0..MAXD).find(|&k| self.mib[k] > 0) { self.disco = k } }
    }
    /// Fundo da janela: o wallpaper com zoom (2x, centro da tela) e vinheta, pre-renderizado uma vez. `false` se o papel de parede for cor solida/degrade.
    fn pintar_fundo(&self, t: &mut Tela, a: Area, c: &Ctx) -> bool {
        if c.fundo.is_null() || a.w == 0 || a.h == 0 { return false }
        if self.bg.get().is_null() || self.bgd.get() != (a.w, a.h) {
            let Some(p) = sys::mmap_anon(a.w * a.h * 4) else { return false };
            let (o, (ow, oh)) = (self.bg.get(), self.bgd.get()); if !o.is_null() { sys::munmap(o, ow * oh * 4) }
            let (sw, sh, aw, ah) = (t.w as i32, t.h as i32, a.w as i32, a.h as i32); let (hw, hh) = ((aw / 2).max(1), (ah / 2).max(1));
            let zoom = (aw * 256 / sw).max(ah * 256 / sh).max(64); // 256 = 1x; aqui: o wallpaper inteiro encolhido ate cobrir a janela (mude para 256 ou mais para dar zoom)
            for j in 0..ah {
                let dy = j - hh; let ty = dy * dy * 256 / (hh * hh); let sy = (sh / 2 + dy * 256 / zoom).clamp(0, sh - 1);
                for i in 0..aw {
                    let dx = i - hw; let tx = dx * dx * 256 / (hw * hw); let d = ((tx + ty) / 2).min(256);
                    let v = (120 + (((d * d) >> 8) * 100 >> 8)) as usize; // escurece o todo (120) e mais nos cantos (vinheta, ate 220)
                    let sx = (sw / 2 + dx * 256 / zoom).clamp(0, sw - 1);
                    unsafe { *p.add((j * aw + i) as usize) = mistura(*c.fundo.add((sy * sw + sx) as usize), 0x04070b, v) }
                }
            }
            self.bg.set(p); self.bgd.set((a.w, a.h));
        }
        t.copiar(a.x, a.y, a.w, a.h, self.bg.get()); true
    }
    fn avancar(&mut self) -> Efeito {
        match self.passo {
            Passo::Inicio => { if self.live { self.atualizar(); self.passo = Passo::Disco } else { self.erro = -1; self.passo = Passo::Erro } }
            Passo::Saber => self.passo = Passo::Inicio,
            Passo::Disco => { if self.mib[self.disco] > 0 { self.passo = Passo::Tipo } else { return Efeito::Nada } }
            Passo::Tipo => { self.bloco = 0; self.pct = 0; self.passo = Passo::Copiando }
            Passo::Fim => return Efeito::Reiniciar,
            Passo::Erro => return Efeito::Sair,
            Passo::Copiando => return Efeito::Nada,
        }
        Efeito::Mudou
    }
    fn voltar(&mut self) -> Efeito {
        match self.passo { Passo::Saber | Passo::Disco => self.passo = Passo::Inicio, Passo::Tipo => self.passo = Passo::Disco, _ => return Efeito::Nada }
        Efeito::Mudou
    }
    fn escolher(&mut self, sobe: bool) -> Efeito {
        if self.passo != Passo::Disco { return Efeito::Nada }
        let (ls, n) = self.lista();
        if n < 2 { return Efeito::Nada }
        let p = (0..n).find(|&p| ls[p] == self.disco).unwrap_or(0);
        self.disco = ls[if sobe { (p + n - 1) % n } else { (p + 1) % n }];
        Efeito::Mudou
    }
    /// Discos que existem (indices da BIOS, em ordem) e quantos sao: a lista da tela e feita so com eles.
    fn lista(&self) -> ([usize; MAXD], usize) {
        let (mut l, mut n) = ([0; MAXD], 0);
        for k in 0..MAXD { if self.mib[k] > 0 { l[n] = k; n += 1 } }
        (l, n)
    }
    /// Numero mostrado do disco escolhido (posicao na lista, a partir de 1).
    fn num(&self) -> i32 { let (l, n) = self.lista(); (0..n).find(|&p| l[p] == self.disco).map_or(1, |p| p as i32 + 1) }
}

// desenho
fn botao(t: &mut Tela, a: Area, r: R, s: &str, on: bool, forte: bool, c: &Ctx) {
    let (x, y, w, h) = (a.x + u(r.0), a.y + u(r.1), u(r.2), u(r.3));
    let (c1, c2, bd) = if on { (mistura(c.acc, 0xffffff, if forte { 130 } else { 70 }), mistura(c.acc, 0x10151c, if forte { 70 } else { 140 }), mistura(c.acc, 0xffffff, 110)) } else { (0x343c47, 0x262d36, 0x434b56) };
    t.degrade(x, y, w, h, c1, c2);
    if on { t.degrade_alfa(x, y, w, h / 2, 0xffffff, 0xffffff, 38) }
    t.rect(x, y, w, 1, bd); t.rect(x, y + h - 1, w, 1, bd); t.rect(x, y, 1, h, bd); t.rect(x + w - 1, y, 1, h, bd);
    sombra(t, x + w.saturating_sub(s.len() * 8) / 2, y + h.saturating_sub(16) / 2, s, if on { 0xffffff } else { 0xa0abb6 });
}
/// texto com sombra escura de 1 px: le bem em cima do wallpaper
fn sombra(t: &mut Tela, x: usize, y: usize, s: &str, c: u32) { t.texto(x + 1, y + 1, s, 0x05080c); t.texto(x, y, s, c) }
fn negrito(t: &mut Tela, x: usize, y: usize, s: &str, c: u32) { t.texto(x + 2, y + 1, s, 0x05080c); t.texto(x + 1, y + 1, s, 0x05080c); t.texto(x, y, s, c); t.texto(x + 1, y, s, c) }
fn titulo(t: &mut Tela, a: Area, s: &str, c: &Ctx) { negrito(t, a.x + 52, a.y + 18, s, c.claro); t.rect(a.x + 52, a.y + 38, a.w.saturating_sub(92), 1, mistura(c.acc, 0x1c2530, 110)) }
fn linha(t: &mut Tela, a: Area, x: i32, y: i32, s: &str, col: u32) { sombra(t, a.x + u(x), a.y + u(y), s, col) }

impl Aplicativo for Instalador {
    fn titulo(&self) -> &'static str { "Instalar o Ferrix" }
    fn tamanho(&self) -> (i32, i32) { (640, 470) }
    fn ativo(&self) -> bool { self.passo == Passo::Copiando }
    fn desenhar(&self, t: &mut Tela, a: Area, c: &Ctx) {
        let (w, h) = (a.w as i32, a.h as i32);
        if !self.pintar_fundo(t, a, c) { t.degrade(a.x, a.y, a.w, a.h, mistura(c.acc, 0x1c2530, 200), 0x1c2530) }
        let dim = 0xd2dae3;
        if matches!(self.passo, Passo::Saber | Passo::Disco | Passo::Tipo) { botao(t, a, r_volta(), "<", true, false, c) }
        match self.passo {
            Passo::Inicio => {
                let cx = a.x + a.w / 2;
                
                                botao(t, a, r_inst(w, h), "Instalar agora", true, true, c);
                if !self.live { let s = "Sessao live nao detectada: o sistema ja esta instalado."; sombra(t, cx - s.len() * 4, a.y + u(h / 2 + 62), s, 0xe0b050) }
                linha(t, a, 36, h - 84, "O que saber antes de instalar o Ferrix", c.claro); t.rect(a.x + 36, a.y + u(h - 67), 38 * 8, 1, c.claro);
                            }
            Passo::Saber => {
                titulo(t, a, "O que saber antes de instalar o Ferrix", c);
                let l = ["- O instalador copia o sistema da sessao live para outro disco.", "- O disco de destino e APAGADO por completo. Faca backup antes.", "- O disco de boot (pendrive/CD live) nunca e escolhido como destino.", "- A copia leva alguns minutos. Nao desligue o computador.", "- Ao terminar, remova a midia live e reinicie."];
                for (k, s) in l.iter().enumerate() { linha(t, a, 52, 68 + 28 * k as i32, s, 0xf2f6fa) }
                botao(t, a, r_prox(w, h), "Voltar", true, true, c);
            }
            Passo::Disco => {
                titulo(t, a, "Onde voce deseja instalar o Ferrix?", c);
                t.degrade(a.x + 40, a.y + 84, u(w - 80), 24, 0x303a47, 0x252e3a);
                linha(t, a, 52, 88, "Nome", dim); linha(t, a, w - 300, 88, "Tamanho total", dim); linha(t, a, w - 140, 88, "Tipo", dim);
                let (ls, nl) = self.lista();
                for p in 0..nl {
                    let k = ls[p]; let r = r_disco(p, w); let (x, y, rw, rh) = (a.x + u(r.0), a.y + u(r.1), u(r.2), u(r.3)); let ok = self.mib[k] > 0;
                    if ok && k == self.disco { t.degrade(x, y, rw, rh, mistura(c.acc, 0x1c2530, 100), mistura(c.acc, 0x1c2530, 150)); let b = mistura(c.acc, 0xffffff, 110); t.rect(x, y, rw, 1, b); t.rect(x, y + rh - 1, rw, 1, b); t.rect(x, y, 1, rh, b); t.rect(x + rw - 1, y, 1, rh, b) }
                    let col = if ok { 0xffffff } else { 0x95a0ac };
                    let mut b = Buf::novo(); b.s("Disco ").n(p as i32 + 1); sombra(t, x + 12, y + 6, b.txt(), col);
                    let mut b = Buf::novo(); if ok { tam(&mut b, self.mib[k]) } else { b.s("---"); } sombra(t, a.x + u(w - 300), y + 6, b.txt(), col);
                    sombra(t, a.x + u(w - 140), y + 6, if ok { "Destino" } else { "Indisponivel" }, col);
                }
                if self.mib.iter().all(|&m| m <= 0) { linha(t, a, 40, h - 100, "Nenhum disco de destino encontrado (o disco de boot nunca e alvo).", 0xe0b050) }
                else { linha(t, a, 40, h - 100, "Aviso: todo o conteudo do disco escolhido sera apagado.", 0xe0b050) }
                botao(t, a, r_prox(w, h), "Avancar", self.mib[self.disco] > 0, true, c); botao(t, a, r_canc(w, h), "Cancelar", true, false, c);
            }
            Passo::Tipo => {
                titulo(t, a, "Que tipo de instalacao voce deseja?", c);
                for k in 0..2usize {
                    let r = r_tipo(k, w); let (x, y, rw, rh) = (a.x + u(r.0), a.y + u(r.1), u(r.2), u(r.3));
                    let sel = k == 1; let b = if sel { mistura(c.acc, 0xffffff, 140) } else { 0x3a434f };
                    t.degrade(x, y, rw, rh, if sel { mistura(c.acc, 0x1c2530, 120) } else { 0x222a35 }, if sel { mistura(c.acc, 0x1c2530, 170) } else { 0x1e2530 });
                    t.rect(x, y, rw, 1, b); t.rect(x, y + rh - 1, rw, 1, b); t.rect(x, y, 1, rh, b); t.rect(x + rw - 1, y, 1, rh, b);
                    if sel { t.rect(x + 1, y + 1, rw - 2, 1, b); t.rect(x + 1, y + rh - 2, rw - 2, 1, b); t.rect(x + 1, y + 1, 1, rh - 2, b); t.rect(x + rw - 2, y + 1, 1, rh - 2, b) }
                    let (tt, d1, d2) = if sel { ("Personalizada (avancada)", "Instala uma nova copia do Ferrix no disco escolhido.", "") } else { ("Atualizacao", "Mantem seus arquivos e programas. Ainda nao disponivel no Ferrix.", "") };
                    negrito(t, x + 16, y + 12, tt, if sel { c.claro } else { 0xb4bfca });
                    sombra(t, x + 16, y + 36, d1, if sel { 0xf2f6fa } else { 0x95a0ac }); let _ = d2;
                    if sel { let mut b = Buf::novo(); b.s("Destino: Disco ").n(self.num()).s(". Esta opcao apaga o disco e copia o sistema e o /home."); sombra(t, x + 16, y + 56, b.txt(), 0xe0b050) }
                }
                botao(t, a, r_prox(w, h), "Instalar", true, true, c); botao(t, a, r_canc(w, h), "Cancelar", true, false, c);
            }
            Passo::Copiando | Passo::Fim => {
                let fim = self.passo == Passo::Fim;
                titulo(t, a, if fim { "Instalacao concluida" } else { "Instalando o Ferrix..." }, c);
                if fim {
                    let mut b = Buf::novo(); b.s("O Ferrix foi instalado no Disco ").n(self.num()).s("."); linha(t, a, 52, 68, b.txt(), 0xf2f6fa);
                    linha(t, a, 52, 96, "Remova a midia live (pendrive/CD) e reinicie o computador", 0xf2f6fa); linha(t, a, 52, 116, "para iniciar o sistema instalado.", 0xf2f6fa);
                    botao(t, a, r_prox(w, h), "Reiniciar", true, true, c); botao(t, a, r_canc(w, h), "Depois", true, false, c);
                } else {
                    linha(t, a, 52, 68, "Esta e toda a informacao de que precisamos agora.", 0xf2f6fa); linha(t, a, 52, 88, "Nao desligue o computador durante a instalacao.", 0xf2f6fa);
                    let atual = if self.pct < 70 { 0 } else { 1 };
                    let it = ["Copiando arquivos do sistema", "Criando e copiando a particao /home", "Gravando o setor de boot e concluindo"];
                    for k in 0..3usize {
                        let col = if k == atual { 0xffffff } else if k < atual { dim } else { 0x95a0ac };
                        let mut b = Buf::novo(); b.s(it[k]); if k == atual { b.s(" (").n(self.pct).s("%) ."); }
                        if k == atual { negrito(t, a.x + 72, a.y + u(136 + 26 * k as i32), b.txt(), col) } else { sombra(t, a.x + 72, a.y + u(136 + 26 * k as i32), b.txt(), col) }
                    }
                    botao(t, a, r_canc(w, h), "Cancelar", false, false, c);
                }
                let (bx, by, bw) = (a.x + 52, a.y + u(h - 100), u(w - 104)); let bd = mistura(c.acc, 0xffffff, 100);
                t.rect(bx, by, bw, 18, 0x161c24); t.rect(bx, by, bw, 1, bd); t.rect(bx, by + 17, bw, 1, bd); t.rect(bx, by, 1, 18, bd); t.rect(bx + bw - 1, by, 1, 18, bd);
                let p = if fim { 100 } else { self.pct.clamp(0, 100) }; let fw = (bw - 4) * u(p) / 100;
                if fw > 0 { t.degrade(bx + 2, by + 2, fw, 14, mistura(c.acc, 0xffffff, 130), mistura(c.acc, 0x10151c, 90)); t.degrade_alfa(bx + 2, by + 2, fw, 7, 0xffffff, 0xffffff, 40) }
            }
            Passo::Erro => {
                titulo(t, a, "Nao foi possivel instalar o Ferrix", c);
                let m = match self.erro { -1 => "O instalador so funciona na sessao live (sistema ja instalado).", -5 => "Erro de leitura/escrita no disco. Verifique o disco de destino.", -19 => "Particao HOME do disco de boot nao encontrada.", -22 => "Disco de destino invalido.", _ => "Erro inesperado do instalador." };
                linha(t, a, 52, 68, m, 0xf2f6fa); let mut b = Buf::novo(); b.s("Codigo: ").n(-self.erro); linha(t, a, 52, 96, b.txt(), dim);
                botao(t, a, r_prox(w, h), "Fechar", true, true, c);
            }
        }
    }
    fn tecla(&mut self, cd: u16, _shift: bool, _ctrl: bool) -> Efeito {
        match cd { 28 | 96 => self.avancar(), 1 => self.voltar(), 103 => self.escolher(true), 108 => self.escolher(false), _ => Efeito::Nada }
    }
    fn clique(&mut self, x: i32, y: i32, w: i32, h: i32) -> Efeito {
        if matches!(self.passo, Passo::Saber | Passo::Disco | Passo::Tipo) && dentro(r_volta(), x, y) { return self.voltar() }
        match self.passo {
            Passo::Inicio => { if dentro(r_inst(w, h), x, y) { return self.avancar() } if dentro(r_saber(h), x, y) { self.passo = Passo::Saber; return Efeito::Mudou } }
            Passo::Saber | Passo::Erro | Passo::Fim => { if dentro(r_prox(w, h), x, y) { return self.avancar() } if self.passo == Passo::Fim && dentro(r_canc(w, h), x, y) { return Efeito::Sair } }
            Passo::Disco => {
                let (ls, nl) = self.lista(); for p in 0..nl { let k = ls[p]; if dentro(r_disco(p, w), x, y) { self.disco = k; return Efeito::Mudou } }
                if dentro(r_prox(w, h), x, y) { return self.avancar() } if dentro(r_canc(w, h), x, y) { return Efeito::Sair }
            }
            Passo::Tipo => { if dentro(r_prox(w, h), x, y) { return self.avancar() } if dentro(r_canc(w, h), x, y) { return Efeito::Sair } }
            Passo::Copiando => {}
        }
        Efeito::Nada
    }
    /// chamado a cada volta do laco do rdesk: copia um bloco por chamada (o kernel faz 256 KiB por vez)
    fn tick(&mut self) -> Efeito {
        if self.passo != Passo::Copiando { return Efeito::Nada }
        let r = sys::instalador(1, self.disco as u32, self.bloco); self.bloco += 1;
        if r < 0 { self.erro = r; self.passo = Passo::Erro; return Efeito::Mudou }
        let mudou = r != self.pct; self.pct = r;
        if r >= 100 { self.passo = Passo::Fim; return Efeito::Mudou }
        if mudou { Efeito::Mudou } else { Efeito::Nada }
    }
}
