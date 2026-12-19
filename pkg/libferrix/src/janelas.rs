//! Gerenciador de janelas (logica pura, testavel no PC): pilha de janelas, foco, mover, redimensionar, maximizar, minimizar, Alt+Tab.
//! Coordenadas em pixels; toda janela fica com x,y >= 0 (o desenho nao precisa recortar valores negativos).
pub const MAX: usize = 8;
pub const TH: i32 = 22; // barra de titulo
pub const BORDA: i32 = 4; // espessura da borda que redimensiona
/// Botoes de legenda (estilo Windows 7): grupo colado no topo, a 5 px da borda direita. k: 0 minimizar, 1 maximizar, 2 fechar.
pub fn botao(r: &Rect, k: usize) -> Rect { const W: [i32; 3] = [26, 26, 40]; let x0 = r.x + r.w - 5 - (W[0] + W[1] + W[2]); Rect { x: x0 + W[..k].iter().sum::<i32>(), y: r.y + 1, w: W[k], h: 18 } }
pub const MIN_W: i32 = 140; pub const MIN_H: i32 = 70;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl Rect {
    pub fn tem(&self, x: i32, y: i32) -> bool { x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h }
    /// Menor retangulo que contem os dois.
    pub fn uniao(&self, o: Rect) -> Rect { let (x, y) = (self.x.min(o.x), self.y.min(o.y)); Rect { x, y, w: (self.x + self.w).max(o.x + o.w) - x, h: (self.y + self.h).max(o.y + o.h) - y } }
}

#[derive(Clone, Copy)]
pub struct Win { pub r: Rect, pub salvo: Rect, titulo: [u8; 32], tl: usize, pub max: bool, pub min: bool, pub vivo: bool, pub ws: u8 }
impl Win { pub fn titulo(&self) -> &str { core::str::from_utf8(&self.titulo[..self.tl]).unwrap_or("?") } }
const VAZIA: Win = Win { r: Rect { x: 0, y: 0, w: 0, h: 0 }, salvo: Rect { x: 0, y: 0, w: 0, h: 0 }, titulo: [0; 32], tl: 0, max: false, min: false, vivo: false, ws: 0 };

/// O que esta sob o ponteiro. `Borda`: bits 1 = esquerda, 2 = direita, 4 = topo, 8 = base.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Alvo { Nada, Corpo(usize), Titulo(usize), Min(usize), Max(usize), Fechar(usize), Borda(usize, u8) }

#[derive(Clone, Copy)]
enum Arr { Mover { i: usize, dx: i32, dy: i32 }, Redim { i: usize, b: u8, o: Rect, px: i32, py: i32 } }

pub const AREAS: usize = 4; // areas de trabalho
pub struct Wm { pub w: [Win; MAX], z: [usize; MAX], n: usize, pub area: Rect, arr: Option<Arr>, pub atual: u8 }

