//! Instalador (base): copia o sistema do disco de boot para outro disco da BIOS e cria a particao HOME.
//! Syscall 500(op, disco 0..3, arg), usada pela janela "Instalador" do rx. O disco de boot nunca e alvo.
//! op 0: tamanho do alvo em MiB (0 = indisponivel) | op 1: copia um bloco, arg = bloco | %<<24; devolve 0..100 | op 2: 1 = sessao live.
use crate::bios;
pub fn run() -> Result<(), &'static str> { Err("use o icone Instalador no desktop (startx)") }
const MARCA: &[u8; 4] = b"FXIN";
/// Setores por chamada (16 KiB). A syscall roda com interrupcoes desligadas: bloco pequeno = mouse solto.
const BLOCO: u32 = 32;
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
    if disco > 3 { return -22 }
    let (src, dst) = (bios::boot_drive(), 0x80 + disco as u8);
    if src == dst { return 0 }
    let mut mbr = [0u8; 512];
    if bios::read(src, 0, &mut mbr).is_err() { return -5 }
    let Some(h) = (0..4).map(|i| 446 + 16 * i).find(|&o| mbr[o + 4] == 0xDA) else { return -19 };
    let home = le(&mbr, h + 8);
    let total = setores(dst).min(0xFFFF_FFFF);
    let livre = total.saturating_sub(home as u64);
    if livre < 4 * 131072 { return 0 }
    if op == 0 { return (total >> 11) as i32 }
    if op != 1 || &bios::boot_sector()[440..444] == MARCA { return -1 }
    let (bloco, pct) = (arg & 0xFF_FFFF, (arg >> 24).clamp(25, 100) as u64);
    let blocos = home.div_ceil(BLOCO);
    if bloco == 0 && bios::write(dst, 0, &[0u8; 512]).is_err() { return -5 }
    if bloco < blocos {
        let ini = (bloco * BLOCO).max(1);
        let n = ((bloco + 1) * BLOCO).min(home) - ini;
        let mut v = alloc::vec![0u8; n as usize * 512];
        if bios::read(src, ini as u64, &mut v).is_err() || bios::write(dst, ini as u64, &v).is_err() { return -5 }
        // entrega o que o teclado/mouse mandaram enquanto a BIOS trabalhava
        let on = crate::arch::irq_save();
        for _ in 0..8 { crate::input::service(); }
        crate::arch::irq_restore(on);
        return (bloco as u64 * 99 / blocos as u64) as i32;
    }
    let n = ((livre * pct / 100) as u32) & !7;
    let idx = (n / 128).clamp(4096, 65536) & !7;
    for s in [0, idx, (n / 2) & !7] { if bios::write(dst, home as u64 + s as u64, &[0u8; 512]).is_err() { return -5 } }
    for i in 0..4 { let o = 446 + 16 * i; if o != h && le(&mbr, o + 8) >= home { mbr[o..o + 16].fill(0) } }
    mbr[h + 12..h + 16].copy_from_slice(&n.to_le_bytes());
    mbr[440..444].copy_from_slice(MARCA);
    if let Err(e) = crate::home::clone_to(dst, home as u64, n) { crate::kprintln!("instalador: {}", e); return -5 }
    if bios::write(dst, 0, &mbr).is_err() { return -5 }
    100
}
