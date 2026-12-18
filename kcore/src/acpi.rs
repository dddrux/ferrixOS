//! ACPI minimo para desligar/reiniciar: RSDP -> RSDT -> FADT, tipos de sono (`_S5_`/`_S3_`) lidos do DSDT sem interpretador AML.
//! So parsing de bytes (o kernel le a memoria fisica e passa as fatias); testado no PC com tabelas sinteticas.
use alloc::vec::Vec;

pub fn sum_ok(b: &[u8]) -> bool { b.iter().fold(0u8, |a, &x| a.wrapping_add(x)) == 0 }
fn u32_at(b: &[u8], i: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)) }
/// Endereco fisico do RSDT a partir dos 20 primeiros bytes do RSDP (ACPI 1.0).
pub fn parse_rsdp(b: &[u8]) -> Option<u32> {
    let h = b.get(..20)?;
    if &h[..8] != b"RSD PTR " || !sum_ok(h) { return None }
    u32_at(h, 16)
}
/// (assinatura, comprimento) de uma tabela, com checksum conferido sobre `b[..len]`.
pub fn table(b: &[u8]) -> Option<([u8; 4], usize)> {
    let len = u32_at(b, 4)? as usize;
    if len < 36 || len > b.len() || !sum_ok(&b[..len]) { return None }
    Some((b[..4].try_into().ok()?, len))
}
/// Enderecos das tabelas listadas no RSDT.
pub fn rsdt_entries(b: &[u8]) -> Vec<u32> {
    let Some((_, len)) = table(b) else { return Vec::new() };
    (36..len.saturating_sub(3)).step_by(4).filter_map(|i| u32_at(b, i)).collect()
}
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Fadt { pub dsdt: u32, pub smi_cmd: u32, pub acpi_enable: u8, pub pm1a_cnt: u32, pub pm1b_cnt: u32, pub flags: u32, pub reset: Option<(u8, u64, u8)> } // reset = (espaco, endereco, valor)
pub fn parse_fadt(b: &[u8]) -> Option<Fadt> {
    let (sig, len) = table(b)?;
    if &sig != b"FACP" || len < 116 { return None }
    let flags = u32_at(b, 112)?;
    let reset = if len >= 129 && flags & (1 << 10) != 0 {
        let a = u64::from_le_bytes(b.get(120..128)?.try_into().ok()?);
        Some((b[116], a, b[128]))
    } else { None };
    Some(Fadt { dsdt: u32_at(b, 40)?, smi_cmd: u32_at(b, 48)?, acpi_enable: b[52], pm1a_cnt: u32_at(b, 64)?, pm1b_cnt: u32_at(b, 68)?, flags, reset })
}
/// SLP_TYPa/SLP_TYPb de `_S5_`, `_S3_`... procurando `Name(_Sx_, Package(){a, b, ..})` nos bytes AML (heuristica classica, sem interpretador).
pub fn sleep_types(aml: &[u8], name: &[u8; 4]) -> Option<(u8, u8)> {
    let mut from = 0;
    while let Some(p) = aml.get(from..)?.windows(4).position(|w| w == name) {
        let i = from + p; from = i + 1;
        let decl = (i >= 1 && aml[i - 1] == 0x08) || (i >= 2 && aml[i - 2] == 0x08 && aml[i - 1] == b'\\');
        if !decl || aml.get(i + 4) != Some(&0x12) { continue }
        let mut j = i + 5;
        j += 1 + (aml.get(j)? >> 6) as usize; // PkgLength: byte lider (2 bits altos = bytes extras)
        j += 1; // NumElements
        let mut v = [0u8; 2];
        for e in v.iter_mut() {
            *e = match *aml.get(j)? { 0x0A => { j += 2; *aml.get(j - 1)? } 0x0B => { j += 3; *aml.get(j - 2)? } 0x00 => { j += 1; 0 } 0x01 => { j += 1; 1 } _ => return None };
        }
        return Some((v[0], v[1]));
    }
    None
}
pub const SLP_EN: u16 = 1 << 13;
pub const SCI_EN: u16 = 1;
/// Valor de PM1x_CNT para entrar no estado de sono `typ`.
pub fn slp_cnt(typ: u8) -> u16 { ((typ as u16 & 7) << 10) | SLP_EN }

