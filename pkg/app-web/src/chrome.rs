//! Um quadro somente enquanto a janela usa o motor externo. Sem cache de paginas.
use super::{Url, Web};
use core::sync::atomic::{AtomicBool, Ordering};
use libferrix::{
    app::{Area, Efeito},
    sys,
    tela::Tela,
};
static IN_USE: AtomicBool = AtomicBool::new(false);
const SIZE: usize = 512 + 640 * 352 * 4;
pub struct Remote {
    frame: *mut u32,
    ticket: u32,
    since: u32,
    pub visible: bool,
    keys: [u8; 64],
    count: usize,
    typing: bool,
}
impl Remote {
    pub fn new() -> Self {
        Self {
            frame: core::ptr::null_mut(),
            ticket: 0,
            since: 0,
            visible: false,
            keys: [0; 64],
            count: 0,
            typing: false,
        }
    }
    // Acumula teclas apenas durante digitacao, nunca durante troca de pagina.
    pub fn queue(&mut self, k: u8) {
        if self.typing && self.count < self.keys.len() {
            self.keys[self.count] = k;
            self.count += 1;
            if k == 10 {
                self.typing = false
            }
        }
    }
    pub fn busy(&self) -> bool {
        self.ticket != 0
    }
}
impl Drop for Remote {
    fn drop(&mut self) {
        if !self.frame.is_null() {
            sys::munmap(self.frame, SIZE);
            IN_USE.store(false, Ordering::Release)
        }
    }
}
impl Web {
    fn fail(&mut self, msg: &[u8]) -> Efeito {
        self.remote.ticket = 0;
        self.remote.visible = false;
        self.remote.count = 0;
        self.page[..msg.len()].copy_from_slice(msg);
        self.len = msg.len();
        self.media.prepare(&mut self.page[..self.len]);
        self.scroll.set(0);
        Efeito::Mudou
    }
    pub(super) fn send(&mut self, op: u8, data: &[u8]) -> Efeito {
        if self.remote.busy() || data.len() > 512 {
            return Efeito::Nada;
        }
        if self.remote.frame.is_null() {
            if IN_USE.swap(true, Ordering::AcqRel) {
                return self.fail(b"Chrome em uso em outra janela.");
            }
            let Some(p) = sys::mmap_anon(SIZE) else {
                IN_USE.store(false, Ordering::Release);
                return self.fail(b"Sem memoria para o quadro.");
            };
            self.remote.frame = p;
        }
        let mut msg = [0; 513];
        msg[0] = op;
        msg[1..=data.len()].copy_from_slice(data);
        let ticket = sys::web_frame(0, &mut msg[..=data.len()]);
        if ticket <= 0 {
            return self.fail(b"Chrome indisponivel. Use make chrome.");
        }
        self.remote.typing = op == 7 && !data.contains(&10);
        self.remote.ticket = ticket as u32;
        self.remote.since = sys::time();
        Efeito::Mudou
    }
    pub(super) fn receive(&mut self) -> Efeito {
        let data = unsafe { core::slice::from_raw_parts_mut(self.remote.frame.cast(), SIZE) };
        let n = sys::web_frame(self.remote.ticket, data);
        if n == 0 && sys::time().wrapping_sub(self.remote.since) < 20 {
            return Efeito::Nada;
        }
        if !(1..=512).contains(&n) {
            return self.fail(b"Chrome: falha HTTPS ou pagina indisponivel.");
        }
        let Some(url) =
            Url::from(&data[..n as usize]).filter(|u| u.bytes().starts_with(b"https://"))
        else {
            return self.fail(b"URL invalida.");
        };
        self.remote.ticket = 0;
        self.remote.visible = true;
        let same = self.history[self.current].bytes() == url.bytes();
        self.input = url;
        self.history[self.current] = url;
        self.editing = false;
        let n = core::mem::take(&mut self.remote.count);
        if n != 0 && same {
            let keys = self.remote.keys;
            return self.send(7, &keys[..n]);
        }
        Efeito::Mudou
    }
    pub(super) fn draw_remote(&self, t: &mut Tela, a: Area) -> bool {
        let Area { x, y, w, h } = a;
        if !self.remote.visible && !self.remote.busy() {
            return false;
        }
        if self.remote.visible {
            let src = unsafe { self.remote.frame.add(128) };
            if (w, h) == (640, 412) {
                t.copiar(x, y + 36, 640, 352, src)
            } else {
                t.copiar_esc(x, y + 36, w, h - 60, 640, 352, src)
            }
        }
        t.rect(x, y + h - 24, w, 24, 0x183348);
        let s = if self.remote.busy() {
            "Chrome no Linux  |  Carregando..."
        } else {
            "Chrome no Linux  |  Ctrl+G HTTPS   F6 Quadro   PgUp/PgDn   Tab/Enter"
        };
        t.texto(x + 8, y + h - 20, &s[..s.len().min((w - 16) / 8)], 0xffffff);
        true
    }
}
