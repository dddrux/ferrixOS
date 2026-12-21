//! java.io de dados: ByteArrayInput/OutputStream e DataInput/OutputStream. Estado em `vm.ext` (fluxos de leitura / saidas); o campo 0 do objeto guarda o indice.
use crate::{lcdui::{campo, set_campo}, nativos::txt, vm::{Nat, Obj, Th, Valor, Vm}};
use alloc::{vec, vec::Vec};

type Rs = Result<Option<Valor>, Th>;
const EOF: Th = Th::Throw("java/io/EOFException");
const IDX: Th = Th::Throw("java/lang/ArrayIndexOutOfBoundsException");
const LIM_SAIDA: usize = 8 << 20; // por ByteArrayOutputStream

pub fn procurar(cls: &str, nome: &str, desc: &str) -> Option<Nat> {
    let f: Nat = match (cls, nome, desc) {
        ("java/io/ByteArrayInputStream", "<init>", "([B)V") => bai_init,
        ("java/io/ByteArrayInputStream", "<init>", "([BII)V") => bai_init3,
        ("java/io/DataInputStream", "<init>", "(Ljava/io/InputStream;)V") | ("java/io/DataOutputStream", "<init>", "(Ljava/io/OutputStream;)V") => copia_idx,
        ("java/io/InputStreamReader", "<init>", "(Ljava/io/InputStream;)V") | ("java/io/InputStreamReader", "<init>", "(Ljava/io/InputStream;Ljava/lang/String;)V") => copia_idx,
        ("java/io/InputStreamReader", "read", "()I") => isr_read,
        ("java/io/InputStreamReader", "close", "()V") => nada,
        ("java/io/DataInputStream", "readBoolean", "()Z") => r_bool,
        ("java/io/DataInputStream", "readByte", "()B") => r_byte,
        ("java/io/DataInputStream", "readUnsignedByte", "()I") => r_ubyte,
        ("java/io/DataInputStream", "readShort", "()S") => r_short,
        ("java/io/DataInputStream", "readUnsignedShort", "()I") | ("java/io/DataInputStream", "readChar", "()C") => r_ushort,
        ("java/io/DataInputStream", "readInt", "()I") => r_int,
        ("java/io/DataInputStream", "readLong", "()J") => r_long,
        ("java/io/DataInputStream", "readUTF", "()Ljava/lang/String;") => r_utf,
        ("java/io/DataInputStream", "readFully", "([B)V") => r_full,
        ("java/io/DataInputStream", "readFully", "([BII)V") => r_full3,
        ("java/io/DataInputStream", "skipBytes", "(I)I") => r_skip,
        ("java/io/OutputStream", "<init>", "()V") | ("java/io/OutputStream", "flush", "()V") | ("java/io/OutputStream", "close", "()V") => nada,
        ("java/io/ByteArrayOutputStream", "<init>", "()V") | ("java/io/ByteArrayOutputStream", "<init>", "(I)V") => bao_init,
        ("java/io/ByteArrayOutputStream", "toByteArray", "()[B") => bao_bytes,
        ("java/io/ByteArrayOutputStream", "size", "()I") => bao_size,
        ("java/io/ByteArrayOutputStream", "reset", "()V") => bao_reset,
        ("java/io/OutputStream", "write", "(I)V") | ("java/io/DataOutputStream", "writeByte", "(I)V") | ("java/io/DataOutputStream", "writeBoolean", "(Z)V") => w_byte,
        ("java/io/OutputStream", "write", "([B)V") => w_arr,
        ("java/io/OutputStream", "write", "([BII)V") => w_arr3,
        ("java/io/DataOutputStream", "writeShort", "(I)V") | ("java/io/DataOutputStream", "writeChar", "(I)V") => w_short,
        ("java/io/DataOutputStream", "writeInt", "(I)V") => w_int,
        ("java/io/DataOutputStream", "writeLong", "(J)V") => w_long,
        ("java/io/DataOutputStream", "writeUTF", "(Ljava/lang/String;)V") => w_utf,
        _ => return None,
    };
    Some(f)
}

fn nada(_: &mut Vm, _: &[Valor]) -> Rs { Ok(None) }
fn bytes_de(vm: &Vm, arr: Valor, off: i32, len: i32) -> Result<Vec<u8>, Th> {
    match vm.obj(arr.r())? {
        Obj::Bs(v) => { if off < 0 || len < 0 || (off as usize).saturating_add(len as usize) > v.len() { return Err(IDX) } Ok(v[off as usize..(off + len) as usize].iter().map(|&b| b as u8).collect()) }
        _ => Err(Th::Fatal("esperava byte[]")),
    }
}
fn alen(vm: &Vm, r: Valor) -> Result<i32, Th> { match vm.obj(r.r())? { Obj::Bs(v) => Ok(v.len() as i32), _ => Err(Th::Fatal("esperava byte[]")) } }
fn idx(vm: &Vm, this: Valor, n: usize) -> Result<usize, Th> { let i = campo(vm, this, 0)?.i() as usize; if i < n { Ok(i) } else { Err(Th::Fatal("fluxo invalido")) } }

