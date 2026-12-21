//! /usr/bin/j2me: roda um MIDlet (.jar) em tela cheia (Ferrix i686, sem libc). Uso: `j2me [-w] [-t LARGxALT] JOGO.jar [indice]` (-w = dentro da janela do rdesk) (padrao 240x320, indice 0).
//! Video: /dev/fb0 (32 bpp, tela cheia em 16:9, centralizado); teclado: /dev/input/event0 (setas, Enter/Espaco = fire, 0-9, F1/F2 = softkeys, Esc sai).
//! Toda a logica fica em `j2me::host` (testada no PC); aqui so ha syscalls. RMS em `JOGO.jar.N.rms`. Build: `make pkg-j2me`.
#![no_std]
#![no_main]
extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use core::alloc::{GlobalAlloc, Layout};
use j2me::host::{self, Sis};

#[cfg(target_arch = "x86")]
core::arch::global_asm!(".globl _start", "_start:", "mov eax, esp", "push eax", "call fe_main");
// int 0x80 com 6 argumentos (cdecl). Em global_asm porque o LLVM reserva esi/ebx no i686.
#[cfg(target_arch = "x86")]
core::arch::global_asm!(".globl fe_sc", "fe_sc:", "push ebx", "push esi", "push edi", "push ebp",
    "mov eax, [esp+20]", "mov ebx, [esp+24]", "mov ecx, [esp+28]", "mov edx, [esp+32]", "mov esi, [esp+36]", "mov edi, [esp+40]", "mov ebp, [esp+44]",
    "int 0x80", "pop ebp", "pop edi", "pop esi", "pop ebx", "ret");
#[cfg(target_arch = "x86")]
extern "C" { fn fe_sc(n: i32, a: u32, b: u32, c: u32, d: u32, e: u32, f: u32) -> i32; }
#[cfg(not(target_arch = "x86"))]
unsafe fn fe_sc(_: i32, _: u32, _: u32, _: u32, _: u32, _: u32, _: u32) -> i32 { -38 } // so para `cargo check` no PC
unsafe fn sc(n: i32, a: u32, b: u32, c: u32) -> i32 { fe_sc(n, a, b, c, 0, 0, 0) }

fn say(s: &str) { unsafe { sc(4, 1, s.as_ptr() as u32, s.len() as u32); } }
fn quit(code: u32) -> ! { unsafe { sc(1, code, 0, 0); } loop {} }
fn die(s: &str) -> ! { say(s); quit(1) }

/// Alocador com listas livres por classe de tamanho (potencias de 2) sobre brk: a VM e o host alocam e liberam sem parar.
struct Heap;
static mut CUR: usize = 0;
static mut END: usize = 0;
static mut LIVRES: [usize; 40] = [0; 40];
fn classe(l: &Layout) -> usize { l.size().max(l.align()).max(16).next_power_of_two().trailing_zeros() as usize }
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let c = classe(&l);
        if LIVRES[c] != 0 { let p = LIVRES[c]; LIVRES[c] = *(p as *const usize); return p as *mut u8 }
        if CUR == 0 { CUR = sc(45, 0, 0, 0) as usize; END = CUR; }
        let a = l.align().max(16); let p = (CUR + a - 1) & !(a - 1); let e = p + (1usize << c);
        if e > END {
            let ne = (e + 0xFFFF) & !0xFFFF;
            if sc(45, ne as u32, 0, 0) as usize != ne { return core::ptr::null_mut() }
            END = ne;
        }
        CUR = e; p as *mut u8
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { let c = classe(&l); *(p as *mut usize) = LIVRES[c]; LIVRES[c] = p as usize }
}
#[global_allocator]
static A: Heap = Heap;
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { die("j2me: erro interno (panic)\n") }

fn cstr(p: &str) -> Vec<u8> { let mut v = Vec::with_capacity(p.len() + 1); v.extend_from_slice(p.as_bytes()); v.push(0); v }

