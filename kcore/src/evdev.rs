//! Linux evdev (`/dev/input/eventN`): struct input_event (i386), codigos de tecla a partir do scancode set 1 e bitmaps de capacidades (EVIOCG*).
pub const EV_SYN: u16 = 0; pub const EV_KEY: u16 = 1; pub const EV_REL: u16 = 2; pub const EV_ABS: u16 = 3;
pub const ABS_X: u16 = 0; pub const ABS_Y: u16 = 1;   // absoluto: 0..=65535 (vmmouse do QEMU)
pub const REL_X: u16 = 0; pub const REL_Y: u16 = 1; pub const REL_WHEEL: u16 = 8;
pub const BTN_LEFT: u16 = 0x110; pub const BTN_RIGHT: u16 = 0x111; pub const BTN_MIDDLE: u16 = 0x112;
pub const KIND_KBD: u8 = 0; pub const KIND_MOUSE: u8 = 1;
/// 16 bytes: tv_sec, tv_usec, type, code, value.
pub fn event(sec: u32, usec: u32, ty: u16, code: u16, value: i32) -> [u8; 16] {
    let mut b = [0u8; 16];
    b[..4].copy_from_slice(&sec.to_le_bytes()); b[4..8].copy_from_slice(&usec.to_le_bytes());
    b[8..10].copy_from_slice(&ty.to_le_bytes()); b[10..12].copy_from_slice(&code.to_le_bytes()); b[12..].copy_from_slice(&value.to_le_bytes()); b
}
/// Scancode set 1 (ja sem o bit de soltar) -> KEY_*. `ext` = veio depois de 0xE0. 0 = ignorar.
pub fn keycode(sc: u8, ext: bool) -> u16 {
    if !ext { return if (1..=0x58).contains(&sc) { sc as u16 } else if sc == 0x73 { 89 } else { 0 } }
    match sc { 0x1C => 96, 0x1D => 97, 0x35 => 98, 0x38 => 100, 0x47 => 102, 0x48 => 103, 0x49 => 104, 0x4B => 105, 0x4D => 106, 0x4F => 107, 0x50 => 108, 0x51 => 109, 0x52 => 110, 0x53 => 111, 0x5B => 125, 0x5C => 126, 0x5D => 127, _ => 0 }
}
fn setbits(out: &mut [u8], bits: &[u16]) { for &b in bits { if let Some(x) = out.get_mut(b as usize / 8) { *x |= 1 << (b % 8) } } }
/// Responde a um ioctl EVIOC* (`req` completo). Devolve Some(bytes escritos) preenchendo `out`; None = nao suportado.
pub fn ioctl(kind: u8, req: u32, out: &mut [u8]) -> Option<usize> {
    if (req >> 8) & 0xFF != 0x45 { return None }
    let (nr, len) = (req & 0xFF, ((req >> 16) & 0x3FFF) as usize);
    let n = len.min(out.len()); out[..n].fill(0);
    let name: &[u8] = if kind == KIND_KBD { b"Ferrix PS/2 Keyboard\0" } else { b"Ferrix PS/2 Mouse\0" };
    match nr {
        0x01 => { out[..4].copy_from_slice(&0x010001u32.to_le_bytes()); Some(4) }                        // EV_VERSION
        0x02 => { out[..8].copy_from_slice(&[0x11, 0, 1, 0, 1, 0, 1, 0]); Some(8) }                     // BUS_I8042, id 1/1/1
        0x06 => { let k = name.len().min(n); out[..k].copy_from_slice(&name[..k]); Some(k) }
        0x07 | 0x08 => Some(0), 0x09 => Some(n), 0x18 | 0x19 | 0x1b => Some(n),                          // PHYS, UNIQ, PROP, KEY, LED, SW: vazio
        0x90 => Some(0),                                                                                  // EVIOCGRAB
        0x20 => { let o = &mut out[..n];                                                                  // EVIOCGBIT(0): tipos de evento
            setbits(o, if kind == KIND_KBD { &[EV_SYN, EV_KEY] } else { &[EV_SYN, EV_KEY, EV_REL] }); Some(n) }
        0x21 => { let o = &mut out[..n];                                                                  // EVIOCGBIT(EV_KEY)
            if kind == KIND_KBD { for k in 1..=127u16 { setbits(o, &[k]) } } else { setbits(o, &[BTN_LEFT, BTN_RIGHT, BTN_MIDDLE]) } Some(n) }
        0x22 => { if kind == KIND_MOUSE { setbits(&mut out[..n], &[REL_X, REL_Y, REL_WHEEL]) } Some(n) }   // EVIOCGBIT(EV_REL)
        0x23..=0x3F => Some(n),                                                                           // outros bitmaps: vazios
        _ => None,
    }
}
#[cfg(test)] mod t {
    use super::*;
    #[test] fn ev() { let e = event(1, 2, EV_KEY, 30, 1); assert_eq!(&e[8..], &[1, 0, 30, 0, 1, 0, 0, 0]); }
    #[test] fn keys() { assert_eq!(keycode(0x1E, false), 30); assert_eq!(keycode(0x48, true), 103); assert_eq!(keycode(0x48, false), 72); }
    #[test] fn caps() {
        let mut b = [0u8; 8];
        assert_eq!(ioctl(KIND_MOUSE, 0x80084520 | (8 << 16) & 0x3FFF0000 | 0x80000000, &mut b), Some(8));
        assert_eq!(b[0], 0b111);
        let mut n = [0u8; 64]; let r = 0x80004506 | (64 << 16);
        assert_eq!(ioctl(KIND_KBD, r, &mut n), Some(21)); assert_eq!(&n[..4], b"Ferr");
        assert_eq!(ioctl(KIND_KBD, 0x5401, &mut n), None);
    }
}
