//! Engine 2D da Chrome9 HC (P4M900/VN896, 1106:3371), so 32 bpp. Sequencia do `hw_bitblt_1` do viafb (Linux),
//! escrita de memoria: NAO validada no hardware. Por isso ha `selftest` antes de usar e desligamento por timeout.
use crate::{hw::{Blitter, Soft}, Surface};

pub const GECMD: usize = 0x00;
pub const GEMODE: usize = 0x04;
pub const SRCPOS: usize = 0x08;
pub const DSTPOS: usize = 0x0C;
pub const DIMENSION: usize = 0x10;
pub const FGCOLOR: usize = 0x18;
pub const SRCBASE: usize = 0x30;
pub const DSTBASE: usize = 0x34;
pub const PITCH: usize = 0x38;
pub const STATUS: usize = 0x400;
/// Fila de comandos | 2D | 3D ocupados.
pub const BUSY: u32 = 0x83;
const CMD_BLT: u32 = 0x01;
const CMD_PATFILL: u32 = 0x2000;
pub const DECX: u32 = 0x8000;
pub const DECY: u32 = 0x4000;
const LIMIT: u32 = 200_000; // leituras de STATUS (~0,2 s)
const TW: usize = 32;
const TH: usize = 24;
/// Bytes de VRAM fora da tela usados pelo `selftest`.
pub const TEST_BYTES: usize = TW * TH * 4;

pub trait Regs { fn rd(&self, off: usize) -> u32; fn wr(&mut self, off: usize, v: u32); }

pub struct Mmio(*mut u8);
impl Mmio {
    /// # Safety
    /// `p` deve apontar para o MMIO (BAR1) mapeado sem cache, com pelo menos 0x404 bytes.
    pub unsafe fn new(p: *mut u8) -> Self { Mmio(p) }
}
impl Regs for Mmio {
    fn rd(&self, off: usize) -> u32 { unsafe { core::ptr::read_volatile(self.0.add(off) as *const u32) } }
    fn wr(&mut self, off: usize, v: u32) {
        // esvazia o buffer write-combining da CPU antes de disparar o comando
        if off == GECMD { core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst) }
        unsafe { core::ptr::write_volatile(self.0.add(off) as *mut u32, v) }
    }
}

/// Superficie em VRAM: deslocamento e passo em bytes, tamanho em pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target { pub off: u32, pub pitch: u32, pub w: u32, pub h: u32 }
impl Target {
    pub fn valid(&self) -> bool {
        self.off % 8 == 0 && self.off < 0x2000_0000 && self.pitch % 8 == 0 && self.pitch > 0 && self.pitch < 0x4000
            && self.w <= 4096 && self.h <= 4096 && self.w * 4 <= self.pitch
    }
}

#[derive(Debug, PartialEq)]
pub enum Fail { Args, Timeout }

pub struct Engine<R: Regs> { pub regs: R, pub dead: bool }
impl<R: Regs> Engine<R> {
    pub fn new(regs: R) -> Self { Engine { regs, dead: false } }
    /// `true` se o MMIO le tudo em 1 (nao mapeado/decodificado).
    pub fn regs_dead(&self) -> bool { self.regs.rd(STATUS) == 0xFFFF_FFFF }
    pub fn wait_idle(&mut self) -> Result<(), Fail> {
        if self.dead { return Err(Fail::Timeout) }
        for _ in 0..LIMIT { if self.regs.rd(STATUS) & BUSY == 0 { return Ok(()) } }
        self.dead = true;
        Err(Fail::Timeout)
    }
    /// Zera os registradores 2D (0x00..0x44).
    pub fn reset(&mut self) { for r in (0..=0x44).step_by(4) { self.regs.wr(r, 0) } }

