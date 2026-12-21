//! Ciclo de vida de um MIDlet (MIDP 2.0): carrega o .jar, le manifesto/JAD, cria a instancia e chama startApp/pauseApp/destroyApp.
use crate::manifest::{Atributos, Entrada};
use crate::vm::{fonte_rc, Obj, Valor, Vm, VmErro};
use crate::{zip::Zip, Erro};
use alloc::{string::String, vec::Vec};

pub struct Midlet { pub vm: Vm, pub obj: u32, pub classe: String, pub nome: String }

/// Lista os MIDlets do pacote (manifesto + .jad opcional) sem criar a VM.
pub fn listar(jar: &[u8], jad: Option<&str>) -> Result<(Atributos, Vec<Entrada>), Erro> {
    let z = Zip::abrir(jar)?;
    let mf = z.ler("META-INF/MANIFEST.MF")?;
    let mut at = Atributos::parse(core::str::from_utf8(&mf).map_err(|_| Erro::Utf8)?);
    if let Some(j) = jad { at.mesclar(&Atributos::parse(j)) }
    let m = at.midlets();
    Ok((at, m))
}

impl Midlet {
    /// Cria a VM, instancia o MIDlet de indice `indice` (0 = MIDlet-1) e roda o construtor. NAO chama `startApp`.
    pub fn abrir(jar: Vec<u8>, jad: Option<&str>, indice: usize) -> Result<Midlet, VmErro> {
        let jar = alloc::rc::Rc::new(jar);
        let (at, lista) = listar(&jar, jad)?;
        let e = lista.get(indice).ok_or(VmErro::Formato(Erro::Indice))?.clone();
        let mut vm = Vm::novo(fonte_rc(jar.clone())); vm.ext.jar = Some(jar);
        for (k, v) in &at.itens { vm.props.insert(k.clone(), v.clone()); }
        let classe = e.classe.replace('.', "/");
        let obj = vm.novo_obj(&classe)?;
        vm.raizes.push(obj);
        vm.chamar(&classe, "<init>", "()V", &[Valor::R(obj)])?;
        Ok(Midlet { vm, obj, classe, nome: e.nome })
    }
    pub fn iniciar(&mut self) -> Result<(), VmErro> { self.vm.pausado = false; self.chamar("startApp", "()V", &[]) }
    pub fn pausar(&mut self) -> Result<(), VmErro> { self.chamar("pauseApp", "()V", &[]) }
    /// `destroyApp(true)`.
    pub fn destruir(&mut self) -> Result<(), VmErro> { self.chamar("destroyApp", "(Z)V", &[Valor::I(1)]) }
    fn chamar(&mut self, nome: &str, desc: &str, extra: &[Valor]) -> Result<(), VmErro> {
        let mut a = alloc::vec![Valor::R(self.obj)]; a.extend_from_slice(extra);
        let cls = self.classe.clone();
        self.vm.chamar(&cls, nome, desc, &a).map(|_| ())
    }
    /// Um quadro do host: avanca o relogio virtual `ms` e roda os fios. Retorna fios vivos.
    pub fn passo(&mut self, ms: i64, passos: usize) -> Result<usize, VmErro> { self.vm.avancar(ms); self.vm.rodar_fios(passos) }

    // ---------- RMS (RecordStore): o host persiste os dados ----------
    /// Serializa as lojas RMS (para gravar em disco quando `rms_alterado()` for true).
    pub fn exportar_rms(&self) -> Vec<u8> { self.vm.ext.exportar() }
    /// Carrega lojas gravadas antes (chamar antes de `iniciar`).
    pub fn importar_rms(&mut self, d: &[u8]) -> Result<(), Erro> { self.vm.ext.importar(d) }
    /// True se algum registro mudou desde a ultima chamada (e zera a marca).
    pub fn rms_alterado(&mut self) -> bool { core::mem::replace(&mut self.vm.ext.rms_sujo, false) }

