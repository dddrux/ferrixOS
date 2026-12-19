//! Pacote de dados da imagem ("FXDT"): programas grandes (rx.elf) ficam FORA do kernel, num trecho fixo do disco, e o kernel os le por INT 13h.
//! Formato: "FXDT", n u32, total u32 (bytes do pacote inteiro, cabecalho incluso), depois n x [nome 24 bytes][tam u32][dados alinhados em 4].
use alloc::vec::Vec;
pub const MAGIC: &[u8; 4] = b"FXDT";
/// Setor (LBA) onde o pacote comeca: depois do maior kernel possivel (modo alto: 1 + 3327 setores, ~1,6 MiB; modo baixo usa so 1144) e antes da particao 1 (LBA 4096).
pub const LBA: u64 = 3328;
/// Setores reservados ate a particao 1 (384 KiB).
/// Setor onde comeca a particao unica (FAT16 + HOME): 4 MiB. O pacote de dados ocupa LBA..PART_LBA (~2,4 MiB).
pub const PART_LBA: u32 = 8192;
pub const MAX_SECTORS: usize = PART_LBA as usize - LBA as usize;
const HDR: usize = 12;
/// Monta o pacote (usado pelo mkimage). `Err` se nome longo ou se passar de `MAX_SECTORS`.
pub fn build(items: &[(&str, &[u8])]) -> Result<Vec<u8>, &'static str> {
    let mut v = Vec::new();
    v.extend_from_slice(MAGIC); v.extend_from_slice(&(items.len() as u32).to_le_bytes()); v.extend_from_slice(&[0; 4]);
    for (name, d) in items {
        if name.len() > 23 { return Err("nome longo demais") }
        let mut n = name.as_bytes().to_vec(); n.resize(24, 0);
        v.extend_from_slice(&n); v.extend_from_slice(&(d.len() as u32).to_le_bytes()); v.extend_from_slice(d);
        v.resize((v.len() + 3) & !3, 0);
    }
    if v.len() > MAX_SECTORS * 512 { return Err("pacote maior que o espaco reservado") }
    let t = v.len() as u32; v[8..12].copy_from_slice(&t.to_le_bytes());
    Ok(v)
}
/// Tamanho total anunciado no primeiro setor (None se nao for um pacote valido ou passar do limite).
pub fn total_len(sector0: &[u8]) -> Option<usize> {
    if sector0.len() < HDR || &sector0[..4] != MAGIC { return None }
    let t = u32::from_le_bytes(sector0[8..12].try_into().ok()?) as usize;
    if t < HDR || t > MAX_SECTORS * 512 { None } else { Some(t) }
}
/// Lista (nome, dados) de um pacote inteiro; None se truncado/corrompido.
pub fn parse(b: &[u8]) -> Option<Vec<(&str, &[u8])>> {
    let t = total_len(b)?;
    if b.len() < t { return None }
    let n = u32::from_le_bytes(b[4..8].try_into().ok()?) as usize;
    let (mut o, mut out) = (HDR, Vec::new());
    for _ in 0..n {
        let h = b.get(o..o.checked_add(28)?)?;
        if o + 28 > t { return None }
        let end = h[..24].iter().position(|&c| c == 0).unwrap_or(24);
        let name = core::str::from_utf8(&h[..end]).ok()?;
        let len = u32::from_le_bytes(h[24..28].try_into().ok()?) as usize;
        let d = b.get(o + 28..(o + 28).checked_add(len)?)?;
        if o + 28 + len > t { return None }
        out.push((name, d));
        o = (o + 28 + len + 3) & !3;
    }
    Some(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ida_e_volta() {
        let a = [1u8, 2, 3]; let b = [9u8; 1000];
        let p = build(&[("rx", &a), ("outro", &b)]).unwrap();
        assert_eq!(total_len(&p[..512.min(p.len())]), Some(p.len()));
        let l = parse(&p).unwrap();
        assert_eq!(l.len(), 2); assert_eq!(l[0], ("rx", &a[..])); assert_eq!(l[1].0, "outro"); assert_eq!(l[1].1, &b[..]);
    }
    #[test] fn rejeita_lixo() {
        assert!(total_len(&[0; 512]).is_none());
        let p = build(&[("x", &[1, 2, 3, 4])]).unwrap();
        assert!(parse(&p[..p.len() - 1]).is_none());
        let mut q = p.clone(); q[24 + 12] = 0xFF; q[24 + 13] = 0xFF;   // tamanho do item absurdo
        assert!(parse(&q).is_none());
    }
    #[test] fn limites() {
        assert!(build(&[("x", &vec![0u8; MAX_SECTORS * 512])]).is_err());
        assert!(build(&[("nome-com-mais-de-vinte-e-tres-letras", &[])]).is_err());
        assert!(build(&[("x", &vec![0u8; 300_000])]).is_ok());
    }
}
