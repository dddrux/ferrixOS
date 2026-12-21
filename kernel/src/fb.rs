//! Framebuffer linear via VBE 2.0 (BIOS, pelo thunk de `bios`). O console de texto 80x25 continua igual: `vga.rs` entrega cada celula
//! (CP437 + atributo VGA) para ca e o glifo 8x16 e desenhado no framebuffer, centralizado e com escala inteira.
//! A fonte vem da propria placa: antes de trocar o modo, le-se o plano 2 da VGA (256 glifos x 32 bytes).
//! So aceita modos 32 bpp BGRX com LFB acima de 0xC0000000 (la o kernel mapeia MMIO sob demanda, ver paging::kernel_fault).
use crate::{arch::{inb, outb}, bios::{self, Regs, LOW_BUF}, kprintln};
use alloc::{format, string::String, vec, vec::Vec};
use core::ptr::{read_volatile, write_volatile};
pub use kcore::fbdev::Mode;

const W0: usize = 80; const H0: usize = 25; const GW: usize = 8; const GH: usize = 16;
const PAL: [u32; 16] = [0x000000, 0x0000AA, 0x00AA00, 0x00AAAA, 0xAA0000, 0xAA00AA, 0xAA5500, 0xAAAAAA,
                        0x555555, 0x5555FF, 0x55FF55, 0x55FFFF, 0xFF5555, 0xFF55FF, 0xFFFF55, 0xFFFFFF];
const WANT: [(u32, u32); 9] = [(1280, 768), (1280, 800), (1024, 768), (1024, 600), (800, 600), (640, 480), (1280, 720), (400, 300), (320, 240)];   // 1280x720: so o QEMU a prefere (ver find_mode)

struct St { on: bool, m: Mode, scale: usize, ox: usize, oy: usize, w: usize, h: usize, cur: (usize, usize), cur_on: bool, cells: Vec<u16>, wallpaper: Vec<u32>, font: [u8; 256 * GH] }
static mut ST: St = St { on: false, m: Mode { w: 0, h: 0, bpp: 0, pitch: 0, base: 0 }, scale: 1, ox: 0, oy: 0, w: W0, h: H0, cur: (0, 0), cur_on: true, cells: Vec::new(), wallpaper: Vec::new(), font: [0; 256 * GH] };
fn st() -> &'static mut St { unsafe { &mut *core::ptr::addr_of_mut!(ST) } }

pub fn active() -> bool { st().on }
/// Colunas x linhas do console (a tela inteira em celulas de 8x16, com escala inteira se a tela for grande).
pub fn dims() -> (usize, usize) { (st().w, st().h) }
/// Fonte 8x16 da VGA (256 glifos x 16 bytes), para quem desenha texto no framebuffer (ioctl de /dev/fb0).
pub fn font() -> &'static [u8] { &st().font[..] }
pub fn mode() -> Option<Mode> { if st().on { Some(st().m) } else { None } }