/// `win`: modo janela (`-w`): o quadro vai para /tmp/j2me.fb ([u32 contador][pixels]) e as teclas vem de /tmp/j2me.keys (256 bytes, 1 = pressionada; byte 0 != 0 = sair).
static mut CURBUF: Vec<u32> = Vec::new();
static mut NATIVO: bool = false; // -n: nao troca o modo de video
static mut FULL: bool = false; // -f: estica o jogo na tela toda (antigo padrao; no 2133 grava ~3,7 MB/quadro na VRAM e derruba o FPS)
const BUDGET_INT: usize = 400_000; // padrao: escala inteira (2x, 3x...) com no maximo ~1,6 MB/quadro na VRAM; LBC 320x240 -> 640x480
static mut UM: bool = false; // -1: quadro 1:1 (menos escrita na VRAM, com bordas); padrao: preenche a tela
const BUDGET_PX: usize = 181_760; // 568x320 (1:1, sem escala): menos escrita na VRAM lenta do 2133
struct Fb { ptr: *mut u8, sw: usize, sh: usize, pitch: usize, ev: i32, buf: [u8; 256], win: bool, out: i32, inp: i32, prev: [u8; 256], cont: u32, tam: (i32, i32), sp: (usize, usize), xmap: Vec<u32>, xkey: (usize, usize), linha: Vec<u32>, ant: Vec<u32>, me: i32, mx: i32, my: i32, bt: bool, pm: (i32, i32), dest: (usize, usize, usize, usize), cdim: (usize, usize) }
// Som: PCM s16 estereo 48 kHz em /dev/dsp (nao bloqueia; abre sob demanda, tenta de novo se estiver ocupado).
static mut AUD_FD: i32 = -1; static mut AUD_TRY: u32 = 0; static mut AUD_PEND: Vec<i16> = Vec::new(); static mut AUD_TOT: u32 = 0; static mut AUD_ULT: i32 = 0; static mut AUD_N: u32 = 0;
unsafe fn som_dbg(path: &[u8], v: [i32; 5]) {
    let mut s = [0u8; 96]; let mut n = 0usize;
    for x in v { let mut x = x as i64; if x < 0 { s[n] = b'-'; n += 1; x = -x } let mut d = [0u8; 12]; let mut k = 0; loop { d[k] = b'0' + (x % 10) as u8; k += 1; x /= 10; if x == 0 { break } } while k > 0 { k -= 1; s[n] = d[k]; n += 1 } s[n] = b' '; n += 1 }
    s[n] = b'\n'; n += 1;
    let fd = sc(5, path.as_ptr() as u32, 0x241, 0o644); if fd < 0 { return }
    sc(4, fd as u32, s.as_ptr() as u32, n as u32); sc(6, fd as u32, 0, 0);
}

