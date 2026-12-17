//! Etapa 2: TX/RX do BCM5788 (classe 5705, PCI), por polling (INTx mascarada). Sequencia e offsets conferidos com o
//! driver `bge` do FreeBSD (if_bge.c / if_bgereg.h), so o ramo 5705 sem PCIe/jumbo. Fisico == virtual no Ferrix.
use core::ptr::{addr_of, addr_of_mut, read_volatile, write_volatile};

pub const RX_N: usize = 64;          // buffers postados (o anel do chip tem 512 entradas)
const STD: usize = 512; const TXN: usize = 512; const RET: usize = 512; const TXB: usize = 32; pub const BUF: usize = 1536;

pub trait Bus {
    fn r(&self, off: usize) -> u32;  fn w(&mut self, off: usize, v: u32);       // registradores (BAR0)
    fn cr(&self, off: u8) -> u32;    fn cw(&mut self, off: u8, v: u32);         // configuracao PCI
    fn delay_us(&self, us: u32);
    fn fence(&self) { core::sync::atomic::fence(core::sync::atomic::Ordering::SeqCst) }
}

#[repr(C)] #[derive(Clone, Copy)] pub struct TxBd { pub hi: u32, pub lo: u32, pub flags: u16, pub len: u16, pub vlan: u16, pub mss: u16 }
#[repr(C)] #[derive(Clone, Copy)] pub struct RxBd { pub hi: u32, pub lo: u32, pub len: u16, pub idx: u16, pub flags: u16, pub ty: u16, pub csum: [u16; 2], pub vlan: u16, pub err: u16, pub rsvd: u32, pub opaque: u32 }
#[repr(C, align(4096))]
pub struct Rings {
    pub std: [RxBd; STD], pub ret: [RxBd; RET], pub tx: [TxBd; TXN], pub status: [u32; 8],
    pub rxbuf: [[u8; BUF]; RX_N], pub txbuf: [[u8; BUF]; TXB],
}

pub struct Nic<B: Bus> { pub bus: B, r: *mut Rings, tx_prod: usize, ret_cons: usize, std_prod: usize }

const PCI_CMD: u8 = 0x04; const PCI_MISC: u8 = 0x68; const PCI_DMARW: u8 = 0x6C; const WIN_BASE: u8 = 0x7C; const WIN_DATA: u8 = 0x84;
const MISC_INIT: u32 = 0x9B;                              // clear INTA, mascara INTx, word swap, acesso indireto, PCISTATE RW
const FW_MB: u32 = 0xB50; const FW_MAGIC: u32 = 0x4B65_7654;
const MODE_CTL: u32 = 0x0001_0000 | 0x0002_0000 | 0x0010_0000 | 0x0080_0000 | 0x34;   // stack up, BDs no host, sem pseudo-csum, swap
const MBX_IRQ: usize = 0x204; const MBX_STD: usize = 0x26C; const MBX_RET: usize = 0x284; const MBX_TX: usize = 0x304;

/// Tira a placa de D3 (capability PCI Power Management). Devolve o estado anterior (0 = D0); em D3 o MMIO nao responde.
pub fn power_up<B: Bus>(b: &mut B) -> u8 {
    let mut p = (b.cr(0x34) & 0xFC) as u8;
    for _ in 0..16 {
        if p < 0x40 { break }
        let v = b.cr(p);
        if v & 0xFF == 1 {
            let cs = b.cr(p + 4);
            if cs & 3 != 0 { b.cw(p + 4, cs & !3); b.delay_us(10_000) }
            return (cs & 3) as u8;
        }
        p = ((v >> 8) & 0xFC) as u8;
    }
    0
}
fn pa<T>(p: *const T) -> u32 { p as usize as u32 }

impl<B: Bus> Nic<B> {
    /// `r` precisa apontar para uma `Rings` zerada, contigua e que viva para sempre.
    pub unsafe fn new(bus: B, r: *mut Rings) -> Nic<B> { Nic { bus, r, tx_prod: 0, ret_cons: 0, std_prod: 0 } }

    fn mem_w(&mut self, addr: u32, v: u32) { self.bus.cw(WIN_BASE, addr); self.bus.cw(WIN_DATA, v); self.bus.cw(WIN_BASE, 0); }
    fn mem_r(&mut self, addr: u32) -> u32 { self.bus.cw(WIN_BASE, addr); let v = self.bus.cr(WIN_DATA); self.bus.cw(WIN_BASE, 0); v }
    fn wait(&self, off: usize, mask: u32, want: u32) -> bool {
        for _ in 0..10_000 { if self.bus.r(off) & mask == want { return true } self.bus.delay_us(10) } false
    }

