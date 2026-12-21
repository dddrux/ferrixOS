//! Instalador (base): copia o sistema do disco de boot para outro disco da BIOS e cria a particao HOME.
//! Syscall 500(op, disco 0..7, arg), usada pela janela "Instalador" do rx. O disco de boot nunca e alvo.
//! op 0: tamanho do alvo em MiB (0 = indisponivel) | op 1: copia um bloco, arg = bloco | %<<24; devolve 0..100 | op 2: 1 = sessao live.
use crate::bios;
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
pub fn run() -> Result<(), &'static str> { Err("use o icone Instalador no desktop (startx)") }
const MARCA: &[u8; 4] = b"FXIN";
/// Setores por chamada (64 KiB): o cliente faz uma chamada por quadro, entao bloco pequeno deixava a copia lenta.
const BLOCO: u32 = 128;
fn setores(drive: u8) -> u64 {
    let p = bios::LOW_BUF as *mut u8;
    unsafe { core::ptr::write_bytes(p, 0, 30); (p as *mut u16).write_volatile(0x1A) }
    let mut r = bios::Regs { eax: 0x4800, edx: drive as u32, esi: bios::LOW_BUF as u32, ..Default::default() };
    bios::int_call(0x13, &mut r);
    if r.cf { return 0 }
    unsafe { ((p.add(16)) as *const u64).read_unaligned() }
}
fn le(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
pub fn syscall(op: u32, disco: u32, arg: u32) -> i32 {
    if op == 2 { return (&bios::boot_sector()[440..444] != MARCA) as i32 }
    if disco > 7 { return -22 }
    let (src, dst) = (bios::boot_drive(), 0x80 + disco as u8);
    if src == dst { return 0 }
    let mut mbr = [0u8; 512];
    if bios::read(src, 0, &mut mbr).is_err() { return -5 }
    let Some(h) = (0..4).map(|i| 446 + 16 * i).find(|&o| matches!(mbr[o + 4], 0xDA | 0x0C)) else { return -19 };
    let home = le(&mbr, h + 8);
    let total = setores(dst).min(0xFFFF_FFFF);
    let livre = total.saturating_sub(home as u64);
    if livre < 4 * 131072 { return 0 }
    if op == 0 { return (total >> 11) as i32 }
    if op != 1 || &bios::boot_sector()[440..444] == MARCA { return -1 }
    let (bloco, pct) = (arg & 0xFF_FFFF, 100u64);
    let blocos = home.div_ceil(BLOCO);
    static POS: AtomicU32 = AtomicU32::new(0);   // blocos do sistema ja copiados
    static HOME: AtomicBool = AtomicBool::new(false); // copia do /home em andamento
    if bloco == 0 {
        POS.store(0, SeqCst); HOME.store(false, SeqCst); crate::home::clone_abort();
        if bios::write(dst, 0, &[0u8; 512]).is_err() { return -5 }
    }
    let mut pos = POS.load(SeqCst);
    if pos < blocos {
        let mut v = alloc::vec![0u8; BLOCO as usize * 512];
        for _ in 0..2 { // 2 x 64 KiB por chamada, entregando mouse/teclado depois de cada um (a BIOS roda com IRQs mascaradas: bytes do PS/2 se perdiam e o mouse sumia)
            if pos >= blocos { break }
            let ini = (pos * BLOCO).max(1);
            let n = ((pos + 1) * BLOCO).min(home) - ini;
            let v = &mut v[..n as usize * 512];
            if bios::read(src, ini as u64, v).is_err() || bios::write(dst, ini as u64, v).is_err() { return -5 }
            pos += 1;
            let on = crate::arch::irq_save();
            for _ in 0..8 { crate::input::service(); }
            crate::arch::irq_restore(on);
        }
        POS.store(pos, SeqCst);
        return (pos as u64 * 70 / blocos as u64) as i32;
    }
    let n = ((livre * pct / 100) as u32) & !7;
    let idx = (n / 128).clamp(4096, 65536) & !7;
    if !HOME.swap(true, SeqCst) { for s in [0, idx, (n / 2) & !7] { if bios::write(dst, home as u64 + s as u64, &[0u8; 512]).is_err() { return -5 } } }
    let ks = [mbr[508], mbr[509]];   // setores do kernel (mkimage): ficam em 508..510, dentro da 4a entrada da tabela; zerar isso deixava o boot sem kernel (tela preta + reinicio)
    for i in 0..4 { let o = 446 + 16 * i; if o != h { mbr[o..o + 16].fill(0) } }
    mbr[508..510].copy_from_slice(&ks);
    mbr[h] = 0x80;
    mbr[h + 4] = 0xDA;   // o disco instalado usa o formato HOME
    mbr[h + 12..h + 16].copy_from_slice(&n.to_le_bytes());
    mbr[440..444].copy_from_slice(MARCA);
    match crate::home::clone_step(dst, home as u64, n) {
        Ok(Some(p)) => return 70 + (p * 29 / 100) as i32,
        Ok(None) => {}
        Err(e) => { crate::kprintln!("instalador: {}", e); return -5 }
    }
    if bios::write(dst, 0, &mbr).is_err() { return -5 }
    100
}
