//! Drivers internos como modulos. Modelo para um driver novo: um `kmodule!` com a tabela PCI, um `init` e (opcional) um `test`.
use crate::{hal::KHal, kapi::PciDev, kmod::{Kind, Module, PciMatch}, kmodule, pit, arch, sync::IrqLock};
use alloc::{format, string::{String, ToString}};

// ---- video: VIA Chrome9 HC3 (HP 2133) ----
struct G(viachrome9::hw::Gpu);
unsafe impl Send for G {}
static GPU: IrqLock<Option<G>> = IrqLock::new(None);
fn video_init(d: Option<PciDev>) -> Result<String, String> {
    let d = d.ok_or("sem dispositivo")?;
    let g = viachrome9::hw::Gpu::init_limited(&mut KHal, viachrome9::PciAddr { bus: d.bus, dev: d.dev, func: d.func }, 16 << 20).map_err(|e| e.to_string())?;
    let info = format!("{:04x}:{:04x} fb {} MiB, mmio {} KiB", d.vendor, d.device, g.fb_len >> 20, g.mmio_len >> 10);
    GPU.lock(|s| *s = Some(G(g))); Ok(info)
}
fn video_test() -> Result<String, String> {
    GPU.lock(|s| {
        let g = &s.as_ref().ok_or("GPU nao iniciada")?.0;
        if g.fb_len < 8192 { return Err("framebuffer pequeno demais".to_string()) }
        let p = unsafe { g.fb.add(g.fb_len - 4096) } as *mut u32;          // ultima pagina do fb: leitura/escrita e restaura
        let old = unsafe { p.read_volatile() };
        unsafe { p.write_volatile(0xA55A_5AA5) }; let back = unsafe { p.read_volatile() }; unsafe { p.write_volatile(old) };
        if back == 0xA55A_5AA5 { Ok("memoria de video: leitura/escrita ok".to_string()) } else { Err(format!("memoria de video leu {:#x}", back)) }
    })
}
kmodule!(VIACHROME9, Module { name: "viachrome9", kind: Kind::Video, prio: 10, pci: &[PciMatch { vendor: 0x1106, device: 0x3371, class: 0xFFFF }], init: video_init, test: Some(video_test) });