    /// MAC que o bootcode deixa na SRAM (assinatura "HK"), para quando o registrador MAC esta vazio.
    pub fn sram_mac(&mut self) -> Option<[u8; 6]> {
        self.bus.cw(PCI_MISC, MISC_INIT);
        let (h, l) = (self.mem_r(0x0C14), self.mem_r(0x0C18));
        if h >> 16 != 0x484B { return None }
        let (h, l) = ((h as u16).to_be_bytes(), l.to_be_bytes());
        Some([h[0], h[1], l[0], l[1], l[2], l[3]])
    }

    /// Reinicia o chip e liga os aneis. `mac` deve ter sido lido ANTES (o reset recarrega da NVRAM).
    pub fn init(&mut self, mac: [u8; 6]) -> Result<(), &'static str> {
        let cmd = self.bus.cr(PCI_CMD) & 0xFFFF;
        self.bus.cw(PCI_MISC, MISC_INIT);
        self.mem_w(FW_MB, FW_MAGIC);                                       // pede ao bootcode para avisar quando terminar
        self.bus.w(0x6804, 0x0400_0000 | (65 << 1) | 1);                   // MISC_CFG: reset do nucleo (mantem o PHY)
        self.bus.delay_us(2000);
        self.bus.cw(PCI_MISC, MISC_INIT); self.bus.cw(PCI_CMD, cmd | 0x06);
        self.bus.w(0x4000, 2); self.bus.w(0x6800, MODE_CTL);               // arbitro de memoria + swap
        self.bus.w(0x400, 0); self.bus.delay_us(40);
        for _ in 0..1000 { if self.mem_r(FW_MB) == !FW_MAGIC { break } self.bus.delay_us(1000) } // sem bootcode: segue mesmo assim
        self.bus.cw(PCI_MISC, MISC_INIT);
        self.bus.cw(PCI_DMARW, (6 << 24) | (7 << 28) | (7 << 16) | (7 << 19));
        self.bus.w(0x6804, 65 << 1);                                       // timer de 66 MHz
        self.bus.w(MBX_IRQ, 1);                                            // sem interrupcao: polling

        // gerenciador de buffers e filas
        for (o, v) in [(0x4410, 0), (0x4414, 0x10), (0x4418, 0x60), (0x4434, 5), (0x4438, 10), (0x4400, 0x12)] { self.bus.w(o, v) }
        if !self.wait(0x4400, 2, 2) { return Err("tg3: buffer manager nao ligou") }
        self.bus.w(0x5C00, 0xFFFF_FFFF); self.bus.w(0x5C00, 0);

