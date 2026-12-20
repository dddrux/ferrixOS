//! ARM7TDMI: ARM (sem coprocessador) e Thumb, com SWIs da BIOS em alto nivel. Sem IRQ e sem contagem real de ciclos.
//! Convencao: `step` le o opcode em `r[15]`, avanca `r[15]` e executa; um operando r15 vale pc+8 (ARM) ou pc+4 (Thumb).
use crate::bus::Bus;
#[derive(Debug, PartialEq)]
pub enum Trap { Unimpl { pc: u32, op: u32 }, Swi { pc: u32, n: u32 } }
pub const N: u32 = 1 << 31; pub const Z: u32 = 1 << 30; pub const C: u32 = 1 << 29; pub const V: u32 = 1 << 28; pub const T: u32 = 1 << 5;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode { User = 0x10, Fiq = 0x11, Irq = 0x12, Svc = 0x13, Abt = 0x17, Und = 0x1B, Sys = 0x1F }
fn bank(m: u32) -> usize { match m & 0x1F { 0x11 => 1, 0x12 => 2, 0x13 => 3, 0x17 => 4, 0x1B => 5, _ => 0 } } // User/Sys compartilham o banco 0
pub struct Cpu { pub r: [u32; 16], pub cpsr: u32, pub spsr: [u32; 6], sp_lr: [[u32; 2]; 6], hi: [[u32; 5]; 2], wait: u16, wait_pc: u32, wait_mode: u32 }
fn add(a: u32, b: u32, c: u32) -> (u32, bool, bool) {
    let w = a as u64 + b as u64 + c as u64; let r = w as u32;
    (r, w >> 32 != 0, (!(a ^ b) & (a ^ r)) >> 31 != 0)
}
/// Barrel shifter. `imm` = quantidade no opcode (0 tem sentido especial em LSR/ASR/ROR).
fn shift(v: u32, kind: u32, mut n: u32, c: bool, imm: bool) -> (u32, bool) {
    if imm && n == 0 { match kind { 0 => return (v, c), 1 | 2 => n = 32, _ => return ((c as u32) << 31 | v >> 1, v & 1 != 0) } }
    if n == 0 { return (v, c) }
    match kind {
        0 => if n < 32 { (v << n, v >> (32 - n) & 1 != 0) } else { (0, n == 32 && v & 1 != 0) },
        1 => if n < 32 { (v >> n, v >> (n - 1) & 1 != 0) } else { (0, n == 32 && v >> 31 != 0) },
        2 => if n < 32 { (((v as i32) >> n) as u32, v >> (n - 1) & 1 != 0) } else { (((v as i32) >> 31) as u32, v >> 31 != 0) },
        _ => { let r = v.rotate_right(n & 31); (r, r >> 31 != 0) }
    }
}
fn ldr(bus: &Bus, a: u32) -> u32 { bus.read32(a).rotate_right((a & 3) * 8) }
/// LDRH/LDRSB/LDRSH (kind 1/2/3), com as peculiaridades de endereco impar.
fn ldx(bus: &Bus, a: u32, kind: u32) -> u32 {
    match kind {
        1 => u32::from(bus.read16(a)).rotate_right((a & 1) * 8),
        3 if a & 1 == 0 => bus.read16(a) as i16 as u32,
        _ => bus.read8(a) as i8 as u32,
    }
}
impl Cpu {
    /// Estado pos-BIOS: modo Sys, ARM, IRQs desligadas, pilhas como a BIOS deixa, PC na ROM.
    pub fn new() -> Cpu {
        let mut c = Cpu { r: [0; 16], cpsr: Mode::Sys as u32, spsr: [0; 6], sp_lr: [[0; 2]; 6], hi: [[0; 5]; 2], wait: 0, wait_pc: 0, wait_mode: 0 };
        c.sp_lr[bank(Mode::Irq as u32)][0] = 0x0300_7FA0; c.sp_lr[bank(Mode::Svc as u32)][0] = 0x0300_7FE0;
        c.r[13] = 0x0300_7F00; c.r[15] = 0x0800_0000; c
    }
    pub fn mode(&self) -> u32 { self.cpsr & 0x1F }
    /// Troca de modo, com os bancos de SP/LR e de r8-r12 (FIQ).
    pub fn set_mode(&mut self, m: Mode) { self.switch(m as u32) }
    fn switch(&mut self, m: u32) {
        let (old, new) = (bank(self.cpsr), bank(m));
        if old != new {
            self.sp_lr[old] = [self.r[13], self.r[14]]; [self.r[13], self.r[14]] = self.sp_lr[new];
            if (old == 1) != (new == 1) { self.hi[(old == 1) as usize].copy_from_slice(&self.r[8..13]); let h = self.hi[(new == 1) as usize]; self.r[8..13].copy_from_slice(&h) }
        }
        self.cpsr = self.cpsr & !0x1F | m & 0x1F;
    }
    fn set_cpsr(&mut self, v: u32) { self.switch(v); self.cpsr = v }
    fn restore(&mut self) { let b = bank(self.cpsr); if b != 0 { self.set_cpsr(self.spsr[b]) } }
    pub fn thumb(&self) -> bool { self.cpsr & T != 0 }
    fn cond(&self, c: u32) -> bool {
        let (n, z, cf, v) = (self.cpsr & N != 0, self.cpsr & Z != 0, self.cpsr & C != 0, self.cpsr & V != 0);
        match c { 0 => z, 1 => !z, 2 => cf, 3 => !cf, 4 => n, 5 => !n, 6 => v, 7 => !v, 8 => cf && !z, 9 => !cf || z, 10 => n == v, 11 => n != v,
            12 => !z && n == v, 13 => z || n != v, _ => true }
    }
    /// Executa uma instrucao; devolve os ciclos gastos (1 por enquanto, sem wait states).
    pub fn step(&mut self, bus: &mut Bus) -> Result<u32, Trap> {
        let pc = self.r[15];
        // IntrWait: ao voltar do tratador, dorme de novo se a interrupcao esperada ainda nao veio
        if self.wait != 0 && pc == self.wait_pc && self.mode() == self.wait_mode {
            let got = bus.read16(0x0300_7FF8);
            if got & self.wait != 0 { bus.write16(0x0300_7FF8, got & !self.wait); self.wait = 0 }
            else { bus.halted = true; return Ok(1) }
        }
        if self.thumb() { let op = bus.read16(pc); self.r[15] = pc.wrapping_add(2); self.thumb_op(bus, pc, op as u32)? }
        else {
            let op = bus.read32(pc); self.r[15] = pc.wrapping_add(4);
            if op >> 28 != 0xF && self.cond(op >> 28) { self.arm_op(bus, pc, op)? }
        }
        Ok(1)
    }
    fn nz(&mut self, v: u32) { self.cpsr = self.cpsr & !(N | Z) | v & N | if v == 0 { Z } else { 0 } }
    fn flag(&mut self, f: u32, on: bool) { if on { self.cpsr |= f } else { self.cpsr &= !f } }
    fn carry(&self) -> u32 { (self.cpsr & C != 0) as u32 }
    /// Soma com carry; `set` atualiza NZCV. Subtracao = somar o complemento com carry 1.
    fn sum(&mut self, a: u32, b: u32, c: u32, set: bool) -> u32 {
        let (r, cf, v) = add(a, b, c);
        if set { self.nz(r); self.flag(C, cf); self.flag(V, v) }
        r
    }
    fn bx(&mut self, t: u32) { self.flag(T, t & 1 != 0); self.r[15] = t & if t & 1 != 0 { !1 } else { !3 } }
    /// Escreve registrador; em r15 o endereco e alinhado conforme o estado atual.
    fn put(&mut self, i: u32, v: u32) { self.r[i as usize] = if i == 15 { v & if self.thumb() { !1 } else { !3 } } else { v } }

