//! Teclado PS/2 (scancode set 1) -> teclas. Layouts: US e ABNT2 (pt-BR). Teclas mortas viram o proprio simbolo.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key { Char(char), Up, Down, Left, Right, Home, End, PageUp, PageDown, Delete, Insert, F(u8), AltF(u8), CtrlAltF(u8) }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Layout { Us, Abnt2 }

pub struct Decoder { layout: Layout, shift: u8, caps: bool, ctrl: bool, alt: bool, ext: bool }

fn us(code: u8) -> Option<(char, char)> {
    const NUM: &[u8; 10] = b"1234567890"; const SYM: &[u8; 10] = b")!@#$%^&*(";
    let r = |a: u8, b: u8| Some((a as char, b as char));
    match code {
        0x01 => r(0x1B, 0x1B), 0x0E => r(8, 8), 0x0F => r(b'\t', b'\t'), 0x1C => r(b'\n', b'\n'), 0x39 => r(b' ', b' '),
        0x02..=0x0B => { let i = (code - 2) as usize; r(NUM[i], SYM[(i + 1) % 10]) }
        0x0C => r(b'-', b'_'), 0x0D => r(b'=', b'+'), 0x1A => r(b'[', b'{'), 0x1B => r(b']', b'}'),
        0x27 => r(b';', b':'), 0x28 => r(b'\'', b'"'), 0x29 => r(b'`', b'~'), 0x2B | 0x56 => r(b'\\', b'|'),
        0x33 => r(b',', b'<'), 0x34 => r(b'.', b'>'), 0x35 => r(b'/', b'?'), 0x37 => r(b'*', b'*'),
        0x10..=0x19 => { let c = b"qwertyuiop"[(code - 0x10) as usize]; r(c, c.to_ascii_uppercase()) }
        0x1E..=0x26 => { let c = b"asdfghjkl"[(code - 0x1E) as usize]; r(c, c.to_ascii_uppercase()) }
        0x2C..=0x32 => { let c = b"zxcvbnm"[(code - 0x2C) as usize]; r(c, c.to_ascii_uppercase()) }
        _ => None,
    }
}
fn abnt2(code: u8) -> Option<(char, char)> {
    match code {
        0x07 => Some(('6', '¨')), 0x29 => Some(('\'', '"')), 0x1A => Some(('´', '`')), 0x1B => Some(('[', '{')),
        0x27 => Some(('ç', 'Ç')), 0x28 => Some(('~', '^')), 0x2B => Some((']', '}')), 0x56 => Some(('\\', '|')),
        0x35 => Some((';', ':')), 0x73 => Some(('/', '?')), 0x0C => Some(('-', '_')), 0x0D => Some(('=', '+')),
        0x33 => Some((',', '<')), 0x34 => Some(('.', '>')),
        _ => us(code),
    }
}