/// Instala um wallpaper RGB; a imagem fica centralizada sem distorcao e e mantida como fundo do console.
pub fn set_wallpaper(w: usize, h: usize, pixels: &[u32]) -> Result<(), &'static str> {
    let s = st(); if !s.on { return Err("framebuffer desativado") }
    if w == 0 || h == 0 || w.checked_mul(h) != Some(pixels.len()) || w > 1280 || h > 720 { return Err("imagem invalida") }
    let sw=s.m.w as usize; let sh=s.m.h as usize; let count=sw.checked_mul(sh).filter(|&n| n <= 1280*800).ok_or("modo de video invalido")?;
    let mut bg=Vec::new(); bg.try_reserve_exact(count).map_err(|_| "memoria insuficiente")?; bg.resize(count, 0);
    let (dw,dh)=crate::image::fit(w,h,sw,sh);
    let img=crate::image::downscale(w,h,dw,dh,|x,y| pixels.get(y*w+x).copied())?;
    let (ox,oy)=((sw-dw)/2,(sh-dh)/2);
    for y in 0..dh { bg[(oy+y)*sw+ox..(oy+y)*sw+ox+dw].copy_from_slice(&img[y*dw..(y+1)*dw]) }
    s.wallpaper=bg; redraw(); Ok(())
}
pub fn clear_wallpaper() { st().wallpaper.clear(); redraw(); }
use core::sync::atomic::{AtomicU8, AtomicU32, Ordering::Relaxed};
static VSYNC: AtomicU8 = AtomicU8::new(0); // 0 nao testado, 1 ok, 2 sem resposta
static WC: AtomicU8 = AtomicU8::new(0);    // 0 nao testado, 1 ligado, 2 CPU sem PAT
/// Framebuffer em write-combining: troca a entrada 1 do PAT (WT, que o kernel nao usa) por WC. So vale para o mapeamento do fb.
pub fn wc_for(phys: u32) -> bool {
    let Some(m) = mode() else { return false };
    if phys < m.base || phys - m.base >= vsize() { return false }
    if WC.load(Relaxed) == 0 {
        let pat = unsafe { core::arch::x86::__cpuid(1) }.edx & (1 << 16) != 0;
        if pat { unsafe {
            let (lo, hi): (u32, u32);
            core::arch::asm!("rdmsr", in("ecx") 0x277u32, out("eax") lo, out("edx") hi);
            core::arch::asm!("wbinvd", "wrmsr", "wbinvd", in("ecx") 0x277u32, in("eax") (lo & !0xFF00) | 0x0100, in("edx") hi);
        }}
        WC.store(if pat { 1 } else { 2 }, Relaxed);
    }
    WC.load(Relaxed) == 1
}
/// Espera o inicio do retraco vertical (VGA input status 1, porta 0x3DA, bit 3). Se a placa nao responde, desiste e nao tenta mais.
/// Antes cedia a CPU a cada 32 leituras: se outra tarefa ficava com a CPU por 10 ms a borda passava e o blit comecava no meio do quadro (tearing).
/// Agora o periodo do quadro e medido com o TSC (`pit::micros`): dorme ate ~2,5 ms antes da proxima borda prevista e so depois le a porta sem ceder a CPU.
static LAST: AtomicU32 = AtomicU32::new(0);    // micros (32 bits, com wrap) da ultima borda vista
static PERIOD: AtomicU32 = AtomicU32::new(0);  // periodo medido do quadro em us (0 = ainda nao medido)
pub fn wait_vsync() {
    if VSYNC.load(Relaxed) == 2 { return }
    let vb = || (unsafe { crate::arch::inb(0x3DA) } & 8) != 0;
    let (last, per) = (LAST.load(Relaxed), PERIOD.load(Relaxed));
    if per != 0 && last != 0 {
        let el = (crate::pit::micros() as u32).wrapping_sub(last); let nxt = per - el % per;
        if nxt > 3500 { crate::task::sleep_us(((nxt - 2500).min(11_000)) as u64) }
    } else { crate::task::yield_now() }
    let spin = |on: bool, max: u32| (0..max).any(|_| vb() == on);
    let ok = spin(false, 60_000) && spin(true, 400_000);
    VSYNC.store(if ok { 1 } else { 2 }, Relaxed);
    if !ok { return }
    let t = crate::pit::micros() as u32;
    if last != 0 {
        let d = t.wrapping_sub(last); let n = if per == 0 { 1 } else { (d + per / 2) / per };
        if (1..=8).contains(&n) { let p = d / n; if p > 10_000 && p < 40_000 { PERIOD.store(if per == 0 { p } else { (per * 7 + p) / 8 }, Relaxed) } }
    }
    LAST.store(t, Relaxed);
}
// ---- 2 paginas (QEMU/Bochs VGA): o rx desenha na pagina escondida e troca por Y_OFFSET (instantaneo, sem tearing) ----
static FLIP: AtomicU8 = AtomicU8::new(0);  // 1 = fb com altura virtual 2*h
static PAGE: AtomicU8 = AtomicU8::new(0);  // pagina visivel (0 ou 1); o console do kernel desenha nela
fn dispi(i: u16, v: u16) { unsafe { crate::arch::outw(0x1CE, i); crate::arch::outw(0x1CF, v) } }
fn dispi_rd(i: u16) -> u16 { unsafe { crate::arch::outw(0x1CE, i); crate::arch::inw(0x1CF) } }
fn bochs() -> bool { dispi_rd(0) & 0xFFF0 == 0xB0C0 }
/// Programa o modo m.w x m.h x 32 direto nos registradores Bochs VBE (pitch = w*4, sem depender da lista de modos da BIOS) com 2 paginas se a VRAM der.
fn dispi_pages(m: &mut Mode) -> bool {
    FLIP.store(0, Relaxed); PAGE.store(0, Relaxed);
    if !bochs() || m.w == 0 || m.h == 0 || m.w > 4096 || m.h > 2048 { return false }
    let two = dispi_rd(0xA) as u32 * 65536 >= m.w * 4 * m.h * 2;
    for &(i, v) in &[(4u16, 0u16), (3, 32), (1, m.w as u16), (2, m.h as u16), (5, 0), (6, m.w as u16), (7, if two { m.h * 2 } else { m.h } as u16), (8, 0), (9, 0), (4, 0xC1)] { dispi(i, v) }   // 0xC1 = ligado + LFB + sem limpar a VRAM
    m.pitch = m.w * 4; FLIP.store(two as u8, Relaxed); true
}
pub fn pages() -> u32 { if FLIP.load(Relaxed) == 1 { 2 } else { 1 } }
/// Tamanho visivel do fb em bytes (todas as paginas): limite de mmap/write/lseek.
pub fn vsize() -> u32 { mode().map_or(0, |m| m.pitch * m.h * pages()) }
/// Mostra a pagina `p` (ioctl 0x4621). Falha se o fb nao tem 2 paginas.
pub fn flip(p: u32) -> bool {
    let Some(m) = mode() else { return false };
    if FLIP.load(Relaxed) != 1 || p > 1 { return false }
    dispi(9, (p * m.h) as u16); PAGE.store(p as u8, Relaxed); true
}
pub fn info() -> String {
    let st = |v: &AtomicU8, no: &'static str| match v.load(Relaxed) { 0 => "nao testado (rode startx antes)", 1 => "ok", _ => no };
    match mode() { Some(m) => format!("vsync: {}\nwrite-combining: {}\n{}x{}x{} pitch {} base {:#010x}\ntexto {}x{} escala {} borda ({},{})\n", st(&VSYNC, "sem resposta em 0x3DA"), st(&WC, "CPU sem PAT"), m.w, m.h, m.bpp, m.pitch, m.base, self::st().w, self::st().h, self::st().scale, self::st().ox, self::st().oy), None => String::from("off\n") }
}

