//! Entrada para programas de usuario: evdev (`/dev/input/event0` = teclado, `event1` = mouse PS/2). O teclado entrega scancodes crus
//! (IRQ1) e o mouse segue o protocolo de 3 bytes (IRQ12). So enfileira eventos enquanto alguem tem o dispositivo aberto.
use crate::{arch::{inb, io_wait, outb}, idt, pic, pit, sync::IrqLock};
use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use kcore::{evdev::{self, ABS_X, ABS_Y, BTN_LEFT, BTN_MIDDLE, BTN_RIGHT, EV_ABS, EV_KEY, EV_REL, EV_SYN, REL_WHEEL, REL_X, REL_Y}, ring::Ring};

type Q = Ring<[u8; 16], 256>;
static QS: [IrqLock<Q>; 2] = [IrqLock::new(Q::new()), IrqLock::new(Q::new())];
static OPEN: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
static HAS_MOUSE: AtomicBool = AtomicBool::new(false);
struct Ms { pkt: [u8; 3], n: usize, btn: u8 }
static MS: IrqLock<Ms> = IrqLock::new(Ms { pkt: [0; 3], n: 0, btn: 0 });
static E0: AtomicBool = AtomicBool::new(false);
static VM: AtomicBool = AtomicBool::new(false);   // mouse absoluto (vmmouse) ligado: o ponteiro do hospedeiro e o do Ferrix sao o mesmo