unsafe fn audio_enviar(pcm: &[i16]) {
    let pend = &mut *core::ptr::addr_of_mut!(AUD_PEND);
    AUD_TOT = AUD_TOT.wrapping_add(pcm.len() as u32); AUD_N += 1;
    if AUD_N % 30 == 1 { som_dbg(b"/tmp/som-j2me.dbg\0", [AUD_FD, AUD_TRY as i32, AUD_ULT, (AUD_TOT / 2) as i32, pend.len() as i32]) }
    pend.extend_from_slice(pcm);
    if AUD_FD < 0 { AUD_TRY += 1; if AUD_TRY % 30 == 1 { AUD_FD = sc(5, b"/dev/dsp\0".as_ptr() as u32, 1, 0) } if AUD_FD < 0 { pend.clear(); return } }
    if pend.len() > 24_000 { let k = pend.len() - 12_000; pend.drain(..k); } // atrasou: descarta o mais velho
    if pend.is_empty() { return }
    let n = sc(4, AUD_FD as u32, pend.as_ptr() as u32, (pend.len() * 2) as u32);
    AUD_ULT = n;
    if n > 0 { let k = (n as usize / 2) & !1; pend.drain(..k); }
}
impl Sis for Fb {
    fn audio(&mut self, pcm: &[i16]) { unsafe { audio_enviar(pcm) } }
    fn ler(&mut self, caminho: &str) -> Option<Vec<u8>> { unsafe {
        let p = cstr(caminho); let fd = sc(5, p.as_ptr() as u32, 0, 0); if fd < 0 { return None }
        let size = sc(19, fd as u32, 0, 2); sc(19, fd as u32, 0, 0);
        if size < 0 || size > 64 << 20 { sc(6, fd as u32, 0, 0); return None }
        let mut v: Vec<u8> = Vec::with_capacity(size as usize + 1);
        loop {
            let n = sc(3, fd as u32, v.as_mut_ptr().add(v.len()) as u32, (v.capacity() - v.len()) as u32);
            if n <= 0 { break }
            v.set_len(v.len() + n as usize); if v.len() == v.capacity() { v.reserve(4096) }
        }
        sc(6, fd as u32, 0, 0); Some(v)
    } }
    fn gravar(&mut self, caminho: &str, d: &[u8]) -> bool { unsafe {
        let p = cstr(caminho); let fd = sc(5, p.as_ptr() as u32, 0x241, 0o644); if fd < 0 { return false }
        let mut o = 0; while o < d.len() { let n = sc(4, fd as u32, d.as_ptr().add(o) as u32, (d.len() - o) as u32); if n <= 0 { sc(6, fd as u32, 0, 0); return false } o += n as usize }
        sc(6, fd as u32, 0, 0); sc(36, 0, 0, 0); true // 36 = grava a particao HOME
    } }
    fn agora(&mut self) -> i64 { let mut t = [0u32; 2]; unsafe { sc(265, 0, t.as_mut_ptr() as u32, 0); } t[0] as i64 * 1000 + (t[1] / 1_000_000) as i64 }
    // igual ao GBA (patch 01): o sleep do kernel tem tick de 10 ms; so dorme se faltar >= 12 ms, o resto e espera com sched_yield (158) ate o instante exato
    fn dormir(&mut self, ms: u32) {
        let us = || { let mut t = [0u32; 2]; unsafe { sc(265, 0, t.as_mut_ptr() as u32, 0); } (t[0] as i64) * 1_000_000 + (t[1] / 1000) as i64 };
        let fim = us() + ms.min(50) as i64 * 1000;
        if ms >= 12 { let d = [0u32; 2]; unsafe { sc(168, d.as_ptr() as u32, 0, ms - 2); } }
        while fim - us() > 0 { unsafe { sc(158, 0, 0, 0); } }
    }
    fn teclas(&mut self, saida: &mut Vec<(u16, u8)>) {
        if self.win {
            let mut t = [0u8; 256]; unsafe { sc(19, self.inp as u32, 0, 0); }
            if unsafe { sc(3, self.inp as u32, t.as_mut_ptr() as u32, 256) } < 256 { return } // arquivo sendo regravado: mantem o estado
            if t[0] != 0 { quit(0) }
            for c in 1..256 { if t[c] != self.prev[c] { saida.push((c as u16, t[c])) } }
            self.prev = t; return
        }
        if self.ev < 0 { return }
        loop {
            let n = unsafe { sc(3, self.ev as u32, self.buf.as_mut_ptr() as u32, 256) };
            if n < 16 { break }
            let mut o = 0;
            while o + 16 <= n as usize {
                let b = &self.buf; let (ty, code, val) = (u16::from_le_bytes([b[o + 8], b[o + 9]]), u16::from_le_bytes([b[o + 10], b[o + 11]]), i32::from_le_bytes([b[o + 12], b[o + 13], b[o + 14], b[o + 15]]));
                if ty == 1 && (0..=2).contains(&val) { saida.push((code, val as u8)) }
                o += 16;
            }
        }
    }
    fn ponteiro(&mut self, saida: &mut Vec<(u8, i32, i32)>) {
        if self.win || self.me < 0 { return }
        let (sw, sh) = (self.sw as i32, self.sh as i32); let mut b = [0u8; 256];
        loop {
            let n = unsafe { sc(3, self.me as u32, b.as_mut_ptr() as u32, 256) }; if n < 16 { break }
            let mut o = 0;
            while o + 16 <= n as usize {
                let (ty, cd, v) = (u16::from_le_bytes([b[o + 8], b[o + 9]]), u16::from_le_bytes([b[o + 10], b[o + 11]]), i32::from_le_bytes([b[o + 12], b[o + 13], b[o + 14], b[o + 15]]));
                o += 16;
                // posicao na tela -> pixel do canvas (area onde o jogo foi desenhado)
                let (ox, oy, dw, dh) = self.dest; let (cw, ch) = self.cdim;
                let (cx, cy) = ((((self.mx - ox as i32) * cw as i32) / dw.max(1) as i32).clamp(0, cw as i32 - 1), (((self.my - oy as i32) * ch as i32) / dh.max(1) as i32).clamp(0, ch as i32 - 1));
                match (ty, cd) {
                    (2, 0) => self.mx = (self.mx + v).clamp(0, sw - 1), (2, 1) => self.my = (self.my + v).clamp(0, sh - 1),
                    (3, 0) => self.mx = (v as i64 * (sw as i64 - 1) / 65535).clamp(0, sw as i64 - 1) as i32, (3, 1) => self.my = (v as i64 * (sh as i64 - 1) / 65535).clamp(0, sh as i64 - 1) as i32,
                    (1, 0x110) => if v == 1 && !self.bt { self.bt = true; saida.push((0, cx, cy)); self.pm = (cx, cy) } else if v == 0 && self.bt { self.bt = false; saida.push((1, cx, cy)) },
                    (0, 0) => if self.bt && self.pm != (cx, cy) { self.pm = (cx, cy); saida.push((2, cx, cy)) },
                    _ => {}
                }
            }
        }
    }
    fn mostrar(&mut self, px: &[u32], w: i32, h: i32) {
        if self.win {
            self.cont = self.cont.wrapping_add(1);
            // arquivo: [u32 contador][u32 w][u32 h][w*h pixels]; contador por ultimo
            let hd = [w as u32, h as u32];
            let z = 0u32; unsafe { sc(19, self.out as u32, 0, 0); sc(4, self.out as u32, &z as *const u32 as u32, 4); /* contador 0 = gravando */ sc(19, self.out as u32, 4, 0); sc(4, self.out as u32, hd.as_ptr() as u32, 8); sc(4, self.out as u32, px.as_ptr() as u32, (w * h * 4) as u32); sc(19, self.out as u32, 0, 0); sc(4, self.out as u32, &self.cont as *const u32 as u32, 4); }
            return
        }
        // tela cheia sempre em 16:9 (vizinho mais proximo)
        let (w, h) = (w as usize, h as usize); if w == 0 || h == 0 { return }
        // cursor do mouse: seta desenhada em cima de uma copia do quadro (o jogo e escalado, entao o tamanho acompanha a escala)
        let px: &[u32] = if self.me >= 0 && px.len() >= w * h {
            let cb = unsafe { &mut *core::ptr::addr_of_mut!(CURBUF) }; cb.clear(); cb.extend_from_slice(&px[..w * h]);
            let (ox, oy, dw, dh) = self.dest; let (dw, dh) = (dw.max(1) as i32, dh.max(1) as i32);
            let (cx, cy) = ((self.mx - ox as i32) * w as i32 / dw, (self.my - oy as i32) * h as i32 / dh);
            let k = (w as i32 * 3 / dw).max(1); // 1 pixel de tela = k pixels do canvas (ao menos 1)
            const SETA: [&str; 12] = ["X", "XX", "XWX", "XWWX", "XWWWX", "XWWWWX", "XWWWWWX", "XWWWXXXX", "XWXWX", "XX XWX", "X  XWX", "    XX"];
            for (j, l) in SETA.iter().enumerate() { for (i, c) in l.bytes().enumerate() {
                let col = match c { b'X' => 0x000000, b'W' => 0xFFFFFF, _ => continue };
                for dy in 0..k { for dx in 0..k { let (x, y) = (cx + i as i32 * k + dx, cy + j as i32 * k + dy); if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h { cb[y as usize * w + x as usize] = col } } }
            } }
            &cb[..]
        } else { px };
        // area 16:9 (maior possivel na tela); o jogo e esticado para preencher toda ela
        let (dw, dh) = if self.sw * h <= self.sh * w { (self.sw, (self.sw * h / w).max(1)) } else { ((self.sh * w / h).max(1), self.sh) }; // maior area com a proporcao do canvas (568x320 ~ 16:9; 320x240 = 4:3)
        // limite de pixels escritos na memoria de video por quadro (no 2133 a VRAM e lenta: 1280x720 = 3,7 MB/quadro nao chega a 60 fps); acima disso reduz mantendo a proporcao, centralizado
        let (dw, dh) = if unsafe { UM } { (dw, dh) } else if unsafe { FULL } { (self.sw, self.sh) } else { let mut k = (self.sw / w).min(self.sh / h).max(1); while k > 1 && w * k * h * k > BUDGET_INT { k -= 1 } if k > 1 { (w * k, h * k) } else if (self.sw * h).abs_diff(self.sh * w) * 4 < self.sh * w { (self.sw, self.sh) } else { (dw, dh) } }; // k=1 (ex.: Bounce Tales 568x320): enche a tela, sem tarjas (estica se a proporcao for parecida) // padrao: preenche a tela toda (sem tarjas, leve esticada se a tela nao for 16:9)
        let (mut dw, mut dh) = (dw, dh); if unsafe { UM } && dw * dh > BUDGET_PX { let mut k = 1000usize; while k > 100 && (dw * k / 1000) * (dh * k / 1000) > BUDGET_PX { k -= 10 } dw = (dw * k / 1000).max(1); dh = (dh * k / 1000).max(1) }
        if unsafe { UM } && w * h <= BUDGET_PX && dw * dh > w * h * 7 / 10 && w <= self.sw && h <= self.sh { dw = w; dh = h } // sem escala (copia direta)
        let (ox, oy) = ((self.sw - dw) / 2, (self.sh - dh) / 2); self.dest = (ox, oy, dw, dh); self.cdim = (w, h);
        // tabela de colunas e linha de trabalho ficam em cache (so refaz se a largura de origem/destino mudar)
        let novo = self.xkey != (dw, w);
        if novo { self.xmap.clear(); self.xmap.extend((0..dw).map(|x| (x * w / dw) as u32)); self.linha.clear(); self.linha.resize(dw, 0); self.xkey = (dw, w) }
        // quadro anterior (origem): so reescreve na tela as linhas que mudaram (escrever na memoria de video e o custo maior)
        let forcar = novo || self.ant.len() != w * h;
        if forcar { self.ant.clear(); self.ant.resize(w * h, 0) }
        let (mut ult, mut mud) = (usize::MAX, true);
        for dy in 0..dh {
            let y = dy * h / dh;
            if y != ult {
                let src = &px[y * w..y * w + w];
                let old = &self.ant[y * w..y * w + w];
                // um passe em u32 (o memcmp do compiler_builtins compara byte a byte: ~700 KB por quadro): acha o 1o e o ultimo pixel diferente
                let d0 = if forcar { Some(0) } else { src.iter().zip(old).position(|(a, b)| a != b) };
                mud = d0.is_some();
                if let (true, Some(i0)) = (mud && !forcar, d0) { let i1 = w - src.iter().rev().zip(old.iter().rev()).position(|(a, b)| a != b).unwrap_or(0); self.sp = (i0, i1) }
                if mud {
                    if dw == w { self.linha.copy_from_slice(src) } else { for (d, &m) in self.linha.iter_mut().zip(self.xmap.iter()) { *d = unsafe { *src.get_unchecked(m as usize) } } }
                    self.ant[y * w..y * w + w].copy_from_slice(src);
                }
                ult = y
            }
            if mud { unsafe {
                // 1:1: escreve so o trecho que mudou na linha (a linha anterior ja foi atualizada em `ant`, entao usa o span guardado)
                let (i0, i1) = if dw == w && !forcar { (self.sp.0, self.sp.1) } else { (0, dw) };
                if i1 > i0 { core::ptr::copy_nonoverlapping(self.linha.as_ptr().add(i0), self.ptr.add((oy + dy) * self.pitch + (ox + i0) * 4) as *mut u32, i1 - i0) }
            } }
        }
    }
    fn tamanho(&mut self) -> Option<(i32, i32)> {
        if !self.win { return None }
        // o rdesk grava /tmp/j2me.size = [u32 w][u32 h] (240x320 normal; 16:9 com a janela grande)
        let fd = unsafe { sc(5, b"/tmp/j2me.size\0".as_ptr() as u32, 0, 0) }; if fd < 0 { return None }
        let mut b = [0u32; 2]; let n = unsafe { sc(3, fd as u32, b.as_mut_ptr() as u32, 8) }; unsafe { sc(6, fd as u32, 0, 0); }
        if n < 8 { return None }
        let (w, h) = (b[0] as i32, b[1] as i32);
        if !(16..=640).contains(&w) || !(16..=360).contains(&h) || (w, h) == self.tam { return None }
        self.tam = (w, h); Some((w, h))
    }
    fn log(&mut self, msg: &str) { say(msg) }
    fn fps(&mut self, emu: u32, tela: u32) { // /tmp/j2me.fps: "emu=N render=M" (meta: emu=60)
        let mut b = [0u8; 120]; let mut n = 0;
        let (fw_, fh_, dw_, dh_) = (self.sw as u32, self.sh as u32, self.dest.2 as u32, self.dest.3 as u32);
        for (k, v) in [(&b"emu="[..], emu), (&b" render="[..], tela), (&b" fb="[..], fw_), (&b"x"[..], fh_), (&b" jogo="[..], dw_), (&b"x"[..], dh_)] {
            b[n..n + k.len()].copy_from_slice(k); n += k.len();
            let mut d = [0u8; 10]; let mut i = 10; let mut x = v; loop { i -= 1; d[i] = b'0' + (x % 10) as u8; x /= 10; if x == 0 { break } }
            b[n..n + 10 - i].copy_from_slice(&d[i..]); n += 10 - i;
        }
        b[n] = b'\n'; n += 1;
        unsafe { let fd = sc(5, b"/tmp/j2me.fps\0".as_ptr() as u32, 0x241, 0o644); if fd >= 0 { sc(4, fd as u32, b.as_ptr() as u32, n as u32); sc(6, fd as u32, 0, 0); } }
    }
}