/// Le a fonte 8x16 da VGA (plano 2) enquanto a placa ainda esta em modo texto.
fn dump_font(font: &mut [u8; 256 * GH]) {
    unsafe {
        let rd = |p: u16, i: u8| { outb(p, i); inb(p + 1) };
        let (s2, s4, g4, g5, g6) = (rd(0x3C4, 2), rd(0x3C4, 4), rd(0x3CE, 4), rd(0x3CE, 5), rd(0x3CE, 6));
        outb(0x3C4, 2); outb(0x3C5, 0x04); outb(0x3C4, 4); outb(0x3C5, 0x07);
        outb(0x3CE, 4); outb(0x3CF, 0x02); outb(0x3CE, 5); outb(0x3CF, 0x00); outb(0x3CE, 6); outb(0x3CF, 0x04);
        for c in 0..256usize { for y in 0..GH { font[c * GH + y] = read_volatile((0xA0000 + c * 32 + y) as *const u8) } }
        outb(0x3C4, 2); outb(0x3C5, s2); outb(0x3C4, 4); outb(0x3C5, s4);
        outb(0x3CE, 4); outb(0x3CF, g4); outb(0x3CE, 5); outb(0x3CF, g5); outb(0x3CE, 6); outb(0x3CF, g6);
    }
}

fn vbe(ax: u32, bx: u32, cx: u32, di: u32) -> Option<Regs> {
    let mut r = Regs { eax: ax, ebx: bx, ecx: cx, edi: di, ..Default::default() };
    bios::int_call(0x10, &mut r);
    if r.eax & 0xFFFF == 0x004F { Some(r) } else { None }
}
fn rd16(a: usize) -> u32 { unsafe { read_volatile(a as *const u16) as u32 } }
fn rd8(a: usize) -> u32 { unsafe { read_volatile(a as *const u8) as u32 } }
fn rd32(a: usize) -> u32 { unsafe { read_volatile(a as *const u32) } }