impl Decoder {
    pub const fn new(layout: Layout) -> Self { Decoder { layout, shift: 0, caps: false, ctrl: false, alt: false, ext: false } }
    pub fn set_layout(&mut self, l: Layout) { self.layout = l }
    /// Alimenta um byte da porta 0x60; devolve uma tecla quando ha uma (so no "make", nao no "break").
    pub fn feed(&mut self, sc: u8) -> Option<Key> {
        if sc == 0xE0 { self.ext = true; return None; }
        let (release, code) = (sc & 0x80 != 0, sc & 0x7F);
        if self.ext {
            self.ext = false;
            return match (code, release) {
                (0x1D, r) => { self.ctrl = !r; None }
                (0x38, r) => { self.alt = !r; None }
                (_, true) => None,
                (0x48, _) => Some(Key::Up), (0x50, _) => Some(Key::Down), (0x4B, _) => Some(Key::Left), (0x4D, _) => Some(Key::Right),
                (0x47, _) => Some(Key::Home), (0x4F, _) => Some(Key::End), (0x49, _) => Some(Key::PageUp), (0x51, _) => Some(Key::PageDown),
                (0x53, _) => Some(Key::Delete), (0x52, _) => Some(Key::Insert), (0x1C, _) => Some(Key::Char('\n')), (0x35, _) => Some(Key::Char('/')),
                _ => None,
            };
        }
        match (code, release) {
            (0x2A | 0x36, false) => { self.shift = (self.shift + 1).min(2); return None }
            (0x2A | 0x36, true) => { self.shift = self.shift.saturating_sub(1); return None }
            (0x1D, r) => { self.ctrl = !r; return None }
            (0x38, r) => { self.alt = !r; return None }
            (0x3B..=0x44 | 0x57 | 0x58, false) => {
                let n = if code <= 0x44 { code - 0x3A } else { code - 0x57 + 11 };
                return Some(if self.alt && self.ctrl { Key::CtrlAltF(n) } else if self.alt { Key::AltF(n) } else { Key::F(n) });
            }
            (0x3A, false) => { self.caps = !self.caps; return None }
            (_, true) => return None,
            _ => {}
        }
        let (n, s) = if self.layout == Layout::Abnt2 { abnt2(code)? } else { us(code)? };
        let up = if n.is_alphabetic() { (self.shift > 0) != self.caps } else { self.shift > 0 };
        let c = if up { s } else { n };
        if self.ctrl && c.is_ascii_alphabetic() { return Some(Key::Char(((c as u8) & 0x1F) as char)); }
        Some(Key::Char(c))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(d: &mut Decoder, s: &[u8]) -> std::string::String { s.iter().filter_map(|&b| d.feed(b)).map(|k| match k { Key::Char(c) => c, _ => '?' }).collect() }
    #[test] fn us_basic_shift_caps() {
        let mut d = Decoder::new(Layout::Us);
        assert_eq!(run(&mut d, &[0x23, 0x12, 0x26, 0x26, 0x18]), "hello");
        assert_eq!(run(&mut d, &[0x2A, 0x23, 0xA3, 0xAA, 0x23]), "Hh");            // shift segurado so no primeiro; release ignorado
        assert_eq!(run(&mut d, &[0x3A, 0x1E, 0x9E, 0x3A, 0x1E]), "Aa");           // caps liga e desliga
        assert_eq!(run(&mut d, &[0x2A, 0x02, 0x82, 0xAA, 0x02]), "!1");
    }
    #[test] fn ctrl_arrows_and_ext() {
        let mut d = Decoder::new(Layout::Us);
        assert_eq!(run(&mut d, &[0x1D, 0x2E, 0xAE, 0x9D]), "\u{3}");               // Ctrl+C
        assert_eq!(d.feed(0xE0), None); assert_eq!(d.feed(0x48), Some(Key::Up));
        assert_eq!(d.feed(0xE0), None); assert_eq!(d.feed(0xC8), None);            // break da seta
    }
    #[test] fn function_keys_and_alt() {
        let mut d = Decoder::new(Layout::Us);
        assert_eq!(d.feed(0x3B), Some(Key::F(1))); assert_eq!(d.feed(0x58), Some(Key::F(12)));
        assert_eq!(d.feed(0x38), None); assert_eq!(d.feed(0x3C), Some(Key::AltF(2))); assert_eq!(d.feed(0xB8), None); assert_eq!(d.feed(0x3C), Some(Key::F(2)));
    }
    #[test] fn ctrl_alt_f() {
        let mut d = Decoder::new(Layout::Us);
        assert_eq!(d.feed(0x1D), None); assert_eq!(d.feed(0x38), None); assert_eq!(d.feed(0x41), Some(Key::CtrlAltF(7)));
    }
    #[test] fn abnt2_specials() {
        let mut d = Decoder::new(Layout::Abnt2);
        assert_eq!(run(&mut d, &[0x27, 0x73, 0x35, 0x2A, 0x27, 0x73, 0xAA]), "ç/;Ç?");
        d.set_layout(Layout::Us); assert_eq!(run(&mut d, &[0x27]), ";");
    }
}