// Canal VMware (porta 0x5658) do QEMU: `in eax,dx` com eax=magico, ecx=comando. Em asm porque o LLVM nao deixa usar ebx em asm!.
// void ferrix_vmport(u32 r[4])  r = eax ebx ecx edx (entra e sai)
core::arch::global_asm!(r#"
.text
.globl ferrix_vmport
ferrix_vmport:
    pushl %ebx
    pushl %esi
    movl 12(%esp), %esi
    movl 0(%esi), %eax
    movl 4(%esi), %ebx
    movl 8(%esi), %ecx
    movl 12(%esi), %edx
    inl (%dx), %eax
    movl %eax, 0(%esi)
    movl %ebx, 4(%esi)
    movl %ecx, 8(%esi)
    movl %edx, 12(%esi)
    popl %esi
    popl %ebx
    ret
"#, options(att_syntax));
extern "C" { fn ferrix_vmport(r: *mut [u32; 4]); }
const VM_MAGIC: u32 = 0x564D_5868; const VM_DATA: u32 = 39; const VM_STATUS: u32 = 40; const VM_COMMAND: u32 = 41;
fn vmp(cmd: u32, arg: u32) -> [u32; 4] { let mut r = [VM_MAGIC, arg, cmd, 0x5658]; unsafe { ferrix_vmport(&mut r) } r }
/// Liga o mouse absoluto do QEMU (`-machine vmport=on`). false (e nada muda) em hardware real ou sem vmport: fica o PS/2 relativo.
fn vm_enable() -> bool {
    if !crate::bochs::present() { return false }                              // so tenta dentro do QEMU
    let v = vmp(10, 0xFFFF_FFFF); if v[1] != VM_MAGIC || v[0] == 0xFFFF_FFFF { return false }
    vmp(VM_COMMAND, 0x4541_4552);                                            // READ_ID
    let s = vmp(VM_STATUS, 0)[0];
    if s >> 16 == 0xFFFF || s & 0xFFFF == 0 || vmp(VM_DATA, 1)[0] != 0x3442_554A { vmp(VM_COMMAND, 0xF5); return false }
    vmp(VM_COMMAND, 0x5342_4152); true                                       // REQUEST_ABSOLUTE
}
/// Esvazia a fila do vmmouse (pacotes de 4 palavras: botoes, x, y, roda) e vira eventos evdev ABS. Interrupcoes desligadas.
fn vm_drain() {
    for _ in 0..64 {
        let s = vmp(VM_STATUS, 0)[0];
        if s >> 16 != 0 { VM.store(false, Ordering::Relaxed); return }       // QEMU desligou o vmmouse: volta ao PS/2
        if s & 0xFFFF < 4 { return }
        let d = vmp(VM_DATA, 4);
        let (b, x, y, z) = (d[0], d[1].min(0xFFFF) as i32, d[2].min(0xFFFF) as i32, d[3] as i32);
        let btn = ((b & 0x20 != 0) as u8) | (((b & 0x10 != 0) as u8) << 1) | (((b & 0x08 != 0) as u8) << 2);
        MS.lock(|m| {
            push(1, EV_ABS, ABS_X, x); push(1, EV_ABS, ABS_Y, y);
            if z != 0 { push(1, EV_REL, REL_WHEEL, -z) }
            for (bit, code) in [(1u8, BTN_LEFT), (2, BTN_RIGHT), (4, BTN_MIDDLE)] { if (btn ^ m.btn) & bit != 0 { push(1, EV_KEY, code, (btn & bit != 0) as i32) } }
            m.btn = btn; push(1, EV_SYN, 0, 0);
        });
    }
}

fn push(dev: usize, ty: u16, code: u16, val: i32) {
    if OPEN[dev].load(Ordering::Relaxed) == 0 { return }
    let t = pit::ticks();
    QS[dev].lock(|q| { q.push(evdev::event(t / pit::HZ, (t % pit::HZ) * 10_000, ty, code, val)); });
}
pub fn open(dev: usize) { if OPEN[dev].fetch_add(1, Ordering::SeqCst) == 0 { QS[dev].lock(|q| while q.pop().is_some() {}) } }
pub fn close(dev: usize) { OPEN[dev].fetch_sub(1, Ordering::SeqCst); }
pub fn pending(dev: usize) -> bool { QS[dev].lock(|q| !q.is_empty()) }
pub fn pop(dev: usize) -> Option<[u8; 16]> { QS[dev].lock(|q| q.pop()) }
pub fn has_mouse() -> bool { HAS_MOUSE.load(Ordering::Relaxed) }

/// Ao voltar para a sessao grafica: joga fora o que chegou nos terminais e solta Ctrl/Alt (o servidor nao viu soltarem).
pub fn resume() {
    for q in &QS { q.lock(|q| while q.pop().is_some() {}) }
    for code in [29, 97, 56, 100] { push(0, EV_KEY, code, 0) }
    push(0, EV_SYN, 0, 0);
}
/// Chamado pela IRQ1 com cada byte de scancode (set 1).
pub fn kbd_scancode(sc: u8) {
    if sc == 0xE0 { E0.store(true, Ordering::Relaxed); return }
    let ext = E0.swap(false, Ordering::Relaxed);
    // Fn+F10 = volume -, Fn+F11 = volume + (F10=0x44, F11=0x57); vale em qualquer app, ate em tela cheia. O repeat do teclado repete o passo.
    if !ext && (sc == 0x44 || sc == 0x57) { crate::som::command(if sc == 0x44 { "down\n" } else { "up\n" }); return }
    if !ext && (sc == 0xC4 || sc == 0xD7) { return } // solta: engolida junto
    let code = evdev::keycode(sc & 0x7F, ext);
    if code != 0 { push(0, EV_KEY, code, if sc & 0x80 != 0 { 0 } else { 1 }); push(0, EV_SYN, 0, 0) }
}

fn wait_in() { for _ in 0..100_000 { if unsafe { inb(0x64) } & 2 == 0 { return } io_wait() } }
fn wait_out() -> bool { for _ in 0..100_000 { if unsafe { inb(0x64) } & 1 != 0 { return true } io_wait() } false }
fn mouse_cmd(b: u8) -> bool {
    unsafe { wait_in(); outb(0x64, 0xD4); wait_in(); outb(0x60, b); }
    wait_out() && unsafe { inb(0x60) } == 0xFA
}
/// Liga a porta auxiliar do i8042 e o mouse (PS/2 padrao, 3 bytes). Sem mouse, os eventos simplesmente nao aparecem.
pub fn init() {
    unsafe {
        wait_in(); outb(0x64, 0xA8);
        wait_in(); outb(0x64, 0x20); let cfg = if wait_out() { inb(0x60) } else { 0x47 };
        wait_in(); outb(0x64, 0x60); wait_in(); outb(0x60, (cfg | 0x02) & !0x20);        // IRQ12 ligada, clock do mouse ligado
    }
    let ok = mouse_cmd(0xF6) && mouse_cmd(0xF4);
    HAS_MOUSE.store(ok, Ordering::Relaxed);
    if ok && vm_enable() { VM.store(true, Ordering::Relaxed) }
    idt::set_irq_handler(12, service);
    pic::unmask(12);
}

/// Le um byte pendente do i8042 e entrega ao teclado ou ao mouse. Chamada pelas IRQ1/IRQ12 e pelo timer: se uma borda de IRQ
/// se perder, o byte preso no controlador travaria os dois dispositivos para sempre. So chamar com interrupcoes desligadas.
pub fn service() {
    if VM.load(Ordering::Relaxed) { vm_drain() }
    let st = unsafe { inb(0x64) };
    if st & 1 == 0 { return }
    let b = unsafe { inb(0x60) };
    if st & 0x20 == 0 { crate::keyboard::feed(b) } else { mouse_byte(b) }
}
fn mouse_byte(b: u8) {
    MS.lock(|m| {
        if m.n == 0 && b & 8 == 0 { return }                                       // fora de sincronia: espera um byte com o bit 3
        m.pkt[m.n] = b; m.n += 1;
        if m.n < 3 { return }
        m.n = 0;
        if VM.load(Ordering::Relaxed) { return }                                   // pacote PS/2 falso so para acordar o driver: os dados vem do vmmouse
        let p = m.pkt; if p[0] & 0xC0 != 0 { return }                              // overflow: descarta
        let dx = p[1] as i32 - ((p[0] as i32) << 4 & 0x100); let dy = p[2] as i32 - ((p[0] as i32) << 3 & 0x100);
        if dx != 0 { push(1, EV_REL, REL_X, dx) } if dy != 0 { push(1, EV_REL, REL_Y, -dy) }
        for (bit, code) in [(1u8, BTN_LEFT), (2, BTN_RIGHT), (4, BTN_MIDDLE)] { if (p[0] ^ m.btn) & bit != 0 { push(1, EV_KEY, code, (p[0] & bit != 0) as i32) } }
        m.btn = p[0] & 7; push(1, EV_SYN, 0, 0);
    });
}
