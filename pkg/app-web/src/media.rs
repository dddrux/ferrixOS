//! Recursos limitados da pagina. Nenhum script acessa syscalls ou o shell.
pub struct Media {
    pub fg: u32,
    pub bg: u32,
    pub pixels: [u32; 1024],
    pub size: Option<(usize, usize)>,
}
impl Media {
    pub fn new() -> Self {
        Self {
            fg: 0x192e42,
            bg: 0xf6f9fc,
            pixels: [0; 1024],
            size: None,
        }
    }
    fn css(&mut self, s: &str) {
        for rule in s.split('}') {
            let decl = match rule.split_once('{') {
                Some((key, d)) if key.trim().eq_ignore_ascii_case("body") => d,
                Some(_) => continue,
                None => rule,
            };
            for d in decl.split(';') {
                let Some((k, v)) = d.split_once(':') else {
                    continue;
                };
                let rgb = match v.trim() {
                    "red" => 0xff0000,
                    "blue" => 255,
                    "green" => 0x008000,
                    "white" => 0xffffff,
                    "black" => 0,
                    v => {
                        let Some(hex) = v
                            .strip_prefix('#')
                            .filter(|x| x.len() == 6 && x.bytes().all(|b| b.is_ascii_hexdigit()))
                        else {
                            continue;
                        };
                        let Ok(c) = u32::from_str_radix(hex, 16) else {
                            continue;
                        };
                        c
                    }
                };
                match k.trim() {
                    "color" => self.fg = rgb,
                    "background" | "background-color" => self.bg = rgb,
                    _ => (),
                }
            }
        }
    }
    fn image(&mut self, url: &str) -> bool {
        if self.size.is_some() {
            return false;
        }
        let Some((mime, data)) = url.split_once(";base64,") else {
            return false;
        };
        if !mime.starts_with("data:image/") {
            return false;
        }
        let mut buf = [0u8; 4096];
        let mut n = 0;
        let (mut acc, mut bits) = (0u32, 0);
        for b in data.bytes() {
            let v = match b {
                b'A'..=b'Z' => b - b'A',
                b'a'..=b'z' => b - b'a' + 26,
                b'0'..=b'9' => b - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                b'=' => break,
                _ => return false,
            };
            acc = (acc << 6) | v as u32;
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                if n == buf.len() {
                    return false;
                }
                buf[n] = (acc >> bits) as u8;
                n += 1;
            }
        }
        let bytes = &buf[..n];
        if ![b"BM", b"P6", b"P5"].iter().any(|m| bytes.starts_with(*m)) {
            return false;
        }
        let Some((w, h)) = libferrix::imagem::info(bytes) else {
            return false;
        };
        if w > 32 || h > 32 || !libferrix::imagem::decodificar(bytes, &mut self.pixels) {
            return false;
        }
        self.size = Some((w, h));
        true
    }
    // Consome registros da syscall 504 em uma passagem. A escrita nunca ultrapassa a leitura.
    pub fn prepare(&mut self, page: &mut [u8]) -> usize {
        self.fg = 0x192e42;
        self.bg = 0xf6f9fc;
        self.size = None;
        let (mut i, mut j) = (0, 0);
        while i < page.len() {
            let b = page[i];
            i += 1;
            if (1..=3).contains(&b) {
                let Some(len) = page[i..].iter().position(|&c| c == 4) else {
                    break;
                };
                let s = core::str::from_utf8(&page[i..i + len]).unwrap_or("");
                i += len + 1;
                let mut tmp = [0u8; 256];
                let val: &[u8] = match b {
                    1 => {
                        self.css(s);
                        continue;
                    }
                    2 => write(s, &mut tmp).unwrap_or_default(),
                    _ if self.image(s) => b"\n\x03\n",
                    _ => b"[img]",
                };
                if val.len() <= i - j {
                    page[j..j + val.len()].copy_from_slice(val);
                    j += val.len()
                }
            } else if b & 0xc0 != 0x80 {
                page[j] = match b {
                    0 | 10 | 32..=126 => b,
                    _ => b'?',
                };
                j += 1;
            }
        }
        j
    }
}
// Apenas document.write com literais ASCII e + associativo a esquerda.
// Sem recursao, funcoes aninhadas, codigo dinamico ou acesso ao DOM.
fn write<'a>(s: &str, out: &'a mut [u8]) -> Option<&'a [u8]> {
    let mut s = s
        .trim()
        .trim_end_matches(';')
        .trim_end()
        .strip_prefix("document.write(")?
        .strip_suffix(')')?
        .trim();
    let mut number = None::<u32>;
    let mut n = 0;
    loop {
        let b = *s.as_bytes().first()?;
        if b == b'"' || b == 39 {
            let (v, rest) = s[1..].split_once(b as char)?;
            if !v.bytes().all(|c| (32..=126).contains(&c) && c != 92) {
                return None;
            }
            out.get_mut(n..n + v.len())?.copy_from_slice(v.as_bytes());
            n += v.len();
            s = rest;
            number = None;
        } else {
            let end = s.bytes().take_while(u8::is_ascii_digit).count();
            let v = s[..end].parse::<u32>().ok()?;
            s = &s[end..];
            let v = if let Some(prev) = number {
                n = 0;
                prev.checked_add(v)?
            } else {
                v
            };
            let mut x = v;
            let start = n;
            loop {
                *out.get_mut(n)? = b'0' + (x % 10) as u8;
                n += 1;
                x /= 10;
                if x == 0 {
                    break;
                }
            }
            out[start..n].reverse();
            if start == 0 && !s.is_empty() {
                number = Some(v)
            }
        }
        s = s.trim_start();
        if s.is_empty() {
            return Some(&out[..n]);
        }
        s = s.strip_prefix('+')?.trim_start();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restricted_js() {
        let mut buf = [0; 256];
        assert_eq!(
            write("document.write(20+22+'!');", &mut buf).unwrap(),
            b"42!"
        );
        assert_eq!(write("document.write('a'+2+3)", &mut buf).unwrap(), b"a23");
        for s in [
            "document.write(fetch('x'))",
            "document.write(4294967295+1)",
            "while(1){}",
        ] {
            assert!(write(s, &mut buf).is_none())
        }
    }
    #[test]
    fn page() {
        let mut m = Media::new();
        let mut p =
            *b"\x01body{color:#123abc;background:white}\x04\x02document.write(2+3)\x04\0http://x";
        let n = m.prepare(&mut p);
        assert_eq!(&p[..n], b"5\0http://x");
        assert_eq!((m.fg, m.bg), (0x123abc, 0xffffff));
        assert!(m.image("data:image/x-portable-pixmap;base64,UDYKMSAxCjI1NQr/AAA="));
        assert_eq!(m.pixels[0], 0xff0000);
    }
}