impl Wm {
    pub fn novo(area: Rect) -> Wm { Wm { w: [VAZIA; MAX], z: [0; MAX], n: 0, area, arr: None, atual: 0 } }
    /// Abre uma janela na frente; devolve o indice (slot) ou None se nao ha vaga.
    pub fn abrir(&mut self, titulo: &str, r: Rect) -> Option<usize> {
        let i = (0..MAX).find(|&i| !self.w[i].vivo)?;
        let mut w = VAZIA; w.vivo = true; w.r = r; w.ws = self.atual;
        let b = titulo.as_bytes(); let tl = b.len().min(32);
        w.titulo[..tl].copy_from_slice(&b[..tl]); w.tl = tl;
        self.w[i] = w; self.z[self.n] = i; self.n += 1;
        Some(i)
    }
    fn tirar_z(&mut self, i: usize) { if let Some(p) = self.z[..self.n].iter().position(|&k| k == i) { self.z.copy_within(p + 1..self.n, p); self.n -= 1 } }
    pub fn fechar(&mut self, i: usize) { if i < MAX && self.w[i].vivo { self.tirar_z(i); self.w[i].vivo = false; self.arr = None } }
    pub fn focar(&mut self, i: usize) { if i < MAX && self.w[i].vivo { self.tirar_z(i); self.z[self.n] = i; self.n += 1; self.w[i].min = false; self.atual = self.w[i].ws } }
    /// Viva, nao minimizada e na area de trabalho atual.
    pub fn visivel(&self, i: usize) -> bool { i < MAX && self.w[i].vivo && !self.w[i].min && self.w[i].ws == self.atual }
    /// Janela do topo que esta visivel.
    pub fn foco(&self) -> Option<usize> { self.z[..self.n].iter().rev().copied().find(|&i| self.visivel(i)) }
    /// Janela sendo movida/redimensionada.
    pub fn arrastado(&self) -> Option<usize> { match self.arr { Some(Arr::Mover { i, .. }) | Some(Arr::Redim { i, .. }) => Some(i), None => None } }
    pub fn ir_para(&mut self, n: u8) { if (n as usize) < AREAS { self.atual = n; self.arr = None } }
    /// Manda a janela para a area `n` (ela some da atual se for outra).
    pub fn mandar_para(&mut self, i: usize, n: u8) { if i < MAX && self.w[i].vivo && (n as usize) < AREAS { self.w[i].ws = n; self.arr = None } }
    /// Janelas da area atual (minimizadas incluidas), da frente para tras; devolve quantas.
    pub fn candidatos(&self, o: &mut [usize; MAX]) -> usize {
        let mut n = 0; for &i in self.z[..self.n].iter().rev() { if self.w[i].ws == self.atual { o[n] = i; n += 1 } } n
    }
    /// Indices de tras para frente.
    pub fn ordem(&self) -> &[usize] { &self.z[..self.n] }
    pub fn arrastando(&self) -> bool { self.arr.is_some() }

    pub fn alvo(&self, x: i32, y: i32) -> Alvo {
        for &i in self.z[..self.n].iter().rev() {
            let w = &self.w[i];
            if !self.visivel(i) || !w.r.tem(x, y) { continue }
            let r = w.r;
            if y < r.y + TH {
                for (k, a) in [Alvo::Min(i), Alvo::Max(i), Alvo::Fechar(i)].into_iter().enumerate() { if botao(&r, k).tem(x, y) { return a } }
            }
            if !w.max {
                let mut b = 0u8;
                if x < r.x + BORDA { b |= 1 } if x >= r.x + r.w - BORDA { b |= 2 }
                if y < r.y + BORDA { b |= 4 } if y >= r.y + r.h - BORDA { b |= 8 }
                if b != 0 { return Alvo::Borda(i, b) }
            }
            return if y < r.y + TH { Alvo::Titulo(i) } else { Alvo::Corpo(i) };
        }
        Alvo::Nada
    }