    /// Preenche, cortando na superficie.
    pub fn fill(&mut self, t: Target, x: usize, y: usize, w: usize, h: usize, c: u32) -> Result<(), Fail> {
        if !t.valid() { return Err(Fail::Args) }
        let (w, h) = (w.min((t.w as usize).saturating_sub(x)), h.min((t.h as usize).saturating_sub(y)));
        if w == 0 || h == 0 { return Ok(()) }
        self.wait_idle()?;
        let r = &mut self.regs;
        r.wr(GEMODE, 0x300);
        r.wr(DSTPOS, x as u32 | (y as u32) << 16);
        r.wr(DIMENSION, (w - 1) as u32 | ((h - 1) as u32) << 16);
        r.wr(FGCOLOR, c);
        r.wr(DSTBASE, t.off >> 3);
        r.wr(PITCH, 0x8000_0000 | (t.pitch >> 3) << 16);
        r.wr(GECMD, 0xF0 << 24 | CMD_PATFILL | CMD_BLT);
        self.wait_idle()
    }

    /// Copia VRAM->VRAM, cortando nas duas superficies. Sobreposicao e tratada quando `s.off == d.off`.
    pub fn copy(&mut self, s: Target, d: Target, sx: usize, sy: usize, dx: usize, dy: usize, w: usize, h: usize) -> Result<(), Fail> {
        if !s.valid() || !d.valid() { return Err(Fail::Args) }
        let w = w.min((s.w as usize).saturating_sub(sx)).min((d.w as usize).saturating_sub(dx));
        let h = h.min((s.h as usize).saturating_sub(sy)).min((d.h as usize).saturating_sub(dy));
        if w == 0 || h == 0 { return Ok(()) }
        self.wait_idle()?;
        let (mut sx, mut sy, mut dx, mut dy) = (sx, sy, dx, dy);
        let mut cmd = 0xCC00_0000 | CMD_BLT;
        if s.off == d.off {
            if sx < dx { cmd |= DECX; sx += w - 1; dx += w - 1; }
            if sy < dy { cmd |= DECY; sy += h - 1; dy += h - 1; }
        }
        let r = &mut self.regs;
        r.wr(GEMODE, 0x300);
        r.wr(SRCPOS, sx as u32 | (sy as u32) << 16);
        r.wr(DSTPOS, dx as u32 | (dy as u32) << 16);
        r.wr(DIMENSION, (w - 1) as u32 | ((h - 1) as u32) << 16);
        r.wr(SRCBASE, s.off >> 3);
        r.wr(DSTBASE, d.off >> 3);
        r.wr(PITCH, 0x8000_0000 | s.pitch >> 3 | (d.pitch >> 3) << 16);
        r.wr(GECMD, cmd);
        self.wait_idle()
    }

    /// Desenha com o engine numa area fora da tela e confere pixel a pixel com o software.
    /// # Safety
    /// `cpu` deve apontar para `TEST_BYTES` de VRAM livre, a mesma que o engine ve em `off`.
    pub unsafe fn selftest(&mut self, cpu: *mut u32, off: u32) -> bool {
        let t = Target { off, pitch: (TW * 4) as u32, w: TW as u32, h: TH as u32 };
        let mut want = [0u32; TW * TH];
        for (i, p) in want.iter_mut().enumerate() { *p = (i as u32).wrapping_mul(0x0001_0307) & 0xFF_FFFF; core::ptr::write_volatile(cpu.add(i), *p) }
        let mut soft = Surface::new(want.as_mut_ptr(), TW, TH, TW);
        let ok = |e: &mut Self, soft: &Surface| e.wait_idle().is_ok() && (0..TW * TH).all(|i| core::ptr::read_volatile(cpu.add(i)) == *soft.ptr.add(i));
        if self.fill(t, 3, 2, 17, 9, 0x12_3456).is_err() { return false }
        soft.fill(3, 2, 17, 9, 0x12_3456);
        if !ok(self, &soft) { return false }
        // copias sobrepostas nos dois sentidos
        for (sx, sy, dx, dy) in [(1, 1, 5, 4), (6, 7, 2, 3), (2, 5, 9, 5)] {
            if self.copy(t, t, sx, sy, dx, dy, 20, 14).is_err() { return false }
            let s = Surface::new(soft.ptr, TW, TH, TW);
            // memmove 2D: origem salva antes de escrever
            let mut tmp = [0u32; TW * TH];
            Surface::new(tmp.as_mut_ptr(), TW, TH, TW).blit(&s, 0, 0, 0, 0, TW, TH);
            soft.blit(&Surface::new(tmp.as_mut_ptr(), TW, TH, TW), sx, sy, dx, dy, 20, 14);
            if !ok(self, &soft) { return false }
        }
        true
    }
}

