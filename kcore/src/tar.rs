//! Pacotes Ferrix (.fpk): arquivo tar (ustar) com o manifesto `FPKINFO` (linhas `chave: valor`: name, version, depends, desc) na raiz.
//! Itera sobre um buffer em memoria; nomes `./x` perdem o prefixo.
#[derive(Debug, PartialEq)]
pub struct Entry<'a> { pub name: &'a str, pub kind: u8, pub mode: u32, pub link: &'a str, pub data: &'a [u8] }
fn oct(b: &[u8]) -> Option<usize> {
    let s = core::str::from_utf8(b).ok()?.trim_matches(|c| c == '\0' || c == ' ');
    if s.is_empty() { Some(0) } else { usize::from_str_radix(s, 8).ok() }
}
fn cstr(b: &[u8]) -> &str { let n = b.iter().position(|&c| c == 0).unwrap_or(b.len()); core::str::from_utf8(&b[..n]).unwrap_or("") }
/// Cabecalho de uma entrada (leitura em fluxo, sem o tar inteiro em memoria). `None` = bloco zerado (fim).
pub struct Hdr<'a> { pub name: &'a str, pub kind: u8, pub size: usize }
pub fn header(h: &[u8]) -> Option<Result<Hdr<'_>, &'static str>> {
    if h.len() < 512 || h[..512].iter().all(|&c| c == 0) { return None }
    let sum: u32 = h[..512].iter().enumerate().map(|(i, &c)| if (148..156).contains(&i) { 32 } else { c as u32 }).sum();
    if oct(&h[148..156]) != Some(sum as usize) { return Some(Err("bad tar checksum")) }
    let Some(size) = oct(&h[124..136]) else { return Some(Err("bad tar size")) };
    let name = cstr(&h[0..100]);
    let name = name.strip_prefix("./").unwrap_or(name).trim_end_matches('/');
    Some(Ok(Hdr { name, kind: if h[156] == 0 { b'0' } else { h[156] }, size }))
}
pub struct Iter<'a> { b: &'a [u8], pos: usize }
pub fn entries(b: &[u8]) -> Iter<'_> { Iter { b, pos: 0 } }
impl<'a> Iterator for Iter<'a> {
    type Item = Result<Entry<'a>, &'static str>;
    fn next(&mut self) -> Option<Self::Item> {
        let h = self.b.get(self.pos..self.pos + 512)?;
        if h.iter().all(|&c| c == 0) { return None }
        let sum: u32 = h.iter().enumerate().map(|(i, &c)| if (148..156).contains(&i) { 32 } else { c as u32 }).sum();
        if oct(&h[148..156]) != Some(sum as usize) { self.pos = self.b.len(); return Some(Err("bad tar checksum")) }
        let (size, mode) = (oct(&h[124..136])?, oct(&h[100..108])? as u32);
        let start = self.pos + 512;
        let Some(data) = self.b.get(start..start + size) else { self.pos = self.b.len(); return Some(Err("truncated tar")) };
        self.pos = start + (size + 511) / 512 * 512;
        let name = cstr(&h[0..100]);
        let name = name.strip_prefix("./").unwrap_or(name).trim_end_matches('/');
        let kind = if h[156] == 0 { b'0' } else { h[156] };
        Some(Ok(Entry { name, kind, mode, link: cstr(&h[157..257]), data }))
    }
}
/// Nome que um pacote pode instalar: relativo, dentro de `usr/`, sem `..`, `.` ou partes vazias.
pub fn safe_path(n: &str) -> bool { (n == "usr" || n.starts_with("usr/")) && n.split('/').all(|p| !p.is_empty() && p != "." && p != "..") }
/// Valor de `chave` no manifesto.
pub fn field<'a>(manifest: &'a str, key: &str) -> Option<&'a str> {
    manifest.lines().find_map(|l| { let (k, v) = l.split_once(':')?; if k.trim() == key { Some(v.trim()) } else { None } })
}
#[cfg(test)] pub fn build(files: &[(&str, u8, &[u8])]) -> alloc_free::Vec {
    let mut out = alloc_free::Vec::new();
    for (n, k, d) in files {
        let mut h = [0u8; 512];
        h[..n.len()].copy_from_slice(n.as_bytes());
        h[100..107].copy_from_slice(b"0000755"); h[124..135].copy_from_slice(format!("{:011o}", d.len()).as_bytes()); h[156] = *k;
        h[148..156].fill(b' ');
        let s: u32 = h.iter().map(|&c| c as u32).sum();
        h[148..155].copy_from_slice(format!("{:06o}\0", s).as_bytes()); h[155] = b' ';
        out.extend_from_slice(&h); out.extend_from_slice(d); out.resize(out.len().div_ceil(512) * 512, 0);
    }
    out.extend_from_slice(&[0u8; 1024]); out
}
#[cfg(test)] mod alloc_free { pub type Vec = std::vec::Vec<u8>; }
#[cfg(test)] mod t {
    use super::*;
    #[test] fn roundtrip() {
        let t = build(&[("./FPKINFO", b'0', b"name: hello\nversion: 1.2\n"), ("./usr/bin/", b'5', b""), ("./usr/bin/hello", b'0', b"\x7fELFxx")]);
        let v: Vec<_> = entries(&t).collect::<Result<_, _>>().unwrap();
        assert_eq!(v.len(), 3);
        assert_eq!(v[1].name, "usr/bin"); assert_eq!(v[1].kind, b'5');
        assert_eq!(v[2].data, b"\x7fELFxx");
        assert_eq!(field(core::str::from_utf8(v[0].data).unwrap(), "version"), Some("1.2"));
    }
    #[test] fn paths() { assert!(safe_path("usr/bin/x")); for p in ["etc/passwd", "/usr/x", "usr/../etc", "usr//x", "usrx"] { assert!(!safe_path(p), "{}", p) } }
    #[test] fn bad_sum() { let mut t = build(&[("a", b'0', b"x")]); t[0] ^= 1; assert!(entries(&t).next().unwrap().is_err()) }
}