    /// Botao esquerdo apertado em (x,y): foca, comeca a arrastar/redimensionar ou aciona o botao da barra. Devolve o alvo.
    pub fn apertar(&mut self, x: i32, y: i32) -> Alvo {
        let a = self.alvo(x, y);
        match a {
            Alvo::Nada => {}
            Alvo::Corpo(i) => self.focar(i),
            Alvo::Titulo(i) => { self.focar(i); if !self.w[i].max { self.arr = Some(Arr::Mover { i, dx: x - self.w[i].r.x, dy: y - self.w[i].r.y }) } }
            Alvo::Borda(i, b) => { self.focar(i); self.arr = Some(Arr::Redim { i, b, o: self.w[i].r, px: x, py: y }) }
            Alvo::Min(i) => self.minimizar(i),
            Alvo::Max(i) => { self.focar(i); self.maximizar(i) }
            Alvo::Fechar(i) => self.fechar(i),
        }
        a
    }
    /// Ponteiro em (x,y) com o botao apertado; `true` se alguma janela mudou de lugar/tamanho.
    pub fn mover(&mut self, x: i32, y: i32) -> bool {
        let a = self.area;
        match self.arr {
            Some(Arr::Mover { i, dx, dy }) => {
                let w = &mut self.w[i];
                let nx = (x - dx).clamp(a.x, (a.x + a.w - w.r.w).max(a.x));
                let ny = (y - dy).clamp(a.y, (a.y + a.h - TH).max(a.y));
                let ch = (nx, ny) != (w.r.x, w.r.y); w.r.x = nx; w.r.y = ny; ch
            }
            Some(Arr::Redim { i, b, o, px, py }) => {
                let (dx, dy) = (x - px, y - py); let mut n = o;
                if b & 1 != 0 { n.x = (o.x + dx).min(o.x + o.w - MIN_W).max(a.x); n.w = o.w + o.x - n.x }
                if b & 2 != 0 { n.w = (o.w + dx).max(MIN_W) }
                if b & 4 != 0 { n.y = (o.y + dy).min(o.y + o.h - MIN_H).max(a.y); n.h = o.h + o.y - n.y }
                if b & 8 != 0 { n.h = (o.h + dy).max(MIN_H) }
                let ch = n != self.w[i].r; self.w[i].r = n; ch
            }
            None => false,
        }
    }
    pub fn soltar(&mut self) { self.arr = None }
    pub fn maximizar(&mut self, i: usize) {
        let a = self.area; let w = &mut self.w[i];
        if w.max { w.r = w.salvo; w.max = false } else { w.salvo = w.r; w.r = a; w.max = true }
    }
    pub fn minimizar(&mut self, i: usize) { self.w[i].min = true; self.arr = None }
    /// Traz para a frente a janela visivel mais ao fundo (apertos repetidos percorrem todas).
    pub fn alt_tab(&mut self) {
        let f = self.foco();
        let r = self.z[..self.n].iter().copied().find(|&i| self.visivel(i));
        if let (Some(f), Some(r)) = (f, r) { if r != f { self.focar(r) } }
    }
}