/// `Blitter` por hardware para superficies dentro da VRAM; o resto (e qualquer falha) vai por software.
pub struct HwBlitter<R: Regs> { pub eng: Engine<R>, vram: *mut u8, len: usize }
impl<R: Regs> HwBlitter<R> {
    /// # Safety
    /// `vram..vram+len` deve ser o framebuffer mapeado, com deslocamento 0 = endereco 0 do engine.
    pub unsafe fn new(eng: Engine<R>, vram: *mut u8, len: usize) -> Self { HwBlitter { eng, vram, len } }
    fn target(&self, s: &Surface) -> Option<Target> {
        let off = (s.ptr as usize).checked_sub(self.vram as usize)?;
        if off.checked_add(s.pitch.checked_mul(s.h)?.checked_mul(4)?)? > self.len { return None }
        let t = Target { off: off as u32, pitch: (s.pitch * 4) as u32, w: s.w as u32, h: s.h as u32 };
        t.valid().then_some(t)
    }
}
impl<R: Regs> Blitter for HwBlitter<R> {
    fn fill(&mut self, d: &mut Surface, x: usize, y: usize, w: usize, h: usize, c: u32) {
        if let Some(t) = self.target(d) { if self.eng.fill(t, x, y, w, h, c).is_ok() { return } }
        Soft.fill(d, x, y, w, h, c)
    }
    fn copy(&mut self, d: &mut Surface, s: &Surface, sx: usize, sy: usize, dx: usize, dy: usize, w: usize, h: usize) {
        if let (Some(st), Some(dt)) = (self.target(s), self.target(d)) {
            // bases diferentes que se sobrepoem: o engine nao sabe a direcao certa
            let end = |t: Target| t.off + t.pitch * t.h;
            if (st.off == dt.off || end(st) <= dt.off || end(dt) <= st.off) && self.eng.copy(st, dt, sx, sy, dx, dy, w, h).is_ok() { return }
        }
        Soft.copy(d, s, sx, sy, dx, dy, w, h)
    }
}

#[cfg(test)]
mod t {
    use super::*;
    use std::{vec, vec::Vec};
    /// Simulador dos registradores: executa o comando na "VRAM" quando GECMD e escrito.
    struct Sim { r: [u32; 0x101], vram: *mut u32, words: usize, hang: bool, ran: u32, broken: bool }
    impl Regs for Sim {
        fn rd(&self, o: usize) -> u32 { if o == STATUS && self.hang { BUSY } else { self.r[o / 4] } }
        fn wr(&mut self, o: usize, v: u32) {
            self.r[o / 4] = v;
            if o != GECMD || v == 0 { return }
            self.ran += 1;
            let r = |o: usize| self.r[o / 4];
            assert_eq!(r(GEMODE), 0x300);
            assert!(r(PITCH) & 0x8000_0000 != 0);
            let (w, h) = ((r(DIMENSION) & 0xFFFF) as isize + 1, (r(DIMENSION) >> 16) as isize + 1);
            let (sp, dp) = ((r(PITCH) & 0x3FFF) as isize * 2, ((r(PITCH) >> 16) & 0x3FFF) as isize * 2); // em pixels
            let at = |base: u32, pos: u32, p: isize, i: isize, j: isize| {
                let (xs, ys) = (if v & DECX != 0 { -1 } else { 1 }, if v & DECY != 0 { -1 } else { 1 });
                let k = base as isize * 2 + ((pos >> 16) as isize + j * ys) * p + (pos & 0xFFFF) as isize + i * xs;
                assert!(k >= 0 && (k as usize) < self.words, "fora da VRAM");
                k as usize
            };
            for j in 0..h { for i in 0..w {
                let px = if v & CMD_PATFILL != 0 { r(FGCOLOR) } else { unsafe { *self.vram.add(at(r(SRCBASE), r(SRCPOS), sp, i, j)) } };
                let px = if self.broken { px ^ 1 } else { px };
                unsafe { *self.vram.add(at(r(DSTBASE), r(DSTPOS), dp, i, j)) = px }
            }}
        }
    }
    fn sim(v: &mut Vec<u32>) -> Sim { Sim { r: [0; 0x101], vram: v.as_mut_ptr(), words: v.len(), hang: false, ran: 0, broken: false } }
    fn rnd(s: &mut u64, n: usize) -> usize { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; (*s % n as u64) as usize }
    const W: usize = 64;
    const H: usize = 48;