// ---- som: HD Audio (HP 2133: VIA + codec ADI) ----
fn audio_init(d: Option<PciDev>) -> Result<String, String> {
    let d = d.ok_or("sem dispositivo")?;
    Ok(format!("HDA {:04x}:{:04x}{}", d.vendor, d.device, if d.vendor == hda2133::VIA_VENDOR { "" } else { " (nao e VIA: so o teste por alto-falante do PC)" }))
}
static DUMPED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
fn audio_test() -> Result<String, String> {
    let mut h = KHal;
    let mut a = hda2133::audio::Audio::start(&mut h, hda2133::pcm::Format::CD).map_err(|e| e.to_string())?;
    let k = a.codec;
    crate::kprintln!("codec {:08X}: dac {:#04x} pino {:#04x} ctl {:#04x} eapd {}", k.vendor, k.dac, k.pin, k.pin_ctl, k.eapd as u8);
    if !DUMPED.swap(true, core::sync::atomic::Ordering::SeqCst) { if let Err(e) = a.dump(&h) { crate::kprintln!("dump do codec falhou: {}", e) } }   // so na 1a vez (vai para o log persistente)
    // SEM FONE: so o pino 0x16 (alto-falante) ligado; varre EAPD/BTL (0..3) x GPIO1 (0/1). Anote a fase em que o ALTO-FALANTE tocar.
    let mut fase = 0;
    for eapd in 0u8..4 {
        for g1 in [0u8, 2] {
            fase += 1;
            crate::kprint!("fase {}: 0x16 eapd {} gpio1 {} ", fase, eapd, g1 >> 1);
            a.abre_tudo(&h, 8).map_err(|e| e.to_string())?;
            a.set_eapd(&h, 0x16, eapd).map_err(|e| e.to_string())?;
            a.set_gpio(&h, 0x02, g1).map_err(|e| e.to_string())?;
            a.tone(&h, 440, 12000).map_err(|e| e.to_string())?;
            let t0 = pit::ticks();
            while pit::ticks().wrapping_sub(t0) < 80 { arch::hlt(); if pit::ticks().wrapping_sub(t0) % 25 == 0 { crate::kprint!(".") } }
            crate::kprintln!();
            if fase == 1 { if let Err(e) = a.diag(&h) { crate::kprintln!("diag falhou: {}", e) } }
        }
    }
    // Fases 9-14: o que o driver ADI (INF [HdGalileo]) faz a mais: coeficiente 0x4DFD (ou 0x0DFD) <- 0x6100 ANTES de abrir tudo,
    // GPIO1 so mascara/direcao (dado 0), e opcionalmente o alto-falante pelo DAC 0x04 (seletores 0x0F e 0x22 na entrada 1).
    for (idx, dac4) in [(0x4DFDu16, false), (0x0DFD, false), (0x4DFD, true), (0x0DFD, true), (0, false), (0, true)] {
        fase += 1;
        crate::kprint!("fase {}: coef {:04x}{} dac {} ", fase, idx, if idx == 0 { " (nenhum)" } else { "" }, if dac4 { "0x04" } else { "0x03" });
        if idx != 0 { let r = a.set_coef(&h, idx, 0x6100).map_err(|e| e.to_string())?; crate::kprint!("lido {:#x} ", r); }
        a.abre_tudo(&h, 8).map_err(|e| e.to_string())?;
        a.set_gpio(&h, 0x02, 0).map_err(|e| e.to_string())?;
        if dac4 { for n in [0x0Fu8, 0x22] { a.set_sel(&h, n, 1).map_err(|e| e.to_string())?; } }
        a.tone(&h, 440, 12000).map_err(|e| e.to_string())?;
        let t0 = pit::ticks();
        while pit::ticks().wrapping_sub(t0) < 80 { arch::hlt(); if pit::ticks().wrapping_sub(t0) % 25 == 0 { crate::kprint!(".") } }
        crate::kprintln!();
    }
    a.stop(&h).map_err(|e| e.to_string())?;
    Ok("14 fases (SEM fone): anote a fase em que o ALTO-FALANTE tocar".to_string())
}
kmodule!(HDA2133, Module { name: "hda2133", kind: Kind::Audio, prio: 20, pci: &[PciMatch { vendor: 0x1106, device: 0x3288, class: 0xFFFF }, PciMatch { vendor: 0xFFFF, device: 0xFFFF, class: 0x0403 }],
    init: audio_init, test: Some(audio_test) });

