//! Ajustes no layout do Painel de Controle (Windows 7, por categoria): Sistema, Rede, Dispositivos, Plano de fundo e Resolucao da tela.
//! Quem aplica e grava papel/estilo e o desktop (`Efeito::Papel` / `Efeito::Solido`); a resolucao vem em `Efeito::Resolucao` (o desktop troca o modo e reinicia).
//! Textos sem acento: a fonte do desktop e 8x16 por byte.
#![cfg_attr(not(test), no_std)]

/// Papeis de parede: (nome, cor do topo, cor da base, arquivo .ppm terminado em 0; vazio = so degrade).
pub const PAPEIS: [(&str, u32, u32, &[u8]); 12] = [
    ("Padrao", 0x4a8fb5, 0x15384f, b"/home/live/wallpaper.ppm\0"), ("Montanha", 0x7d8da3, 0x2a3442, b"/home/live/wallpaper-montanha.ppm\0"),
    ("Nebulosa", 0x9a5fc0, 0x25103f, b"/home/live/wallpaper-nebulosa.ppm\0"), ("Via Lactea", 0x2a3a66, 0x06091a, b"/home/live/wallpaper-via-lactea.ppm\0"),
    ("Janelas", 0x2f86d6, 0x0a3b78, b""), ("Oceano", 0x1f9fb0, 0x063a4a, b""), ("Floresta", 0x4fa56a, 0x10382a, b""), ("Entardecer", 0xe8935a, 0x5a2347, b""),
    ("Ameixa", 0x8b5fc0, 0x2a1450, b""), ("Grafite", 0x6a7380, 0x15181d, b""), ("Rosa", 0xe07aa0, 0x5a1d3c, b""), ("Noite", 0x16202c, 0x0b1017, b"")];

/// Papel (0..PAPEIS.len()) sob o ponto (rx, ry) da area cliente.
pub fn papel_em(rx: i32, ry: i32) -> Option<usize> {
    (0..PAPEIS.len()).find(|&k| { let (x, y) = (10 + (k % 4) as i32 * 100, 30 + (k / 4) as i32 * 76); rx >= x && rx < x + 90 && ry >= y && ry < y + 52 })
}
/// `true` se (rx, ry) esta no botao de estilo (degrade / cor solida).
pub fn no_estilo(rx: i32, ry: i32) -> bool { rx >= 10 && rx < 210 && ry >= 262 && ry < 286 }


