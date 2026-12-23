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

fn attr<'a>(mut attrs: &'a str, wanted: &str) -> Option<&'a str> {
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
        if key.eq_ignore_ascii_case(wanted) {
            return Some(value);
        }
    }
    None
}

/// Base sem esquema. Preserva a porta e resolve segmentos antes da query.
pub fn resolve_link(base: &str, url: &str) -> Option<String> {
    if !url.is_ascii() || url.bytes().any(|b| b <= 32 || b == 127 || b == b'\\') {
        return None;
    }
    let url = url.split('#').next()?;
    if url.is_empty() || url.len() > 512 {
        return None;
    }
    let link = if url.starts_with("http://") || url.starts_with("https://") {
        url.into()
    } else if url.starts_with("//") {
        format!("http:{url}")
    } else {
        if url.split(['/', '?']).next()?.contains(':') {
            return None;
        }
        let (host, path) = target(base);
        let path = path.split('?').next()?;
        let joined = if url.starts_with('?') {
            format!("{path}{url}")
        } else if url.starts_with('/') {
            url.into()
        } else {
            format!("{}/{url}", path.rsplit_once('/')?.0)
        };
        let (path, query) = joined.split_at(joined.find('?').unwrap_or(joined.len()));
        let mut parts = Vec::new();
        for segment in path[1..].split('/') {
            match segment {
                "." => (),
                ".." => {
                    parts.pop();
                }
                s => parts.push(s),
            }
        }
        let slash = if path.ends_with("/.") || path.ends_with("/..") {
            "/"
        } else {
            ""
        };
        format!("http://{host}/{}{slash}{query}", parts.join("/"))
    };
    (link.len() <= 512).then_some(link)
}

// Registros para o rdesk. Controles reservados nunca entram pela pagina.
fn record(out: &mut String, kind: char, data: &str, limit: usize) {
    if data.len() + out.len() + 2 <= limit && !data.bytes().any(|b| b <= 4) {
        out.push(kind);
        out.push_str(data);
        out.push('\x04');
    }
}

pub fn render(body: &[u8], limit: usize, base: &str, graphical: bool) -> String {
    let text = String::from_utf8_lossy(body);
    let mut src = text.as_ref();
    let mut out = String::new();
    let mut links = Vec::new();
    let mut space = false;
    let mut hidden = "";
    while !src.is_empty() && out.len() < limit {
        // Dentro de script/style, um operador "<" nao pode consumir a tag de fechamento.
        if !hidden.is_empty() {
            let Some(at) = src
                .as_bytes()
                .windows(hidden.len() + 1)
                .position(|w| w[0] == b'<' && w[1..].eq_ignore_ascii_case(hidden.as_bytes()))
            else {
                break;
            };
            if graphical && hidden == "/style" {
                record(&mut out, '\x01', &src[..at], limit);
            } else if graphical
                && hidden == "/script"
                && src[..at].trim_start().starts_with("document.write(")
            {
                record(&mut out, '\x02', &src[..at], limit);
            }
            src = &src[at..];
        } else if let Some(comment) = src.strip_prefix("<!--") {
            let Some((_, rest)) = comment.split_once("-->") else {
                break;
            };
            src = rest;
            continue;
        }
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
            } else if graphical && name.eq_ignore_ascii_case("body") {
                if let Some(style) = attr(&tag[i..], "style") {
                    record(&mut out, '\x01', style, limit);
                }
            } else if graphical && name.eq_ignore_ascii_case("img") {
                let before = out.len();
                if let Some(url) = attr(&tag[i..], "src").filter(|s| s.starts_with("data:image/")) {
                    record(&mut out, '\x03', url, limit);
                }
                if before == out.len() {
                    let alt = attr(&tag[i..], "alt").unwrap_or("[imagem]");
                    out.extend(alt.chars().filter(|c| !c.is_control()).take(80));
                }
            } else if name.eq_ignore_ascii_case("a") && links.len() < 8 {
                if let Some(url) = attr(&tag[i..], "href") {
                    if let Some(link) = resolve_link(base, &url.replace("&amp;", "&")) {
                        let n = links.iter().position(|v| v == &link).unwrap_or(links.len());
                        if n == links.len() {
                            links.push(link);
                        }
                        if graphical {
                            out += &format!(" [{}]", n + 1);
                        }
                    }
                }
            } else if graphical && name.eq_ignore_ascii_case("li") {
                out.push_str("\n-");
            } else if graphical
                && [
                    "br", "br/", "p", "div", "section", "article", "header", "footer", "h4", "h5",
                    "h6", "h1", "h2", "h3", "/title", "tr",
                ]
                .iter()
                .any(|v| name.eq_ignore_ascii_case(v))
                && !out.is_empty()
                && !out.ends_with('\n')
            {
                out.push('\n');
            }
            space = true;
            continue;
        }
        let mut c = src.chars().next().unwrap();
        src = &src[c.len_utf8()..];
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
        if space && !out.is_empty() && !out.ends_with('\n') {
            out.push(' ');
        }
        space = false;
        out.push(c);
    }
    for link in links {
        out += if graphical {
            "\0"
        } else if link.starts_with("https:") {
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
            "site",
            false
        ),
        "Olá & ç fim"
    );
    assert_eq!(
        render(
            b"<A id='x' HREF = '/ok'>go</A><a href='javascript:x'></a>",
            100,
            "site:81",
            false
        ),
        "go\nbrowse http://site:81/ok"
    );
}

#[test]
fn navigation() {
    let b = "host:90/a/b.html?q";
    for (url, dest) in [
        ("../x?i=2#f", "host:90/x?i=2"),
        ("next", "host:90/a/next"),
        ("?p", "host:90/a/b.html?p"),
        ("//other/x", "other/x"),
    ] {
        assert_eq!(resolve_link(b, url), Some(format!("http://{dest}")));
    }
    for url in ["javascript:alert(1)", "file:///a", "#here", "x\r\n", "a\\x"] {
        assert_eq!(resolve_link(b, url), None);
    }
    assert_eq!(
        render(b"<p>Oi</p><p><a href='next'>Ler</a>&#0;", 6000, b, true),
        "Oi\n [1] Ler\0http://host:90/a/next"
    );
}

#[test]
fn hidden_markup() {
    assert_eq!(
        render(
            b"<script>if (a < b) {}</SCRIPT><!-- <a href='/bad'> --><p>OK</p>",
            200,
            "site",
            true
        ),
        "OK"
    );
}

#[test]
fn metadata() {
    assert_eq!(
        render(
            b"<body style='color:red'><script>document.write(2+3)</script><img alt='Logo' src='x'>",
            100,
            "site",
            true
        ),
        "\x01color:red\x04\x02document.write(2+3)\x04Logo"
    );
    assert!(!render(b"<img alt='a\0b'><style>x\0y</style>", 100, "x", true).contains('\0'));
}
