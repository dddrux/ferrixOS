//! P64: perfil de hardware (HP 2133 x generico) e `lshw`. Logica em `kcore::hwdb` (testada no PC). Ligado como modulo de prio 1 (roda antes dos drivers).
//! Os drivers especificos (viachrome9, hda2133, tg3, tplink) ja so ligam quando o ID PCI existe; em outra maquina o kernel cai nos genericos
//! (framebuffer da BIOS, HDA por classe, EHCI, discos por int13) e `lshw` mostra o que ainda esta sem driver.
use crate::{kapi::PciDev, kmod::{Kind, Module}, kmodule, pci};
use alloc::{string::String, vec::Vec};
use core::sync::atomic::{AtomicU8, Ordering::Relaxed};
use kcore::hwdb::{self, Profile};

static PROF: AtomicU8 = AtomicU8::new(1);
pub fn profile() -> Profile { if PROF.load(Relaxed) == 0 { Profile::Hp2133 } else { Profile::Generic } }

fn init(_: Option<PciDev>) -> Result<String, String> {
    let ids: Vec<(u16, u16)> = pci::all().iter().map(|d| (d.vendor, d.device)).collect();
    let p = hwdb::detect(&ids, None);
    PROF.store(if p == Profile::Hp2133 { 0 } else { 1 }, Relaxed);
    Ok(alloc::format!("perfil {}", p.name()))
}
kmodule!(HWPROFILE, Module { name: "hwprofile", kind: Kind::Misc, prio: 1, pci: &[], init, test: None });

/// `lshw`: um dispositivo PCI por linha com a situacao de suporte. `lshw -s` = so os SEM driver.
pub fn lshw(only_missing: bool) {
    crate::tprintln!("perfil: {}", profile().name());
    for f in kcore::plataforma::faltando(kcore::plataforma::Plataforma::BiosI686) { crate::tprintln!("falta nesta plataforma: {:?}", f) }
    let (mut tot, mut sem) = (0, 0);
    for d in pci::all() {
        // "especifico" = algum modulo interno casa com este dispositivo por vendor:device (classe so conta como generico).
        let spec = crate::kmod::rows(|r| r.iter().any(|x| x.m.map_or(false, |m| m.pci.iter().any(|p| p.vendor == d.vendor && p.device == d.device)) && x.st == crate::kmod::St::Ok));
        let s = hwdb::support(d.class, spec); tot += 1;
        if s == hwdb::Support::Planned { sem += 1 }
        if !only_missing || s == hwdb::Support::Planned { crate::tprintln!("{}", hwdb::line(d.bus, d.dev, d.func, d.vendor, d.device, d.class, spec)) }
    }
    crate::tprintln!("{} dispositivo(s) PCI, {} sem driver", tot, sem);
}