    // ---------- lcdui: o host chama estas funcoes a cada quadro / evento ----------
    /// Define o tamanho da tela (ex.: 176x208, 240x320). Chamar antes de `iniciar`.
    pub fn tamanho_tela(&mut self, w: i32, h: i32) { self.vm.definir_tela(w, h) }
    /// Muda o tamanho do canvas em execucao (janela <-> tela cheia 16:9) e avisa o jogo (`sizeChanged`).
    pub fn redimensionar(&mut self, w: i32, h: i32) -> Result<(), VmErro> {
        if self.vm.tela.w == w && self.vm.tela.h == h { return Ok(()) }
        let (ow, oh) = (self.vm.tela.w, self.vm.tela.h);
        for k in 0..self.vm.ext.telas.len() { // imagens criadas com o tamanho da tela (back buffers do jogo) passam ao tamanho novo
            let i = self.vm.ext.telas[k];
            if i < self.vm.imagens.len() && self.vm.imagens[i].w == ow && self.vm.imagens[i].h == oh {
                let v = self.vm.imagens[i].px.len(); self.vm.px_imagens = self.vm.px_imagens.saturating_sub(v) + (w * h) as usize;
                self.vm.imagens[i] = crate::grafico::Img::nova(w, h, 0xFFFFFFFF);
            }
        }
        self.vm.definir_tela(w, h); self.evento("sizeChanged", "(II)V", &[Valor::I(w), Valor::I(h)])
    }
    /// Pixels ARGB atuais da tela e suas dimensoes.
    pub fn tela(&self) -> (&[u32], i32, i32) { (&self.vm.tela.px, self.vm.tela.w, self.vm.tela.h) }
    pub fn tela_dim(&self) -> (i32, i32) { (self.vm.tela.w, self.vm.tela.h) }
    fn atual_canvas(&self) -> Option<(u32, String)> {
        let d = self.vm.atual; if d == 0 { return None }
        let c = self.vm.cls_de(d);
        if self.vm.sub(c, "javax/microedition/lcdui/Canvas") { Some((d, self.vm.classes[c].nome.clone())) } else { None }
    }
    /// Se o Canvas atual pediu repaint (ou acabou de ser exibido), chama `paint(Graphics)`. Retorna true se pintou.
    pub fn quadro(&mut self) -> Result<bool, VmErro> {
        if !self.vm.sujo { return Ok(false) }
        let Some((d, cls)) = self.atual_canvas() else { return Ok(false) };
        self.vm.sujo = false; // antes do paint: um repaint() dentro do paint pede o proximo quadro
        let g = crate::lcdui::graphics_da_tela(&mut self.vm);
        self.vm.chamar(&cls, "paint", "(Ljavax/microedition/lcdui/Graphics;)V", &[Valor::R(d), Valor::R(g)])?;
        Ok(true)
    }
    fn evento(&mut self, nome: &str, desc: &str, args: &[Valor]) -> Result<(), VmErro> {
        let Some((d, cls)) = self.atual_canvas() else { return Ok(()) };
        let mut a = alloc::vec![Valor::R(d)]; a.extend_from_slice(args);
        self.vm.chamar(&cls, nome, desc, &a).map(|_| ())
    }
    pub fn tecla_pressionada(&mut self, codigo: i32) -> Result<(), VmErro> { crate::jogo::tecla(&mut self.vm, codigo, true); if crate::jogo::suprime(&self.vm) { return Ok(()) } self.evento("keyPressed", "(I)V", &[Valor::I(codigo)]) }
    pub fn tecla_solta(&mut self, codigo: i32) -> Result<(), VmErro> { crate::jogo::tecla(&mut self.vm, codigo, false); if crate::jogo::suprime(&self.vm) { return Ok(()) } self.evento("keyReleased", "(I)V", &[Valor::I(codigo)]) }
    pub fn tecla_repetida(&mut self, codigo: i32) -> Result<(), VmErro> { if crate::jogo::suprime(&self.vm) { return Ok(()) } self.evento("keyRepeated", "(I)V", &[Valor::I(codigo)]) }
    pub fn ponteiro_pressionado(&mut self, x: i32, y: i32) -> Result<(), VmErro> { self.evento("pointerPressed", "(II)V", &[Valor::I(x), Valor::I(y)]) }
    pub fn ponteiro_solto(&mut self, x: i32, y: i32) -> Result<(), VmErro> { self.evento("pointerReleased", "(II)V", &[Valor::I(x), Valor::I(y)]) }
    pub fn ponteiro_arrastado(&mut self, x: i32, y: i32) -> Result<(), VmErro> { self.evento("pointerDragged", "(II)V", &[Valor::I(x), Valor::I(y)]) }
    /// Comandos (softkeys) do Displayable atual: (objeto, rotulo, tipo, prioridade).
    pub fn comandos(&self) -> Vec<(u32, String, i32, i32)> {
        let mut r = Vec::new();
        for &(d, c) in &self.vm.comandos {
            if d != self.vm.atual { continue }
            if let Ok(Obj::Inst { f, .. }) = self.vm.obj(c) {
                let rot = match f[0] { Valor::R(s) if s != 0 => match self.vm.obj(s) { Ok(Obj::Str(t)) => String::from_utf16_lossy(t), _ => String::new() }, _ => String::new() };
                r.push((c, rot, f[1].i(), f[2].i()));
            }
        }
        r
    }
    /// Dispara `CommandListener.commandAction(cmd, displayable)` do Displayable atual.
    pub fn acionar_comando(&mut self, cmd: u32) -> Result<(), VmErro> {
        let d = self.vm.atual; if d == 0 { return Ok(()) }
        let l = match self.vm.obj(d) { Ok(Obj::Inst { f, .. }) => f[0].r(), _ => 0 };
        if l == 0 { return Ok(()) }
        let c = self.vm.cls_de(l); let nome = self.vm.classes[c].nome.clone();
        self.vm.chamar(&nome, "commandAction", "(Ljavax/microedition/lcdui/Command;Ljavax/microedition/lcdui/Displayable;)V", &[Valor::R(l), Valor::R(cmd), Valor::R(d)]).map(|_| ())
    }
}
