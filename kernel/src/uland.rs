//! Programas de usuario (userland/rx, um binario so que escolhe o papel por argv[0]). Desde o P02 NAO ficam dentro do kernel:
//! o mkimage os grava no pacote de dados da imagem (`kcore::datapack`, LBA fixo) e `load()` os le por INT 13h no boot, para a RAM.
use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};
static RX_P: AtomicUsize = AtomicUsize::new(0);
static RX_L: AtomicUsize = AtomicUsize::new(0);
static PK_P: AtomicUsize = AtomicUsize::new(0);
static PK_L: AtomicUsize = AtomicUsize::new(0);
/// Outro arquivo do pacote FXDT (ex.: firmware), depois de `load()`.
pub fn arquivo(nome: &str) -> Option<&'static [u8]> {
    let (p, l) = (PK_P.load(Relaxed), PK_L.load(Relaxed));
    if l == 0 { return None }
    let b: &'static [u8] = unsafe { core::slice::from_raw_parts(p as *const u8, l) };
    kcore::datapack::parse(b)?.into_iter().find(|(n, _)| *n == nome).map(|(_, d)| d)
}
/// Le o pacote de dados do disco de boot; deve ser chamado depois de `bios::init` e do heap. Erro = texto para o log.
pub fn load() -> Result<usize, &'static str> {
    use kcore::datapack as dp;
    let mut s0 = [0u8; 512];
    crate::bios::read(crate::bios::boot_drive(), dp::LBA, &mut s0).map_err(|_| "erro de leitura (BIOS)")?;
    let total = dp::total_len(&s0).ok_or("pacote FXDT ausente na imagem")?;
    let mut buf = alloc::vec![0u8; (total + 511) & !511];
    crate::bios::read(crate::bios::boot_drive(), dp::LBA, &mut buf).map_err(|_| "erro de leitura (BIOS)")?;
    let buf: &'static [u8] = alloc::boxed::Box::leak(buf.into_boxed_slice());
    PK_P.store(buf.as_ptr() as usize, Relaxed); PK_L.store(buf.len(), Relaxed);
    let itens = dp::parse(buf).ok_or("pacote FXDT corrompido")?;
    let rx: &[u8] = itens.iter().find(|(n, _)| *n == "rx").map(|x| x.1).unwrap_or(&[]); // rx (C) foi removido: opcional
    RX_P.store(rx.as_ptr() as usize, Relaxed); RX_L.store(rx.len(), Relaxed);
    Ok(rx.len())
}
fn rx() -> &'static [u8] { let (p, l) = (RX_P.load(Relaxed), RX_L.load(Relaxed)); if l == 0 { &[] } else { unsafe { core::slice::from_raw_parts(p as *const u8, l) } } }
pub fn bins() -> [(&'static str, &'static [u8]); 6] { let r = rx(); [("rx", r), ("startx", r), ("rxserver", r), ("rbox", r), ("rxterm", r), ("rxclock", r)] }
/// Foto do fundo do login: `wall.jpg` do pacote de dados (userland/wall.jpg); senao o JPEG embutido no `rx` antigo, se houver.
pub fn foto() -> Option<&'static [u8]> { arquivo("wall.jpg").or_else(|| kcore::image::find_jpeg(rx())) }