    fn arm_op(&mut self, bus: &mut Bus, pc: u32, op: u32) -> Result<(), Trap> {
        let rn = op >> 16 & 15; let rd = op >> 12 & 15; let rs = op >> 8 & 15; let rm = op & 15;
        let bit = |n: u32| op >> n & 1 != 0;
        let reg = |c: &Cpu, i: u32| if i == 15 { pc.wrapping_add(8) } else { c.r[i as usize] };
        if op & 0x0FFF_FFF0 == 0x012F_FF10 { let t = reg(self, rm); self.bx(t) }
        else if op & 0x0FC0_00F0 == 0x90 { // MUL / MLA (Rd nos bits 16..19)
            let mut v = reg(self, rm).wrapping_mul(reg(self, rs));
            if bit(21) { v = v.wrapping_add(reg(self, rd)) }
            self.put(rn, v); if bit(20) { self.nz(v) }
        } else if op & 0x0F80_00F0 == 0x0080_0090 { // UMULL/UMLAL/SMULL/SMLAL
            let (a, b) = (reg(self, rm), reg(self, rs));
            let mut v = if bit(22) { (a as i32 as i64 * b as i32 as i64) as u64 } else { a as u64 * b as u64 };
            if bit(21) { v = v.wrapping_add((reg(self, rn) as u64) << 32 | reg(self, rd) as u64) }
            self.put(rd, v as u32); self.put(rn, (v >> 32) as u32);
            if bit(20) { self.flag(N, v >> 63 != 0); self.flag(Z, v == 0) }
        } else if op & 0x0FB0_0FF0 == 0x0100_0090 { // SWP / SWPB
            let a = reg(self, rn); let new = reg(self, rm);
            let old = if bit(22) { let o = bus.read8(a) as u32; bus.write8(a, new as u8); o } else { let o = ldr(bus, a); bus.write32(a, new); o };
            self.put(rd, old)
        } else if op & 0x0E00_0090 == 0x90 { // meia-palavra e byte com sinal
            let kind = op >> 5 & 3;
            if kind == 0 || (!bit(20) && kind != 1) { return Err(Trap::Unimpl { pc, op }) }
            let off = if bit(22) { op >> 4 & 0xF0 | op & 15 } else { reg(self, rm) };
            let base = reg(self, rn); let end = if bit(23) { base.wrapping_add(off) } else { base.wrapping_sub(off) };
            let a = if bit(24) { end } else { base };
            let store = if rd == 15 { pc.wrapping_add(12) } else { reg(self, rd) };
            if !bit(24) || bit(21) { self.put(rn, end) }
            if bit(20) { let v = ldx(bus, a, kind); self.put(rd, v) } else { bus.write16(a, store as u16) }
        } else if op & 0x0FBF_0FFF == 0x010F_0000 { // MRS
            let v = if bit(22) { self.spsr[bank(self.cpsr)] } else { self.cpsr }; self.put(rd, v)
        } else if op & 0x0FB0_FFF0 == 0x0120_F000 || op & 0x0FB0_F000 == 0x0320_F000 { // MSR
            let v = if bit(25) { (op & 0xFF).rotate_right(rs * 2) } else { reg(self, rm) };
            let mut mask = 0u32;
            for i in 0..4 { if bit(16 + i) { mask |= 0xFF << (8 * i) } }
            if bit(22) { let b = bank(self.cpsr); self.spsr[b] = self.spsr[b] & !mask | v & mask }
            else { if self.mode() == Mode::User as u32 { mask &= 0xFF00_0000 } mask &= !T; self.set_cpsr(self.cpsr & !mask | v & mask) }
        } else if op & 0x0C00_0000 == 0 { // processamento de dados
            let kind = op >> 21 & 15; let s = bit(20); let byreg = !bit(25) && bit(4);
            let rv = |c: &Cpu, i: u32| if i == 15 { pc.wrapping_add(if byreg { 12 } else { 8 }) } else { c.r[i as usize] };
            let cin = self.cpsr & C != 0;
            let (b, sc) = if bit(25) { let v = (op & 0xFF).rotate_right(rs * 2); (v, if rs == 0 { cin } else { v >> 31 != 0 }) }
                else { let n = if byreg { rv(self, rs) & 0xFF } else { op >> 7 & 31 }; shift(rv(self, rm), op >> 5 & 3, n, cin, !byreg) };
            let a = rv(self, rn); let c = cin as u32;
            let set = s && rd != 15;
            let v = match kind {
                0 | 8 => a & b, 1 | 9 => a ^ b, 12 => a | b, 13 => b, 14 => a & !b, 15 => !b,
                2 | 10 => self.sum(a, !b, 1, set), 3 => self.sum(b, !a, 1, set),
                4 | 11 => self.sum(a, b, 0, set), 5 => self.sum(a, b, c, set), 6 => self.sum(a, !b, c, set), _ => self.sum(b, !a, c, set),
            };
            if set && matches!(kind, 0 | 1 | 8 | 9 | 12..=15) { self.nz(v); self.flag(C, sc) }
            if s && rd == 15 { self.restore() }
            if !(8..=11).contains(&kind) { self.put(rd, v) }
        } else if op & 0x0C00_0000 == 0x0400_0000 { // LDR / STR
            if bit(25) && bit(4) { return Err(Trap::Unimpl { pc, op }) }
            let off = if bit(25) { shift(reg(self, rm), op >> 5 & 3, op >> 7 & 31, self.cpsr & C != 0, true).0 } else { op & 0xFFF };
            let base = reg(self, rn); let end = if bit(23) { base.wrapping_add(off) } else { base.wrapping_sub(off) };
            let a = if bit(24) { end } else { base };
            let store = if rd == 15 { pc.wrapping_add(12) } else { reg(self, rd) };
            if !bit(24) || bit(21) { self.put(rn, end) }
            if bit(20) { let v = if bit(22) { bus.read8(a) as u32 } else { ldr(bus, a) }; self.put(rd, v) }
            else if bit(22) { bus.write8(a, store as u8) } else { bus.write32(a, store) }
        } else if op & 0x0E00_0000 == 0x0800_0000 { // LDM / STM
            self.block(bus, pc.wrapping_add(12), rn, op & 0xFFFF, bit(24), bit(23), bit(22), bit(21), bit(20))
        } else if op & 0x0E00_0000 == 0x0A00_0000 { // B / BL
            if bit(24) { self.r[14] = pc.wrapping_add(4) }
            self.r[15] = pc.wrapping_add(8).wrapping_add(((op << 8) as i32 >> 6) as u32);
        } else if op & 0x0F00_0000 == 0x0F00_0000 { self.swi(bus, pc, op >> 16 & 0xFF)? }
        else { return Err(Trap::Unimpl { pc, op }) }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn block(&mut self, bus: &mut Bus, pc_store: u32, rn: u32, mut list: u32, pre: bool, up: bool, s: bool, wb: bool, load: bool) {
        let mut n = list.count_ones();
        if n == 0 { list = 1 << 15; n = 16 } // lista vazia: transfere r15 e anda 0x40
        let base = self.r[rn as usize];
        let end = if up { base.wrapping_add(n * 4) } else { base.wrapping_sub(n * 4) };
        let mut a = if up { base } else { end };
        if pre == up { a = a.wrapping_add(4) }
        let old = self.mode();
        let user = s && !(load && list & 0x8000 != 0);
        if user { self.switch(Mode::Sys as u32) }
        if load && wb { self.r[rn as usize] = end }
        for i in 0..16 {
            if list & 1 << i == 0 { continue }
            if load { let v = bus.read32(a); if i == 15 && s { self.restore() } self.put(i, v) }
            else { let v = if i == 15 { pc_store } else { self.r[i as usize] }; bus.write32(a, v); if wb { self.r[rn as usize] = end } }
            a = a.wrapping_add(4);
        }
        if user { self.switch(old) }
    }

    fn thumb_op(&mut self, bus: &mut Bus, pc: u32, op: u32) -> Result<(), Trap> {
        let rd = op & 7; let rs = op >> 3 & 7; let ro = op >> 6 & 7; let r8 = op >> 8 & 7;
        let imm5 = op >> 6 & 31; let imm8 = op & 0xFF;
        let pc4 = pc.wrapping_add(4);
        let (vd, vs) = (self.r[rd as usize], self.r[rs as usize]);
        let bit = |n: u32| op >> n & 1 != 0;
        match op >> 11 {
            0..=2 => { let (v, c) = shift(vs, op >> 11, imm5, self.cpsr & C != 0, true); self.nz(v); self.flag(C, c); self.put(rd, v) }
            3 => { let b = if bit(10) { ro } else { self.r[ro as usize] };
                   let v = if bit(9) { self.sum(vs, !b, 1, true) } else { self.sum(vs, b, 0, true) }; self.put(rd, v) }
            4 => { self.nz(imm8); self.put(r8, imm8) }
            5 => { self.sum(self.r[r8 as usize], !imm8, 1, true); }
            6 => { let v = self.sum(self.r[r8 as usize], imm8, 0, true); self.put(r8, v) }
            7 => { let v = self.sum(self.r[r8 as usize], !imm8, 1, true); self.put(r8, v) }
            8 if !bit(10) => {
                let kind = op >> 6 & 15; let c = self.carry(); let cin = c != 0;
                let v = match kind {
                    0 | 8 => vd & vs, 1 => vd ^ vs, 12 => vd | vs, 14 => vd & !vs, 15 => !vs,
                    2 | 3 | 4 | 7 => { let (v, cf) = shift(vd, if kind == 7 { 3 } else { kind - 2 }, vs & 0xFF, cin, false); self.flag(C, cf); v }
                    5 => self.sum(vd, vs, c, true), 6 => self.sum(vd, !vs, c, true), 9 => self.sum(0, !vs, 1, true),
                    10 => self.sum(vd, !vs, 1, true), 11 => self.sum(vd, vs, 0, true), _ => vd.wrapping_mul(vs),
                };
                self.nz(v); if !matches!(kind, 8 | 10 | 11) { self.put(rd, v) }
            }
            8 => { // registradores altos e BX
                let d = rd | (op >> 4 & 8); let s = op >> 3 & 15;
                let val = |c: &Cpu, i: u32| if i == 15 { pc4 } else { c.r[i as usize] };
                let (a, b) = (val(self, d), val(self, s));
                match op >> 8 & 3 { 0 => self.put(d, a.wrapping_add(b)), 1 => { self.sum(a, !b, 1, true); } 2 => self.put(d, b), _ => self.bx(b) }
            }
            9 => { let v = ldr(bus, (pc4 & !2).wrapping_add(imm8 * 4)); self.put(r8, v) }
            10 | 11 => { // deslocamento por registrador
                let a = vs.wrapping_add(self.r[ro as usize]);
                match op >> 9 & 7 {
                    0 => bus.write32(a, vd), 1 => bus.write16(a, vd as u16), 2 => bus.write8(a, vd as u8),
                    3 => { let v = ldx(bus, a, 2); self.put(rd, v) }
                    4 => { let v = ldr(bus, a); self.put(rd, v) }
                    5 => { let v = ldx(bus, a, 1); self.put(rd, v) }
                    6 => { let v = bus.read8(a) as u32; self.put(rd, v) }
                    _ => { let v = ldx(bus, a, 3); self.put(rd, v) }
                }
            }
            12 => bus.write32(vs.wrapping_add(imm5 * 4), vd),
            13 => { let v = ldr(bus, vs.wrapping_add(imm5 * 4)); self.put(rd, v) }
            14 => bus.write8(vs.wrapping_add(imm5), vd as u8),
            15 => { let v = bus.read8(vs.wrapping_add(imm5)) as u32; self.put(rd, v) }
            16 => bus.write16(vs.wrapping_add(imm5 * 2), vd as u16),
            17 => { let v = ldx(bus, vs.wrapping_add(imm5 * 2), 1); self.put(rd, v) }
            18 => bus.write32(self.r[13].wrapping_add(imm8 * 4), self.r[r8 as usize]),
            19 => { let v = ldr(bus, self.r[13].wrapping_add(imm8 * 4)); self.put(r8, v) }
            20 => self.put(r8, (pc4 & !2).wrapping_add(imm8 * 4)),
            21 => self.put(r8, self.r[13].wrapping_add(imm8 * 4)),
            22 | 23 if op & 0xFF00 == 0xB000 => { let o = (op & 0x7F) * 4; self.r[13] = if bit(7) { self.r[13].wrapping_sub(o) } else { self.r[13].wrapping_add(o) } }
            22 if op & 0xF600 == 0xB400 => self.block(bus, pc4, 13, imm8 | (op & 0x100) << 6, true, false, false, true, false), // PUSH
            23 if op & 0xF600 == 0xB400 => self.block(bus, pc4, 13, imm8 | (op & 0x100) << 7, false, true, false, true, true),  // POP
            24 => self.block(bus, pc4, r8, imm8, false, true, false, true, false),
            25 => self.block(bus, pc4, r8, imm8, false, true, false, true, true),
            26 | 27 => {
                let c = op >> 8 & 15;
                if c == 15 { self.swi(bus, pc, imm8)? }
                else if c == 14 { return Err(Trap::Unimpl { pc, op }) }
                else if self.cond(c) { self.r[15] = pc4.wrapping_add((imm8 as i8 as i32 * 2) as u32) }
            }
            28 => self.r[15] = pc4.wrapping_add(((op << 21) as i32 >> 20) as u32),
            30 => self.r[14] = pc4.wrapping_add(((op << 21) as i32 >> 9) as u32),
            31 => { let t = self.r[14].wrapping_add((op & 0x7FF) * 2); self.r[14] = pc.wrapping_add(2) | 1; self.r[15] = t & !1 }
            _ => return Err(Trap::Unimpl { pc, op }),
        }
        Ok(())
    }

    /// BIOS em alto nivel: so as chamadas abaixo; as de espera voltam na hora (ainda nao ha IRQ).
    /// Entra na excecao de IRQ, se IME e o bit I deixarem.
    pub fn irq(&mut self, bus: &mut Bus) {
        if bus.io16(crate::hw::IME) & 1 == 0 || self.cpsr & 0x80 != 0 { return }
        let (old, ret) = (self.cpsr, self.r[15].wrapping_add(4));
        self.switch(Mode::Irq as u32);
        self.spsr[bank(Mode::Irq as u32)] = old;
        self.r[14] = ret;
        self.cpsr = self.cpsr & !T | 0x80;
        self.r[15] = 0x18;
    }
    fn swi(&mut self, bus: &mut Bus, pc: u32, n: u32) -> Result<(), Trap> {
        match n {
            9 => { let r = crate::bios::arctan(self.r[0] as i32); self.r[0] = r as u32; }
            10 => { let r = crate::bios::arctan2(self.r[0] as i32, self.r[1] as i32); self.r[0] = r; }
            13 => self.r[0] = 0xBAAE_187F, // checksum da BIOS do GBA
            16 => crate::bios::bit_unpack(bus, self.r[0], self.r[1], self.r[2]),
            19 => crate::bios::huff(bus, self.r[0], self.r[1]),
            22 | 23 => crate::bios::diff(bus, self.r[0], self.r[1], false, n == 23),
            24 => crate::bios::diff(bus, self.r[0], self.r[1], true, false),
            1 | 3 | 0x19..=0x2A => {} // reset de RAM, dormir e som: ignorados
            2 => bus.halted = true,
            4 | 5 => {
                let (discard, mask) = if n == 5 { (1, 1) } else { (self.r[0], self.r[1] as u16) };
                if discard != 0 { let got = bus.read16(0x0300_7FF8); bus.write16(0x0300_7FF8, got & !mask) }
                bus.write16(0x0400_0208, 1);
                self.wait = mask; self.wait_pc = self.r[15]; self.wait_mode = self.mode();
                bus.halted = true;
            }
            14 => crate::bios::bg_affine(bus, self.r[0], self.r[1], self.r[2]),
            15 => crate::bios::obj_affine(bus, self.r[0], self.r[1], self.r[2], self.r[3]),
            17 | 18 => crate::bios::lz77(bus, self.r[0], self.r[1], n == 18),
            20 | 21 => crate::bios::rle(bus, self.r[0], self.r[1], n == 21),
            6 | 7 => {
                let (mut a, mut b) = (self.r[0] as i32, self.r[1] as i32);
                if n == 7 { core::mem::swap(&mut a, &mut b) }
                if b == 0 { return Err(Trap::Swi { pc, n }) }
                let q = a.wrapping_div(b);
                self.r[0] = q as u32; self.r[1] = a.wrapping_rem(b) as u32; self.r[3] = q.unsigned_abs();
            }
            8 => { let v = self.r[0]; let mut r = 0u32; for i in (0..16).rev() { let t = r | 1 << i; if t as u64 * t as u64 <= v as u64 { r = t } } self.r[0] = r }
            11 | 12 => { // CpuSet / CpuFastSet
                let (src, dst, ctl) = (self.r[0], self.r[1], self.r[2]);
                let fill = ctl & 1 << 24 != 0; let word = n == 12 || ctl & 1 << 26 != 0;
                let mut count = ctl & 0x1F_FFFF; if n == 12 { count = (count + 7) & !7 }
                let size = if word { 4 } else { 2 };
                for i in 0..count {
                    let s = src.wrapping_add(if fill { 0 } else { i * size }); let d = dst.wrapping_add(i * size);
                    if word { let v = bus.read32(s); bus.write32(d, v) } else { let v = bus.read16(s); bus.write16(d, v) }
                }
            }
            _ => return Err(Trap::Swi { pc, n }),
        }
        Ok(())
    }
}
impl Default for Cpu { fn default() -> Cpu { Cpu::new() } }
#[cfg(test)] mod t {
    use super::*;
    fn run(ops: &[u32], n: usize) -> (Cpu, Bus, Result<u32, Trap>) {
        let mut b = Bus::new(&crate::t::rom(ops)); let mut c = Cpu::new(); let mut r = Ok(0);
        for _ in 0..n { r = c.step(&mut b); if r.is_err() { break } } (c, b, r)
    }
    #[test] fn reset() { let c = Cpu::new(); assert_eq!((c.mode(), c.r[13], c.r[15], c.thumb()), (0x1F, 0x0300_7F00, 0x0800_0000, false)); }
    #[test] fn branch_e_link() {
        let (c, _, r) = run(&[0xEB00_0002], 1); // bl +8 -> alvo 0x08000010
        assert!(r.is_ok()); assert_eq!((c.r[15], c.r[14]), (0x0800_0010, 0x0800_0004));
        let (c, ..) = run(&[0xEAFF_FFFE], 3); assert_eq!(c.r[15], 0x0800_0000); // b . fica no proprio endereco
    }
    #[test] fn condicao_pula() { let (c, ..) = run(&[0x0A00_0010], 1); assert_eq!(c.r[15], 0x0800_0004); } // beq com Z=0
    #[test] fn bx_thumb() {
        let mut b = Bus::new(&crate::t::rom(&[0xE12F_FF10])); let mut c = Cpu::new(); c.r[0] = 0x0800_0101; // bx r0
        assert!(c.step(&mut b).is_ok()); assert!(c.thumb()); assert_eq!(c.r[15], 0x0800_0100);
        
    }
    #[test] fn bancos() {
        let mut c = Cpu::new(); c.set_mode(Mode::Irq); assert_eq!(c.r[13], 0x0300_7FA0);
        c.r[13] = 0x1111; c.set_mode(Mode::Sys); assert_eq!(c.r[13], 0x0300_7F00); c.set_mode(Mode::Irq); assert_eq!(c.r[13], 0x1111);
    }
    /// Programa montado com arm-none-eabi-as: ALU, LDM/STM, MUL, halfword, BL/BX e depois Thumb.
    #[test] fn programa_arm_e_thumb() {
        const P: [u32; 32] = [0xE3A00000, 0xE3A0100A, 0xE0800001, 0xE2511001, 0x1AFFFFFC, 0xE3A04402, 0xE3E02000, 0xE8A40007, 0xE93400E0, 0xE0080090, 0xE08A9292, 0xE1D4B0F8, 0xE1B030A2, 0xE2A33000, 0xE5A40004, 0xE414C004, 0xEB000002, 0xE0800001, 0xE28F100D, 0xE12FFF11, 0xE92D4001, 0xE3A01064, 0xE8BD8001, 0x01092107, 0xF000B402, 0xBC08F808, 0x1092424A, 0x42994690, 0x2601DB00, 0xB510E7FE, 0x19092405, 0x46C0BD10];
        let mut r = crate::t::rom(&[]); r.resize(0x200, 0);
        // o programa passa do cabecalho: aqui so a CPU roda, sem validar o cartucho
        for (i, w) in P.iter().enumerate() { r[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes()) }
        let mut b = Bus::new(&r); let mut c = Cpu::new();
        for _ in 0..200 { c.step(&mut b).unwrap(); }
        assert_eq!((c.r[0], c.r[5], c.r[6], c.r[7]), (155, 55, 1, 0xFFFF_FFFF));
        assert_eq!((c.r[9], c.r[10], c.r[11], c.r[12]), (1, 0xFFFF_FFFE, 0xFFFF_FFFF, 55));
        assert_eq!((c.r[1], c.r[2], c.r[3], c.r[4]), (117, (-30i32) as u32, 112, 0x0200_0000));
        assert_eq!((c.r[8], c.r[13], c.thumb()), ((-30i32) as u32, 0x0300_7F00, true));
    }
    #[test] fn swi_divisao() {
        let mut b = Bus::new(&crate::t::rom(&[0xEF06_0000])); let mut c = Cpu::new(); c.r[0] = (-7i32) as u32; c.r[1] = 2;
        c.step(&mut b).unwrap(); assert_eq!((c.r[0] as i32, c.r[1] as i32, c.r[3]), (-3, -1, 3));
    }
}
