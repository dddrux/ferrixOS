//! Leitura ELF64 x86-64, sem alocacao. Execucao separada da identificacao.
type Result<T> = core::result::Result<T, &'static str>;
fn num<const N: usize>(data: &[u8], offset: usize) -> Result<[u8; N]> {
    data.get(offset..offset + N)
        .and_then(|b| b.try_into().ok())
        .ok_or("cabecalho incompleto")
}
pub struct Image<'a> {
    pub entry: u64,
    pub interpreter: Option<&'a str>,
    headers: &'a [u8],
    bytes: &'a [u8],
}
impl<'a> Image<'a> {
    pub fn parse(data: &'a [u8]) -> Result<Self> {
        if data.get(..7) != Some(b"\x7fELF\x02\x01\x01")
            || u16::from_le_bytes(num(data, 16)?) != 3
            || u16::from_le_bytes(num(data, 18)?) != 62
            || u32::from_le_bytes(num(data, 20)?) != 1
            || u16::from_le_bytes(num(data, 52)?) != 64
            || u16::from_le_bytes(num(data, 54)?) != 56
        {
            return Err("esperado ELF64 ET_DYN x86-64");
        }
        let entry = u64::from_le_bytes(num(data, 24)?);
        let off = word(data, 32)?;
        let count = u16::from_le_bytes(num(data, 56)?) as usize;
        if !(1..=128).contains(&count) || off < 64 {
            return Err("tabela invalida");
        }
        let headers = data
            .get(off..)
            .and_then(|s| s.get(..count * 56))
            .ok_or("tabela truncada")?;
        let mut interpreter = None;
        let mut executable = false;
        for h in headers.chunks_exact(56) {
            let kind = u32::from_le_bytes(num(h, 0)?);
            if kind != 1 && kind != 3 {
                continue;
            }
            let bytes = segment(data, h)?;
            if kind == 3 {
                let path = bytes.strip_suffix(&[0]).ok_or("PT_INTERP sem NUL")?;
                if path.is_empty() || path.contains(&0) || interpreter.is_some() {
                    return Err("PT_INTERP invalido");
                }
                interpreter = Some(core::str::from_utf8(path).map_err(|_| "PT_INTERP invalido")?);
            } else {
                let start = u64::from_le_bytes(num(h, 16)?);
                let size = u64::from_le_bytes(num(h, 40)?);
                if size < (bytes.len() as u64) || start.checked_add(size).is_none() {
                    return Err("PT_LOAD invalido");
                }
                if h[4] & 1 != 0 && entry >= start && entry - start < (bytes.len() as u64) {
                    executable = true
                }
            }
        }
        if !executable {
            return Err("entrada fora do codigo");
        }
        Ok(Self {
            entry,
            interpreter,
            headers,
            bytes: data,
        })
    }
    /// Perfil deliberadamente estreito do piloto. So para o objeto confiavel
    /// ligado no build, sem relocacoes, dados mutaveis, BSS ou bibliotecas.
    pub fn flat_rx(&self) -> Result<(&'a [u8], usize)> {
        if self.interpreter.is_some() {
            return Err("requer carregador dinamico Linux");
        }
        let h = self.headers;
        if h.len() != 56
            || u32::from_le_bytes(num(h, 0)?) != 1
            || u32::from_le_bytes(num(h, 4)?) != 5
            || word(h, 32)? != word(h, 40)?
            || word(h, 32)? > 4096
        {
            return Err("esperado um segmento RX de ate uma pagina");
        }
        let code = segment(self.bytes, h)?;
        let offset = self
            .entry
            .checked_sub(u64::from_le_bytes(num(h, 16)?))
            .ok_or("entrada invalida")?;
        if offset >= code.len() as u64 {
            return Err("entrada invalida");
        }
        Ok((code, offset as usize))
    }
}
fn word(data: &[u8], i: usize) -> Result<usize> {
    usize::try_from(u64::from_le_bytes(num(data, i)?)).map_err(|_| "fora do espaco de enderecos")
}
fn segment<'a>(data: &'a [u8], h: &[u8]) -> Result<&'a [u8]> {
    let n = word(h, 32)?;
    data.get(word(h, 8)?..)
        .and_then(|b| b.get(..n))
        .ok_or("segmento truncado")
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> [u8; 121] {
        let mut b = [0u8; 121];
        b[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        for (i, v) in [
            (16, 3),
            (18, 62),
            (20, 1),
            (24, 120),
            (32, 64),
            (52, 64),
            (54, 56),
            (56, 1),
            (64, 1),
            (68, 5),
            (72, 120),
            (80, 120),
            (96, 1),
            (104, 1),
            (120, 195),
        ] {
            b[i] = v
        }
        b
    }
    #[test]
    fn valid() {
        let b = sample();
        assert_eq!(
            Image::parse(&b).unwrap().flat_rx().unwrap(),
            (&[195][..], 0)
        );
        for i in 0..b.len() {
            assert!(Image::parse(&b[..i]).is_err())
        }
    }
    #[test]
    fn rejected() {
        for (pos, v) in [
            (4, 1),
            (18, 3),
            (24, 121),
            (68, 4),
            (104, 0),
            (39, 255),
            (79, 255),
        ] {
            let mut b = sample();
            b[pos] = v;
            assert!(Image::parse(&b).is_err())
        }
        let mut b = sample();
        b[68] = 7;
        assert!(Image::parse(&b).unwrap().flat_rx().is_err());
    }
}