// ---------- entrada ----------
fn novo_fluxo(vm: &mut Vm, this: Valor, d: Vec<u8>) -> Rs {
    vm.ext.bytes_fluxos += d.len(); vm.ext.fluxos.push((d, 0));
    set_campo(vm, this, 0, Valor::I(vm.ext.fluxos.len() as i32 - 1))?; Ok(None)
}
fn bai_init(vm: &mut Vm, a: &[Valor]) -> Rs { let l = alen(vm, a[1])?; let d = bytes_de(vm, a[1], 0, l)?; novo_fluxo(vm, a[0], d) }
fn bai_init3(vm: &mut Vm, a: &[Valor]) -> Rs { let d = bytes_de(vm, a[1], a[2].i(), a[3].i())?; novo_fluxo(vm, a[0], d) }
/// DataInputStream(in) / DataOutputStream(out): compartilham o mesmo estado do fluxo interno.
fn copia_idx(vm: &mut Vm, a: &[Valor]) -> Rs { let v = campo(vm, a[1], 0)?; set_campo(vm, a[0], 0, v)?; Ok(None) }
fn pegar(vm: &mut Vm, this: Valor, n: usize) -> Result<Vec<u8>, Th> {
    let i = idx(vm, this, vm.ext.fluxos.len())?; let (d, p) = &mut vm.ext.fluxos[i];
    if d.len() - *p < n { return Err(EOF) }
    let r = d[*p..*p + n].to_vec(); *p += n; Ok(r)
}
fn isr_read(vm: &mut Vm, a: &[Valor]) -> Rs {
    let i = idx(vm, a[0], vm.ext.fluxos.len())?; let (d, p) = &mut vm.ext.fluxos[i];
    Ok(Some(Valor::I(utf8_um(d, p))))
}
/// Proximo caractere UTF-8 do fluxo (-1 = fim; byte invalido ou fora do BMP vira U+FFFD).
fn utf8_um(d: &[u8], p: &mut usize) -> i32 {
    let Some(&b) = d.get(*p) else { return -1 };
    let n = match b { 0..=0x7F => 1, 0xC2..=0xDF => 2, 0xE0..=0xEF => 3, 0xF0..=0xF4 => 4, _ => 1 };
    let c = d.get(*p..*p + n).and_then(|s| core::str::from_utf8(s).ok()).and_then(|s| s.chars().next());
    match c { Some(c) => { *p += n; if (c as u32) <= 0xFFFF { c as i32 } else { 0xFFFD } } None => { *p += 1; 0xFFFD } }
}
#[cfg(test)]
mod testes_isr {
    #[test]
    fn le_utf8_ate_o_fim() {
        let (d, mut p) = ([b'a', 0xC3, 0xA9, 0xFF], 0);
        assert_eq!([0; 5].map(|_| super::utf8_um(&d, &mut p)), [97, 233, 0xFFFD, -1, -1]);
    }
}
fn r_bool(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I((pegar(vm, a[0], 1)?[0] != 0) as i32))) }
fn r_byte(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(pegar(vm, a[0], 1)?[0] as i8 as i32))) }
fn r_ubyte(vm: &mut Vm, a: &[Valor]) -> Rs { Ok(Some(Valor::I(pegar(vm, a[0], 1)?[0] as i32))) }
fn r_short(vm: &mut Vm, a: &[Valor]) -> Rs { let b = pegar(vm, a[0], 2)?; Ok(Some(Valor::I(i16::from_be_bytes([b[0], b[1]]) as i32))) }
fn r_ushort(vm: &mut Vm, a: &[Valor]) -> Rs { let b = pegar(vm, a[0], 2)?; Ok(Some(Valor::I(u16::from_be_bytes([b[0], b[1]]) as i32))) }
fn r_int(vm: &mut Vm, a: &[Valor]) -> Rs { let b = pegar(vm, a[0], 4)?; Ok(Some(Valor::I(i32::from_be_bytes([b[0], b[1], b[2], b[3]])))) }
fn r_long(vm: &mut Vm, a: &[Valor]) -> Rs { let b = pegar(vm, a[0], 8)?; Ok(Some(Valor::L(i64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])))) }
fn decodificar(b: &[u8]) -> Option<Vec<u16>> {
    let (mut o, mut i) = (Vec::new(), 0);
    while i < b.len() {
        let c = b[i] as u16;
        match c >> 4 {
            0..=7 => { o.push(c); i += 1 }
            12 | 13 => { let c2 = *b.get(i + 1)? as u16; if c2 & 0xC0 != 0x80 { return None } o.push((c & 0x1F) << 6 | (c2 & 0x3F)); i += 2 }
            14 => { let (c2, c3) = (*b.get(i + 1)? as u16, *b.get(i + 2)? as u16); if c2 & 0xC0 != 0x80 || c3 & 0xC0 != 0x80 { return None } o.push((c & 0x0F) << 12 | (c2 & 0x3F) << 6 | (c3 & 0x3F)); i += 3 }
            _ => return None,
        }
    }
    Some(o)
}
fn r_utf(vm: &mut Vm, a: &[Valor]) -> Rs {
    let h = pegar(vm, a[0], 2)?; let n = u16::from_be_bytes([h[0], h[1]]) as usize;
    let b = pegar(vm, a[0], n)?;
    let s = decodificar(&b).ok_or(Th::Throw("java/io/UTFDataFormatException"))?;
    Ok(Some(Valor::R(vm.alloc(Obj::Str(s)))))
}
fn escrever(vm: &mut Vm, arr: Valor, off: usize, d: &[u8]) -> Result<(), Th> { if let Obj::Bs(v) = vm.obj_mut(arr.r())? { for (k, &b) in d.iter().enumerate() { v[off + k] = b as i8 } } Ok(()) }
fn r_full(vm: &mut Vm, a: &[Valor]) -> Rs { let l = alen(vm, a[1])?; r_full3(vm, &[a[0], a[1], Valor::I(0), Valor::I(l)]) }
fn r_full3(vm: &mut Vm, a: &[Valor]) -> Rs {
    let (off, len) = (a[2].i(), a[3].i()); let tam = alen(vm, a[1])?;
    if off < 0 || len < 0 || off as i64 + len as i64 > tam as i64 { return Err(IDX) }
    let d = pegar(vm, a[0], len as usize)?; escrever(vm, a[1], off as usize, &d)?; Ok(None)
}
fn r_skip(vm: &mut Vm, a: &[Valor]) -> Rs {
    let i = idx(vm, a[0], vm.ext.fluxos.len())?; let (d, p) = &mut vm.ext.fluxos[i];
    let n = (a[1].i().max(0) as usize).min(d.len() - *p); *p += n; Ok(Some(Valor::I(n as i32)))
}