fn num(s: &str) -> Option<usize> { let mut n = 0usize; if s.is_empty() { return None } for c in s.bytes() { if !c.is_ascii_digit() { return None } n = n * 10 + (c - b'0') as usize } Some(n) }
unsafe fn arg(sp: *const u32, i: usize) -> String {
    let p = *sp.add(1 + i) as *const u8; let mut n = 0; while *p.add(n) != 0 { n += 1 }
    String::from_utf8_lossy(core::slice::from_raw_parts(p, n)).into_owned()
}

#[no_mangle]
unsafe extern "C" fn fe_main(sp: *const u32) -> ! {
    let argc = *sp as usize; let (mut w, mut h, mut i) = (240i32, 320i32, 1usize);
    let win = argc >= 3 && arg(sp, i) == "-w"; if win { i += 1 }
    while argc >= i + 2 && (arg(sp, i) == "-1" || arg(sp, i) == "-n" || arg(sp, i) == "-f") { if arg(sp, i) == "-1" { UM = true } else if arg(sp, i) == "-f" { FULL = true } else { NATIVO = true } i += 1 }
    if !win { w = 568; h = 320 } // tela cheia: canvas 16:9 de verdade (-t sobrescreve)
    if argc >= i + 2 && arg(sp, i) == "-t" {
        let t = arg(sp, i + 1); let mut it = t.split('x');
        match (it.next().and_then(num), it.next().and_then(num)) { (Some(a), Some(b)) if (16..=2048).contains(&a) && (16..=2048).contains(&b) => { w = a as i32; h = b as i32 } _ => die("j2me: use -t LARGxALT (ex.: -t 176x208)\n") }
        i += 2;
    }
    if i >= argc { say("uso: j2me [-t LARGxALT] JOGO.jar [indice]\n"); quit(2) }
    let jar = arg(sp, i); let indice = if i + 1 < argc { num(&arg(sp, i + 1)).unwrap_or(0) } else { 0 };
    if win { // modo janela: mensagens vao para /tmp/j2me.log (o rdesk mostra se o jogo terminar)
        let lg = sc(5, b"/tmp/j2me.log\0".as_ptr() as u32, 0x241, 0o644); if lg >= 0 { sc(63, lg as u32, 1, 0); sc(63, lg as u32, 2, 0); } say("j2me -w: iniciou\n");
        // o rdesk cria /tmp/j2me.fb e /tmp/j2me.keys antes de iniciar
        let (out, inp) = (sc(5, b"/tmp/j2me.fb\0".as_ptr() as u32, 1, 0), sc(5, b"/tmp/j2me.keys\0".as_ptr() as u32, 0, 0));
        if out < 0 || inp < 0 { die("j2me: sem os arquivos da janela\n") }
        let mut fb = Fb { ptr: core::ptr::null_mut(), sw: 0, sh: 0, pitch: 0, ev: -1, buf: [0; 256], win: true, out, inp, prev: [0; 256], cont: 0, tam: (0, 0), sp: (0, 0), xmap: Vec::new(), xkey: (0, 0), linha: Vec::new(), ant: Vec::new(), me: -1, mx: 0, my: 0, bt: false, pm: (-1, -1), dest: (0, 0, 1, 1), cdim: (1, 1) };
        quit(host::executar(&mut fb, &jar, indice, w, h) as u32)
    }
    let fd = sc(5, b"/dev/fb0\0".as_ptr() as u32, 2, 0); if fd < 0 { die("j2me: sem /dev/fb0\n") }
    // a VRAM do 2133 aceita so ~65 MB/s de escrita: 1280x720x4 = 3,7 MB/quadro = ~17 fps. Troca para o menor modo >= canvas (o painel estica) e restaura ao sair.
    let mut orig = (0u32, 0u32);
    if !NATIVO && !win {
        let mut v0 = [0u32; 40];
        if sc(54, fd as u32, 0x4600, v0.as_mut_ptr() as u32) >= 0 && v0[0] * v0[1] > 320_000 {
            let mut lm = [(0u32, 0u32); 8]; sc(54, fd as u32, 0x46F2, lm.as_mut_ptr() as u32);
            let mut best = (0u32, 0u32);
            for &(mw, mh) in lm.iter() { if mw >= w as u32 && mh >= h as u32 && mw * mh < v0[0] * v0[1] && (best.0 == 0 || mw * mh < best.0 * best.1) { best = (mw, mh) } }
            if best.0 != 0 && sc(54, fd as u32, 0x46F1, best.0 | (best.1 << 16)) >= 0 { orig = (v0[0], v0[1]) }
        }
    }
    let (mut v, mut f) = ([0u32; 40], [0u32; 17]);
    if sc(54, fd as u32, 0x4600, v.as_mut_ptr() as u32) < 0 || sc(54, fd as u32, 0x4602, f.as_mut_ptr() as u32) < 0 { die("j2me: ioctl do fb falhou\n") }
    let (sw, sh, pitch) = (v[0] as usize, v[1] as usize, f[11] as usize);
    if v[6] != 32 { die("j2me: precisa de fb 32 bpp\n") }
    let m = fe_sc(192, 0, (pitch * sh) as u32, 3, 1, fd as u32, 0); if m < 0 && m > -4096 { die("j2me: mmap do fb falhou\n") }
    core::ptr::write_bytes(m as usize as *mut u8, 0, pitch * sh);
    let ev = sc(5, b"/dev/input/event0\0".as_ptr() as u32, 0x800, 0); // O_NONBLOCK
    let me = sc(5, b"/dev/input/event1\0".as_ptr() as u32, 0x800, 0); // mouse/touchpad (absoluto no QEMU, relativo no 2133)
    let mut fb = Fb { ptr: m as usize as *mut u8, sw, sh, pitch, ev, buf: [0; 256], win: false, out: -1, inp: -1, prev: [0; 256], cont: 0, tam: (0, 0), sp: (0, 0), xmap: Vec::new(), xkey: (0, 0), linha: Vec::new(), ant: Vec::new(), me, mx: (sw / 2) as i32, my: (sh / 2) as i32, bt: false, pm: (-1, -1), dest: (0, 0, 1, 1), cdim: (1, 1) };
    let c = host::executar(&mut fb, &jar, indice, w, h);
    core::ptr::write_bytes(fb.ptr, 0, pitch * sh); if orig.0 != 0 { sc(54, fd as u32, 0x46F1, orig.0 | (orig.1 << 16)); } sc(6, fd as u32, 0, 0);
    quit(c as u32)
}