/// Procura o melhor modo de `WANT` (na ordem). Devolve (numero do modo, Mode).
fn find_mode() -> Option<(u32, Mode)> {
    let (info, mi) = (LOW_BUF, LOW_BUF + 0x400);
    unsafe { for (i, b) in b"VBE2".iter().enumerate() { write_volatile((info + i) as *mut u8, *b) } }
    vbe(0x4F00, 0, 0, info as u32)?;
    if rd32(info) != 0x4153_4556 { return None }                       // "VESA"
    let p = rd32(info + 14); let list = ((p >> 16) as usize) * 16 + (p & 0xFFFF) as usize;
    let oem = rd32(info + 6); let oem = ((oem >> 16) as usize) * 16 + (oem & 0xFFFF) as usize;
    let qemu = b"SeaBIOS".iter().enumerate().all(|(i, &c)| rd8(oem + i) as u8 == c);   // BIOS de video do QEMU: abre em 1280x720
    let mut best: Option<(usize, u32, Mode)> = None;
    for k in 0..256 {
        let n = rd16(list + k * 2); if n == 0xFFFF { break }
        if vbe(0x4F01, 0, n, mi as u32).is_none() { continue }
        let (attr, model, bpp) = (rd16(mi), rd8(mi + 27), rd8(mi + 25));
        if attr & 0x91 != 0x91 || model != 6 || bpp != 32 { continue }          // suportado + grafico + LFB, cor direta, 32 bpp
        if (rd8(mi + 31), rd8(mi + 32), rd8(mi + 33), rd8(mi + 34), rd8(mi + 35), rd8(mi + 36)) != (8, 16, 8, 8, 8, 0) { continue }   // BGRX
        let (w, h, base) = (rd16(mi + 18), rd16(mi + 20), rd32(mi + 40));
        if !(0xC000_0000..0xFF80_0000).contains(&base) { continue }
        let Some(rank) = WANT.iter().position(|&x| x == (w, h)).map(|r| if qemu && (w, h) == (1280, 720) { 0 } else { r + 1 }) else { continue };
        if best.map_or(true, |(r, _, _)| rank < r) { best = Some((rank, n, Mode { w, h, bpp, pitch: rd16(mi + 16), base })) }
    }
    best.map(|(_, n, m)| (n, m))
}