// ---------- saida ----------
fn bao_init(vm: &mut Vm, a: &[Valor]) -> Rs { vm.ext.saidas.push(Vec::new()); set_campo(vm, a[0], 0, Valor::I(vm.ext.saidas.len() as i32 - 1))?; Ok(None) }
fn saida(vm: &mut Vm, this: Valor, d: &[u8]) -> Rs {
    let i = idx(vm, this, vm.ext.saidas.len())?; let s = &mut vm.ext.saidas[i];
    if s.len() + d.len() > LIM_SAIDA { return Err(Th::Throw("java/lang/OutOfMemoryError")) }
    s.extend_from_slice(d); Ok(None)
}
fn bao_bytes(vm: &mut Vm, a: &[Valor]) -> Rs { let i = idx(vm, a[0], vm.ext.saidas.len())?; let v = vm.ext.saidas[i].iter().map(|&b| b as i8).collect(); Ok(Some(Valor::R(vm.alloc(Obj::Bs(v))))) }
fn bao_size(vm: &mut Vm, a: &[Valor]) -> Rs { let i = idx(vm, a[0], vm.ext.saidas.len())?; Ok(Some(Valor::I(vm.ext.saidas[i].len() as i32))) }
fn bao_reset(vm: &mut Vm, a: &[Valor]) -> Rs { let i = idx(vm, a[0], vm.ext.saidas.len())?; vm.ext.saidas[i].clear(); Ok(None) }
fn w_byte(vm: &mut Vm, a: &[Valor]) -> Rs { saida(vm, a[0], &[a[1].i() as u8]) }
fn w_short(vm: &mut Vm, a: &[Valor]) -> Rs { saida(vm, a[0], &(a[1].i() as u16).to_be_bytes()) }
fn w_int(vm: &mut Vm, a: &[Valor]) -> Rs { saida(vm, a[0], &a[1].i().to_be_bytes()) }
fn w_long(vm: &mut Vm, a: &[Valor]) -> Rs { saida(vm, a[0], &a[1].l().to_be_bytes()) }
fn w_arr(vm: &mut Vm, a: &[Valor]) -> Rs { let l = alen(vm, a[1])?; let d = bytes_de(vm, a[1], 0, l)?; saida(vm, a[0], &d) }
fn w_arr3(vm: &mut Vm, a: &[Valor]) -> Rs { let d = bytes_de(vm, a[1], a[2].i(), a[3].i())?; saida(vm, a[0], &d) }
fn w_utf(vm: &mut Vm, a: &[Valor]) -> Rs {
    let s = txt(vm, a[1])?; let mut b: Vec<u8> = Vec::new();
    for &c in &s {
        if (1..=0x7f).contains(&c) { b.push(c as u8) }
        else if c <= 0x7ff { b.extend_from_slice(&[0xC0 | (c >> 6) as u8, 0x80 | (c & 0x3F) as u8]) }
        else { b.extend_from_slice(&[0xE0 | (c >> 12) as u8, 0x80 | ((c >> 6) & 0x3F) as u8, 0x80 | (c & 0x3F) as u8]) }
    }
    if b.len() > 65535 { return Err(Th::Throw("java/io/UTFDataFormatException")) }
    let mut o = vec![(b.len() >> 8) as u8, b.len() as u8]; o.extend_from_slice(&b); saida(vm, a[0], &o)
}