// ---- Inicio: categorias (titulo, [(link, acao)]). acao 0 = ainda nao existe no Ferrix.
pub const A_SIS: u8 = 1; pub const A_REDE: u8 = 2; pub const A_PCI: u8 = 3; pub const A_FUNDO: u8 = 4; pub const A_RES: u8 = 5; pub const A_TEMA: u8 = 7; pub const A_INICIO: u8 = 9;
/// Temas do sistema: (nome, cor de destaque das janelas/painel, papel de parede em `PAPEIS`). O rdesk grava o indice em /home/live/.rdesk-tema.
pub const TEMAS: [(&str, u32, usize); 5] = [("Azul", 0x4a6fa5, 0), ("Verde", 0x3f8f5f, 6), ("Roxo", 0x7a5aa6, 2), ("Laranja", 0xc0763a, 7), ("Grafite", 0x5a6270, 9)];
pub const CATS: [(&str, &[(&str, u8)]); 8] = [
    ("Sistema e Seguranca", &[("Ver informacoes do sistema", A_SIS), ("Fazer backup do computador", 0), ("Encontrar e corrigir problemas", 0)]),
    ("Rede e Internet", &[("Exibir o status da rede", A_REDE), ("Opcoes de grupo domestico", 0)]),
    ("Hardware e Sons", &[("Exibir dispositivos (PCI)", A_PCI), ("Adicionar um dispositivo", 0)]),
    ("Programas", &[("Desinstalar um programa", 0), ("Obter programas", 0)]),
    ("Contas de Usuario", &[("Alterar o tipo de conta", 0)]),
    ("Aparencia e Personalizacao", &[("Alterar o tema", A_TEMA), ("Alterar plano de fundo", A_FUNDO), ("Ajustar a resolucao da tela", A_RES)]),
    ("Relogio, Idioma e Regiao", &[("Alterar os teclados", 0), ("Alterar idioma de exibicao", 0)]),
    ("Facilidade de Acesso", &[("Otimizar exibicao visual", 0)]),
];
/// Canto (x, y) do bloco da categoria `k` (4 por coluna; o icone fica em x, o texto em x + 60).
pub fn cat_xy(k: usize) -> (i32, i32) {
    let col = k / 4; let mut y = 64;
    for j in col * 4..k { y += (20 + 18 * CATS[j].1.len() as i32).max(48) + 14 }
    (24 + col as i32 * 368, y)
}
/// Acao do link sob (rx, ry) na pagina inicial (`Some(0)` = link ainda indisponivel).
pub fn link_em(rx: i32, ry: i32) -> Option<u8> {
    for k in 0..CATS.len() {
        let (x, y) = cat_xy(k);
        for (i, (nome, ac)) in CATS[k].1.iter().enumerate() {
            let ly = y + 20 + 18 * i as i32;
            if rx >= x + 60 && rx < x + 60 + 8 * nome.len() as i32 && ry >= ly && ry < ly + 16 { return Some(*ac) }
        }
    }
    None
}
// ---- Resolucao: lista de modos (22 px por linha) e botao Aplicar.
pub const MODOS_Y: i32 = 96;
pub fn modo_em(rx: i32, ry: i32, n: usize) -> Option<usize> { (0..n).find(|&k| rx >= 24 && rx < 324 && ry >= MODOS_Y + 22 * k as i32 && ry < MODOS_Y + 22 * k as i32 + 20) }
pub fn no_aplicar(rx: i32, ry: i32) -> bool { rx >= 24 && rx < 124 && ry >= MODOS_Y + 22 * 8 + 10 && ry < MODOS_Y + 22 * 8 + 36 }
// ---- Personalizacao (tema): barra lateral, grade de temas (caixa em x 260..744, y 96..286) e 4 atalhos embaixo.
pub const LAT: [(&str, i32, u8); 7] = [("Inicio do Painel de Controle", 100, A_INICIO), ("Alterar icones do desktop", 123, 0), ("Alterar ponteiros do mouse", 146, 0), ("Alterar imagem da conta", 169, 0),
    ("Video", 322, A_RES), ("Barra de tarefas e Iniciar", 345, 0), ("Facilidade de Acesso", 368, 0)];
pub fn lat_em(rx: i32, ry: i32) -> Option<u8> { LAT.iter().find(|(n, y, _)| rx >= 14 && rx < 14 + 8 * n.len() as i32 && ry >= *y && ry < *y + 16).map(|x| x.2) }
pub fn tema_xy(k: usize) -> (i32, i32) { (264 + (k % 3) as i32 * 158, 102 + (k / 3) as i32 * 90) }
pub fn tema_em(rx: i32, ry: i32) -> Option<usize> { (0..TEMAS.len()).find(|&k| { let (x, y) = tema_xy(k); rx >= x && rx < x + 150 && ry >= y && ry < y + 82 }) }
/// 0 Plano de fundo, 1 Cor da janela, 2 Sons, 3 Protetor de tela.
pub fn inf_em(rx: i32, ry: i32) -> Option<usize> { (0..4).find(|&k| { let x = 248 + 124 * k as i32; rx >= x && rx < x + 124 && ry >= 294 && ry < 384 }) }
/// Amostras da pagina "Cor da janela" (uma por tema).
pub fn cor_em(rx: i32, ry: i32) -> Option<usize> { (0..TEMAS.len()).find(|&k| { let x = 264 + 92 * k as i32; rx >= x && rx < x + 84 && ry >= 110 && ry < 170 }) }
/// Botao voltar da barra de endereco das paginas internas.
pub fn no_voltar(rx: i32, ry: i32) -> bool { rx < 36 && ry < 28 }

