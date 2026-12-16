//! Cabecalho do cartucho GBA (192 bytes em 0x00..0xC0 da ROM).
#[derive(Debug, PartialEq)]
pub enum CartError { TooShort, TooLong, BadFixed, BadChecksum }
#[derive(Debug, PartialEq)]
pub struct Header<'a> { pub title: &'a str, pub game_code: &'a str, pub maker: &'a str, pub version: u8 }
pub const MAX_ROM: usize = 32 << 20;
fn text(b: &[u8]) -> &str { let n = b.iter().position(|&c| c == 0).unwrap_or(b.len()); core::str::from_utf8(&b[..n]).unwrap_or("").trim_end() }
/// Confere tamanho, byte fixo 0xB2 (=0x96) e checksum de complemento (0xBD). O logo da Nintendo nao e verificado.
pub fn parse(rom: &[u8]) -> Result<Header<'_>, CartError> {
    if rom.len() < 0xC0 { return Err(CartError::TooShort) }
    if rom.len() > MAX_ROM { return Err(CartError::TooLong) }
    if rom[0xB2] != 0x96 { return Err(CartError::BadFixed) }
    let sum = rom[0xA0..0xBD].iter().fold(0x19u8, |a, &b| a.wrapping_add(b));
    if sum.wrapping_neg() != rom[0xBD] { return Err(CartError::BadChecksum) }
    Ok(Header { title: text(&rom[0xA0..0xAC]), game_code: text(&rom[0xAC..0xB0]), maker: text(&rom[0xB0..0xB2]), version: rom[0xBC] })
}
#[cfg(test)] mod t {
    use super::*;
    #[test] fn cabecalho() {
        let mut r = crate::t::rom(&[]);
        assert_eq!(parse(&r), Ok(Header { title: "TESTROM", game_code: "ATST", maker: "01", version: 0 }));
        r[0xA0] = b'X'; assert_eq!(parse(&r), Err(CartError::BadChecksum));
        r[0xB2] = 0; assert_eq!(parse(&r), Err(CartError::BadFixed));
        assert_eq!(parse(&r[..8]), Err(CartError::TooShort));
    }
}
