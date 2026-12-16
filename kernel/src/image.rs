//! Decodificador seguro de imagens e redimensionador para wallpapers.
//! Formatos suportados: BMP 24/32-bit BI_RGB e PPM P6 (8-bit RGB).
use alloc::vec::Vec;

pub const MAX_WIDTH: usize = 1280;
pub const MAX_HEIGHT: usize = 720;
pub const MAX_INPUT_BYTES: usize = 32 * 1024 * 1024;

pub struct Image { pub width: usize, pub height: usize, pub pixels: Vec<u32> }

fn u16le(b: &[u8], o: usize) -> Option<usize> { Some(u16::from_le_bytes(b.get(o..o.checked_add(2)?)?.try_into().ok()?) as usize) }
fn u32le(b: &[u8], o: usize) -> Option<usize> { Some(u32::from_le_bytes(b.get(o..o.checked_add(4)?)?.try_into().ok()?) as usize) }
pub(crate) fn fit(w: usize, h: usize, mw: usize, mh: usize) -> (usize, usize) {
    if w <= mw && h <= mh { return (w, h) }
    let (a, b, c, d) = (w as u64, h as u64, mw as u64, mh as u64);
    if a * d >= b * c { (mw, (((b * c + a / 2) / a) as usize).clamp(1, mh)) }
    else { ((((a * d + b / 2) / b) as usize).clamp(1, mw), mh) }
}
fn dimensions(w: usize, h: usize) -> Option<(usize, usize)> {
    if w == 0 || h == 0 || w > 100_000 || h > 100_000 || w.checked_mul(h).is_none() { return None }
    Some(fit(w, h, MAX_WIDTH, MAX_HEIGHT))
}
fn reserve_pixels(n: usize) -> Result<Vec<u32>, &'static str> {
    let mut v = Vec::new(); v.try_reserve_exact(n).map_err(|_| "memoria insuficiente")?; Ok(v)
}
/// Reduz por media de caixa, so com inteiros (o kernel nao usa ponto flutuante). Nunca amplia.
pub(crate) fn downscale<F: Fn(usize, usize) -> Option<u32>>(sw: usize, sh: usize, dw: usize, dh: usize, sample: F) -> Result<Vec<u32>, &'static str> {
    if dw == 0 || dh == 0 || dw > sw || dh > sh { return Err("dimensoes invalidas") }
    let mut out = reserve_pixels(dw.checked_mul(dh).ok_or("dimensoes invalidas")?)?;
    let edge = |i: usize, s: usize, d: usize| (i as u64 * s as u64 / d as u64) as usize;
    for y in 0..dh { for x in 0..dw {
        let (mut sum, mut n) = ([0u64; 3], 0u64);
        for sy in edge(y, sh, dh)..edge(y + 1, sh, dh) { for sx in edge(x, sw, dw)..edge(x + 1, sw, dw) {
            let px = sample(sx, sy).ok_or("pixel fora dos dados")?;
            sum[0] += ((px >> 16) & 255) as u64; sum[1] += ((px >> 8) & 255) as u64; sum[2] += (px & 255) as u64; n += 1;
        }}
        let c = |v: u64| ((v + n / 2) / n) as u32;
        out.push(c(sum[0]) << 16 | c(sum[1]) << 8 | c(sum[2]));
    }}
    Ok(out)
}
fn bmp(b: &[u8]) -> Result<Image, &'static str> {
    if b.len() < 54 || b.get(..2) != Some(b"BM") { return Err("BMP invalido") }
    let off=u32le(b,10).ok_or("cabecalho BMP truncado")?; let dib=u32le(b,14).ok_or("cabecalho BMP truncado")?;
    if dib < 40 || 14usize.checked_add(dib).filter(|&x| x <= b.len()).is_none() { return Err("cabecalho BMP nao suportado") }
    let wi=u32le(b,18).ok_or("BMP truncado")?; let hs=i32::from_le_bytes(b.get(22..26).ok_or("BMP truncado")?.try_into().unwrap());
    let planes=u16le(b,26).ok_or("BMP truncado")?; let depth=u16le(b,28).ok_or("BMP truncado")?; let comp=u32le(b,30).ok_or("BMP truncado")?;
    if planes != 1 || !matches!(depth,24|32) || comp != 0 || hs == 0 || hs == i32::MIN { return Err("BMP: requer RGB 24/32-bit sem compressao") }
    let h=hs.unsigned_abs() as usize; let w=wi; let (dw,dh)=dimensions(w,h).ok_or("dimensoes BMP excessivas")?;
    let row=((w.checked_mul(depth/8).ok_or("overflow BMP")?).checked_add(3).ok_or("overflow BMP")?) & !3;
    let end=off.checked_add(row.checked_mul(h).ok_or("overflow BMP")?).ok_or("overflow BMP")?;
    if off < 14+dib || end > b.len() { return Err("pixels BMP truncados") }
    let top_down=hs < 0; let bpp=depth/8;
    let pixels=downscale(w,h,dw,dh,|x,y| { let sy=if top_down { y } else { h-1-y }; let p=off.checked_add(sy.checked_mul(row)?)?.checked_add(x.checked_mul(bpp as usize)?)?; let q=b.get(p..p+bpp as usize)?; Some(((q[2] as u32)<<16)|((q[1] as u32)<<8)|q[0] as u32) })?;
    Ok(Image{width:dw,height:dh,pixels})
}
fn ppm_token<'a>(b: &'a [u8], p: &mut usize) -> Option<&'a [u8]> {
    loop { while *p < b.len() && b[*p].is_ascii_whitespace() { *p+=1 } if *p < b.len() && b[*p]==b'#' { while *p < b.len() && b[*p]!=b'\n' { *p+=1 } } else { break } }
    let s=*p; while *p < b.len() && !b[*p].is_ascii_whitespace() && b[*p]!=b'#' { *p+=1 }
    if s==*p { None } else { Some(&b[s..*p]) }
}
fn ppm(b: &[u8]) -> Result<Image, &'static str> {
    let mut p=0; if ppm_token(b,&mut p)!=Some(&b"P6"[..]) { return Err("PPM invalido") }
    let parse=|t: Option<&[u8]>| -> Option<usize> { core::str::from_utf8(t?).ok()?.parse().ok() };
    let w=parse(ppm_token(b,&mut p)).ok_or("largura PPM invalida")?; let h=parse(ppm_token(b,&mut p)).ok_or("altura PPM invalida")?; let max=parse(ppm_token(b,&mut p)).ok_or("maxval PPM invalido")?;
    if max!=255 || p>=b.len() || !b[p].is_ascii_whitespace() { return Err("PPM requer P6 com maxval 255") }
    if b[p]==b'\r' && b.get(p+1)==Some(&b'\n') { p+=2 } else { p+=1 }
    let (dw,dh)=dimensions(w,h).ok_or("dimensoes PPM excessivas")?;
    let bytes=w.checked_mul(h).and_then(|n|n.checked_mul(3)).ok_or("overflow PPM")?; if p.checked_add(bytes).filter(|&e|e<=b.len()).is_none() { return Err("pixels PPM truncados") }
    let pixels=downscale(w,h,dw,dh,|x,y| { let i=p.checked_add(y.checked_mul(w)?.checked_add(x)?.checked_mul(3)?)?; Some(((b[i] as u32)<<16)|((b[i+1] as u32)<<8)|b[i+2] as u32) })?;
    Ok(Image{width:dw,height:dh,pixels})
}
pub fn decode(bytes: &[u8]) -> Result<Image, &'static str> {
    if bytes.len()>MAX_INPUT_BYTES { return Err("arquivo excede 32 MiB") }
    if bytes.starts_with(b"BM") { bmp(bytes) } else if bytes.starts_with(b"P6") { ppm(bytes) } else { Err("formato nao suportado (use BMP 24/32-bit ou PPM P6)") }
}

#[cfg(test)] mod tests {
    use super::*;
    #[test] fn rejects_bad_headers() { assert!(decode(b"BM").is_err()); assert!(decode(b"P6\n1 1\n255\n\0").is_err()); }
    #[test] fn decodes_ppm() { let mut b=b"P6\n2 1\n255\n".to_vec(); b.extend_from_slice(&[255,0,0,0,255,0]); let i=decode(&b).unwrap(); assert_eq!((i.width,i.height),(2,1)); assert_eq!(i.pixels,[0xff0000,0x00ff00]); }
    #[test] fn rejects_oversized_dimensions() { assert!(dimensions(usize::MAX,2).is_none()); }
}