// ---- Wi-Fi: identificacao PCI de Atheros/Ralink/Realtek e Broadcom b43 ----
struct SsbBus { d: PciDev, mmio: *mut u8 }
impl tplink_wifi::ssb::Bus for SsbBus {
    fn window(&mut self) -> u32 { crate::pci::read32(self.d.bus, self.d.dev, self.d.func, tplink_wifi::ssb::WIN_REG) }
    fn set_window(&mut self, v: u32) { crate::pci::write32(self.d.bus, self.d.dev, self.d.func, tplink_wifi::ssb::WIN_REG, v) }
    // SAFETY: `mmio` mapeia 16 KiB do BAR0 e `off` < 4 KiB.
    fn read(&mut self, off: usize) -> u32 { unsafe { (self.mmio.add(off) as *const u32).read_volatile() } }
}
struct B43Hw { d: PciDev, mmio: *mut u8 }
impl tplink_wifi::b43::Hw for B43Hw {
    // SAFETY: `mmio` mapeia 16 KiB do BAR0 e os registradores ficam abaixo de 4 KiB.
    fn r16(&mut self, o: usize) -> u16 { unsafe { (self.mmio.add(o) as *const u16).read_volatile() } }
    fn r32(&mut self, o: usize) -> u32 { unsafe { (self.mmio.add(o) as *const u32).read_volatile() } }
    fn w16(&mut self, o: usize, v: u16) { unsafe { (self.mmio.add(o) as *mut u16).write_volatile(v) } }
    fn w32(&mut self, o: usize, v: u32) { unsafe { (self.mmio.add(o) as *mut u32).write_volatile(v) } }
    fn cfg_r32(&mut self, o: u8) -> u32 { crate::pci::read32(self.d.bus, self.d.dev, self.d.func, o) }
    fn cfg_w32(&mut self, o: u8, v: u32) { crate::pci::write32(self.d.bus, self.d.dev, self.d.func, o, v) }
    fn delay_us(&mut self, us: u32) { crate::hal::delay_us(us) }
}
/// Le a SPROM (BAR0+0x1000; 0x800 em chipcommon rev >= 31) e resume numa linha. Nao depende da janela do BAR0.
fn b43_sprom(mmio: *mut u8) -> (String, u32) {
    for base in [0x1000usize, 0x800] {
        // SAFETY: `mmio` mapeia 16 KiB do BAR0 e a SPROM ocupa 128 bytes a partir de `base`.
        let r = tplink_wifi::sprom::ler(|i| unsafe { (mmio.add(base + i * 2) as *const u16).read_volatile() });
        match r {
            Ok(p) => { let m = p.mac; return (format!("\nwifi: SPROM rev {} em {:#x}; MAC {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}; boardflags {:08x}", p.rev, base, m[0], m[1], m[2], m[3], m[4], m[5], p.bfl), p.bfl) }
            Err(e) if base == 0x800 => return (format!("\nwifi: SPROM invalida: {:?}", e), 0),
            Err(_) => {}
        }
    }
    (String::new(), 0)
}
/// Etapas 1 e 2 do radio (microcodigo, initvals, IDs). Sem o arquivo no pacote, nao toca no chip.
// Registre apenas núcleos que já completaram a escuta durante o boot.
static B43: IrqLock<Option<(PciDev, usize, usize)>> = IrqLock::new(None);
pub fn b43_scan() -> Option<String> {
    use core::sync::atomic::{AtomicBool, Ordering};
    static BUSY: AtomicBool = AtomicBool::new(false);
    let (d, base, n) = B43.lock(|slot| *slot)?;
    if BUSY.swap(true, Ordering::Acquire) { return Some("wifi: varredura em andamento\n".into()) }
    // O teste restaura a janela SSB e desliga o MAC. Nunca segurar IrqLock durante a escuta.
    let report = b43_ucode(d, base as *mut u8, n);
    BUSY.store(false, Ordering::Release);
    Some(format!("wifi: BCM4311 escuta passiva (sem conexao)\n{}\n", report))
}