#[cfg(test)]
mod t {
    use super::*;
    fn wm() -> Wm { Wm::novo(Rect { x: 0, y: 0, w: 800, h: 568 }) }
    fn r(x: i32, y: i32) -> Rect { Rect { x, y, w: 300, h: 200 } }
    #[test] fn abrir_foca_a_ultima_e_limita_vagas() {
        let mut m = wm(); let a = m.abrir("a", r(0, 0)).unwrap(); let b = m.abrir("b", r(50, 50)).unwrap();
        assert_eq!(m.foco(), Some(b)); m.focar(a); assert_eq!(m.foco(), Some(a));
        for _ in 0..MAX - 2 { assert!(m.abrir("x", r(0, 0)).is_some()) } assert!(m.abrir("y", r(0, 0)).is_none());
    }
    #[test] fn alvo_titulo_botoes_corpo_e_borda() {
        let mut m = wm(); let i = m.abrir("a", r(100, 100)).unwrap();
        assert_eq!(m.alvo(200, 110), Alvo::Titulo(i));
        assert_eq!(m.alvo(100 + 300 - 25, 105), Alvo::Fechar(i));
        assert_eq!(m.alvo(100 + 300 - 60, 105), Alvo::Max(i));
        assert_eq!(m.alvo(100 + 300 - 85, 105), Alvo::Min(i));
        assert_eq!(m.alvo(200, 200), Alvo::Corpo(i));
        assert_eq!(m.alvo(101, 200), Alvo::Borda(i, 1));
        assert_eq!(m.alvo(398, 299), Alvo::Borda(i, 2 | 8));
        assert_eq!(m.alvo(5, 5), Alvo::Nada);
    }
    #[test] fn janela_da_frente_recebe_o_clique() {
        let mut m = wm(); let a = m.abrir("a", r(100, 100)).unwrap(); let b = m.abrir("b", r(150, 150)).unwrap();
        assert_eq!(m.alvo(200, 200), Alvo::Corpo(b)); m.focar(a); assert_eq!(m.alvo(200, 200), Alvo::Corpo(a));
    }
    #[test] fn arrastar_pelo_titulo_respeita_a_area() {
        let mut m = wm(); let i = m.abrir("a", r(100, 100)).unwrap();
        assert_eq!(m.apertar(200, 110), Alvo::Titulo(i)); assert!(m.arrastando());
        assert!(m.mover(250, 130)); assert_eq!((m.w[i].r.x, m.w[i].r.y), (150, 120));
        m.mover(-500, -500); assert_eq!((m.w[i].r.x, m.w[i].r.y), (0, 0));
        m.mover(5000, 5000); assert_eq!((m.w[i].r.x, m.w[i].r.y), (500, 546));
        m.soltar(); assert!(!m.arrastando() && !m.mover(0, 0));
    }
    #[test] fn redimensionar_tem_minimo() {
        let mut m = wm(); let i = m.abrir("a", r(100, 100)).unwrap();
        assert_eq!(m.apertar(399, 299), Alvo::Borda(i, 2 | 8)); m.mover(450, 350); assert_eq!((m.w[i].r.w, m.w[i].r.h), (351, 251));
        m.mover(0, 0); assert_eq!((m.w[i].r.w, m.w[i].r.h), (MIN_W, MIN_H)); m.soltar();
        assert_eq!(m.apertar(100, 150), Alvo::Borda(i, 1)); m.mover(60, 150); assert_eq!((m.w[i].r.x, m.w[i].r.w), (60, 180));
    }
    #[test] fn maximizar_alterna_e_restaura() {
        let mut m = wm(); let i = m.abrir("a", r(100, 100)).unwrap();
        m.maximizar(i); assert_eq!(m.w[i].r, m.area); assert_eq!(m.alvo(1, 300), Alvo::Corpo(i)); m.maximizar(i); assert_eq!(m.w[i].r, r(100, 100));
    }
    #[test] fn areas_de_trabalho() {
        let mut m = wm(); let a = m.abrir("a", r(0, 0)).unwrap(); let b = m.abrir("b", r(0, 0)).unwrap();
        m.mandar_para(b, 1); assert_eq!(m.foco(), Some(a)); assert_eq!(m.alvo(50, 50), Alvo::Corpo(a));
        m.ir_para(1); assert_eq!(m.foco(), Some(b)); let c = m.abrir("c", r(0, 0)).unwrap(); assert_eq!(m.w[c].ws, 1);
        let mut o = [0; MAX]; assert_eq!(m.candidatos(&mut o), 2); assert_eq!(&o[..2], &[c, b][..]);
        m.ir_para(9); assert_eq!(m.atual, 1); m.focar(a); assert_eq!(m.atual, 0); assert_eq!(m.foco(), Some(a));
    }
    #[test] fn uniao_e_arrastado() {
        let u = Rect { x: 10, y: 10, w: 20, h: 20 }.uniao(Rect { x: 0, y: 25, w: 5, h: 30 }); assert_eq!(u, Rect { x: 0, y: 10, w: 30, h: 45 });
        let mut m = wm(); let i = m.abrir("a", r(100, 100)).unwrap(); assert_eq!(m.arrastado(), None); m.apertar(200, 110); assert_eq!(m.arrastado(), Some(i));
    }
    #[test] fn minimizar_fechar_e_alt_tab() {
        let mut m = wm(); let a = m.abrir("a", r(0, 0)).unwrap(); let b = m.abrir("b", r(10, 10)).unwrap(); let c = m.abrir("c", r(20, 20)).unwrap();
        m.alt_tab(); assert_eq!(m.foco(), Some(a)); m.alt_tab(); assert_eq!(m.foco(), Some(b));
        m.minimizar(b); assert_eq!(m.foco(), Some(a)); m.focar(b); assert_eq!(m.foco(), Some(b));
        m.fechar(b); assert_eq!(m.ordem(), &[c, a][..]);
    }
}
