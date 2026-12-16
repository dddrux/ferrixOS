//! Programas de usuario (userland/rx, um binario so que escolhe o papel por argv[0]). Desde o P02 NAO ficam dentro do kernel:
//! o mkimage os grava no pacote de dados da imagem (`kcore::datapack`, LBA fixo) e `load()` os le por INT 13h no boot, para a RAM.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static RX_P: AtomicUsize = AtomicUsize::new(0);
static RX_L: AtomicUsize = AtomicUsize::new(0);
static LG_P: AtomicUsize = AtomicUsize::new(0);   // fundo do login (lago, RGB565 320x180), opcional
static LG_L: AtomicUsize = AtomicUsize::new(0);
/// Le o pacote de dados do disco de boot; deve ser chamado depois de `bios::init` e do heap. Erro = texto para o log.
pub fn load() -> Result<usize, &'static str> {
    use kcore::datapack as dp;
    let mut s0 = [0u8; 512];
    crate::bios::read(crate::bios::boot_drive(), dp::LBA, &mut s0).map_err(|_| "erro de leitura (BIOS)")?;
    let total = dp::total_len(&s0).ok_or("pacote FXDT ausente na imagem")?;
    let mut buf = alloc::vec![0u8; (total + 511) & !511];
    crate::bios::read(crate::bios::boot_drive(), dp::LBA, &mut buf).map_err(|_| "erro de leitura (BIOS)")?;
    let buf: &'static [u8] = alloc::boxed::Box::leak(buf.into_boxed_slice());
    let itens = dp::parse(buf).ok_or("pacote FXDT corrompido")?;
    let rx = itens.iter().find(|(n, _)| *n == "rx").ok_or("rx ausente no pacote")?.1;
    RX_P.store(rx.as_ptr() as usize, Relaxed); RX_L.store(rx.len(), Relaxed);
    if let Some((_, lg)) = itens.iter().find(|(n, _)| *n == "lago") { if lg.len() == kcore::image::LAGO_W * kcore::image::LAGO_H * 2 { LG_P.store(lg.as_ptr() as usize, Relaxed); LG_L.store(lg.len(), Relaxed) } }
    Ok(rx.len())
}
fn rx() -> &'static [u8] { let (p, l) = (RX_P.load(Relaxed), RX_L.load(Relaxed)); if l == 0 { &[] } else { unsafe { core::slice::from_raw_parts(p as *const u8, l) } } }
pub fn bins() -> [(&'static str, &'static [u8]); 6] { let r = rx(); [("rx", r), ("startx", r), ("rxserver", r), ("rbox", r), ("rxterm", r), ("rxclock", r)] }
/// Imagem do lago (RGB565 little endian, `kcore::image::LAGO_W` x `LAGO_H`) se estiver no pacote de dados.
pub fn lago() -> Option<&'static [u8]> { let (p, l) = (LG_P.load(Relaxed), LG_L.load(Relaxed)); if l == 0 { None } else { Some(unsafe { core::slice::from_raw_parts(p as *const u8, l) }) } }