fn b43_ucode(d: PciDev, mmio: *mut u8, nucleo: usize) -> String {
    use tplink_wifi::ssb::Bus;
    let Some(fw) = crate::uland::arquivo("ucode13.fw") else { return "ucode13.fw ausente na imagem".into() };
    crate::kprintln!("wifi: carregando firmware (se travar aqui, gere a imagem sem firmware/)");
    crate::klog::flush_quiet();
    let mut janela = SsbBus { d, mmio };
    let antes = janela.window();
    janela.set_window(0x1800_0000 + nucleo as u32 * 0x1000);
    let (sp, bfl) = b43_sprom(mmio);
    let tabelas = match (crate::uland::arquivo("b0g0initvals13.fw"), crate::uland::arquivo("b0g0bsinitvals13.fw")) { (Some(a), Some(b)) => Some([a, b]), _ => None };
    let r = tplink_wifi::b43::testar(&mut B43Hw { d, mmio }, fw, tabelas, bfl);
    janela.set_window(antes);
    match r {
        Ok(t) => {
            let v = t.ucode;
            let mut s = format!("microcodigo RESPONDEU: rev {} patch {} data {:04x} hora {:04x}", v.rev, v.patch, v.data, v.hora);
            match t.etapa2 {
                Some(p) => s += &format!("\nwifi: initvals aplicados; PHY analog {} tipo {} rev {}; radio {:04x} rev {} fab {:03x}", p.analog, p.tipo, p.phy_rev, p.radio, p.radio_rev, p.fabricante),
                None => s += "\nwifi: initvals ausentes na imagem",
            }
            match t.init {
                Some(Ok(g)) => s += &format!("\nwifi: PHY init (com inita) ok: maxlb {} trsw {} initval {:04x}; loopback chegou ao limite: {}", g.max_lb_gain, g.trsw_rx_gain, g.initval, if g.lb_limite { "sim" } else { "nao" }),
                Some(Err(rr)) => s += &format!("\nwifi: PHY init: radio rev {} nao suportado", rr),
                None => {}
            }
            if let Some(e) = t.escuta { s += &format!("\nwifi: escuta: radio {}; tsf {} us; quadros {}; 1o len {}", if e.radio_hw { "ligado" } else { "DESLIGADO na chave" }, e.tsf_us, e.quadros, e.primeiro_len) }
            if let Some(e) = t.escuta {
                B43.lock(|slot| *slot = Some((d, mmio as usize, nucleo)));
                s += &format!("\nwifi: quadros com erro {}; redes vistas {}", e.ruins, e.redes.iter().flatten().count());
                if let Some(d) = e.diag { s += &format!("\nwifi: rx ruim: ctl {:08x} hdr {:08x} status {:08x}", d[0], d[1], d[2]) }
                for (r, dbm) in e.redes.iter().flatten() {
                    let nome: String = String::from_utf8_lossy(r.ssid()).chars().map(|c| if c.is_control() { '?' } else { c }).collect();
                    s += &format!("\nwifi: rede \"{}\" canal {} {}", nome, r.channel, if r.wpa2 { "WPA2" } else if r.secure { "protegida" } else { "aberta" });
                    if *dbm != i8::MIN { s += &format!(" {} dBm", dbm); }
                }
            }
            if let Some(q) = t.sonda { s += &format!("\nwifi: PHY OFDM ver {:04x}; reg canal apos 1/6/11: {}/{}/{}", q.ofdm_ver, q.canais[0], q.canais[1], q.canais[2]) }
            s + &sp
        }
        Err(e) => format!("firmware falhou: {:?}{}", e, sp),
    }
}
fn wifi_init(d: Option<PciDev>) -> Result<String, String> {
    use tplink_wifi::ids::{pci_family, chipset_name, Family};
    use viachrome9::Hal;
    let d = d.ok_or("sem dispositivo")?;
    let fam = pci_family(d.vendor, d.device).ok_or("chipset Wi-Fi ainda nao catalogado")?;
    let sub = crate::pci::read32(d.bus, d.dev, d.func, 0x2C);
    let mut s = format!("{} {:04x}:{:04x} sub {:04x}:{:04x}", fam.name(), d.vendor, d.device, sub & 0xFFFF, sub >> 16);
    if (d.vendor, d.device) == (0x10ec, 0x8179) {
        s += " RTL8188EE PCIe (rtl8188efw.bin; sem TX/RX)";
        let read = |off| crate::pci::read32(d.bus, d.dev, d.func, off);
        let base = tplink_wifi::ids::rtl8188ee_mmio(read(0x18), read(0x1c))
            .ok_or_else(|| format!("{}: BAR2 invalido ou fora de 32 bits", s))?;
        let p = KHal.map_phys(base as u64, 0x4000);
        if p.is_null() { return Err(format!("{}: BAR2 indisponivel", s)) }
        // Sem DMA. Restaura o comando PCI sem escrever nos bits W1C de status.
        let cmd = read(4) & 0xffff;
        if cmd & 2 == 0 { crate::pci::write32(d.bus, d.dev, d.func, 4, cmd | 2); }
        let reg = unsafe { (p.add(0xf0) as *const u32).read_volatile() };
        if cmd & 2 == 0 { crate::pci::write32(d.bus, d.dev, d.func, 4, cmd); }
        if reg == !0 { return Err(format!("{}: chip sem resposta", s)) }
        s += &format!(" SYS_CFG {:08x}", reg);
    } else if let Some(name) = chipset_name(d.vendor, d.device) {
        // SSB: so le os IDs dos nucleos (a unica escrita e a janela do BAR0, restaurada depois).
        s += &format!(" {}", name);
        let bar0 = crate::pci::read32(d.bus, d.dev, d.func, 0x10);
        if bar0 & 1 != 0 { return Err(format!("{}: BAR0 e porta de E/S, esperado MMIO", s)) }
        let cmd = crate::pci::read32(d.bus, d.dev, d.func, 0x04);
        crate::pci::write32(d.bus, d.dev, d.func, 0x04, (cmd & 0xFFFF) | 0x02);
        let mmio = KHal.map_phys((bar0 & !0xF) as u64, 0x4000);
        if mmio.is_null() { return Err(format!("{}: nao consegui mapear BAR0 {:#x}", s, bar0)) }
        match tplink_wifi::ssb::scan(&mut SsbBus { d, mmio }) {
            Some(c) => {
                s += &format!("\nwifi: chip {:04x} rev {}; nucleos", c.id, c.rev);
                for k in &c.cores[..c.n] { s += &format!(" {:03x}r{}", k.id, k.rev); }
                if let Some(fw) = c.wlan().and_then(|w| tplink_wifi::ssb::fw_g(w.rev)) { s += &format!("\nwifi: firmware necessario: {}", fw); }
                if d.device == 0x4312 { if let Some(n) = c.cores[..c.n].iter().position(|k| k.id == tplink_wifi::ssb::CORE_80211 && k.rev == 13) { s += &format!("\nwifi: {}", b43_ucode(d, mmio, n)); } }
            }
            None => s += "\nwifi: SSB nao respondeu",
        }
        s += " (radio desativado)";
    } else {
        let bar0 = crate::pci::read32(d.bus, d.dev, d.func, 0x10);
        if bar0 & 1 != 0 { return Err(format!("{}: BAR0 e porta de E/S, esperado MMIO", s)) }
        let cmd = crate::pci::read32(d.bus, d.dev, d.func, 0x04);
        crate::pci::write32(d.bus, d.dev, d.func, 0x04, (cmd & 0xFFFF) | 0x06);
        if fam == Family::Atheros {
            let p = KHal.map_phys((bar0 & !0xF) as u64, 0x10000);
            if p.is_null() { return Err(format!("{}: nao consegui mapear BAR0 {:#x}", s, bar0)) }
            s += &format!(" SREV {:#010x}", unsafe { tplink_wifi::phy::ath_srev(p) });
        }
        s += if fam.needs_firmware() { " (exige firmware: radio nao implementado)" } else { " (radio ainda nao implementado)" };
    }
    crate::kprintln!("wifi: {}", s);
    Ok(s)
}
kmodule!(TPLINK_WIFI, Module { name: "tplink_wifi", kind: Kind::Misc, prio: 20,
    pci: &[PciMatch { vendor: 0x168C, device: 0xFFFF, class: 0x0280 }, PciMatch { vendor: 0x1814, device: 0xFFFF, class: 0x0280 }, PciMatch { vendor: 0x10EC, device: 0xFFFF, class: 0x0280 }, PciMatch { vendor: 0x14E4, device: 0x4312, class: 0x0280 }, PciMatch { vendor: 0x14E4, device: 0x4315, class: 0x0280 }],
    init: wifi_init, test: None });

