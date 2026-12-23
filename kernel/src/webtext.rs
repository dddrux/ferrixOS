//! Leitor textual HTTP do Ferrix. Não executa scripts nem carrega recursos externos.
extern crate alloc;
use self::alloc::{format, string::String, vec::Vec};

pub fn target(raw: &str) -> (&str, String) {
    let url = raw.split('#').next().unwrap_or("");
    let i = url.find(['/', '?']).unwrap_or(url.len());
    let (authority, path) = url.split_at(i);
    (
        authority,
        if path.starts_with('/') {
            path.into()
        } else {
            format!("/{path}")
        },
    )
}

fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "nbsp" => Some(' '),
        _ => {
            let value = name.strip_prefix('#')?;
            let n = if let Some(hex) = value.strip_prefix(['x', 'X']) {
                u32::from_str_radix(hex, 16).ok()?
            } else {
                value.parse().ok()?
            };
            char::from_u32(n)
        }
    }
}

fn href(mut attrs: &str) -> Option<&str> {
    while !attrs.is_empty() {
        attrs = attrs.trim_start();
        let end = attrs
            .find(|c: char| c == '=' || c.is_whitespace())
            .unwrap_or(attrs.len());
        if end == 0 {
            return None;
        }
        let key = &attrs[..end];
        attrs = attrs[end..].trim_start();
        let Some(rest) = attrs.strip_prefix('=') else {
            continue;
        };
        attrs = rest.trim_start();
        let value;
        if let Some(q @ ('"' | '\'')) = attrs.chars().next() {
            attrs = &attrs[1..];
            let end = attrs.find(q)?;
            value = &attrs[..end];
            attrs = &attrs[end + 1..];
        } else {
            let end = attrs.find(char::is_whitespace).unwrap_or(attrs.len());
            value = &attrs[..end];
            attrs = &attrs[end..];
        }
        if key.eq_ignore_ascii_case("href") {
            return Some(value);
        }
    }
    None
}

pub fn render(body: &[u8], limit: usize, base: &str) -> String {
    let text = String::from_utf8_lossy(body);
    let mut src = text.as_ref();
    let mut out = String::new();
    let mut links = Vec::new();
    let mut space = false;
    let mut hidden = "";
    while !src.is_empty() && out.len() < limit {
        if let Some(tag) = src.strip_prefix('<') {
            let Some((tag, rest)) = tag.split_once('>') else {
                break;
            };
            src = rest;
            let tag = tag.trim();
            let i = tag.find(char::is_whitespace).unwrap_or(tag.len());
            let name = &tag[..i];
            if !hidden.is_empty() {
                if name.eq_ignore_ascii_case(hidden) {
                    hidden = "";
                }
            } else if name.eq_ignore_ascii_case("script") {
                hidden = "/script";
            } else if name.eq_ignore_ascii_case("style") {
                hidden = "/style";
            } else if name.eq_ignore_ascii_case("a") && links.len() < 8 {
                if let Some(url) = href(&tag[i..]) {
                    if url.len() <= 256 && !url.chars().any(|c| c.is_control() || c.is_whitespace())
                    {
                        let url = url.replace("&amp;", "&");
                        let link = if url.starts_with("//") {
                            format!("http:{url}")
                        } else if url.starts_with('/') {
                            format!("http://{base}{url}")
                        } else if url.starts_with("http://") || url.starts_with("https://") {
                            url
                        } else {
                            continue;
                        };
                        if !links.contains(&link) {
                            links.push(link);
                        }
                    }
                }
            }
            space = true;
            continue;
        }
        let mut c = src.chars().next().unwrap();
        src = &src[c.len_utf8()..];
        if !hidden.is_empty() {
            continue;
        }
        if c == '&' {
            if let Some(n) = src.bytes().take(12).position(|b| b == b';') {
                if let Some(decoded) = entity(&src[..n]) {
                    c = decoded;
                    src = &src[n + 1..];
                }
            }
        }
        if c.is_whitespace() {
            space = true;
            continue;
        }
        if c.is_control() {
            continue;
        }
        if space && !out.is_empty() {
            out.push(' ');
        }
        space = false;
        out.push(c);
    }
    for link in links {
        out += if link.starts_with("https:") {
            "\nHTTPS indisponivel: "
        } else {
            "\nbrowse "
        };
        out += &link;
    }
    out
}

#[test]
fn query_and_fragment() {
    assert_eq!(target("site:8000?q=a#x"), ("site:8000", "/?q=a".into()));
    assert_eq!(target("site#x"), ("site", "/".into()));
}
#[test]
fn html() {
    assert_eq!(
        render(
            "Olá &amp; &#xE7; <script>bad()</script><style>x</style> fim".as_bytes(),
            100,
            "site"
        ),
        "Olá & ç fim"
    );
    assert_eq!(
        render(
            b"<A id='x' HREF = '/ok'>go</A><a href='javascript:x'></a>",
            100,
            "site:81"
        ),
        "go\nbrowse http://site:81/ok"
    );
}
