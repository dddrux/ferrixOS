//! Host do MIDlet: loop de quadros, teclado -> codigos MIDP, softkeys (Command), barra de comandos e persistencia do RMS.
//! Tudo atras do trait `Sis` (syscalls no frontend `pkg/j2me/frontend`, simulado nos testes).
use crate::grafico::{self as g, Gfx, Img};
use crate::midlet::Midlet;
use alloc::string::String;
use alloc::vec::Vec;

pub const SOFT_ESQ: i32 = -6;
pub const SOFT_DIR: i32 = -7;

/// Servicos do sistema que o host precisa.
pub trait Sis {
    fn ler(&mut self, caminho: &str) -> Option<Vec<u8>>;
    fn gravar(&mut self, caminho: &str, dados: &[u8]) -> bool;
    /// Relogio monotonico em ms.
    fn agora(&mut self) -> i64;
    fn dormir(&mut self, ms: u32);
    /// Eventos pendentes de teclado: (codigo Linux, 0 solta / 1 aperta / 2 repete).
    fn teclas(&mut self, saida: &mut Vec<(u16, u8)>);
    /// Eventos pendentes do mouse/toque em coordenadas do canvas: (0 pressiona / 1 solta / 2 arrasta, x, y). Padrao: sem ponteiro.
    fn ponteiro(&mut self, _saida: &mut Vec<(u8, i32, i32)>) {}
    /// Mostra um quadro ARGB w x h (o frontend escala e centraliza).
    fn mostrar(&mut self, px: &[u32], w: i32, h: i32);
    /// Tamanho de canvas pedido pelo frontend (janela do rdesk); `None` = nao muda.
    fn tamanho(&mut self) -> Option<(i32, i32)> { None }
    /// PCM s16 estereo 48 kHz gerado pelo Som (so chamado quando ha algo tocando). Padrao: descarta.
    fn audio(&mut self, _pcm: &[i16]) {}
    fn log(&mut self, msg: &str);
    /// Uma vez por segundo: quadros emulados (passo da VM) e quadros mostrados na tela. O frontend grava em /tmp/j2me.fps.
    fn fps(&mut self, _emu: u32, _tela: u32) {}
}

/// Codigo de tecla Linux (evdev) -> codigo MIDP. Setas = -1..-4 (UP DOWN LEFT RIGHT), fire = Enter/Espaco (-5), F1/F2 = softkeys, digitos, `*` e `#`.
pub fn tecla_midp(linux: u16) -> Option<i32> {
    Some(match linux {
        103 => -1, 108 => -2, 105 => -3, 106 => -4, 28 | 57 | 96 => -5, 59 => SOFT_ESQ, 60 => SOFT_DIR,
        2..=10 => 49 + (linux as i32 - 2), 11 => 48, // 1..9, 0
        79..=81 => 49 + (linux as i32 - 79), 75..=77 => 52 + (linux as i32 - 75), 71..=73 => 55 + (linux as i32 - 71), 82 => 48, // teclado numerico
        55 | 13 | 16 => 42, 78 | 12 | 18 => 35, // * = KP*, '=' ou Q; # = KP+, '-' ou E (notebook sem teclado numerico)
        _ => return None,
    })
}

/// Tipos de Command (MIDP): SCREEN 1, BACK 2, CANCEL 3, OK 4, HELP 5, STOP 6, EXIT 7, ITEM 8.
fn tipo_direita(t: i32) -> bool { matches!(t, 2 | 3 | 6 | 7) }
/// Escolhe (esquerda, direita) entre os comandos `(id, rotulo, tipo, prioridade)`: BACK/CANCEL/STOP/EXIT na direita, o resto por prioridade (menor = mais importante) na esquerda;
/// sem comando "de saida", o segundo da lista vai para a direita.
pub fn softkeys(c: &[(u32, String, i32, i32)]) -> (Option<usize>, Option<usize>) {
    let mut idx: Vec<usize> = (0..c.len()).collect(); idx.sort_by_key(|&i| (c[i].3, i));
    let dir = idx.iter().copied().find(|&i| tipo_direita(c[i].2));
    let mut resto = idx.into_iter().filter(|&i| Some(i) != dir);
    let esq = resto.next();
    (esq, dir.or_else(|| resto.next()))
}