/// Todos os modos aceitaveis (um por resolucao de WANT), para o app de ajustes.
fn list_modes() -> Vec<(u32, Mode)> {
    let (info, mi) = (LOW_BUF, LOW_BUF + 0x400);
    let mut out: Vec<(u32, Mode)> = Vec::new();
    unsafe { for (i, b) in b"VBE2".iter().enumerate() { write_volatile((info + i) as *mut u8, *b) } }
    if vbe(0x4F00, 0, 0, info as u32).is_none() || rd32(info) != 0x4153_4556 { return out }
    let p = rd32(info + 14); let list = ((p >> 16) as usize) * 16 + (p & 0xFFFF) as usize;
    for k in 0..256 {
        let n = rd16(list + k * 2); if n == 0xFFFF { break }
        if vbe(0x4F01, 0, n, mi as u32).is_none() { continue }
        let (attr, model, bpp) = (rd16(mi), rd8(mi + 27), rd8(mi + 25));
        if attr & 0x91 != 0x91 || model != 6 || bpp != 32 { continue }
        if (rd8(mi + 31), rd8(mi + 32), rd8(mi + 33), rd8(mi + 34), rd8(mi + 35), rd8(mi + 36)) != (8, 16, 8, 8, 8, 0) { continue }
        let (w, h, base) = (rd16(mi + 18), rd16(mi + 20), rd32(mi + 40));
        if !(0xC000_0000..0xFF80_0000).contains(&base) || !WANT.contains(&(w, h)) { continue }
        if out.iter().any(|(_, m)| m.w == w && m.h == h) { continue }
        out.push((n, Mode { w, h, bpp, pitch: rd16(mi + 16), base }));
    }
    out
}
/// Resolucoes disponiveis (maior primeiro).
pub fn modes() -> Vec<(u32, u32)> { let mut v: Vec<(u32, u32)> = list_modes().iter().map(|(_, m)| (m.w, m.h)).collect(); v.sort_by(|a, b| (b.0 * b.1).cmp(&(a.0 * a.1))); v }
/// EDID do monitor via DDC (VBE 4F15, BL=1); `None` se a BIOS nao souber.
pub fn edid() -> Option<[u8; 128]> {
    vbe(0x4F15, 1, 0, LOW_BUF as u32)?;
    let mut e = [0u8; 128];
    for (i, b) in e.iter_mut().enumerate() { *b = rd8(LOW_BUF + i) as u8 }
    Some(e)
}
/// Alguns VBIOS (VIA) usam um passo de linha diferente do anunciado no modo: pergunta o real (4F06, BL=1).
fn real_pitch(m: &mut Mode) {
    if let Some(r) = vbe(0x4F06, 1, 0, 0) { let p = r.ebx & 0xFFFF; if p >= m.w * 4 && p < m.w * 8 { m.pitch = p } }
}
/// Troca a resolucao em execucao (so com o framebuffer ligado). Valida antes; se a BIOS recusar, volta ao modo anterior.
pub fn set_mode(w: u32, h: u32) -> bool {
    let s = st(); if !s.on { return false }
    if (w, h) == (s.m.w, s.m.h) { return true }
    if bochs() {   // QEMU: registradores DISPI aceitam qualquer resolucao, sem BIOS (ver bochs.rs)
        let Some((w, h)) = kcore::edid::fit(w, h, crate::bochs::vram() / 2) else { return false };
        if (w, h) == (s.m.w, s.m.h) { return true }
        let mut m = Mode { w, h, bpp: 32, pitch: w * 4, base: s.m.base };
        if !dispi_pages(&mut m) { return false }
        apply(m); return true
    }
    crate::accel::off(); // o engine guarda a geometria do modo: religar com `accel on`
    let list = list_modes();
    let Some(&(n, mut m)) = list.iter().find(|(_, m)| m.w == w && m.h == h) else { return false };
    if vbe(0x4F02, n | 0x4000, 0, 0).is_none() {
        if let Some(&(old, _)) = list.iter().find(|(_, o)| o.w == s.m.w && o.h == s.m.h) { let _ = vbe(0x4F02, old | 0x4000, 0, 0); let mut o = s.m; dispi_pages(&mut o); redraw() }
        return false
    }
    real_pitch(&mut m); dispi_pages(&mut m);
    apply(m); true
}
/// Adota o modo `m` (ja programado): recalcula o console e limpa a tela.
fn apply(m: Mode) {
    let s = st(); s.m = m; s.scale = if m.w >= 1920 { 2 } else { 1 };
    let (cw, ch) = (GW * s.scale, GH * s.scale);
    s.w = m.w as usize / cw; s.h = m.h as usize / ch;
    s.ox = (m.w as usize - s.w * cw) / 2; s.oy = (m.h as usize - s.h * ch) / 2;
    s.cells = vec![0x0720; s.w * s.h]; s.cur = (0, 0); s.wallpaper.clear();
    fill_rect(0, 0, m.w as usize, m.h as usize, 0);
}
/// Resolucao que casa com a janela do QEMU (EDID), se o fb esta ligado e for um VGA Bochs com EDID.
pub fn wanted() -> Option<(u32, u32)> { if st().on && bochs() { crate::bochs::wanted() } else { None } }

/// Liga o framebuffer (se a BIOS tiver um modo aceitavel). Chamar depois de `bios::init` e `paging::init`; sem modo = continua em texto.
pub fn init() {
    let s = st(); dump_font(&mut s.font);
    let Some((n, mut m)) = find_mode() else { kprintln!("fb: sem modo VBE 32 bpp utilizavel, ficando em modo texto"); return };
    if vbe(0x4F02, n | 0x4000, 0, 0).is_none() { kprintln!("fb: BIOS recusou o modo {:#x}", n); return }
    real_pitch(&mut m);
    if bochs() { let (w, h) = crate::bochs::wanted().unwrap_or((1280, 720)); if (m.w, m.h) != (w, h) { m.w = w; m.h = h } }   // QEMU: tamanho da janela (EDID) ou 1280x720; os registradores aceitam qualquer resolucao
    if dispi_pages(&mut m) { kprintln!("fb: Bochs VBE {}x{} pitch {} paginas {}", m.w, m.h, m.pitch, pages()) }
    s.m = m; s.scale = if m.w >= 1920 { 2 } else { 1 };
    let (cw, ch) = (GW * s.scale, GH * s.scale);
    s.w = m.w as usize / cw; s.h = m.h as usize / ch;                                  // console de tela cheia (160x48 em 1280x768)
    s.ox = (m.w as usize - s.w * cw) / 2; s.oy = (m.h as usize - s.h * ch) / 2;        // so sobra a fracao de celula
    s.cells = vec![0x0720; s.w * s.h];
    for r in 0..H0.min(s.h) { for c in 0..W0.min(s.w) { s.cells[r * s.w + c] = unsafe { read_volatile((0xB8000 + (r * W0 + c) * 2) as *const u16) } } }   // o que ja estava na tela de texto
    s.on = true; fill_rect(0, 0, m.w as usize, m.h as usize, 0); redraw();
    kprintln!("fb: {}x{}x{} em {:#010x}, console {}x{} escala {}", m.w, m.h, m.bpp, m.base, s.w, s.h, s.scale);
}
/// Volta ao modo texto 80x25 (opcao `nofb`).
pub fn disable() {
    let s = st(); if !s.on { return }
    crate::accel::off();
    s.on = false;
    let mut r = Regs { eax: 3, ..Default::default() }; bios::int_call(0x10, &mut r);
    for rr in 0..H0.min(s.h) { for c in 0..W0.min(s.w) { unsafe { write_volatile((0xB8000 + (rr * W0 + c) * 2) as *mut u16, s.cells[rr * s.w + c]) } } }
    s.w = W0; s.h = H0;
}