#[cfg(test)] mod t {
    use super::*;
    fn fix(v: &mut Vec<u8>) { v[9] = 0; let s = v.iter().fold(0u8, |a, &x| a.wrapping_add(x)); v[9] = 0u8.wrapping_sub(s) }
    fn tab(sig: &[u8; 4], body: usize) -> Vec<u8> { let mut v = vec![0u8; 36 + body]; v[..4].copy_from_slice(sig); let l = v.len() as u32; v[4..8].copy_from_slice(&l.to_le_bytes()); v }
    #[test] fn rsdp_e_rsdt() {
        let mut r = vec![0u8; 20]; r[..8].copy_from_slice(b"RSD PTR "); r[16..20].copy_from_slice(&0x1234u32.to_le_bytes());
        r[8] = 0u8.wrapping_sub(r.iter().fold(0u8, |a, &x| a.wrapping_add(x)));
        assert_eq!(parse_rsdp(&r), Some(0x1234)); r[3] ^= 1; assert_eq!(parse_rsdp(&r), None);
        let mut t = tab(b"RSDT", 8); t[36..40].copy_from_slice(&0xAAu32.to_le_bytes()); t[40..44].copy_from_slice(&0xBBu32.to_le_bytes()); fix(&mut t);
        assert_eq!(rsdt_entries(&t), vec![0xAA, 0xBB]); t[40] ^= 1; assert!(rsdt_entries(&t).is_empty()); // checksum quebrado
    }
    #[test] fn fadt() {
        let mut t = tab(b"FACP", 100); // 136 bytes
        t[40..44].copy_from_slice(&0xD5D7u32.to_le_bytes()); t[48..52].copy_from_slice(&0xB2u32.to_le_bytes()); t[52] = 0xA0;
        t[64..68].copy_from_slice(&0x1004u32.to_le_bytes()); t[112..116].copy_from_slice(&(1u32 << 10).to_le_bytes());
        t[116] = 1; t[120..128].copy_from_slice(&0xCF9u64.to_le_bytes()); t[128] = 6; fix(&mut t);
        let f = parse_fadt(&t).unwrap();
        assert_eq!((f.dsdt, f.smi_cmd, f.acpi_enable, f.pm1a_cnt, f.pm1b_cnt), (0xD5D7, 0xB2, 0xA0, 0x1004, 0));
        assert_eq!(f.reset, Some((1, 0xCF9, 6)));
        t[113] = 0; fix(&mut t); assert_eq!(parse_fadt(&t).unwrap().reset, None); // RESET_REG_SUP desligado
        assert!(parse_fadt(&tab(b"DSDT", 100)).is_none());
    }
    #[test] fn s5() {
        let mut a = vec![0x10, 0x20, 0x08]; a.extend_from_slice(b"_S5_"); a.extend_from_slice(&[0x12, 0x06, 0x04, 0x0A, 0x05, 0x0A, 0x05, 0x0A, 0x00, 0x0A, 0x00, 0xAA]);
        assert_eq!(sleep_types(&a, b"_S5_"), Some((5, 5)));
        assert_eq!(sleep_types(&a, b"_S3_"), None);
        let mut c = vec![0x08, 0x5C]; c.extend_from_slice(b"_S3_"); c.extend_from_slice(&[0x12, 0x04, 0x02, 0x01, 0x00]);
        assert_eq!(sleep_types(&c, b"_S3_"), Some((1, 0)));
        let mut d = b"xx_S5_".to_vec(); d.extend_from_slice(&[0x12, 0x04, 0x02, 0x0A, 0x05, 0x0A, 0x05]); assert_eq!(sleep_types(&d, b"_S5_"), None); // sem Name(
        assert_eq!(slp_cnt(5), 0x1400 | 0x2000);
    }
}

/// Endereco do FACS (X_FIRMWARE_CTRL se houver, senao FIRMWARE_CTRL) dentro da FADT.
pub fn fadt_facs(b: &[u8]) -> Option<u64> {
    let (sig, len) = table(b)?;
    if &sig != b"FACP" { return None }
    let x = if len >= 140 { u64::from_le_bytes(b.get(132..140)?.try_into().ok()?) } else { 0 };
    let a = if x != 0 { x } else { u32_at(b, 36)? as u64 };
    if a == 0 { None } else { Some(a) }
}
/// FACS: assinatura de hardware, vetor de retomada (S3) e flags. O FACS nao tem checksum.
pub struct Facs { pub len: u32, pub hw_sig: u32, pub wake_vec: u32, pub flags: u32, pub x_wake: u64, pub version: u8 }
pub fn parse_facs(b: &[u8]) -> Option<Facs> {
    if b.get(..4)? != b"FACS" { return None }
    let len = u32_at(b, 4)?;
    if len < 24 { return None }
    let x_wake = if len >= 32 && b.len() >= 32 { u64::from_le_bytes(b[24..32].try_into().ok()?) } else { 0 };
    let version = if len >= 33 && b.len() >= 33 { b[32] } else { 0 };
    Some(Facs { len, hw_sig: u32_at(b, 8)?, wake_vec: u32_at(b, 12)?, flags: u32_at(b, 20)?, x_wake, version })
}

#[cfg(test)]
mod facs_tests {
    use super::*;
    #[test] fn facs_basico() {
        let mut b = vec![0u8; 64]; b[..4].copy_from_slice(b"FACS"); b[4..8].copy_from_slice(&64u32.to_le_bytes());
        b[8..12].copy_from_slice(&0xAABBCCDDu32.to_le_bytes()); b[12..16].copy_from_slice(&0x1234u32.to_le_bytes()); b[20..24].copy_from_slice(&1u32.to_le_bytes()); b[32] = 2;
        let f = parse_facs(&b).unwrap();
        assert_eq!((f.hw_sig, f.wake_vec, f.flags, f.version, f.x_wake), (0xAABBCCDD, 0x1234, 1, 2, 0));
    }
    #[test] fn facs_invalido() { assert!(parse_facs(b"XXXX").is_none()); assert!(parse_facs(&[0u8; 64]).is_none()); let mut b = vec![0u8; 16]; b[..4].copy_from_slice(b"FACS"); b[4..8].copy_from_slice(&16u32.to_le_bytes()); assert!(parse_facs(&b).is_none()); }
}