#[cfg(target_arch = "x86")]
use libferrix::{app::{Aplicativo, Area, Ctx, Efeito}, cor::mistura, icones::ids as ic, modos, sys::{self, Fb}, tela::Tela};
#[cfg(target_arch = "x86")]
#[derive(Clone, Copy, PartialEq)]
enum Pag { Inicio, Texto(&'static str), Fundo, Res, Tema, Cor }
#[cfg(target_arch = "x86")]
pub struct Ajustes { pub pap: usize, pub solido: bool, tema: usize, pag: Pag, modos: [(u32, u32); 8], nm: usize, atual: (u32, u32), nativo: (u32, u32), sel: usize, txt: [u8; 2048], tn: usize, msg: &'static str }
#[cfg(target_arch = "x86")]
impl Ajustes {
    pub fn novo(pap: usize, solido: bool, tema: usize) -> Self {
        let (mut m, mut atual, mut nativo) = ([(0u32, 0u32); 8], (0, 0), (0, 0));
        if let Some(fb) = Fb::abrir() {
            let l = fb.modos(); let mut n = 0; for x in l.iter().filter(|x| x.0 > 0) { m[n] = *x; n += 1 }
            atual = fb.atual().unwrap_or((0, 0)); nativo = fb.edid().and_then(|e| modos::preferido(&e)).unwrap_or((0, 0));
        }
        let nm = m.iter().filter(|x| x.0 > 0).count(); let sel = m[..nm].iter().position(|x| *x == atual).unwrap_or(0);
        Ajustes { pap, solido, tema: tema % TEMAS.len(), pag: Pag::Inicio, modos: m, nm, atual, nativo, sel, txt: [0; 2048], tn: 0, msg: "" }
    }
    fn texto(&mut self, titulo: &'static str, caminhos: &[&[u8]]) { // le os arquivos de /proc para a pagina de texto
        self.tn = 0; for c in caminhos { let n = sys::ler(c, &mut self.txt[self.tn..]); self.tn += n } self.pag = Pag::Texto(titulo)
    }
    /// Barra lateral clara das paginas de Personalizacao + "Veja tambem".
    fn lateral(&self, t: &mut Tela, x: usize, y: usize, h: usize) {
        t.degrade(x, y + 28, 240, h - 28, 0xeff4fb, 0xd9e5f4); t.rect(x + 239, y + 28, 1, h - 28, 0xc3d1e6);
        for (n, ly, ac) in LAT.iter() { t.texto(x + 14, y + *ly as usize, n, if *ac == 0 { 0x5a86b8 } else { 0x0066cc }) }
        t.texto(x + 14, y + 300, "Veja tambem", 0x7a8494);
    }
    /// Miniatura de tema: papel de parede ao fundo + janela de vidro na cor do tema.
    fn miniatura(&self, t: &mut Tela, x: usize, y: usize, k: usize) {
        let (p, acc) = (&PAPEIS[TEMAS[k].2 % PAPEIS.len()], TEMAS[k].1);
        t.rect(x - 1, y - 1, 122, 58, 0x9aa7b8); t.degrade(x, y, 120, 56, p.1, p.2);
        t.degrade(x + 30, y + 12, 62, 38, mistura(acc, 0xffffff, 150), mistura(acc, 0x10151c, 110)); t.rect(x + 30, y + 12, 62, 8, mistura(acc, 0xffffff, 110));
        for (bx, by, bw, bh) in [(x + 30, y + 12, 62, 1), (x + 30, y + 49, 62, 1), (x + 30, y + 12, 1, 38), (x + 91, y + 12, 1, 38)] { t.rect(bx, by, bw, bh, 0xffffff) }
    }
    fn acao(&mut self, a: u8) -> Efeito {
        self.msg = "";
        match a {
            A_SIS => self.texto("Informacoes do sistema", &[b"/proc/version\0", b"/proc/cpuinfo\0", b"/proc/meminfo\0"]),
            A_REDE => self.texto("Status da rede", &[b"/proc/net\0"]),
            A_PCI => self.texto("Dispositivos", &[b"/proc/pci\0"]),
            A_FUNDO => self.pag = Pag::Fundo,
            A_RES => self.pag = Pag::Res,
            A_TEMA => self.pag = Pag::Tema,
            _ => self.msg = "Ainda nao disponivel no Ferrix",
        }
        Efeito::Mudou
    }
    fn barra(&self, t: &mut Tela, x: usize, y: usize, w: usize, nome: &str) { // barra de endereco: seta voltar + "Painel de Controle > pagina"
        t.degrade(x, y, w, 28, 0xf4f7fc, 0xdde6f3); t.rect(x, y + 27, w, 1, 0xb8c7dd);
        t.icone(ic::ANTERIOR, 22, x + 6, y + 3); t.texto(x + 40, y + 6, "Painel de Controle", 0x1e3c6e); t.texto(x + 40 + 19 * 8, y + 6, ">", 0x6b7a90); t.texto(x + 40 + 21 * 8, y + 6, nome, 0x1e3c6e);
    }
}
#[cfg(target_arch = "x86")]
impl Aplicativo for Ajustes {
    fn titulo(&self) -> &'static str { "Ajustes" }
    fn tamanho(&self) -> (i32, i32) { (760, 410) }
    fn desenhar(&self, t: &mut Tela, a: Area, c: &Ctx) {
        let Area { x, y, w, h } = a;
        t.rect(x, y, w, h, 0xffffff);
        match self.pag {
            Pag::Inicio => {
                t.rect(x, y, w, 20, 0xf5f6f7); t.rect(x, y + 20, w, 1, 0xd5d9de);
                for (i, m) in ["Arquivo", "Editar", "Exibir", "Ferramentas", "Ajuda"].iter().enumerate() { t.texto(x + 12 + [0, 64, 120, 176, 280][i], y + 2, m, 0x222222) }
                t.texto(x + 24, y + 34, "Ajuste as configuracoes do computador", 0x1e3c6e);
                t.texto(x + w - 200, y + 34, "Exibir por:", 0x555555); t.texto(x + w - 112, y + 34, "Categoria v", 0x0066cc);
                let ics = [ic::AJUSTES, ic::WIFI_ON, ic::VOL_ALTO, ic::APP, ic::PASTA, ic::FOTOS, ic::NOTAS, ic::ZOOM_MAIS];
                for k in 0..CATS.len() {
                    let (cx, cy) = cat_xy(k); let (cx, cy) = (x + cx as usize, y + cy as usize);
                    t.icone(ics[k], 48, cx, cy); t.texto(cx + 60, cy, CATS[k].0, 0x1e7145);
                    for (i, (nome, ac)) in CATS[k].1.iter().enumerate() { t.texto(cx + 60, cy + 20 + 18 * i, nome, if *ac == 0 { 0x5a86b8 } else { 0x0066cc }) }
                }
            }
            Pag::Texto(nome) => {
                self.barra(t, x, y, w, nome);
                let txt = core::str::from_utf8(&self.txt[..self.tn]).unwrap_or("");
                for (i, l) in txt.lines().take(17).enumerate() { t.texto(x + 24, y + 40 + 18 * i, &l[..l.len().min(88)], 0x222222) }
            }
            Pag::Fundo => {
                self.barra(t, x, y, w, "Plano de fundo da area de trabalho");
                for (k, p) in PAPEIS.iter().enumerate() {
                    let (px, py) = (x + 10 + k % 4 * 100, y + 30 + k / 4 * 76);
                    if self.pap == k { t.rect(px - 2, py - 2, 94, 56, 0x3399ff) }
                    t.degrade(px, py, 90, 52, p.1, p.2); t.texto(px + 45 - p.0.len() * 4, py + 56, p.0, 0x222222);
                }
                t.rect(x + 10, y + 262, 200, 24, c.acc); t.texto(x + 18, y + 266, if self.solido { "Estilo: cor solida" } else { "Estilo: degrade" }, 0xffffff);
            }
            Pag::Tema => {
                self.barra(t, x, y, w, "Personalizacao"); self.lateral(t, x, y, h);
                t.texto(x + 260, y + 44, "Altere os elementos visuais e sons", 0x1e3c6e);
                t.texto(x + 260, y + 66, "Clique em um tema para alterar o plano de fundo, a cor", 0x222222); t.texto(x + 260, y + 82, "da janela e os sons de uma so vez.", 0x222222);
                t.rect(x + 260, y + 96, 484, 190, 0x828790); t.rect(x + 261, y + 97, 482, 188, 0xffffff);
                t.rect(x + 727, y + 97, 16, 188, 0xf0f0f0); t.rect(x + 729, y + 112, 12, 60, 0xcdcdcd); t.rect(x + 729, y + 112, 12, 1, 0x9a9a9a);
                for k in 0..TEMAS.len() {
                    let (cx, cy) = tema_xy(k); let (cx, cy) = (x + cx as usize, y + cy as usize);
                    if self.tema == k { t.rect(cx, cy, 150, 82, 0x7da2ce); t.rect(cx + 1, cy + 1, 148, 80, 0xd9e8fa) }
                    self.miniatura(t, cx + 15, cy + 4, k); t.texto(cx + 75 - TEMAS[k].0.len() * 4, cy + 64, TEMAS[k].0, 0x222222);
                }
                let fundo = PAPEIS[self.pap % PAPEIS.len()].0;
                let itens: [(&str, &str); 4] = [("Plano de fundo", fundo), ("Cor da janela", TEMAS[self.tema].0), ("Sons", "Padrao"), ("Protetor de tela", "Nenhum")];
                for (k, (nome, sub)) in itens.iter().enumerate() {
                    let ix = x + 248 + 124 * k; let cx = ix + 62;
                    match k { 0 => t.icone(ic::FOTOS, 48, cx - 24, y + 296), 1 => { t.rect(cx - 21, y + 298, 42, 42, 0x8d9bb0); t.degrade(cx - 20, y + 299, 40, 40, mistura(TEMAS[self.tema].1, 0xffffff, 170), mistura(TEMAS[self.tema].1, 0xffffff, 60)) }
                        2 => t.icone(ic::VOL_ALTO, 48, cx - 24, y + 296), _ => t.icone(ic::APP, 48, cx - 24, y + 296) }
                    t.texto(cx - nome.len() * 4, y + 350, nome, 0x0066cc); t.texto(cx - sub.len() * 4, y + 368, sub, 0x7a8494);
                }
            }
            Pag::Cor => {
                self.barra(t, x, y, w, "Cor da janela");
                t.texto(x + 24, y + 40, "Escolha uma cor para as janelas, o painel e o menu", 0x1e3c6e);
                for k in 0..TEMAS.len() {
                    let (sx, sy) = (x + 264 + 92 * k, y + 110);
                    if self.tema == k { t.rect(sx - 3, sy - 3, 90, 66, 0x3399ff) }
                    t.rect(sx - 1, sy - 1, 86, 62, 0x6b7a90); t.degrade(sx, sy, 84, 60, mistura(TEMAS[k].1, 0xffffff, 150), TEMAS[k].1);
                    t.texto(sx + 42 - TEMAS[k].0.len() * 4, sy + 68, TEMAS[k].0, 0x222222);
                }
            }
            Pag::Res => {
                self.barra(t, x, y, w, "Resolucao da tela");
                t.texto(x + 24, y + 40, "Altere a aparencia do monitor", 0x1e3c6e);
                let mut b = [0u8; 40]; let mut o = Buf(&mut b, 0); let _ = core::fmt::write(&mut o, format_args!("Resolucao atual: {} x {}", self.atual.0, self.atual.1));
                let n = o.1; t.texto(x + 24, y + 64, core::str::from_utf8(&b[..n]).unwrap_or(""), 0x333333);
                for k in 0..self.nm {
                    let (m, ry) = (self.modos[k], y + MODOS_Y as usize + 22 * k);
                    if self.sel == k { t.rect(x + 24, ry, 300, 20, 0xcfe3fb); t.rect(x + 24, ry, 300, 1, 0x7da2ce) }
                    t.rect(x + 30, ry + 5, 10, 10, 0x6b7a90); t.rect(x + 31, ry + 6, 8, 8, if self.sel == k { 0x2a6fd0 } else { 0xffffff });
                    let mut b = [0u8; 48]; let mut o = Buf(&mut b, 0);
                    let _ = core::fmt::write(&mut o, format_args!("{} x {}{}{}", m.0, m.1, if m == self.nativo { " (recomendada)" } else { "" }, if m == self.atual { " (atual)" } else { "" }));
                    let n = o.1; t.texto(x + 48, ry + 2, core::str::from_utf8(&b[..n]).unwrap_or(""), 0x222222);
                }
                let by = y + MODOS_Y as usize + 22 * 8 + 10;
                t.degrade(x + 24, by, 100, 26, 0xf2f2f2, 0xdcdcdc); t.rect(x + 24, by, 100, 1, 0x707070); t.rect(x + 24, by + 25, 100, 1, 0x707070); t.rect(x + 24, by, 1, 26, 0x707070); t.rect(x + 123, by, 1, 26, 0x707070);
                t.texto(x + 24 + 26, by + 5, "Aplicar", 0x111111);
            }
        }
        if !self.msg.is_empty() { t.rect(x, y + h - 22, w, 22, 0xf0f0f0); t.texto(x + 12, y + h - 19, self.msg, 0x333333) }
    }
    fn tecla(&mut self, cd: u16, _shift: bool, _ctrl: bool) -> Efeito { if (cd == 1 || cd == 14) && self.pag != Pag::Inicio { self.pag = Pag::Inicio; self.msg = ""; Efeito::Mudou } else { Efeito::Nada } } // Esc / Backspace voltam
    fn clique(&mut self, rx: i32, ry: i32, _cw: i32, _ch: i32) -> Efeito {
        if self.pag == Pag::Inicio { return match link_em(rx, ry) { Some(a) => self.acao(a), None => Efeito::Nada } }
        if no_voltar(rx, ry) { self.pag = Pag::Inicio; self.msg = ""; return Efeito::Mudou }
        match self.pag {
            Pag::Fundo => {
                if let Some(k) = papel_em(rx, ry) { self.pap = k; return Efeito::Papel(k) }
                if no_estilo(rx, ry) { self.solido = !self.solido; return Efeito::Solido(self.solido) }
            }
            Pag::Tema => {
                if let Some(a) = lat_em(rx, ry) { if a == A_INICIO { self.pag = Pag::Inicio; self.msg = "" } else if a == 0 { self.msg = "Ainda nao disponivel no Ferrix" } else { self.pag = Pag::Res; self.msg = "" } return Efeito::Mudou }
                if let Some(k) = tema_em(rx, ry) { self.tema = k; self.pap = TEMAS[k].2; self.msg = ""; return Efeito::Tema(k) }
                if let Some(k) = inf_em(rx, ry) { match k { 0 => { self.pag = Pag::Fundo; self.msg = "" } 1 => { self.pag = Pag::Cor; self.msg = "" } _ => self.msg = "Ainda nao disponivel no Ferrix" } return Efeito::Mudou }
            }
            Pag::Cor => { if let Some(k) = cor_em(rx, ry) { self.tema = k; return Efeito::Cor(k) } }
            Pag::Res => {
                if let Some(k) = modo_em(rx, ry, self.nm) { self.sel = k; self.msg = ""; return Efeito::Mudou }
                if no_aplicar(rx, ry) && self.nm > 0 {
                    let m = self.modos[self.sel];
                    if m == self.atual { self.msg = "Essa ja e a resolucao atual"; return Efeito::Mudou }
                    return Efeito::Resolucao(m.0, m.1)
                }
            }
            _ => {}
        }
        Efeito::Nada
    }
}
/// Escreve texto num buffer fixo (sem alocador).
#[cfg(target_arch = "x86")]
struct Buf<'a>(&'a mut [u8], usize);
#[cfg(target_arch = "x86")]
impl core::fmt::Write for Buf<'_> { fn write_str(&mut self, s: &str) -> core::fmt::Result { for &c in s.as_bytes() { if self.1 < self.0.len() { self.0[self.1] = c; self.1 += 1 } } Ok(()) } }

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn papeis_e_estilo() {
        assert_eq!(papel_em(12, 32), Some(0)); assert_eq!(papel_em(112, 32), Some(1)); assert_eq!(papel_em(12, 108), Some(4)); assert_eq!(papel_em(310, 184), Some(11));
        assert_eq!(papel_em(105, 32), None); assert_eq!(papel_em(5, 5), None);
        assert!(no_estilo(10, 262) && no_estilo(209, 285) && !no_estilo(210, 262) && !no_estilo(10, 286));
    }
    #[test] fn painel() {
        assert_eq!(cat_xy(0), (24, 64)); assert_eq!(cat_xy(1), (24, 152)); assert_eq!(cat_xy(4), (392, 64)); assert_eq!(cat_xy(5), (392, 126));
        assert_eq!(link_em(24 + 60, 64 + 20 + 2), Some(A_SIS)); assert_eq!(link_em(84, 64 + 38 + 2), Some(0)); // backup: indisponivel
        assert_eq!(link_em(392 + 60, 126 + 20 + 2), Some(A_TEMA)); assert_eq!(link_em(392 + 60, 126 + 20 + 18 + 2), Some(A_FUNDO)); assert_eq!(link_em(392 + 60, 126 + 20 + 36 + 2), Some(A_RES));
        assert_eq!(link_em(30, 70), None); assert_eq!(link_em(84 + 8 * 26, 64 + 22), None); // fora do texto do link
        // nenhum link ultrapassa a largura da janela (760) nem invade a coluna da direita
        for k in 0..8 { let (x, _) = cat_xy(k); for (n, _) in CATS[k].1 { assert!(x + 60 + 8 * n.len() as i32 <= if k < 4 { 392 } else { 760 }, "{}", n) } }
        assert!(cat_xy(3).1 + 20 + 18 * 2 + 14 < 410 - 22);
    }
    #[test] fn personalizacao() {
        assert_eq!(tema_em(270, 108), Some(0)); assert_eq!(tema_em(270 + 158, 108), Some(1)); assert_eq!(tema_em(270, 108 + 90), Some(3)); assert_eq!(tema_em(270 + 316, 108 + 90), None); assert_eq!(tema_em(255, 108), None);
        assert_eq!(inf_em(250, 300), Some(0)); assert_eq!(inf_em(248 + 124 * 3 + 5, 380), Some(3)); assert_eq!(inf_em(250, 290), None); assert_eq!(inf_em(744, 300), None);
        assert_eq!(lat_em(20, 100), Some(A_INICIO)); assert_eq!(lat_em(20, 322), Some(A_RES)); assert_eq!(lat_em(20, 123), Some(0)); assert_eq!(lat_em(20, 200), None);
        assert_eq!(cor_em(270, 120), Some(0)); assert_eq!(cor_em(264 + 92 * 4 + 83, 169), Some(4)); assert_eq!(cor_em(264 + 85, 120), None);
        for (_, _, p) in TEMAS { assert!(p < PAPEIS.len()) }
        for k in 0..TEMAS.len() { let (x, y) = tema_xy(k); assert!(x + 150 <= 744 && y + 82 <= 286, "{}", k) } // celulas dentro da caixa
        for (n, y, _) in LAT { assert!(14 + 8 * n.len() as i32 <= 238 && y + 16 <= 388) } // texto cabe na barra lateral
    }
    #[test] fn resolucao() {
        assert_eq!(modo_em(30, 96, 3), Some(0)); assert_eq!(modo_em(30, 96 + 22 * 2, 3), Some(2)); assert_eq!(modo_em(30, 96 + 22 * 3, 3), None);
        assert!(no_aplicar(24, 96 + 176 + 10) && !no_aplicar(124, 96 + 176 + 10)); assert!(no_voltar(10, 10) && !no_voltar(40, 10));
    }
}