fn row_ptr(y: usize) -> *mut u32 { let s = st(); (s.m.base as usize + (PAGE.load(Relaxed) as usize * s.m.h as usize + y) * s.m.pitch as usize) as *mut u32 }
/// Preenche por linha com `rep stosd` (antes: 1 `write_volatile` por pixel).
fn fill_rect(x: usize, y: usize, w: usize, h: usize, c: u32) { if w == 0 || crate::accel::fill(x, y, w, h, c) { return } for j in y..y + h { let p = unsafe { row_ptr(j).add(x) }; unsafe { core::arch::asm!("rep stosd", inout("ecx") w => _, inout("edi") p => _, in("eax") c, options(nostack, preserves_flags)) } } }
/// Retangulo cortado na tela (para o gerenciador de login, `dm`).
pub fn rect(x: usize, y: usize, w: usize, h: usize, c: u32) {
    let s = st(); if !s.on { return }
    let (x2, y2) = ((x + w).min(s.m.w as usize), (y + h).min(s.m.h as usize));
    if x < x2 && y < y2 { fill_rect(x, y, x2 - x, y2 - y, c) }
}
/// Copia uma linha de pixels 0x00RRGGBB para (x, y), cortada na tela (login: fundo do lago).
pub fn put_row(x: usize, y: usize, px: &[u32]) {
    let s = st(); if !s.on || y >= s.m.h as usize || x >= s.m.w as usize { return }
    let n = px.len().min(s.m.w as usize - x);
    unsafe { core::ptr::copy_nonoverlapping(px.as_ptr(), row_ptr(y).add(x), n) }
}
/// Copia de um retangulo da tela (`None` se faltar memoria).
pub fn snapshot(x: usize, y: usize, w: usize, h: usize) -> Option<Vec<u32>> {
    let s = st(); if !s.on { return None }
    let (w, h) = (w.min((s.m.w as usize).saturating_sub(x)), h.min((s.m.h as usize).saturating_sub(y)));
    let mut v = Vec::new(); v.try_reserve_exact(w * h).ok()?;
    for j in 0..h { let p = row_ptr(y + j); v.extend_from_slice(unsafe { core::slice::from_raw_parts(p.add(x) as *const u32, w) }) }
    Some(v)
}
/// Devolve a tela o que `snapshot` copiou (mesmos x, y, w, h).
pub fn restore(x: usize, y: usize, w: usize, h: usize, v: &[u32]) {
    let s = st(); if !s.on { return }
    let (w, h) = (w.min((s.m.w as usize).saturating_sub(x)), h.min((s.m.h as usize).saturating_sub(y)));
    if v.len() < w * h { return }
    for j in 0..h { let p = row_ptr(y + j); unsafe { core::ptr::copy_nonoverlapping(v.as_ptr().add(j * w), p.add(x), w) } }
}
/// Texto na fonte 8x16 da VGA, fundo transparente, ampliado `k` vezes.
pub fn text(x: usize, y: usize, t: &str, c: u32, k: usize) {
    for (i, ch) in t.chars().enumerate() {
        let g = crate::console::cp437(ch) as usize;
        for gy in 0..GH { let bits = st().font[g * GH + gy]; for gx in 0..GW { if (bits >> (7 - gx)) & 1 != 0 { rect(x + (i * GW + gx) * k, y + gy * k, k, k, c) } } }
    }
}
/// Redesenha o console inteiro (depois que um programa, como o servidor grafico, usou o framebuffer).
pub fn redraw() { let s = st(); if !s.on { return } paint_background(); for i in 0..s.w * s.h { draw(i / s.w, i % s.w) } }
fn paint_background() {
    let s=st(); if !s.on { return }
    if s.wallpaper.len()==(s.m.w as usize).saturating_mul(s.m.h as usize) {
        for y in 0..s.m.h as usize { let dst=row_ptr(y); let src=y*s.m.w as usize; for x in 0..s.m.w as usize { unsafe{write_volatile(dst.add(x),s.wallpaper[src+x])} } }
    } else { fill_rect(0,0,s.m.w as usize,s.m.h as usize,0); }
}

