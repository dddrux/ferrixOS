//! Normalizacao de caminhos estilo Unix: junta `cwd`, resolve `.`, `..` e barras repetidas. Resultado sempre absoluto.
#[derive(Debug, PartialEq, Eq)]
pub enum PathError { TooLong }

pub fn normalize(cwd: &str, path: &str, out: &mut [u8]) -> Result<usize, PathError> {
    if out.is_empty() { return Err(PathError::TooLong); }
    out[0] = b'/';
    let mut len = 1usize;
    let parts = (if path.starts_with('/') { "" } else { cwd }, path);
    for src in [parts.0, parts.1] {
        for comp in src.split('/') {
            match comp {
                "" | "." => {}
                ".." => { while len > 1 && out[len - 1] != b'/' { len -= 1 } if len > 1 { len -= 1 } }
                c => {
                    let need = usize::from(len > 1) + c.len();
                    if len + need > out.len() { return Err(PathError::TooLong); }
                    if len > 1 { out[len] = b'/'; len += 1 }
                    out[len..len + c.len()].copy_from_slice(c.as_bytes()); len += c.len();
                }
            }
        }
    }
    Ok(len)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn n(c: &str, p: &str) -> std::string::String { let mut b = [0u8; 64]; let l = normalize(c, p, &mut b).unwrap(); std::string::String::from_utf8(b[..l].to_vec()).unwrap() }
    #[test] fn absolute_relative_dots() {
        assert_eq!(n("/", "/a/./b/../c"), "/a/c");
        assert_eq!(n("/home/u", "x/y"), "/home/u/x/y");
        assert_eq!(n("/home/u", "../../.."), "/");
        assert_eq!(n("/", ""), "/");
        assert_eq!(n("/a", "//b///c/"), "/b/c");
        assert_eq!(n("/a/b", ".."), "/a");
    }
    #[test] fn overflow_is_an_error() {
        let mut b = [0u8; 8];
        assert_eq!(normalize("/", "/aaaaaaaaaa", &mut b), Err(PathError::TooLong));
        assert_eq!(normalize("/", "/aaaaaaa", &mut b), Ok(8));
    }
}
