//! Navegador HTTP do rdesk. Estado por janela, sem heap ou cache de documentos.
#![cfg_attr(not(test), no_std)]
#![cfg_attr(not(any(test, target_arch = "x86")), allow(dead_code))]
#[cfg(all(feature = "chrome", target_arch = "x86"))]
mod chrome;
mod media;
use core::cell::Cell;

#[derive(Clone, Copy)]
struct Url([u8; 513]);
impl Url {
    const EMPTY: Self = Self([0; 513]);
    fn bytes(&self) -> &[u8] {
        &self.0[..self.0.iter().position(|&b| b == 0).unwrap_or(512)]
    }
    fn from(v: &[u8]) -> Option<Self> {
        if v.is_empty() || v.len() > 512 || !v.iter().all(u8::is_ascii_graphic) {
            return None;
        }
        let mut u = Self::EMPTY;
        u.0[..v.len()].copy_from_slice(v);
        Some(u)
    }
}
const HOME:&[u8]=b"Ferrix Web\n\nDigite um endereco HTTP e pressione Enter.\nExemplo: example.com\n\nCtrl+L   novo endereco      F5   recarregar\nSetas    voltar / avancar   1-8  abrir link\n\nHTTP sem criptografia. Nao envie dados pessoais.\nEste navegador exibe texto e links. HTTPS indisponivel.";
pub struct Web {
    #[cfg(all(feature = "chrome", target_arch = "x86"))]
    remote: chrome::Remote,
    media: media::Media,
    input: Url,
    editing: bool,
    history: [Url; 8],
    current: usize,
    count: usize,
    page: [u8; 11264],
    len: usize,
    scroll: Cell<usize>,
    max: Cell<usize>,
    pending: bool,
}
impl Web {
    pub fn novo() -> Self {
        let mut w = Self {
            #[cfg(all(feature = "chrome", target_arch = "x86"))]
            remote: chrome::Remote::new(),
            media: media::Media::new(),
            input: Url::EMPTY,
            editing: true,
            history: [Url::EMPTY; 8],
            current: 0,
            count: 0,
            page: [0; 11264],
            len: HOME.len(),
            scroll: Cell::new(0),
            max: Cell::new(0),
            pending: false,
        };
        w.page[..HOME.len()].copy_from_slice(HOME);
        #[cfg(feature = "chrome")]
        {
            let help=b"Ferrix Web + Chrome no Linux (sessao temporaria)\n\nCtrl+G   HTTPS     Ctrl+L   HTTP     F6   atualizar quadro\n\nDigite https://demo.ferrix.invalid para testar JS e CSS.\nOu pressione Ctrl+G e digite example.com.\n\nEvite senhas. Uma janela Chrome por vez.";
            w.page[..help.len()].copy_from_slice(help);
            w.len = help.len();
        }
        w
    }
    fn visit(&mut self, url: Url) {
        if url.bytes().is_empty() {
            return;
        }
        if self.count == 0 || self.history[self.current].bytes() != url.bytes() {
            if self.count > 0 {
                self.current += 1;
            }
            if self.current == self.history.len() {
                self.history.rotate_left(1);
                self.current -= 1;
            }
            self.history[self.current] = url;
            self.count = self.current + 1;
        }
        self.go(0);
    }
    fn go(&mut self, d: isize) {
        if self.count == 0 {
            return;
        }
        let Some(i) = self
            .current
            .checked_add_signed(d)
            .filter(|&i| i < self.count)
        else {
            return;
        };
        self.current = i;
        self.input = self.history[i];
        self.editing = false;
        self.pending = true;
        self.scroll.set(0);
    }
    fn follow(&mut self, n: usize) {
        if let Some(url) = self.page[..self.len]
            .split(|&c| c == 0)
            .skip(1)
            .nth(n)
            .and_then(Url::from)
        {
            self.visit(url);
        }
    }
    fn move_by(&self, n: isize) {
        self.scroll.set(
            self.scroll
                .get()
                .saturating_add_signed(n)
                .min(self.max.get()),
        );
    }
    // Mesmo algoritmo de quebra para pintura e clique. So destinos enviados
    // separadamente pelo kernel sao clicaveis, nunca texto da pagina.
    fn rows(&self, cols: usize, mut f: impl FnMut(usize, &[u8], Option<usize>)) -> usize {
        let mut i = 0;
        let mut parts = self.page[..self.len].split(|&b| b == 0);
        for line in parts.next().unwrap_or_default().split(|&b| b == 10) {
            if line == [3] {
                f(i, line, None);
                i += 2;
                continue;
            }
            let mut rem = line;
            while rem.len() > cols {
                let cut = rem[..cols]
                    .iter()
                    .rposition(|&b| b == 32)
                    .map_or(cols, |p| p + 1);
                f(i, &rem[..cut], None);
                i += 1;
                rem = &rem[cut..];
            }
            f(i, rem, None);
            i += 1;
        }
        for (n, link) in parts.enumerate() {
            if n == 0 {
                i += 1;
                f(i, b"Links", None);
                i += 1;
            }
            for line in link.chunks(cols.saturating_sub(4).max(1)) {
                f(i, line, Some(n));
                i += 1;
            }
        }
        i
    }
}
#[cfg(target_arch = "x86")]
mod gui {
    use super::*;
    use libferrix::{
        app::{Aplicativo, Area, Ctx, Efeito},
        tela::Tela,
    };
    fn ascii(b: &[u8]) -> &str {
        core::str::from_utf8(b).unwrap_or("?")
    }
    fn grid(w: usize, h: usize) -> (usize, usize) {
        ((w.saturating_sub(24) / 8).max(1), h.saturating_sub(68) / 18)
    }
    impl Aplicativo for Web {
        fn titulo(&self) -> &'static str {
            "Navegador - Ferrix Web"
        }
        fn tamanho(&self) -> (i32, i32) {
            if cfg!(feature = "chrome") {
                (644, 436)
            } else {
                (660, 420)
            }
        }
        fn ativo(&self) -> bool {
            #[cfg(feature = "chrome")]
            if self.remote.busy() {
                return true;
            }
            self.pending
        }
        fn tick(&mut self) -> Efeito {
            #[cfg(feature = "chrome")]
            {
                if self.remote.busy() {
                    return self.receive();
                }
                if self.pending {
                    self.remote.visible = false;
                    let url = self.history[self.current];
                    if url.bytes().starts_with(b"https://") {
                        self.pending = false;
                        return self.send(1, url.bytes());
                    }
                }
            }
            if !self.pending {
                return Efeito::Nada;
            }
            self.pending = false;
            self.len = libferrix::sys::web(&self.history[self.current].0, &mut self.page);
            if self.len == 0 {
                let msg = b"Falha HTTP. Verifique a versao do kernel.";
                self.page[..msg.len()].copy_from_slice(msg);
                self.len = msg.len();
            }
            self.len = self.media.prepare(&mut self.page[..self.len]);
            Efeito::Mudou
        }
        fn desenhar(&self, t: &mut Tela, a: Area, _: &Ctx) {
            let Area { x, y, w, h } = a;
            t.rect(x, y, w, h, self.media.bg);
            if w < 180 || h < 90 {
                return;
            }
            t.rect(x, y, w, 36, 0x183348);
            for (i, label) in ["<", ">", "F5"].iter().enumerate() {
                t.texto(x + 10 + 32 * i, y + 10, label, 0xffffff);
            }
            t.rect(x + 96, y + 5, w - 136, 26, 0xffffff);
            let v = self.input.bytes();
            let tail = &v[v.len().saturating_sub((w - 152) / 8)..];
            t.texto(x + 100, y + 10, ascii(tail), 0x142336);
            if self.editing {
                t.texto(x + 100 + tail.len() * 8, y + 10, "_", 0x1470be);
            }
            t.texto(x + w - 30, y + 10, "Ir", 0xffffff);
            #[cfg(feature = "chrome")]
            if self.draw_remote(t, a) {
                return;
            }
            let (cols, rows) = grid(w, h);
            let max = self.rows(cols, |_, _, _| {}).saturating_sub(rows);
            self.max.set(max);
            self.move_by(0);
            let top = self.scroll.get();
            self.rows(cols, |i, line, link| {
                if i < top || i >= top + rows {
                    return;
                }
                let yy = y + 44 + (i - top) * 18;
                if line == [3] {
                    if let Some((iw, ih)) = self.media.size.filter(|_| i + 1 < top + rows) {
                        t.copiar(x + 12, yy, iw, ih, self.media.pixels.as_ptr());
                    }
                } else if let Some(n) = link {
                    t.texto(x + 12, yy, ascii(&[b'[', b'1' + n as u8, b']']), 0x005aa8);
                    t.texto(x + 44, yy, ascii(line), 0x005aa8);
                } else {
                    t.texto(
                        x + 12,
                        yy,
                        ascii(line),
                        if i == 0 { 0x006b65 } else { self.media.fg },
                    );
                }
            });
            let foot = if self.pending {
                "Conectando..."
            } else if self.editing {
                "Enter para abrir   |   HTTP sem criptografia"
            } else {
                "Ctrl+L  Endereco    1-8  Links    PgUp/PgDn  Rolar    HTTP sem criptografia"
            };
            t.rect(x, y + h - 23, w, 23, 0xdbeaf2);
            t.texto(
                x + 8,
                y + h - 20,
                &foot[..foot.len().min((w - 16) / 8)],
                0x234358,
            );
        }
        fn tecla(&mut self, cd: u16, shift: bool, ctrl: bool) -> Efeito {
            #[cfg(feature = "chrome")]
            {
                if self.remote.busy() {
                    if !ctrl && self.remote.visible && !self.editing {
                        if let Some(k) = libferrix::apps::tecla(cd, shift) {
                            self.remote.queue(k)
                        }
                    }
                    return Efeito::Nada;
                }
                if ctrl && cd == 34 {
                    self.input = Url::from(b"https://").unwrap();
                    self.editing = true;
                    return Efeito::Mudou;
                }
                if self.remote.visible && !self.editing && !ctrl && cd != 63 {
                    return match cd {
                        104 | 103 => self.send(3, b"u"),
                        109 | 108 => self.send(3, b"d"),
                        64 => self.send(4, b""),
                        105 => self.send(5, b""),
                        106 => self.send(6, b""),
                        _ => match libferrix::apps::tecla(cd, shift) {
                            Some(k) => self.send(7, &[k]),
                            None => Efeito::Nada,
                        },
                    };
                }
            }
            match cd {
                38 if ctrl => {
                    self.input = Url::EMPTY;
                    self.editing = true;
                }
                63 => self.go(0),
                105 => self.go(-1),
                106 => self.go(1),
                103 => self.move_by(-1),
                108 => self.move_by(1),
                104 => self.move_by(-8),
                109 => self.move_by(8),
                102 => self.scroll.set(0),
                107 => self.scroll.set(self.max.get()),
                2..=9 if !self.editing => self.follow((cd - 2) as usize),
                28 | 96 => self.visit(self.input),
                14 if !self.editing => self.go(-1),
                _ if self.editing && !ctrl => {
                    let i = self.input.bytes().len();
                    match libferrix::apps::tecla(cd, shift) {
                        Some(8) if i > 0 => self.input.0[i - 1] = 0,
                        Some(b @ 33..=126) if i < 512 => self.input.0[i] = b,
                        _ => return Efeito::Nada,
                    }
                }
                _ => return Efeito::Nada,
            }
            Efeito::Mudou
        }
        fn roda(&mut self, up: bool) -> Efeito {
            #[cfg(feature = "chrome")]
            if self.remote.visible {
                return self.send(3, if up { b"u" } else { b"d" });
            }
            self.move_by(if up { -3 } else { 3 });
            Efeito::Mudou
        }
        fn clique(&mut self, x: i32, y: i32, w: i32, h: i32) -> Efeito {
            if w < 180 || h < 90 {
                return Efeito::Nada;
            }
            #[cfg(feature = "chrome")]
            if self.remote.busy() {
                return Efeito::Nada;
            }
            #[cfg(feature = "chrome")]
            if self.remote.visible && y >= 36 {
                if y >= h - 24 {
                    return Efeito::Nada;
                }
                let xx = (x * 640 / w).clamp(0, 639) as u16;
                let yy = ((y - 36) * 352 / (h - 60)).clamp(0, 351) as u16;
                self.editing = false;
                return self.send(2, &[xx as u8, (xx >> 8) as u8, yy as u8, (yy >> 8) as u8]);
            }
            #[cfg(feature = "chrome")]
            if self.remote.visible && x < 64 {
                return self.send(if x < 32 { 5 } else { 6 }, b"");
            }
            if y < 36 {
                match x {
                    0..=31 => self.go(-1),
                    32..=63 => self.go(1),
                    64..=95 => self.go(0),
                    _ if x >= w - 40 => self.visit(self.input),
                    _ => self.editing = true,
                }
            } else if y >= 44 {
                let (cols, rows) = grid(w as usize, h as usize);
                let r = (y as usize - 44) / 18;
                let mut found = None;
                self.rows(cols, |i, _, link| {
                    if r < rows && i == self.scroll.get() + r {
                        found = link
                    }
                });
                if let Some(n) = found {
                    self.follow(n)
                }
            }
            Efeito::Mudou
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history() {
        let mut w = Web::novo();
        for i in 0..12 {
            w.visit(Url::from(format!("host/{i}").as_bytes()).unwrap());
        }
        w.go(-1);
        assert_eq!(w.input.bytes(), b"host/10");
        w.go(1);
        assert_eq!(w.input.bytes(), b"host/11");
        w.go(-1);
        w.visit(Url::from(b"other").unwrap());
        w.go(1);
        assert_eq!(w.input.bytes(), b"other");
        for _ in 0..10 {
            w.go(-1)
        }
        assert_eq!(w.input.bytes(), b"host/4");
    }
    #[test]
    fn links() {
        let mut w = Web::novo();
        let page = b"Example\n[1] test\0http://site/a?q=1&b=2";
        w.len = page.len();
        w.page[..w.len].copy_from_slice(page);
        let mut lines = 0;
        w.rows(12, |_, _, l| {
            if l == Some(0) {
                lines += 1
            }
        });
        assert_eq!(lines, 3);
        w.follow(1);
        assert_eq!(w.count, 0);
        w.follow(0);
        assert_eq!(w.input.bytes(), &page[17..]);
        assert!(Url::from(&[65; 513]).is_none());
        assert!(Url::from(b"site\n").is_none());
    }
}