fn draw(row: usize, col: usize) {
    let s = st(); if row >= s.h || col >= s.w { return }
    let v = s.cells[row * s.w + col];
    let (ch, fg, bg) = ((v & 0xFF) as usize, PAL[((v >> 8) & 15) as usize], PAL[((v >> 12) & 15) as usize]);
    let cursor = s.cur_on && s.cur == (row, col) && phase();
    let (x0, y0, k) = (s.ox + col * GW * s.scale, s.oy + row * GH * s.scale, s.scale);
    for gy in 0..GH {
        let bits = s.font[ch * GH + gy]; let inv = cursor && gy >= GH - 2;
        for dy in 0..k {
            let p = unsafe { row_ptr(y0 + gy * k + dy).add(x0) };
            for gx in 0..GW { for dx in 0..k {
                let c = if ((bits >> (7 - gx)) & 1 != 0) != inv { fg } else {
                    let px=x0+gx*k+dx; let py=y0+gy*k+dy;
                    if bg == 0 && s.wallpaper.len()==(s.m.w as usize).saturating_mul(s.m.h as usize) { s.wallpaper[py*s.m.w as usize+px] } else { bg }
                };
                unsafe { write_volatile(p.add(gx * k + dx), c) }
            }}
        }
    }
}
/// Rola `n` linhas para cima sem ler o framebuffer (ler memoria WC e muito lento): com o engine 2D, ele copia;
/// sem ele, redesenha pelas celulas so o que mudou.
pub fn scroll(n: usize, blank: u16) {
    let s = st(); let (w, h) = (s.w, s.h); let (ch, k) = (GH * s.scale, s.scale);
    let n = n.min(h); let len = s.cells.len();
    if crate::accel::copy(s.ox, s.oy + n * ch, s.ox, s.oy, w * GW * k, (h - n) * ch) {
        s.cells.copy_within(n * w.., 0);
        for c in &mut s.cells[len - n * w..] { *c = blank }
        for r in h - n..h { for c in 0..w { draw(r, c) } }
        return
    }
    let cursor = s.cur.0 * w + s.cur.1; // o sublinhado do cursor esta na tela: redesenhar essa celula
    for i in 0..len {
        let novo = s.cells.get(i + n * w).copied().unwrap_or(blank); // a origem fica a frente: ainda nao foi sobrescrita
        if s.cells[i] != novo || i == cursor { s.cells[i] = novo; draw(i / w, i % w) }
    }
}

// ---- interface usada por vga.rs (so com `active()`) ----
pub fn get(i: usize) -> u16 { st().cells.get(i).copied().unwrap_or(0x0720) }
pub fn put(i: usize, v: u16) { let s = st(); if i < s.cells.len() && s.cells[i] != v { s.cells[i] = v; draw(i / s.w, i % s.w) } }
pub fn set_cursor(row: usize, col: usize) { let s = st(); let old = s.cur; s.cur = (row, col); if old != s.cur { draw(old.0, old.1) } draw(row, col) }
pub fn show_cursor(on: bool) { let s = st(); if s.cur_on != on { s.cur_on = on; draw(s.cur.0, s.cur.1) } }
static mut PH: bool = true;
fn phase() -> bool { (crate::pit::ticks() / 50) & 1 == 0 }
/// Pisca o cursor (~1 Hz): chamado do laco de espera de teclas.
pub fn blink() { if !st().on { return } let p = phase(); unsafe { if PH != p { PH = p; let s = st(); if s.cur_on { draw(s.cur.0, s.cur.1) } } } }