    #[test] fn igual_ao_software() {
        let mut vram: Vec<u32> = (0..W * H * 2).map(|i| i as u32).collect();
        let mut soft = vram.clone();
        let p = vram.as_mut_ptr();
        let mut hw = unsafe { HwBlitter::new(Engine::new(sim(&mut vram)), p as *mut u8, W * H * 8) };
        let q = soft.as_mut_ptr();
        let surf = |b: *mut u32, k: usize| unsafe { Surface::new(b.add(k * W * H), W, H, W) };
        let mut s = 0x9E37_79B9u64;
        for n in 0..3000 {
            let (a, b) = (rnd(&mut s, 2), rnd(&mut s, 2));
            let v: Vec<usize> = [W + 8, H + 8, W + 8, H + 8, W + 8, H + 8].iter().map(|&m| rnd(&mut s, m)).collect();
            if n % 3 == 0 {
                hw.fill(&mut surf(p, a), v[0], v[1], v[2], v[3], n);
                Soft.fill(&mut surf(q, a), v[0], v[1], v[2], v[3], n);
            } else {
                hw.copy(&mut surf(p, b), &surf(p, a), v[0], v[1], v[2], v[3], v[4], v[5]);
                // referencia: origem congelada (memmove 2D)
                let mut tmp = unsafe { core::slice::from_raw_parts(q.add(a * W * H), W * H) }.to_vec();
                Soft.copy(&mut surf(q, b), &surf(tmp.as_mut_ptr(), 0), v[0], v[1], v[2], v[3], v[4], v[5]);
            }
            assert!(unsafe { core::slice::from_raw_parts(p, W * H * 2) == core::slice::from_raw_parts(q, W * H * 2) }, "op {n}");
        }
        assert!(hw.eng.regs.ran > 1000);
    }
    #[test] fn selftest_aceita_e_rejeita() {
        let mut vram = vec![0u32; TEST_BYTES / 4];
        let p = vram.as_mut_ptr();
        let mut e = Engine::new(sim(&mut vram));
        assert!(unsafe { e.selftest(p, 0) });
        e.regs.broken = true;
        assert!(!unsafe { e.selftest(p, 0) });
    }
    #[test] fn timeout_cai_no_software() {
        let mut vram = vec![0u32; 64 * 8];
        let p = vram.as_mut_ptr();
        let mut s = sim(&mut vram);
        s.hang = true;
        let mut hw = unsafe { HwBlitter::new(Engine::new(s), p as *mut u8, 64 * 8 * 4) };
        let mut d = unsafe { Surface::new(p, 64, 8, 64) };
        hw.fill(&mut d, 0, 0, 64, 8, 7);
        assert!(hw.eng.dead && hw.eng.regs.ran == 0);
        assert!(vram.iter().all(|&x| x == 7));
    }
    #[test] fn argumentos_invalidos() {
        let mut vram = vec![0u32; 64];
        let mut e = Engine::new(sim(&mut vram));
        let t = Target { off: 4, pitch: 64, w: 16, h: 4 };
        assert_eq!(e.fill(t, 0, 0, 1, 1, 0), Err(Fail::Args));
        assert_eq!(e.regs.ran, 0);
    }
}
