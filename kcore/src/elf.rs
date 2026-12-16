//! ELF32 little-endian i386: cabecalho + program headers (PT_LOAD, PT_INTERP, PT_PHDR). Sem alocacao.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Phdr { pub kind: u32, pub off: u32, pub vaddr: u32, pub filesz: u32, pub memsz: u32, pub flags: u32, pub align: u32 }
pub const PT_LOAD: u32 = 1; pub const PT_INTERP: u32 = 3; pub const PT_PHDR: u32 = 6;
pub const ET_EXEC: u16 = 2; pub const ET_DYN: u16 = 3;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Header { pub etype: u16, pub entry: u32, pub phoff: u32, pub phentsize: u16, pub phnum: u16 }
fn u16at(b: &[u8], o: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?)) }
fn u32at(b: &[u8], o: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?)) }
pub fn parse_header(b: &[u8]) -> Result<Header, &'static str> {
    if b.len() < 52 || &b[..4] != b"\x7fELF" { return Err("not an ELF file") }
    if b[4] != 1 || b[5] != 1 || b[6] != 1 { return Err("not ELF32 little-endian/current") }
    if u16at(b, 18) != Some(3) || u32at(b, 20) != Some(1) { return Err("not i386/current") }
    let etype = u16at(b, 16).unwrap();
    if etype != ET_EXEC && etype != ET_DYN { return Err("not executable") }
    let h = Header { etype, entry: u32at(b, 24).unwrap(), phoff: u32at(b, 28).unwrap(), phentsize: u16at(b, 42).unwrap(), phnum: u16at(b, 44).unwrap() };
    // O tamanho declarado do cabecalho e a tabela de program headers precisam
    // caber integralmente no arquivo. Evita leituras truncadas e overflow.
    if u16at(b, 40) != Some(52) || h.phentsize < 32 || h.phnum == 0 || h.phnum > 64 {
        return Err("bad ELF header/program headers");
    }
    let table_len = (h.phnum as usize)
        .checked_mul(h.phentsize as usize)
        .ok_or("program header overflow")?;
    let table_end = (h.phoff as usize)
        .checked_add(table_len)
        .ok_or("program header overflow")?;
    if h.phoff < 52 || table_end > b.len() { return Err("program headers outside file") }
    Ok(h)
}
/// `b` precisa conter a tabela de program headers (leia `phoff + phnum*phentsize` bytes).
pub fn phdr(b: &[u8], h: &Header, i: usize) -> Option<Phdr> {
    if i >= h.phnum as usize || h.phentsize < 32 { return None }
    let o = (h.phoff as usize).checked_add(i.checked_mul(h.phentsize as usize)?)?;
    let end = o.checked_add(32)?;
    if end > b.len() { return None }
    Some(Phdr { kind: u32at(b, o)?, off: u32at(b, o + 4)?, vaddr: u32at(b, o + 8)?, filesz: u32at(b, o + 16)?, memsz: u32at(b, o + 20)?, flags: u32at(b, o + 24)?, align: u32at(b, o + 28)? })
}
#[cfg(test)] mod t {
    use super::*;
    #[test] fn parses() {
        let mut b = [0u8; 52 + 32];
        b[..4].copy_from_slice(b"\x7fELF"); b[4] = 1; b[5] = 1; b[6] = 1; b[16] = 2; b[18] = 3;
        b[20..24].copy_from_slice(&1u32.to_le_bytes()); b[24..28].copy_from_slice(&0x8048100u32.to_le_bytes()); b[28] = 52; b[40..42].copy_from_slice(&52u16.to_le_bytes()); b[42] = 32; b[44] = 1;
        b[52] = 1; b[52 + 8..52 + 12].copy_from_slice(&0x8048000u32.to_le_bytes()); b[52 + 16] = 0x10; b[52 + 20] = 0x20; b[52 + 24] = 5; b[52 + 28] = 1;
        let h = parse_header(&b).unwrap();
        assert_eq!(h.entry, 0x8048100);
        let p = phdr(&b, &h, 0).unwrap();
        assert_eq!((p.kind, p.vaddr, p.filesz, p.memsz, p.flags), (PT_LOAD, 0x8048000, 0x10, 0x20, 5));
        assert!(phdr(&b, &h, 1).is_none());
        b[18] = 62; assert!(parse_header(&b).is_err());
    }
    #[test] fn rejects_truncated_program_header_table() {
        let mut b = [0u8; 52];
        b[..4].copy_from_slice(b"\x7fELF"); b[4] = 1; b[5] = 1; b[6] = 1;
        b[16..18].copy_from_slice(&ET_EXEC.to_le_bytes());
        b[18..20].copy_from_slice(&3u16.to_le_bytes());
        b[20..24].copy_from_slice(&1u32.to_le_bytes());
        b[40..42].copy_from_slice(&52u16.to_le_bytes());
        b[42..44].copy_from_slice(&32u16.to_le_bytes());
        b[44..46].copy_from_slice(&1u16.to_le_bytes());
        assert!(parse_header(&b).is_err());
    }
}
