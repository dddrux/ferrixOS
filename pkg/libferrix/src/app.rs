//! Interface que todo app do rdesk implementa. O desktop so cuida de janelas, painel e menu; o conteudo, o teclado e o mouse sao do app.
use crate::tela::Tela;

/// Cores do tema atual, repassadas pelo desktop a cada desenho.
pub struct Ctx { pub acc: u32, pub claro: u32, /** wallpaper da tela inteira (w*h da Tela) ou nulo se for cor solida/degrade */ pub fundo: *const u32 }
/// Area cliente (dentro da moldura da janela), em pixels da tela.
#[derive(Clone, Copy)]
pub struct Area { pub x: usize, pub y: usize, pub w: usize, pub h: usize }
/// O que o app pede ao desktop depois de um evento.
pub enum Efeito {
    Nada,
    /// o conteudo mudou: redesenhar a janela
    Mudou,
    /// abrir o app Notas com este arquivo (caminho terminado em 0)
    AbrirNotas([u8; 128]),
    /// abrir o Fotos com esta imagem (caminho terminado em 0)
    AbrirFoto([u8; 128]),
    /// abrir o gerenciador de Arquivos (ex.: botao Abrir do Fotos)
    AbrirArquivos,
    /// rodar o emulador com esta ROM (caminho terminado em 0)
    AbrirRom([u8; 128]),
    /// "Abrir com": abrir este arquivo (caminho terminado em 0) no app escolhido: 0 Notas, 1 Fotos, 2 GBA, 3 J2ME
    AbrirCom(u8, [u8; 128]),
    /// Ajustes: papel de parede escolhido (indice)
    Papel(usize),
    /// Ajustes: alterna cor solida / degrade
    Solido(bool),
    /// Ajustes: aplica um tema inteiro (cor do sistema + papel de parede); indice em `app_ajustes::TEMAS`
    Tema(usize),
    /// Ajustes: so a cor das janelas/painel (indice do tema)
    Cor(usize),
    /// Ajustes: trocar a resolucao da tela (largura, altura); o desktop troca o modo e reinicia a si mesmo
    Resolucao(u32, u32),
    /// Instalador: reiniciar o computador
    Reiniciar,
    /// Instalador: fechar o instalador e voltar ao desktop normal
    Sair,
}
pub trait Aplicativo {
    fn titulo(&self) -> &'static str;
    /// tamanho inicial da janela (largura, altura)
    fn tamanho(&self) -> (i32, i32);
    fn desenhar(&self, t: &mut Tela, a: Area, c: &Ctx);
    /// `cd` e o codigo da tecla (scancode); `shift` e `ctrl` sao os modificadores.
    fn tecla(&mut self, _cd: u16, _shift: bool, _ctrl: bool) -> Efeito { Efeito::Nada }
    /// tecla `cd` solta (so a janela em foco; usado por emuladores que precisam do estado das teclas)
    fn tecla_solta(&mut self, _cd: u16) {}
    /// clique em (rx, ry) relativo a area cliente de tamanho cw x ch
    fn clique(&mut self, _rx: i32, _ry: i32, _cw: i32, _ch: i32) -> Efeito { Efeito::Nada }
    /// Como `clique`, com os modificadores (Shift/Ctrl) no momento do clique. Quem nao precisa deles so implementa `clique`.
    fn clique_mod(&mut self, rx: i32, ry: i32, cw: i32, ch: i32, _shift: bool, _ctrl: bool) -> Efeito { self.clique(rx, ry, cw, ch) }
    /// botao direito em (rx, ry) relativo a area cliente de tamanho cw x ch (menu de contexto do proprio app)
    fn clique_direito(&mut self, _rx: i32, _ry: i32, _cw: i32, _ch: i32) -> Efeito { Efeito::Nada }
    /// roda do mouse: `sobe` = para cima
    fn roda(&mut self, _sobe: bool) -> Efeito { Efeito::Nada }
    /// chamado a cada volta do laco do desktop (trabalho em segundo plano, ex.: instalador)
    fn tick(&mut self) -> Efeito { Efeito::Nada }
    /// `true` enquanto o app precisa de tick rapido (o desktop deixa de dormir 250 ms)
    fn ativo(&self) -> bool { false }
}