        let r = self.r;
        unsafe {
            for i in 0..RX_N { self.post(i as u16); }
            // anel de recepcao padrao (512 entradas, NIC addr 0x6000)
            self.bus.w(0x2450, 0); self.bus.w(0x2454, pa(addr_of!((*r).std))); self.bus.w(0x2458, (512u32) << 16); self.bus.w(0x245C, 0x6000);
            self.bus.w(0x2C18, 8);
            // RCBs ficam na SRAM, vistos pela janela de memoria em BAR0+0x8000
            for (o, v) in [(0x8100, 0), (0x8104, pa(addr_of!((*r).tx))), (0x8108, (TXN as u32) << 16), (0x810C, 0x4000),
                           (0x8200, 0), (0x8204, pa(addr_of!((*r).ret))), (0x8208, (RET as u32) << 16), (0x820C, 0)] { self.bus.w(o, v) }
        }
        self.bus.w(MBX_TX, 0); self.bus.w(MBX_RET, 0);
        // MAC
        let lo = u32::from_be_bytes([0, 0, mac[0], mac[1]]); let hi = u32::from_be_bytes([mac[2], mac[3], mac[4], mac[5]]);
        for i in 0..4 { self.bus.w(0x410 + i * 8, lo); self.bus.w(0x414 + i * 8, hi); }
        self.bus.w(0x438, mac.iter().map(|&b| b as u32).sum::<u32>() & 0x3FF);
        self.bus.w(0x464, 0x2620); self.bus.w(0x43C, 1522);
        for (o, v) in [(0x500, 0x08), (0x2010, 0x181), (0x2018, 0x007F_FFFF), (0x2014, 1)] { self.bus.w(o, v) }
        // coalescencia: o chip grava o status block na RAM
        self.bus.w(0x3C00, 0); if !self.wait(0x3C00, 2, 0) { return Err("tg3: host coalescing nao parou") }
        for (o, v) in [(0x3C08, 150), (0x3C0C, 150), (0x3C10, 1), (0x3C14, 10)] { self.bus.w(o, v) }
        self.bus.w(0x3C44, 0xB00); self.bus.w(0x3C38, 0); self.bus.w(0x3C3C, unsafe { pa(addr_of!((*r).status)) });
        self.bus.w(0x3C00, 0x102);
        self.bus.w(0x3000, 6); self.bus.w(0x2000, 2);
        self.bus.w(0x400, 0x00E0_0000 | 8);                                // DMA TX/RX/FRMHDR, porta GMII
        self.bus.w(0x4C00, 0x3FE); self.bus.delay_us(40);
        self.bus.w(0x4800, 0x3FE); self.bus.delay_us(40);
        for o in [0x2800, 0x2C00, 0x2400, 0x3800, 0x1C00, 0x1000] { self.bus.w(o, if o == 0x2400 { 2 } else { 6 }) }
        self.bus.w(0x0C00, 6); self.bus.w(0x1800, 6); self.bus.w(0x1400, 6);
        self.bus.w(0x0C0C, 0x007F_FFFF); self.bus.w(0x0C08, 1);
        // liga o MAC
        self.bus.w(0x45C, 2); self.bus.delay_us(100);
        self.bus.w(0x468, 2); self.bus.delay_us(10);
        self.bus.w(0x504, 2);
        self.bus.w(MBX_STD, self.std_prod as u32);
        Ok(())
    }

    /// Ajusta a porta do MAC ao que o PHY negociou (`aux` = registrador 0x19 do PHY Broadcom).
    pub fn set_speed(&mut self, aux: u16) {
        let sp = (aux >> 8) & 7;
        let port = if sp >= 6 { 8 } else { 4 };
        let half = if matches!(sp, 1 | 3 | 6) { 2 } else { 0 };
        let v = (self.bus.r(0x400) & !0x0E) | port | half;
        self.bus.w(0x400, v);
    }

    unsafe fn post(&mut self, buf: u16) {
        let r = self.r; let p = self.std_prod;
        let bd = RxBd { hi: 0, lo: pa(addr_of!((*r).rxbuf[buf as usize])), len: BUF as u16, idx: buf, flags: 4, ty: 0, csum: [0; 2], vlan: 0, err: 0, rsvd: 0, opaque: 0 };
        write_volatile(addr_of_mut!((*r).std[p]), bd);
        self.std_prod = (p + 1) % STD;
    }

    /// (rx_prod, tx_cons) do status block.
    fn idx(&self) -> (usize, usize) {
        let v = unsafe { read_volatile(addr_of!((*self.r).status[4])) };
        ((v & 0xFFFF) as usize % RET, (v >> 16) as usize % TXN)
    }

    /// Envia um quadro. false = anel cheio ou quadro grande demais (a pilha retransmite).
    pub fn send(&mut self, f: &[u8]) -> bool {
        let used = (self.tx_prod + TXN - self.idx().1) % TXN;
        if f.len() > BUF || used >= TXB - 1 { return false }
        let (r, p) = (self.r, self.tx_prod);
        unsafe {
            let b = addr_of_mut!((*r).txbuf[p % TXB]);        // TXN e multiplo de TXB
            core::ptr::copy_nonoverlapping(f.as_ptr(), b as *mut u8, f.len());
            write_volatile(addr_of_mut!((*r).tx[p]), TxBd { hi: 0, lo: pa(b), flags: 4, len: f.len() as u16, vlan: 0, mss: 0 });
        }
        self.tx_prod = (p + 1) % TXN;
        self.bus.fence(); self.bus.w(MBX_TX, self.tx_prod as u32);
        true
    }

    /// Copia o proximo quadro recebido (sem o CRC) e devolve o buffer ao chip.
    pub fn recv(&mut self, out: &mut [u8]) -> Option<usize> {
        loop {
            if self.ret_cons == self.idx().0 { return None }
            let r = self.r;
            let bd = unsafe { read_volatile(addr_of!((*r).ret[self.ret_cons])) };
            self.ret_cons = (self.ret_cons + 1) % RET;
            let i = bd.idx as usize;
            let n = (bd.len as usize).saturating_sub(4);
            let ok = bd.flags & 0x400 == 0 && i < RX_N && n >= 14 && n <= out.len() && n <= BUF;
            if ok { unsafe { core::ptr::copy_nonoverlapping(addr_of!((*r).rxbuf[i]) as *const u8, out.as_mut_ptr(), n) } }
            if i < RX_N { unsafe { self.post(i as u16) } }
            self.bus.w(MBX_RET, self.ret_cons as u32);
            self.bus.fence(); self.bus.w(MBX_STD, self.std_prod as u32);
            if ok { return Some(n) }
        }
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::{boxed::Box, collections::HashMap, vec::Vec};
    #[derive(Default)] struct Sim { reg: HashMap<usize, u32>, cfg: HashMap<u8, u32>, sram: HashMap<u32, u32>, log: Vec<usize> }
    impl Bus for Sim {
        fn r(&self, o: usize) -> u32 { *self.reg.get(&o).unwrap_or(&0) }
        fn w(&mut self, o: usize, v: u32) { self.reg.insert(o, v); self.log.push(o);
            if o == 0x6804 && v & 1 != 0 { self.sram.insert(FW_MB, !FW_MAGIC); } }          // bootcode responde ao reset
        fn cr(&self, o: u8) -> u32 { if o == WIN_DATA { *self.sram.get(self.cfg.get(&WIN_BASE).unwrap_or(&0)).unwrap_or(&0) } else { *self.cfg.get(&o).unwrap_or(&0) } }
        fn cw(&mut self, o: u8, v: u32) { if o == WIN_DATA { let b = *self.cfg.get(&WIN_BASE).unwrap_or(&0); self.sram.insert(b, v); } self.cfg.insert(o, v); }
        fn delay_us(&self, _: u32) {}
    }
    fn zeroed() -> Box<Rings> { unsafe { let l = std::alloc::Layout::new::<Rings>(); Box::from_raw(std::alloc::alloc_zeroed(l) as *mut Rings) } }
    #[test] fn formatos() { assert_eq!((core::mem::size_of::<TxBd>(), core::mem::size_of::<RxBd>()), (16, 32)); }
    #[test] fn acorda_de_d3_e_le_mac_da_sram() {
        let mut s = Sim::default();
        s.cfg.insert(0x34, 0x48); s.cfg.insert(0x48, 0x5001); s.cfg.insert(0x4C, 0x2003);
        assert_eq!(power_up(&mut s), 3); assert_eq!(s.cr(0x4C), 0x2000); assert_eq!(power_up(&mut s), 0);
        s.sram.insert(0x0C14, 0x484B_0011); s.sram.insert(0x0C18, 0x2233_4455);
        let mut m = zeroed(); let r: *mut Rings = &mut *m;
        assert_eq!(unsafe { Nic::new(s, r) }.sram_mac(), Some([0, 0x11, 0x22, 0x33, 0x44, 0x55]));
    }
    #[test] fn init_tx_rx() {
        let mut m = zeroed(); let r: *mut Rings = &mut *m;
        let mut n = unsafe { Nic::new(Sim::default(), r) };
        n.init([0, 0x11, 0x22, 0x33, 0x44, 0x55]).unwrap();
        assert_eq!(n.bus.r(0x410), 0x0011); assert_eq!(n.bus.r(0x414), 0x2233_4455);
        assert_eq!(n.bus.r(MBX_STD), RX_N as u32); assert_eq!(n.bus.r(MBX_IRQ), 1);
        assert!(n.send(&[7; 60])); assert_eq!(n.bus.r(MBX_TX), 1);
        assert_eq!(unsafe { (*r).tx[0].len }, 60);
        for _ in 1..TXB - 1 { assert!(n.send(&[7; 60])) }
        assert!(!n.send(&[7; 60]));                                        // cheio
        unsafe { (*r).status[4] = ((TXB as u32 - 1) << 16) }; assert!(n.send(&[7; 60]));
        let mut out = [0u8; 1600];
        assert_eq!(n.recv(&mut out), None);
        // o "chip" entrega 70 quadros (mais que RX_N): buffers precisam ser reciclados
        for k in 0..70usize {
            let i = k % RX_N;
            unsafe { (*r).rxbuf[i][0] = k as u8; (*r).ret[k] = RxBd { len: 64, idx: i as u16, flags: 4, ..(*r).std[0] }; (*r).status[4] = (k + 1) as u32 | ((TXB as u32) << 16); }
            assert_eq!(n.recv(&mut out), Some(60)); assert_eq!(out[0], k as u8);
        }
        assert_eq!(n.bus.r(MBX_STD), (RX_N + 70) as u32); assert_eq!(n.bus.r(MBX_RET), 70);
    }
}
