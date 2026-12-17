//! RTL8188EUS: ligar o MAC e carregar o firmware do 8051 (sequencia do driver GPL da Realtek, `rtl8188e_hal_init.c`).
//! So logica: o acesso aos registradores vem do trait `Chip` (kernel: transferencias de controle USB).
pub trait Chip {
    fn r8(&mut self, a: u16) -> Result<u8, &'static str>;
    fn write(&mut self, a: u16, d: &[u8]) -> Result<(), &'static str>;
    fn delay_us(&mut self, us: u64);
}
type R = Result<(), &'static str>;
const MCUFWDL: u16 = 0x80;
fn w8<C: Chip>(c: &mut C, a: u16, v: u8) -> R { c.write(a, &[v]) }
fn set<C: Chip>(c: &mut C, a: u16, clear: u8, on: u8) -> R { let v = c.r8(a)?; w8(c, a, v & !clear | on) }
fn poll<C: Chip>(c: &mut C, a: u16, mask: u8, want: u8, err: &'static str) -> R {
    for _ in 0..200 { if c.r8(a)? & mask == want { return Ok(()) } c.delay_us(1000) }
    Err(err)
}
/// CARDEMU -> ATIVO e habilita DMA/protocolo no REG_CR.
pub fn power_on<C: Chip>(c: &mut C) -> R {
    poll(c, 0x06, 2, 2, "energia nao ficou pronta")?;
    set(c, 0x02, 3, 0)?;
    set(c, 0x26, 0, 0x80)?;
    set(c, 0x05, 0x80, 0)?;
    set(c, 0x05, 0x18, 0)?;
    set(c, 0x05, 0, 1)?;
    poll(c, 0x05, 1, 0, "MAC nao ligou")?;
    set(c, 0x23, 0x10, 0)?;
    c.write(0x100, &[0, 0])?;
    c.write(0x100, &0x063Fu16.to_le_bytes())
}
fn reset_8051<C: Chip>(c: &mut C) -> R { set(c, 0x03, 4, 0)?; set(c, 0x03, 0, 4) }
/// `fw` e o arquivo com o cabecalho de 32 bytes (assinatura 0x88Ex).
pub fn load_firmware<C: Chip>(c: &mut C, fw: &[u8]) -> R {
    if fw.len() <= 32 || fw.len() > 32 + 8 * 4096 || u16::from_le_bytes([fw[0], fw[1]]) & 0xFFF0 != 0x88E0 { return Err("arquivo de firmware invalido") }
    let body = &fw[32..];
    if c.r8(MCUFWDL)? & 0x80 != 0 { w8(c, MCUFWDL, 0)?; reset_8051(c)?; }
    set(c, MCUFWDL, 0, 1)?;
    set(c, MCUFWDL + 2, 8, 0)?;
    set(c, MCUFWDL, 0, 4)?; // zera o resultado do checksum
    for (page, data) in body.chunks(4096).enumerate() {
        set(c, MCUFWDL + 2, 7, page as u8)?;
        for (i, block) in data.chunks(196).enumerate() {
            let mut b = [0u8; 196]; b[..block.len()].copy_from_slice(block);
            let n = (block.len() + 3) & !3; // completa com zeros ate multiplo de 4
            let at = 0x1000 + (i * 196) as u16;
            if n == 196 { c.write(at, &b)?; } else { for (k, w) in b[..n].chunks(4).enumerate() { c.write(at + (k * 4) as u16, w)?; } }
        }
    }
    let ok = poll(c, MCUFWDL, 4, 4, "checksum do firmware falhou");
    set(c, MCUFWDL, 1, 0)?;
    w8(c, MCUFWDL + 1, 0)?;
    ok?;
    set(c, MCUFWDL, 0x40, 2)?; // RDY ligado, WINTINI desligado
    reset_8051(c)?;
    poll(c, MCUFWDL, 0x40, 0x40, "firmware nao iniciou")
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake { m: Vec<u8>, ram: Vec<u8> }
    impl Chip for Fake {
        fn r8(&mut self, a: u16) -> Result<u8, &'static str> {
            Ok(match a { 0x05 => self.m[5] & !1, 0x06 => 2, 0x80 => self.m[0x80] | if self.ram.is_empty() { 0 } else { 4 } | if self.m[0x80] & 2 != 0 { 0x40 } else { 0 }, _ => self.m[a as usize] })
        }
        fn write(&mut self, a: u16, d: &[u8]) -> R {
            if a >= 0x1000 { let at = (self.m[0x82] & 7) as usize * 4096 + a as usize - 0x1000; if self.ram.len() < at + d.len() { self.ram.resize(at + d.len(), 0) } self.ram[at..at + d.len()].copy_from_slice(d) }
            else { self.m[a as usize..a as usize + d.len()].copy_from_slice(d) }
            Ok(())
        }
        fn delay_us(&mut self, _: u64) {}
    }
    #[test]
    fn liga_e_carrega() {
        let mut f = Fake { m: vec![0; 0x200], ram: Vec::new() };
        power_on(&mut f).unwrap();
        for bytes in [include_bytes!("../../firmware/rtlwifi/rtl8188eufw.bin").as_slice(), include_bytes!("../../firmware/rtlwifi/rtl8188eufw_i.bin")] {
            f.ram.clear(); load_firmware(&mut f, bytes).unwrap();
            assert_eq!(&f.ram[..bytes.len() - 32], &bytes[32..]);
        }
        assert!(load_firmware(&mut f, &[0; 64]).is_err());
    }
}