// ---- Ethernet: Broadcom NetXtreme tg3 (HP 2133: 14e4:169c). MAC/PHY/link e TX/RX (drivers/tg3_eth::nic) ----
fn eth_init(d: Option<PciDev>) -> Result<String, String> {
    use viachrome9::Hal;
    let d = d.ok_or("sem dispositivo")?;
    if !tg3_eth::supported(d.vendor, d.device) { return Err(format!("tg3: PCI {:04x}:{:04x} nao suportado", d.vendor, d.device)) }
    let sub = crate::pci::read32(d.bus, d.dev, d.func, 0x2C);
    let bar0 = crate::pci::read32(d.bus, d.dev, d.func, 0x10);
    let bar0h = crate::pci::read32(d.bus, d.dev, d.func, 0x14);
    if bar0 & 1 != 0 { return Err(format!("BAR0 {:#x} e porta de E/S, esperado MMIO", bar0)) }
    if bar0 & 6 == 4 && bar0h != 0 { return Err(format!("BAR0 acima de 4 GiB ({:#x}:{:08x})", bar0h, bar0)) }
    if bar0 & !0xF == 0 { return Err("tg3: BAR0 nao configurado".to_string()) }
    let cmd = crate::pci::read32(d.bus, d.dev, d.func, 0x04);
    crate::pci::write32(d.bus, d.dev, d.func, 0x04, (cmd & 0xFFFF) | 0x06);                   // memoria + bus master
    let p = KHal.map_phys((bar0 & !0xF) as u64, 0x10000);
    let mut bus = TgBus { mmio: p, b: d.bus, d: d.dev, f: d.func };
    let dstate = tg3_eth::nic::power_up(&mut bus);
    crate::kprintln!("eth: {:04x}:{:04x} BAR0 {:#x} estava em D{}", d.vendor, d.device, bar0, dstate);
    let t = unsafe { tg3_eth::Tg3::new(p) }.map_err(|_| format!("nao consegui mapear BAR0 {:#x}", bar0))?;
    let dl = |us: u32| crate::hal::delay_us(us);
    let r = crate::hal::dma_alloc(core::mem::size_of::<tg3_eth::nic::Rings>(), 4096) as *mut tg3_eth::nic::Rings;
    if r.is_null() { return Err("tg3: sem memoria para os aneis".to_string()) }
    let mut n = unsafe { tg3_eth::nic::Nic::new(bus, r) };
    let mut m = t.mac();
    if !tg3_eth::Tg3::mac_valid(m) { if let Some(x) = n.sram_mac() { m = x } }
    let bmcr = t.phy_wake(&dl);
    crate::kprintln!("eth: BMCR {:x?}", bmcr);
    let rd = |r: u8| t.phy_read(1, r, &dl);
    let (id1, id2, bmsr) = (rd(tg3_eth::MII_PHYSID1), rd(tg3_eth::MII_PHYSID2), rd(tg3_eth::MII_BMSR));
    let link = match bmsr { Ok(b) => if b & 4 != 0 { "link UP" } else { "link down" }, Err(_) => "PHY sem resposta" };
    let s = format!("{} {:04x}:{:04x} sub {:04x}:{:04x} BAR0 {:#x} mac {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}{} phy {:?}/{:?} bmsr {:?} {} mac_mode {:#x} status {:#x} ",
        tg3_eth::chipset_name(d.vendor, d.device).unwrap_or("Broadcom tg3"), d.vendor, d.device, sub & 0xFFFF, sub >> 16, bar0, m[0], m[1], m[2], m[3], m[4], m[5], if tg3_eth::Tg3::mac_valid(m) { "" } else { " (INVALIDO)" },
        id1, id2, bmsr, link, t.rd(tg3_eth::MAC_MODE), t.rd(tg3_eth::MAC_STATUS));
    crate::kprintln!("eth: {}", s);
    if !tg3_eth::Tg3::mac_valid(m) { return Err(s) }
    n.init(m).map_err(|e| e.to_string())?;
    crate::net::attach(alloc::boxed::Box::new(TgNic { n, phy: t, mac: m }));
    Ok(format!("{} | TX/RX ligado", s))
}
struct TgBus { mmio: *mut u8, b: u8, d: u8, f: u8 }
impl tg3_eth::nic::Bus for TgBus {
    fn r(&self, o: usize) -> u32 { unsafe { core::ptr::read_volatile(self.mmio.add(o) as *const u32) } }
    fn w(&mut self, o: usize, v: u32) { unsafe { core::ptr::write_volatile(self.mmio.add(o) as *mut u32, v) } }
    fn cr(&self, o: u8) -> u32 { crate::pci::read32(self.b, self.d, self.f, o) }
    fn cw(&mut self, o: u8, v: u32) { crate::pci::write32(self.b, self.d, self.f, o, v) }
    fn delay_us(&self, us: u32) { crate::hal::delay_us(us) }
}
struct TgNic { n: tg3_eth::nic::Nic<TgBus>, phy: tg3_eth::Tg3, mac: [u8; 6] }
unsafe impl Send for TgNic {}
impl crate::net::Nic for TgNic {
    fn mac(&self) -> [u8; 6] { self.mac }
    fn send(&mut self, f: &[u8]) { let _ = self.n.send(f); }
    fn recv(&mut self, buf: &mut [u8]) -> Option<usize> { self.n.recv(buf) }
    fn link(&mut self) -> Option<bool> {
        let dl = |us: u32| crate::hal::delay_us(us);
        let _ = self.phy.phy_read(1, tg3_eth::MII_BMSR, &dl);              // bit de link e "latched": ler duas vezes
        let up = self.phy.phy_read(1, tg3_eth::MII_BMSR, &dl).map(|v| v & 4 != 0).unwrap_or(false);
        if up { if let Ok(a) = self.phy.phy_read(1, 0x19, &dl) { self.n.set_speed(a) } }
        Some(up)
    }
}
kmodule!(TG3_ETH, Module { name: "tg3_eth", kind: Kind::Misc, prio: 20, pci: &[PciMatch { vendor: 0x14E4, device: 0x169C, class: 0xFFFF }], init: eth_init, test: None });
