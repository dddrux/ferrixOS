//! Modulos de kernel do Ferrix. Dois tipos: INTERNOS (`kmodule!`, linkados em `.kmods`, ligados por ID PCI) e EXTERNOS (.ko ELF no pacote
//! da imagem, ver kelf.rs). Para criar um driver interno: veja drv.rs (um `kmodule!` + `init` + `test`). Nada de editar main.rs.
use crate::{kapi::PciDev, pci, sync::IrqLock};
use alloc::{string::String, vec::Vec};

#[derive(Clone, Copy, PartialEq, Eq)] #[allow(dead_code)] pub enum Kind { Video, Audio, Misc }
impl Kind { pub fn name(self) -> &'static str { match self { Kind::Video => "video", Kind::Audio => "som", Kind::Misc => "misc" } } }
/// 0xFFFF = qualquer. `class` = base<<8|sub do codigo de classe PCI.
pub struct PciMatch { pub vendor: u16, pub device: u16, pub class: u16 }
impl PciMatch {
    fn matches(&self, d: &PciDev) -> bool {
        (self.vendor == 0xffff || self.vendor == d.vendor)
            && (self.device == 0xffff || self.device == d.device)
            && (self.class == 0xffff || self.class == (d.class >> 8) as u16)
    }
}
pub struct Module {
    pub name: &'static str, pub kind: Kind, pub prio: u8,
    pub pci: &'static [PciMatch],                       // vazio = sem hardware (init(None))
    pub init: fn(Option<PciDev>) -> Result<String, String>,
    pub test: Option<fn() -> Result<String, String>>,
}
#[macro_export] macro_rules! kmodule { ($id:ident, $m:expr) => { #[used] #[link_section = ".kmods"] static $id: $crate::kmod::Module = $m; } }

#[derive(Clone, Copy, PartialEq, Eq)] pub enum St { Ok, Absent, Fail }
pub struct Row { pub m: Option<&'static Module>, pub kind: &'static str, pub name: String, pub st: St, pub info: String }
static ROWS: IrqLock<Vec<Row>> = IrqLock::new(Vec::new());
pub fn push(r: Row) { ROWS.lock(|v| v.push(r)) }

fn builtin() -> &'static [Module] {
    extern "C" { static __kmods_start: u8; static __kmods_end: u8; }
    unsafe {
        let (s, e) = (&__kmods_start as *const u8, &__kmods_end as *const u8);
        core::slice::from_raw_parts(s as *const Module, (e as usize - s as usize) / core::mem::size_of::<Module>())
    }
}
/// Liga todos os modulos internos por ordem de prioridade (menor primeiro).
pub fn load_builtin() {
    let mut mods: Vec<&'static Module> = builtin().iter().collect();
    mods.sort_by_key(|m| m.prio);
    // Um único snapshot. Nunca manter o lock PCI ao chamar um driver.
    let devices = pci::all();
    for m in mods {
        let mut found = false;
        let mut start = |dev| {
            found = true;
            let (st, info) = match (m.init)(dev) { Ok(s) => (St::Ok, s), Err(e) => (St::Fail, e) };
            if st == St::Fail { crate::kprintln!("modulo {} falhou: {}", m.name, info) }
            push(Row { m: Some(m), kind: m.kind.name(), name: m.name.into(), st, info });
        };
        if m.pci.is_empty() {
            start(None);
        } else if matches!(m.name, "e1000" | "rtl8139" | "tg3_eth" | "tplink_wifi") {
            // Cada placa uma vez, mesmo que vários filtros coincidam.
            for &d in &devices {
                if m.pci.iter().any(|p| p.matches(&d)) { start(Some(d)); }
            }
        } else if let Some(&d) = m.pci.iter().find_map(|p| devices.iter().find(|d| p.matches(d))) {
            // Vídeo e áudio têm estado único. Preserve a prioridade dos filtros.
            start(Some(d));
        }
        if !found {
            push(Row { m: Some(m), kind: m.kind.name(), name: m.name.into(), st: St::Absent, info: "hardware ausente".into() });
        }
    }
    // Placas de rede no log (classe 02), mesmo as sem driver: e o que permite diagnosticar pelo FERRIX.LOG.
    for d in devices.iter().filter(|d| d.class >> 16 == 2) {
        crate::kprintln!("pci rede: {:04x}:{:04x} em {:02x}:{:02x}.{}", d.vendor, d.device, d.bus, d.dev, d.func);
    }
}
pub fn rows<R>(f: impl FnOnce(&[Row]) -> R) -> R { ROWS.lock(|v| f(v)) }
pub fn counts() -> (usize, usize, usize) {
    rows(|r| (r.iter().filter(|x| x.st == St::Ok).count(), r.iter().filter(|x| x.st == St::Absent).count(), r.iter().filter(|x| x.st == St::Fail).count()))
}
/// Roda o teste do primeiro modulo ativo do tipo `k`; `None` se nao ha nenhum com teste.
pub fn run_test(k: Kind) -> Option<(&'static str, Result<String, String>)> {
    let m = rows(|r| r.iter().find(|x| x.st == St::Ok && x.m.map_or(false, |m| m.kind == k && m.test.is_some())).and_then(|x| x.m))?;
    Some((m.name, (m.test.unwrap())()))
}