/// Desenha a barra de softkeys (rotulos) na base de `img`.
pub fn barra(img: &mut Img, c: &[(u32, String, i32, i32)]) {
    let (e, d) = softkeys(c); if e.is_none() && d.is_none() { return }
    let (w, h) = (img.w, img.h); let f = g::fonte(0); let bh = f.h + 2; let mut gf = Gfx::novo(0, w, h);
    gf.cor = 0xFF000000; g::fill_rect(img, &gf, 0, h - bh, w, bh);
    gf.cor = 0xFFFFFFFF; gf.fonte = 0; let max = ((w / 2) / f.w.max(1)).max(1) as usize;
    let corta = |s: &str| -> Vec<u16> { s.encode_utf16().take(max).collect() };
    if let Some(i) = e { g::draw_texto(img, &gf, &corta(&c[i].1), 2, h - bh + 1, 20) }
    if let Some(i) = d { let t = corta(&c[i].1); g::draw_texto(img, &gf, &t, w - 2, h - bh + 1, 24) } // TOP|RIGHT
}

fn base(p: &str) -> &str { p.rsplit('/').next().unwrap_or(p) }
pub fn caminho_rms(jar: &str, indice: usize) -> String { alloc::format!("{}.{}.rms", jar, indice) }

/// Roda o MIDlet `indice` de `jar` ate ele sair (`destroyApp`/Esc/erro). Retorna o codigo de saida (0 ok).
/// Duracao alvo de um quadro (ms): ~60 quadros/s; se a VM demorar mais, nao dorme.
const QUADRO_MS: i64 = 16;
/// So descarta um quadro (um sim, um nao) abaixo de ~20 fps. Com o limite em 16 ms o FPS visivel caia pela metade a toa.
const LENTO_MS: i64 = 50;
/// Menor espera do laco (ms). Com 10 o quadro de um jogo a 50 ms virava ~58-64 ms (16+16+16+10); o sleep do host cobre <12 ms com sched_yield, entao 2 ms e preciso.
pub const MIN_ESPERA_MS: i64 = 2;
/// Jogos que desenham num tamanho fixo (o codigo ignora getWidth/getHeight): (MIDlet-Name, largura, altura).
/// Quarto campo = `girar`: o jogo desenha o quadro ja girado 90 graus horario (espera o celular deitado); o host gira de volta (90 anti-horario) e mapeia o toque.
/// Ritmo do `Thread.sleep` do jogo em % (100 = como foi escrito). LBC dorme 64 ms por quadro (15,6 fps, igual ao celular); 84% => ~20 fps (na cidade o LBC roda a ~17 fps por si so). Escala o Thread.sleep E o currentTimeMillis que o jogo ve: o jogo todo anda ~1,19x mais rapido (animacoes, timers). Use 100 para o ritmo original.
const RITMOS: &[(&str, i64)] = &[("Little Big City", 84), ("LittleBigCity", 84)];
const FIXOS: &[(&str, i32, i32, bool)] = &[("Little Big City", 240, 320, true), ("LittleBigCity", 240, 320, true), ("Diamond Rush", 320, 240, false)];
pub fn executar(s: &mut impl Sis, jar: &str, indice: usize, w: i32, h: i32) -> i32 {
    let Some(dados) = s.ler(jar) else { s.log(&alloc::format!("j2me: nao abriu {}\n", jar)); return 1 };
    let jad = s.ler(&alloc::format!("{}.jad", jar.strip_suffix(".jar").unwrap_or(jar))).and_then(|b| String::from_utf8(b).ok());
    let mut m = match Midlet::abrir(dados.clone(), jad.as_deref(), indice) { Ok(m) => m, Err(e) => { s.log(&alloc::format!("j2me: jar invalido ({:?})\n", e)); return 1 } };
    let rms = caminho_rms(jar, indice);
    if let Some(d) = s.ler(&rms) { if m.importar_rms(&d).is_err() { s.log("j2me: RMS salvo ilegivel, ignorado\n") } }
    let ritmo = RITMOS.iter().find(|r| r.0 == m.nome).map_or(100, |r| r.1); let fx = FIXOS.iter().find(|f| f.0 == m.nome); let fixo = fx.map(|f| (f.1, f.2)); let girar = fx.map_or(false, |f| f.3); let mut rot: Vec<u32> = Vec::new();
    let (w, h) = fixo.or_else(|| s.tamanho()).unwrap_or((w, h)); // janela: ja inicia no tamanho pedido pelo rdesk (jogo de tamanho fixo ignora)
    m.tamanho_tela(w, h);
    s.log(&alloc::format!("j2me: {} ({})\n", m.nome, base(jar)));
    if let Err(e) = m.iniciar() { s.log(&alloc::format!("j2me: erro em startApp: {:?}\n", e)); return 1 }
    let (mut codigo, mut ultimo_rms, mut pendente) = (0, s.agora(), false);
    let mut t = s.agora(); let mut ev: Vec<(u16, u8)> = Vec::new(); let mut pt: Vec<(u8, i32, i32)> = Vec::new(); let mut primeiro = true; let mut quadros = 0u32; let mut esc = Img { w: 0, h: 0, px: Vec::new(), mutavel: true };
    let mut pcm: Vec<i16> = Vec::new(); let mut som_ate = 0i64; let mut linhas_jogo = 0u32; let (mut atrasou, mut c_emu, mut c_tela, mut t_fps) = (false, 0u32, 0u32, s.agora());
    'laco: loop {
        quadros += 1;
        if let Some((nw, nh)) = s.tamanho().filter(|_| fixo.is_none()) {
            if quadros < 4 { match m.redimensionar(nw, nh) { Ok(()) => primeiro = true, Err(e) => s.log(&alloc::format!("j2me: erro em sizeChanged: {:?}\n", e)) } }
            else { // o jogo ja montou o mundo no tamanho antigo e nao o refaz: reinicia o MIDlet no tamanho novo (RMS preservado)
                let rms_atual = m.exportar_rms();
                if let Ok(mut n) = Midlet::abrir(dados.clone(), jad.as_deref(), indice) {
                    let _ = n.importar_rms(&rms_atual); n.tamanho_tela(nw, nh);
                    if n.iniciar().is_ok() { let _ = m.destruir(); m = n; primeiro = true; quadros = 0; pendente = false }
                }
            }
        }
        ev.clear(); s.teclas(&mut ev);
        for &(c, estado) in &ev {
            if c == 1 { if estado == 1 { break 'laco } continue } // Esc sai
            let Some(k) = tecla_midp(c) else { continue };
            let r = if (k == SOFT_ESQ || k == SOFT_DIR) && estado == 1 {
                let cmds = m.comandos(); let (e, d) = softkeys(&cmds);
                match if k == SOFT_ESQ { e } else { d } { Some(i) => m.acionar_comando(cmds[i].0), None => m.tecla_pressionada(k) }
            } else { match estado { 1 => m.tecla_pressionada(k), 2 => m.tecla_repetida(k), _ => m.tecla_solta(k) } };
            if let Err(e) = r { s.log(&alloc::format!("j2me: erro no evento de tecla: {:?}\n", e)); codigo = 1; break 'laco }
        }
        pt.clear(); s.ponteiro(&mut pt);
        for &(k, x, y) in &pt {
            let (x, y) = if girar { let (cw, ch) = m.tela_dim(); ((cw - 1 - y).clamp(0, cw - 1), x.clamp(0, ch - 1)) } else { (x, y) }; // tela girada -> pixel do canvas
            let r = match k { 0 => m.ponteiro_pressionado(x, y), 1 => m.ponteiro_solto(x, y), _ => m.ponteiro_arrastado(x, y) };
            if let Err(e) = r { s.log(&alloc::format!("j2me: erro no evento de ponteiro: {:?}\n", e)); codigo = 1; break 'laco }
        }
        let agora = s.agora(); let dt = (agora - t).clamp(1, 200); t = agora;
        // mantem ~80 ms de som na fila pelo relogio (antes: so o tempo do quadro, qualquer atraso virava estalo)
        if m.vm.ext.som.ativo() {
            let agora48 = agora * 48; if som_ate < agora48 { som_ate = agora48 }
            let n = (agora48 + 80 * 48 - som_ate).clamp(0, 9600) as usize;
            pcm.clear(); m.vm.ext.som.gerar(n, &mut pcm); som_ate += n as i64; s.audio(&pcm)
        } else { som_ate = 0 }
        m.vm.ritmo = ritmo;
        if let Err(e) = m.passo(dt, 400_000) { s.log(&alloc::format!("j2me: erro: {:?}\n", e)); codigo = 1; break }
        // System.out e excecoes que matam um fio do jogo vao para o log (antes sumiam: o jogo "travava" sem pista)
        if !m.vm.saida.is_empty() { let t = core::mem::take(&mut m.vm.saida); if linhas_jogo < 200 { linhas_jogo += 1; s.log(&alloc::format!("j2me jogo: {}\n", t.chars().take(600).collect::<String>().trim_end())) } }
        match m.quadro() {
            // como no GBA: se o quadro anterior estourou o orcamento, nao mostra este (so o passo da VM roda), nunca dois seguidos
            Ok(pintou) => if (pintou || primeiro) && (primeiro || !atrasou) {
                primeiro = false; c_tela += 1; let (px, tw, th) = m.tela(); let cmds = m.comandos();
                let (px, tw, th) = if girar { rot.clear(); rot.resize((tw * th) as usize, 0); for yy in 0..tw { for xx in 0..th { rot[(yy * th + xx) as usize] = px[(xx * tw + (tw - 1 - yy)) as usize] } } (&rot[..], th, tw) } else { (px, tw, th) };
                if cmds.is_empty() { s.mostrar(px, tw, th) } else { esc.w = tw; esc.h = th; esc.px.clear(); esc.px.extend_from_slice(px); barra(&mut esc, &cmds); s.mostrar(&esc.px, tw, th) }
            },
            Err(e) => { s.log(&alloc::format!("j2me: erro em paint: {:?}\n", e)); codigo = 1; break }
        }
        if m.vm.destruido { break }
        if m.rms_alterado() { pendente = true }
        if pendente && agora - ultimo_rms >= 2000 { if s.gravar(&rms, &m.exportar_rms()) { pendente = false } ultimo_rms = agora }
        let gasto = (s.agora() - agora).max(0); atrasou = gasto > LENTO_MS && !atrasou; c_emu += 1;
        if agora - t_fps >= 1000 { s.fps(c_emu, c_tela); c_emu = 0; c_tela = 0; t_fps = agora }
        // acorda quando o fio do jogo pedir (antes: grade fixa de 16 ms; sleep(35) virava 48 ms)
        let alvo = m.vm.espera_ms().map_or(QUADRO_MS, |e| e.clamp(MIN_ESPERA_MS, QUADRO_MS));
        if gasto < alvo { s.dormir((alvo - gasto) as u32) }
    }
    if !m.vm.ignorados.is_empty() { s.log(&alloc::format!("j2me: {} metodo(s) de API ignorado(s): {}\n", m.vm.ignorados.len(), m.vm.ignorados.iter().take(25).cloned().collect::<Vec<_>>().join(" | "))) }
    let _ = m.destruir();
    if m.rms_alterado() || pendente { if !s.gravar(&rms, &m.exportar_rms()) { s.log("j2me: nao gravou o RMS\n") } }
    codigo
}
