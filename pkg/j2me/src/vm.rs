//! Maquina virtual: carregador de classes, heap com mark-sweep e interpretador de bytecode (CLDC 1.1, sem invokedynamic).
use crate::class::{mutf8, Class, Const, Excecao};
use crate::{nativos, Erro};
use alloc::{boxed::Box, collections::BTreeMap, format, rc::Rc, string::String, vec, vec::Vec};

pub type Fonte = Box<dyn Fn(&str) -> Option<Vec<u8>>>;
static RT_JAR: &[u8] = include_bytes!("rt.jar");
pub type Nat = fn(&mut Vm, &[Valor]) -> Result<Option<Valor>, Th>;

/// Fonte de classes a partir de um .jar em memoria.
pub fn fonte_rc(dados: alloc::rc::Rc<Vec<u8>>) -> Fonte {
    Box::new(move |n: &str| { let z = crate::zip::Zip::abrir(&dados).ok()?; z.ler(&format!("{}.class", n)).ok() })
}
pub fn fonte_jar(dados: Vec<u8>) -> Fonte {
    Box::new(move |n: &str| { let z = crate::zip::Zip::abrir(&dados).ok()?; z.ler(&format!("{}.class", n)).ok() })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Valor { I(i32), L(i64), F(f32), D(f64), R(u32) }
impl Valor {
    pub fn i(self) -> i32 { match self { Valor::I(x) => x, Valor::R(r) => r as i32, Valor::L(x) => x as i32, _ => 0 } }
    pub fn l(self) -> i64 { match self { Valor::L(x) => x, Valor::I(x) => x as i64, _ => 0 } }
    pub fn f(self) -> f32 { match self { Valor::F(x) => x, Valor::D(x) => x as f32, _ => 0.0 } }
    pub fn d(self) -> f64 { match self { Valor::D(x) => x, Valor::F(x) => x as f64, _ => 0.0 } }
    pub fn r(self) -> u32 { match self { Valor::R(x) => x, _ => 0 } }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Th { Throw(&'static str), Fatal(&'static str) }

#[derive(Debug, PartialEq)]
pub enum VmErro { Formato(Erro), NaoAchada(String), SemMetodo, Fatal(&'static str), Excecao(String) }
impl From<Erro> for VmErro { fn from(e: Erro) -> VmErro { VmErro::Formato(e) } }

pub enum Obj { Inst { cls: usize, f: Vec<Valor> }, Bs(Vec<i8>), Cs(Vec<u16>), Ss(Vec<i16>), Is(Vec<i32>), Ls(Vec<i64>), Fs(Vec<f32>), Ds(Vec<f64>), Rs(Vec<u32>), Str(Vec<u16>), Sb(Vec<u16>),
    /// Colecao nativa (Vector/Stack/Hashtable/Enumeration/Random): `v` = elementos/valores, `k` = chaves (Hashtable), `p` = posicao (Enumeration).
    Col { cls: usize, v: Vec<Valor>, k: Vec<Valor>, p: usize } }
impl Obj {
    fn tamanho(&self) -> usize {
        16 + match self {
            Obj::Inst { f, .. } => f.len() * 16, Obj::Bs(v) => v.len(), Obj::Cs(v) | Obj::Str(v) | Obj::Sb(v) => v.len() * 2, Obj::Ss(v) => v.len() * 2,
            Obj::Is(v) => v.len() * 4, Obj::Fs(v) => v.len() * 4, Obj::Ls(v) => v.len() * 8, Obj::Ds(v) => v.len() * 8, Obj::Rs(v) => v.len() * 4, Obj::Col { v, k, .. } => (v.len() + k.len()) * 16,
        }
    }
}

#[derive(Clone)]
pub enum Oc { Nulo, Int(i32), Float(f32), Long(i64), Double(f64), Str(Rc<str>), Classe(Rc<str>), Ref { cls: Rc<str>, nome: Rc<str>, desc: Rc<str> } }

pub struct Metodo { pub nome: String, pub desc: String, pub acesso: u16, pub params: Vec<u8>, pub max_locais: usize, pub max_pilha: usize, pub cod: Rc<Vec<u8>>, pub exc: Vec<Excecao> }
impl Metodo { fn tem_codigo(&self) -> bool { !self.cod.is_empty() } }

pub struct Cls { pub nome: String, pub super_: Option<usize>, pub interfaces: Vec<usize>, pub pool: Rc<Vec<Oc>>, pub metodos: Vec<Metodo>, pub campos: Vec<(String, usize)>, /* descritor de cada item de `campos` (mesmo indice): campos podem repetir o nome com tipos diferentes */ pub dcampos: Vec<String>, pub padrao: Vec<Valor>, pub estaticos: Vec<(String, String, Valor)>, pub init: u8 }

pub struct Frame { cls: usize, met: usize, cod: Rc<Vec<u8>>, pc: usize, loc: Vec<Valor>, pil: Vec<Valor> }
/// Fio de execucao cooperativo (java.lang.Thread): pilha propria, acorda quando `vm.tempo >= acorda`.
pub struct Fio { cur: Option<Frame>, pilha: Vec<Frame>, acorda: i64, pub obj: u32, pub fim: bool }
enum Est { Passos, Cedeu(i64), Fim }
enum Fluxo { Normal, Chamar(Frame), Retornar(Option<Valor>), Lancar(u32) }
#[derive(Clone, Copy)]
enum Alvo { Bytecode(usize, usize), Nativo(Nat) }

#[cfg(test)]
pub(crate) static SEM_ATALHO: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
const BUILTIN: &[(&str, &str)] = &[
    ("java/lang/Object", ""), ("java/lang/String", "java/lang/Object"), ("java/lang/StringBuffer", "java/lang/Object"), ("java/lang/Integer", "java/lang/Object"),
    ("java/lang/Math", "java/lang/Object"), ("java/lang/System", "java/lang/Object"), ("java/lang/Runtime", "java/lang/Object"), ("java/io/PrintStream", "java/lang/Object"), ("java/lang/Runnable", "java/lang/Object"),
    ("java/lang/Throwable", "java/lang/Object"), ("java/lang/Exception", "java/lang/Throwable"), ("java/lang/Error", "java/lang/Throwable"),
    ("java/lang/RuntimeException", "java/lang/Exception"), ("java/lang/InterruptedException", "java/lang/Exception"), ("java/io/IOException", "java/lang/Exception"),
    ("java/lang/OutOfMemoryError", "java/lang/Error"), ("java/lang/ArithmeticException", "java/lang/RuntimeException"),
    ("java/lang/NullPointerException", "java/lang/RuntimeException"), ("java/lang/ClassCastException", "java/lang/RuntimeException"),
    ("java/lang/IllegalArgumentException", "java/lang/RuntimeException"), ("java/lang/IllegalStateException", "java/lang/RuntimeException"),
    ("java/lang/NumberFormatException", "java/lang/IllegalArgumentException"), ("java/lang/NegativeArraySizeException", "java/lang/RuntimeException"),
    ("java/lang/ArrayStoreException", "java/lang/RuntimeException"), ("java/lang/IndexOutOfBoundsException", "java/lang/RuntimeException"),
    ("java/lang/ArrayIndexOutOfBoundsException", "java/lang/IndexOutOfBoundsException"), ("java/lang/StringIndexOutOfBoundsException", "java/lang/IndexOutOfBoundsException"),
    ("java/util/NoSuchElementException", "java/lang/RuntimeException"), ("java/util/EmptyStackException", "java/lang/RuntimeException"),
    ("java/util/Enumeration", "java/lang/Object"), ("java/util/Vector", "java/lang/Object"), ("java/util/Stack", "java/util/Vector"),
    ("java/util/Hashtable", "java/lang/Object"), ("java/util/Random", "java/lang/Object"),
    ("java/lang/Thread", "java/lang/Object"), ("javax/microedition/midlet/MIDlet", "java/lang/Object"),
    ("javax/microedition/midlet/MIDletStateChangeException", "java/lang/Exception"),
    ("javax/microedition/lcdui/Display", "java/lang/Object"), ("javax/microedition/lcdui/Displayable", "java/lang/Object"), ("javax/microedition/lcdui/Canvas", "javax/microedition/lcdui/Displayable"),
    ("javax/microedition/lcdui/Command", "java/lang/Object"), ("javax/microedition/lcdui/CommandListener", "java/lang/Object"), ("javax/microedition/lcdui/Graphics", "java/lang/Object"),
    ("javax/microedition/lcdui/Font", "java/lang/Object"), ("javax/microedition/lcdui/Image", "java/lang/Object"),
    ("javax/microedition/lcdui/game/Layer", "java/lang/Object"), ("javax/microedition/lcdui/game/Sprite", "javax/microedition/lcdui/game/Layer"), ("javax/microedition/lcdui/game/TiledLayer", "javax/microedition/lcdui/game/Layer"),
    ("javax/microedition/lcdui/game/LayerManager", "java/lang/Object"), ("javax/microedition/lcdui/game/GameCanvas", "javax/microedition/lcdui/Canvas"),
    ("java/io/EOFException", "java/io/IOException"), ("java/io/UTFDataFormatException", "java/io/IOException"), ("java/io/OutputStream", "java/lang/Object"),
    ("java/lang/Class", "java/lang/Object"), ("java/io/InputStream", "java/lang/Object"), ("java/io/InputStreamReader", "java/lang/Object"),
    ("java/io/ByteArrayInputStream", "java/io/InputStream"), ("java/io/DataInputStream", "java/io/InputStream"),
    ("java/io/ByteArrayOutputStream", "java/io/OutputStream"), ("java/io/DataOutputStream", "java/io/OutputStream"), ("javax/microedition/rms/RecordStore", "java/lang/Object"),
    ("javax/microedition/rms/RecordStoreException", "java/lang/Exception"), ("javax/microedition/rms/RecordStoreNotFoundException", "javax/microedition/rms/RecordStoreException"),
    ("javax/microedition/rms/RecordStoreNotOpenException", "javax/microedition/rms/RecordStoreException"), ("javax/microedition/rms/InvalidRecordIDException", "javax/microedition/rms/RecordStoreException"),
    ("javax/microedition/rms/RecordStoreFullException", "javax/microedition/rms/RecordStoreException"),
    ("java/lang/Float", "java/lang/Object"), ("java/lang/Double", "java/lang/Object"),
    ("javax/microedition/media/Manager", "java/lang/Object"), ("javax/microedition/media/Control", "java/lang/Object"), ("javax/microedition/media/Player", "java/lang/Object"),
    ("javax/microedition/media/PlayerListener", "java/lang/Object"), ("javax/microedition/media/MediaException", "java/lang/Exception"),
    ("javax/microedition/media/control/VolumeControl", "javax/microedition/media/Control"),
    ("com/nokia/mid/ui/DeviceControl", "java/lang/Object"), ("com/nokia/mid/ui/DirectUtils", "java/lang/Object"), ("com/nokia/mid/ui/DirectGraphics", "java/lang/Object"),
    ("com/nokia/mid/ui/FullCanvas", "javax/microedition/lcdui/Canvas"),
];

pub fn nparams(desc: &str) -> usize {
    let b = desc.as_bytes(); let mut n = 0; let mut i = 1;
    while i < b.len() && b[i] != b')' {
        match b[i] {
            b'L' => { while b[i] != b';' { i += 1 } }
            b'[' => { while b[i] == b'[' { i += 1 } if b[i] == b'L' { while b[i] != b';' { i += 1 } } }
            _ => {}
        }
        n += 1; i += 1;
    }
    n
}
pub fn params(desc: &str) -> Vec<u8> {
    let b = desc.as_bytes(); let mut v = Vec::new(); let mut i = 1;
    while i < b.len() && b[i] != b')' {
        match b[i] {
            b'L' => { while b[i] != b';' { i += 1 } v.push(b'L') }
            b'[' => { while b[i] == b'[' { i += 1 } if b[i] == b'L' { while b[i] != b';' { i += 1 } } v.push(b'L') }
            c => v.push(c),
        }
        i += 1;
    }
    v
}
fn padrao_de(desc: &str) -> Valor { match desc.as_bytes().first() { Some(b'J') => Valor::L(0), Some(b'F') => Valor::F(0.0), Some(b'D') => Valor::D(0.0), Some(b'L') | Some(b'[') => Valor::R(0), _ => Valor::I(0) } }
fn raiz(v: &Valor, p: &mut Vec<u32>) { if let Valor::R(r) = *v { if r != 0 { p.push(r) } } }

pub struct Vm {
    fonte: Fonte, pub classes: Vec<Cls>, mapa: BTreeMap<String, usize>, objs: Vec<Option<Obj>>, marcas: Vec<bool>, livres: Vec<u32>,
    pub bytes: usize, pub limite: usize, internadas: BTreeMap<String, u32>, cache_inv: crate::tab::Tab<(usize, usize, usize), (Alvo, usize)>, cache_cls: crate::tab::Tab<usize, usize>, vpool: Vec<Vec<Valor>>, cache_str: crate::tab::Tab<usize, u32>, cache_sub: crate::tab::Tab<(usize, usize), bool>, cache_slot: crate::tab::Tab<(usize, usize, usize), usize>, cache_est: crate::tab::Tab<(usize, usize), (usize, usize)>, frames: Vec<Frame>, falha: Option<VmErro>,
    pub tracar: bool, pub contagem: BTreeMap<String, u32>, pub saida: String, pub tempo: i64, fios: Vec<Option<Fio>>, ceder: Option<i64>, pub em_fio: bool, raiz_fio: u32, pub leituras: u32, pub ritmo: i64,
    /// Propriedades do MIDlet (manifesto + JAD) lidas por `getAppProperty`; `raizes` = objetos que o host mantem vivos; flags de `notifyDestroyed/notifyPaused`.
    /// lcdui: tela do host (ARGB), imagens e estados de Graphics, Displayable atual e comandos registrados.
    pub tela: crate::grafico::Img, pub imagens: Vec<crate::grafico::Img>, pub gfx: Vec<crate::grafico::Gfx>, pub atual: u32, pub display: u32, pub gfx_tela: u32, pub sujo: bool, pub ks: (i32, i32), pub comandos: Vec<(u32, u32)>, pub px_imagens: usize,
    pub props: BTreeMap<String, String>, pub raizes: Vec<u32>, pub destruido: bool, pub pausado: bool, pub c_obj: usize, pub c_str: usize, pub c_sb: usize, out_obj: u32, pub ext: crate::recursos::Ext,
    /// Diagnóstico: pilha ("classe.método@pc", do topo para a base) da última exceção que escapou do MIDlet.
    pub rastro: Vec<String>,
    /// Diagnóstico: último método que o MIDlet chamou e a VM não tem ("classe.nome(desc) em chamador@pc").
    pub ausente: String,
    pub ignorados: Vec<String>, // metodos de API ausentes que foram ignorados (diagnostico)
    /// Diagnóstico: as primeiras exceções que o próprio MIDlet capturou ("Classe em metodo@pc"); jogos costumam engolir erros.
    pub capturadas: Vec<String>,
}

impl Vm {
    pub fn novo(fonte: Fonte) -> Vm {
        let mut vm = Vm { fonte, classes: Vec::new(), mapa: BTreeMap::new(), objs: Vec::new(), marcas: Vec::new(), livres: Vec::new(), bytes: 0, limite: 8 * 1024 * 1024,
            internadas: BTreeMap::new(), cache_inv: crate::tab::Tab::new(), cache_cls: crate::tab::Tab::new(), vpool: Vec::new(), cache_str: crate::tab::Tab::new(), cache_sub: crate::tab::Tab::new(), cache_slot: crate::tab::Tab::new(), cache_est: crate::tab::Tab::new(), frames: Vec::new(), falha: None, rastro: Vec::new(), ausente: String::new(), ignorados: Vec::new(), capturadas: Vec::new(), tracar: false, contagem: BTreeMap::new(), saida: String::new(), tempo: 0, fios: Vec::new(), ceder: None, em_fio: false, leituras: 0, ritmo: 100, raiz_fio: 0, props: BTreeMap::new(), tela: crate::grafico::Img::nova(240, 320, 0xFF000000), imagens: Vec::new(), gfx: Vec::new(), atual: 0, display: 0, gfx_tela: 0, sujo: false, ks: (0, 0), comandos: Vec::new(), px_imagens: 0, raizes: Vec::new(), destruido: false, pausado: false, c_obj: 0, c_str: 0, c_sb: 0, out_obj: 0, ext: Default::default() };
        for &(n, s) in BUILTIN {
            let super_ = if s.is_empty() { None } else { Some(vm.mapa[s]) };
            let mut padrao = match super_ { Some(i) => vm.classes[i].padrao.clone(), None => Vec::new() };
            if n == "java/lang/Throwable" { padrao.push(Valor::R(0)) } // mensagem
            if n == "java/lang/Integer" { padrao.push(Valor::I(0)) } // valor
            if n == "java/lang/Float" { padrao.push(Valor::F(0.0)) } if n == "java/lang/Double" { padrao.push(Valor::D(0.0)) }
            if n == "java/lang/Thread" { padrao.push(Valor::R(0)) } // alvo (Runnable)
            match n { "javax/microedition/lcdui/Displayable" => padrao.push(Valor::R(0)), // listener
                "javax/microedition/lcdui/Command" => padrao.extend([Valor::R(0), Valor::I(0), Valor::I(0)]), // rotulo, tipo, prioridade
                "java/io/InputStream" | "java/io/InputStreamReader" | "java/io/OutputStream" | "javax/microedition/rms/RecordStore" => padrao.push(Valor::I(0)), // indice do fluxo / da loja aberta
                "javax/microedition/lcdui/Graphics" => padrao.push(Valor::I(0)), // indice em vm.gfx
                "javax/microedition/media/Player" => { padrao.push(Valor::I(100)); padrao.push(Valor::I(-1)) } // estado (UNREALIZED), id no Som
                "javax/microedition/media/control/VolumeControl" => { padrao.push(Valor::I(100)); padrao.push(Valor::I(-1)) } // nivel, id do Player
                "com/nokia/mid/ui/DirectGraphics" => padrao.push(Valor::R(0)), // Graphics envolvido
                "javax/microedition/lcdui/Font" => padrao.push(Valor::I(1)), // 0 pequena, 1 media, 2 grande
                "javax/microedition/lcdui/Image" => padrao.extend([Valor::I(0), Valor::R(0)]), // indice em vm.imagens, Graphics em cache
                "javax/microedition/lcdui/game/Layer" => padrao.extend([Valor::I(0), Valor::I(0), Valor::I(0), Valor::I(0), Valor::I(1)]), // x, y, w, h, visivel
                "javax/microedition/lcdui/game/Sprite" => padrao.extend([Valor::R(0), Valor::I(0), Valor::I(0), Valor::I(0), Valor::R(0), Valor::I(0), Valor::I(0), Valor::I(0), Valor::I(0), Valor::I(0), Valor::I(0), Valor::I(0), Valor::I(0)]),
                "javax/microedition/lcdui/game/TiledLayer" => padrao.extend([Valor::R(0), Valor::I(0), Valor::I(0), Valor::I(0), Valor::I(0), Valor::R(0), Valor::R(0), Valor::I(0), Valor::I(0)]),
                "javax/microedition/lcdui/game/LayerManager" => padrao.extend([Valor::I(0), Valor::I(0), Valor::I(i32::MAX), Valor::I(i32::MAX), Valor::R(0)]),
                "javax/microedition/lcdui/game/GameCanvas" => padrao.extend([Valor::I(0), Valor::R(0)]), // suprime teclas, Image do buffer
                _ => {} }
            let i = vm.classes.len(); vm.mapa.insert(String::from(n), i);
            vm.classes.push(Cls { nome: String::from(n), super_, interfaces: Vec::new(), pool: Rc::new(Vec::new()), metodos: Vec::new(), campos: Vec::new(), dcampos: Vec::new(), padrao, estaticos: Vec::new(), init: 2 });
        }
        vm.c_obj = vm.mapa["java/lang/Object"]; vm.c_str = vm.mapa["java/lang/String"]; vm.c_sb = vm.mapa["java/lang/StringBuffer"];
        let ps = vm.mapa["java/io/PrintStream"]; vm.out_obj = vm.alloc(Obj::Inst { cls: ps, f: Vec::new() });
        vm
    }

    pub fn slot_pub(&self, c: usize, nome: &str, desc: &str) -> Option<usize> { self.slot(c, nome, desc) }
    pub fn raiz_fio_obj(&mut self) -> u32 { if self.raiz_fio != 0 { return self.raiz_fio } let c = self.mapa["java/lang/Thread"]; let f = self.classes[c].padrao.clone(); let r = self.alloc(Obj::Inst { cls: c, f }); self.raizes.push(r); r }
    // ---------- heap ----------
    pub fn alloc(&mut self, o: Obj) -> u32 {
        self.bytes += o.tamanho();
        if let Some(i) = self.livres.pop() { self.objs[i as usize] = Some(o); i + 1 } else { self.objs.push(Some(o)); self.marcas.push(false); self.objs.len() as u32 }
    }
    pub fn obj(&self, r: u32) -> Result<&Obj, Th> { if r == 0 { return Err(Th::Throw("java/lang/NullPointerException")) } self.objs.get((r - 1) as usize).and_then(|o| o.as_ref()).ok_or(Th::Fatal("referencia invalida")) }
    pub fn obj_mut(&mut self, r: u32) -> Result<&mut Obj, Th> { if r == 0 { return Err(Th::Throw("java/lang/NullPointerException")) } self.objs.get_mut((r - 1) as usize).and_then(|o| o.as_mut()).ok_or(Th::Fatal("referencia invalida")) }
    pub fn nova_str(&mut self, s: &str) -> u32 { self.alloc(Obj::Str(s.encode_utf16().collect())) }
    /// Indice de uma classe ja carregada (as embutidas sempre estao).
    pub fn classe(&self, nome: &str) -> Option<usize> { self.mapa.get(nome).copied() }
    /// Cria uma instancia (roda o <clinit> da classe, mas NAO o construtor).
    pub fn novo_obj(&mut self, nome: &str) -> Result<u32, VmErro> {
        let c = self.carregar(nome)?;
        while let Some(f) = self.init_passo(c) { self.executar(f)?; }
        let f = self.classes[c].padrao.clone(); Ok(self.alloc(Obj::Inst { cls: c, f }))
    }
    pub fn definir_tela(&mut self, w: i32, h: i32) { self.tela = crate::grafico::Img::nova(w, h, 0xFF000000); self.sujo = true }
    pub fn nova_exc(&mut self, nome: &str) -> u32 {
        let cls = self.mapa.get(nome).copied().unwrap_or(self.c_obj); let f = self.classes[cls].padrao.clone(); self.alloc(Obj::Inst { cls, f })
    }
    fn interna(&mut self, s: &str) -> u32 { if let Some(&r) = self.internadas.get(s) { return r } let r = self.nova_str(s); self.internadas.insert(String::from(s), r); r }
    pub fn cls_de(&self, r: u32) -> usize {
        match self.objs.get((r as usize).wrapping_sub(1)) { Some(Some(Obj::Inst { cls, .. })) | Some(Some(Obj::Col { cls, .. })) => *cls, Some(Some(Obj::Str(_))) => self.c_str, Some(Some(Obj::Sb(_))) => self.c_sb, _ => self.c_obj }
    }
    fn reservar(&mut self, cur: &Frame, est: usize) -> Result<(), Th> {
        if self.bytes + est > self.limite { self.gc(cur); if self.bytes + est > self.limite { return Err(Th::Throw("java/lang/OutOfMemoryError")) } }
        Ok(())
    }
    fn gc(&mut self, cur: &Frame) {
        for m in self.marcas.iter_mut() { *m = false }
        let mut p: Vec<u32> = Vec::new();
        for f in self.frames.iter().chain(core::iter::once(cur)) { for v in f.loc.iter().chain(f.pil.iter()) { raiz(v, &mut p) } }
        for c in &self.classes { for (_, _, v) in &c.estaticos { raiz(v, &mut p) } }
        for &r in self.internadas.values() { p.push(r) }
        p.push(self.out_obj); p.push(self.raiz_fio); p.push(self.atual); p.push(self.display); p.push(self.gfx_tela); for &(d, c) in &self.comandos { p.push(d); p.push(c) } p.extend(self.raizes.iter().copied());
        for f in self.fios.iter().flatten() {
            p.push(f.obj);
            for fr in f.cur.iter().chain(f.pilha.iter()) { for v in fr.loc.iter().chain(fr.pil.iter()) { raiz(v, &mut p) } }
        }
        p.retain(|&r| r != 0);
        while let Some(r) = p.pop() {
            let i = (r - 1) as usize; if self.marcas[i] { continue } self.marcas[i] = true;
            match &self.objs[i] { Some(Obj::Inst { f, .. }) => { for v in f { raiz(v, &mut p) } } Some(Obj::Rs(v)) => { for &x in v { if x != 0 { p.push(x) } } } Some(Obj::Col { v, k, .. }) => { for x in v.iter().chain(k.iter()) { raiz(x, &mut p) } } _ => {} }
        }
        let mut total = 0;
        for i in 0..self.objs.len() {
            if self.objs[i].is_some() && !self.marcas[i] { self.objs[i] = None; self.livres.push(i as u32) }
            if let Some(o) = &self.objs[i] { total += o.tamanho() }
        }
        self.bytes = total;
    }

    // ---------- arrays ----------
    pub fn aload(&self, r: u32, i: i32) -> Result<Valor, Th> {
        let k = i as usize;
        let v = match self.obj(r)? {
            Obj::Is(a) => a.get(k).map(|x| Valor::I(*x)), Obj::Bs(a) => a.get(k).map(|x| Valor::I(*x as i32)), Obj::Cs(a) => a.get(k).map(|x| Valor::I(*x as i32)),
            Obj::Ss(a) => a.get(k).map(|x| Valor::I(*x as i32)), Obj::Ls(a) => a.get(k).map(|x| Valor::L(*x)), Obj::Fs(a) => a.get(k).map(|x| Valor::F(*x)),
            Obj::Ds(a) => a.get(k).map(|x| Valor::D(*x)), Obj::Rs(a) => a.get(k).map(|x| Valor::R(*x)), _ => return Err(Th::Fatal("nao e array")),
        };
        v.ok_or(Th::Throw("java/lang/ArrayIndexOutOfBoundsException"))
    }
    pub fn astore(&mut self, r: u32, i: i32, v: Valor) -> Result<(), Th> {
        let k = i as usize;
        let ok = match self.obj_mut(r)? {
            Obj::Is(a) => a.get_mut(k).map(|s| *s = v.i()), Obj::Bs(a) => a.get_mut(k).map(|s| *s = v.i() as i8), Obj::Cs(a) => a.get_mut(k).map(|s| *s = v.i() as u16),
            Obj::Ss(a) => a.get_mut(k).map(|s| *s = v.i() as i16), Obj::Ls(a) => a.get_mut(k).map(|s| *s = v.l()), Obj::Fs(a) => a.get_mut(k).map(|s| *s = v.f()),
            Obj::Ds(a) => a.get_mut(k).map(|s| *s = v.d()), Obj::Rs(a) => a.get_mut(k).map(|s| *s = v.r()), _ => return Err(Th::Fatal("nao e array")),
        };
        ok.ok_or(Th::Throw("java/lang/ArrayIndexOutOfBoundsException"))
    }
    pub fn alen(&self, r: u32) -> Result<usize, Th> {
        Ok(match self.obj(r)? { Obj::Is(a) => a.len(), Obj::Bs(a) => a.len(), Obj::Cs(a) => a.len(), Obj::Ss(a) => a.len(), Obj::Ls(a) => a.len(), Obj::Fs(a) => a.len(), Obj::Ds(a) => a.len(), Obj::Rs(a) => a.len(), _ => return Err(Th::Fatal("nao e array")) })
    }
    fn novo_array(&mut self, elem: u8, n: i32) -> Result<u32, Th> {
        if n < 0 { return Err(Th::Throw("java/lang/NegativeArraySizeException")) } let n = n as usize;
        Ok(self.alloc(match elem { b'Z' | b'B' => Obj::Bs(vec![0; n]), b'C' => Obj::Cs(vec![0; n]), b'S' => Obj::Ss(vec![0; n]), b'I' => Obj::Is(vec![0; n]), b'J' => Obj::Ls(vec![0; n]), b'F' => Obj::Fs(vec![0.0; n]), b'D' => Obj::Ds(vec![0.0; n]), _ => Obj::Rs(vec![0; n]) }))
    }
    fn matriz(&mut self, desc: &[u8], dims: &[i32]) -> Result<u32, Th> {
        if dims.len() == 1 { return self.novo_array(desc[1], dims[0]) }
        let n = self.novo_array(b'L', dims[0])?;
        for k in 0..dims[0] { let sub = self.matriz(&desc[1..], &dims[1..])?; self.astore(n, k, Valor::R(sub))?; }
        Ok(n)
    }

    // ---------- classes ----------
    pub fn carregar(&mut self, nome: &str) -> Result<usize, VmErro> {
        if let Some(&i) = self.mapa.get(nome) { return Ok(i) }
        let bytes = match (self.fonte)(nome).or_else(|| crate::zip::Zip::abrir(RT_JAR).ok().and_then(|z| z.ler(&format!("{}.class", nome)).ok())) {
            Some(b) => b,
            None => return self.stub(nome),
        };
        let c = Class::parse(&bytes)?;
        let nome_s = mutf8(c.nome())?;
        let super_ = match c.nome_super() { Some(s) => Some(self.carregar(&mutf8(s)?)?), None => None };
        let mut interfaces = Vec::new();
        for &i in &c.interfaces { let n = mutf8(c.nome_classe(i).ok_or(Erro::Indice)?)?; interfaces.push(self.carregar(&n)?); }
        let mut pool = Vec::with_capacity(c.pool.len());
        for k in 0..c.pool.len() {
            pool.push(match c.pool[k] {
                Const::Int(v) => Oc::Int(v), Const::Float(v) => Oc::Float(v), Const::Long(v) => Oc::Long(v), Const::Double(v) => Oc::Double(v),
                Const::Str(i) => Oc::Str(Rc::from(mutf8(c.utf8(i).ok_or(Erro::Indice)?)?)),
                Const::Classe(i) => Oc::Classe(Rc::from(mutf8(c.utf8(i).ok_or(Erro::Indice)?)?)),
                Const::Campo(a, b) | Const::Metodo(a, b) | Const::IMetodo(a, b) => {
                    let cls: Rc<str> = Rc::from(mutf8(c.nome_classe(a).ok_or(Erro::Indice)?)?);
                    let (n, d) = match c.pool.get(b as usize) { Some(Const::NomeTipo(n, d)) => (*n, *d), _ => return Err(Erro::Indice.into()) };
                    Oc::Ref { cls, nome: Rc::from(mutf8(c.utf8(n).ok_or(Erro::Indice)?)?), desc: Rc::from(mutf8(c.utf8(d).ok_or(Erro::Indice)?)?) }
                }
                _ => Oc::Nulo,
            });
        }
        let mut metodos = Vec::new();
        for m in &c.metodos {
            let desc = mutf8(c.utf8(m.desc).ok_or(Erro::Indice)?)?;
            let (cod, ml, mp, exc) = match c.codigo(m)? { Some(k) => (k.codigo.to_vec(), k.max_locais as usize, k.max_pilha as usize, k.excecoes), None => (Vec::new(), 0, 0, Vec::new()) };
            metodos.push(Metodo { nome: mutf8(c.utf8(m.nome).ok_or(Erro::Indice)?)?, params: params(&desc), desc, acesso: m.acesso, max_locais: ml, max_pilha: mp, cod: Rc::new(cod), exc });
        }
        let mut padrao = match super_ { Some(s) => self.classes[s].padrao.clone(), None => Vec::new() };
        let (mut campos, mut dcampos, mut estaticos) = (Vec::new(), Vec::new(), Vec::new());
        for f in &c.campos {
            let (n, d) = (mutf8(c.utf8(f.nome).ok_or(Erro::Indice)?)?, mutf8(c.utf8(f.desc).ok_or(Erro::Indice)?)?);
            if f.acesso & 8 != 0 { estaticos.push((n, d.clone(), padrao_de(&d))) } else { campos.push((n, padrao.len())); dcampos.push(d.clone()); padrao.push(padrao_de(&d)) }
        }
        let i = self.classes.len(); self.mapa.insert(nome_s.clone(), i);
        self.classes.push(Cls { nome: nome_s, super_, interfaces, pool: Rc::new(pool), metodos, campos, dcampos, padrao, estaticos, init: 0 });
        Ok(i)
    }
    /// Classe de API da plataforma que nao existe nem no jar nem no rt.jar: cria uma classe vazia (metodos ausentes viram no-op/valor padrao em `invocar`).
    fn stub(&mut self, nome: &str) -> Result<usize, VmErro> {
        let plat = ["java/", "javax/", "com/nokia/", "com/siemens/", "com/motorola/", "com/samsung/", "com/sonyericsson/", "com/mascotcapsule/", "com/vodafone/", "org/microedition/", "com/lge/", "com/sprintpcs/"].iter().any(|p| nome.starts_with(p));
        if !plat { return Err(VmErro::NaoAchada(String::from(nome))) }
        let sup = if nome.ends_with("Exception") { "java/lang/Exception" } else if nome.ends_with("Error") { "java/lang/Error" } else { "java/lang/Object" };
        let si = self.carregar(sup)?;
        let padrao = self.classes[si].padrao.clone();
        let i = self.classes.len(); self.mapa.insert(String::from(nome), i);
        self.classes.push(Cls { nome: String::from(nome), super_: Some(si), interfaces: Vec::new(), pool: Rc::new(Vec::new()), metodos: Vec::new(), campos: Vec::new(), dcampos: Vec::new(), padrao, estaticos: Vec::new(), init: 2 });
        Ok(i)
    }
    fn cls(&mut self, n: &str) -> Result<usize, Th> { match self.carregar(n) { Ok(i) => Ok(i), Err(e) => { self.falha = Some(e); Err(Th::Fatal("carregar")) } } }

    pub fn sub(&self, c: usize, alvo: &str) -> bool {
        let mut k = Some(c);
        while let Some(i) = k { let cl = &self.classes[i]; if cl.nome == alvo { return true } for &it in &cl.interfaces { if self.sub(it, alvo) { return true } } k = cl.super_ }
        false
    }
    /// Campo de instância por nome + descritor (o bytecode pode ter `int b` e `Object b` na mesma classe); sem descritor igual, cai no nome.
    fn slot(&self, c: usize, nome: &str, desc: &str) -> Option<usize> {
        let mut k = Some(c);
        while let Some(i) = k {
            let cl = &self.classes[i];
            if let Some(j) = cl.campos.iter().enumerate().position(|(j, (n, _))| n == nome && cl.dcampos.get(j).map_or(true, |d| d == desc)) { return Some(cl.campos[j].1) }
            k = cl.super_
        }
        let mut k = Some(c);
        while let Some(i) = k { if let Some((_, s)) = self.classes[i].campos.iter().find(|(n, _)| n == nome) { return Some(*s) } k = self.classes[i].super_ }
        None
    }
    /// Campo estático por nome + descritor (mesma razão de `slot`).
    fn estatico(&self, c: usize, nome: &str, desc: &str) -> Option<(usize, usize)> {
        let mut k = Some(c);
        while let Some(i) = k { if let Some(p) = self.classes[i].estaticos.iter().position(|(n, d, _)| n == nome && d == desc) { return Some((i, p)) } k = self.classes[i].super_ }
        let mut k = Some(c);
        while let Some(i) = k { if let Some(p) = self.classes[i].estaticos.iter().position(|(n, _, _)| n == nome) { return Some((i, p)) } k = self.classes[i].super_ }
        None
    }
    /// Liga um campo estatico booleano (usado pelos atalhos nativos).
    pub(crate) fn estatico_bool(&mut self, cls: &str, nome: &str) {
        if let Some(&c) = self.mapa.get(cls) { if let Some(e) = self.classes[c].estaticos.iter_mut().find(|e| e.0 == nome && e.1 == "Z") { e.2 = Valor::I(1) } }
    }
    pub(crate) fn estatico_mut(&mut self, cls: &str, nome: &str, desc: &str) -> Option<&mut Valor> {
        let c = *self.mapa.get(cls)?; self.classes[c].estaticos.iter_mut().find(|e| e.0 == nome && e.1 == desc).map(|e| &mut e.2)
    }
    #[cfg(test)]
    pub(crate) fn indice_campo(&self, r: Valor, nome: &str, desc: &str) -> Option<usize> { match self.obj(r.r()).ok()? { Obj::Inst { cls, .. } => self.slot(*cls, nome, desc), _ => None } }
    pub(crate) fn campo_nome(&self, r: Valor, nome: &str, desc: &str) -> Option<Valor> {
        match self.obj(r.r()).ok()? { Obj::Inst { cls, f } => f.get(self.slot(*cls, nome, desc)?).copied(), _ => None }
    }
    #[cfg(test)]
    pub(crate) fn sem_atalho_lbc() -> bool { SEM_ATALHO.load(core::sync::atomic::Ordering::Relaxed) }
    fn resolver(&self, c: usize, nome: &str, desc: &str) -> Option<Alvo> {
        let mut k = Some(c);
        while let Some(i) = k {
            let cl = &self.classes[i];
            if let Some(m) = cl.metodos.iter().position(|m| m.nome == nome && m.desc == desc && (m.tem_codigo() || m.acesso & 0x100 != 0)) {
                if cl.metodos[m].tem_codigo() {
                    let atalho = crate::lbc::atalho(&cl.nome, desc, &cl.metodos[m].cod);
                    #[cfg(test)]
                    let atalho = atalho.filter(|_| !Self::sem_atalho_lbc());
                    if let Some(f) = atalho { return Some(Alvo::Nativo(f)) }
                    return Some(Alvo::Bytecode(i, m))
                }
            }
            if let Some(f) = nativos::procurar(&cl.nome, nome, desc) { return Some(Alvo::Nativo(f)) }
            k = cl.super_;
        }
        None
    }
    fn vec_novo(&mut self, cap: usize) -> Vec<Valor> { let mut v = self.vpool.pop().unwrap_or_default(); v.clear(); v.reserve(cap); v }
    fn reciclar(&mut self, f: Frame) { if self.vpool.len() < 128 { self.vpool.push(f.loc); self.vpool.push(f.pil) } }
    fn quadro(&mut self, c: usize, m: usize, args: &[Valor]) -> Frame {
        let (nl, mp, acesso, cod) = { let me = &self.classes[c].metodos[m]; (me.max_locais.max(args.len() * 2), me.max_pilha, me.acesso, me.cod.clone()) };
        let mut loc = self.vec_novo(nl); loc.resize(nl, Valor::I(0));
        let pil = self.vec_novo(mp);
        let me = &self.classes[c].metodos[m];
        let mut it = args.iter(); let mut idx = 0;
        if acesso & 8 == 0 { if let Some(v) = it.next() { loc[0] = *v } idx = 1 }
        for &p in &me.params { if let Some(v) = it.next() { loc[idx] = *v } idx += if p == b'J' || p == b'D' { 2 } else { 1 }; }
        Frame { cls: c, met: m, cod, pc: 0, loc, pil }
    }
    fn init_passo(&mut self, c: usize) -> Option<Frame> {
        if self.classes[c].init == 2 { return None }
        let mut cadeia = Vec::new(); let mut k = Some(c);
        while let Some(i) = k { cadeia.push(i); k = self.classes[i].super_ }
        for &i in cadeia.iter().rev() {
            if self.classes[i].init == 0 {
                self.classes[i].init = 1;
                if let Some(m) = self.classes[i].metodos.iter().position(|m| m.nome == "<clinit>") { return Some(self.quadro(i, m, &[])) }
            }
        }
        self.classes[c].init = 2; None
    }

    // ---------- execucao ----------
    /// Chama um metodo estatico (inicializando a classe antes). Ex.: vm.chamar("Jogo", "soma", "(II)I", &[Valor::I(1), Valor::I(2)]).
    pub fn chamar(&mut self, cls: &str, nome: &str, desc: &str, args: &[Valor]) -> Result<Option<Valor>, VmErro> {
        let c = self.carregar(cls)?;
        while let Some(f) = self.init_passo(c) { self.executar(f)?; }
        match self.resolver(c, nome, desc) {
            Some(Alvo::Bytecode(k, m)) => { let f = self.quadro(k, m, args); self.executar(f) }
            Some(Alvo::Nativo(n)) => n(self, args).map_err(|e| match e { Th::Throw(s) => VmErro::Excecao(String::from(s)), Th::Fatal(s) => VmErro::Fatal(s) }),
            None => Err(VmErro::SemMetodo),
        }
    }

    fn executar(&mut self, inicio: Frame) -> Result<Option<Valor>, VmErro> {
        let base = self.frames.len(); let mut cur = inicio; let mut fatias = 0u32; let mut orc = 1usize << 20;
        loop {
            let r = self.passo(&mut cur, &mut orc);
            if orc == 0 { self.tempo += 10; fatias += 1; orc = 1 << 20; if fatias > 2000 { self.frames.truncate(base); return Err(VmErro::Fatal("laco sem fim em chamada sincrona")) } }
            match r {
                Ok(Fluxo::Normal) => {}
                Ok(Fluxo::Chamar(nf)) => { let old = core::mem::replace(&mut cur, nf); self.frames.push(old); }
                Ok(Fluxo::Retornar(v)) => {
                    if self.frames.len() == base { return Ok(v) }
                    if let Some(f) = self.frames.pop() { let old = core::mem::replace(&mut cur, f); self.reciclar(old) }
                    if let Some(v) = v { cur.pil.push(v) }
                }
                Ok(Fluxo::Lancar(e)) => self.desviar(&mut cur, e, base)?,
                Err(Th::Throw(c)) => { if self.tracar { let m = &self.classes[cur.cls].metodos[cur.met]; *self.contagem.entry(format!("!{} em {}.{}{}@{}", c, self.classes[cur.cls].nome, m.nome, m.desc, cur.pc)).or_insert(0) += 1; } let e = self.nova_exc(c); self.desviar(&mut cur, e, base)? }
                Err(Th::Fatal(s)) => { self.frames.truncate(base); return Err(self.falha.take().unwrap_or(VmErro::Fatal(s))) }
            }
        }
    }

    // ---------- fios (java.lang.Thread) ----------
    /// `Thread.start()`: cria o fio (usa `run()` da subclasse ou o do Runnable passado ao construtor).
    pub fn lancar_fio(&mut self, thr: u32) -> Result<(), Th> {
        let c = self.cls_de(thr);
        let alvo = match self.obj(thr)? { Obj::Inst { f, .. } => f.first().map_or(0, |v| v.r()), _ => 0 };
        let mut frame = None;
        if let Some(Alvo::Bytecode(k, m)) = self.resolver(c, "run", "()V") { frame = Some(self.quadro(k, m, &[Valor::R(thr)])) }
        else if alvo != 0 { let ac = self.cls_de(alvo); if let Some(Alvo::Bytecode(k, m)) = self.resolver(ac, "run", "()V") { frame = Some(self.quadro(k, m, &[Valor::R(alvo)])) } }
        if let Some(fr) = frame { self.fios.push(Some(Fio { cur: Some(fr), pilha: Vec::new(), acorda: 0, obj: thr, fim: false })) }
        Ok(())
    }
    pub fn fio_vivo(&self, obj: u32) -> bool { self.fios.iter().flatten().any(|f| f.obj == obj && !f.fim) }
    pub fn fios_vivos(&self) -> usize { self.fios.iter().flatten().filter(|f| !f.fim).count() }
    /// Pede para o fio atual ceder por `ms` (ou, fora de um fio, avanca o relogio virtual).
    pub fn dormir(&mut self, ms: i64) { let ms = ms.max(0); if self.em_fio { self.ceder = Some(ms) } else { self.tempo += ms } }
    pub fn avancar(&mut self, ms: i64) { self.tempo += ms }
    /// Quanto falta para o proximo fio acordar.
    pub fn espera_ms(&self) -> Option<i64> { self.fios.iter().flatten().filter(|f| !f.fim).map(|f| (f.acorda - self.tempo).max(0)).min() }
    /// Roda cada fio pronto por ate `passos` instrucoes (round-robin). Chamar so com a VM parada (fora de `chamar`).
    /// Retorna quantos fios continuam vivos.
    /// Diagnostico: metodo@pc atual de cada fio e quando acorda.
    pub fn dbg_fios(&self) -> Vec<String> { self.fios.iter().flatten().map(|f| match &f.cur { Some(c) => { let m = &self.classes[c.cls].metodos[c.met]; format!("{}.{}{}@{} acorda={} fim={}", self.classes[c.cls].nome, m.nome, m.desc, c.pc, f.acorda, f.fim) } None => String::from("-") }).collect() }
    pub fn rodar_fios(&mut self, passos: usize) -> Result<usize, VmErro> {
        for i in 0..self.fios.len() {
            let Some(mut fio) = self.fios[i].take() else { continue };
            if fio.fim || fio.acorda > self.tempo { self.fios[i] = Some(fio); continue }
            let salvo = core::mem::replace(&mut self.frames, core::mem::take(&mut fio.pilha));
            self.em_fio = true; self.raiz_fio = fio.obj; self.leituras = 0;
            let mut cur = fio.cur.take().expect("fio sem frame");
            let r = self.fatia(&mut cur, passos);
            self.em_fio = false; self.raiz_fio = 0; self.ceder = None;
            fio.pilha = core::mem::replace(&mut self.frames, salvo);
            match r {
                Ok(Est::Cedeu(ms)) => { fio.acorda = self.tempo + ms; fio.cur = Some(cur) }
                Ok(Est::Passos) => fio.cur = Some(cur),
                Ok(Est::Fim) => fio.fim = true,
                Err(VmErro::Excecao(n)) => { self.saida.push_str(&format!("Exception in thread: {}\n", n)); fio.fim = true }
                Err(e) => { fio.fim = true; self.fios[i] = Some(fio); return Err(e) }
            }
            self.fios[i] = Some(fio);
        }
        self.fios.retain(|f| matches!(f, Some(x) if !x.fim));
        Ok(self.fios.len())
    }
    fn fatia(&mut self, cur: &mut Frame, max: usize) -> Result<Est, VmErro> {
        let mut gasto = 0usize; while gasto < max {
            let mut orc = (max - gasto).min(4096); let ini = orc; let r = self.passo(cur, &mut orc); gasto += ini - orc + 1;
            match r {
                Ok(Fluxo::Normal) => {}
                Ok(Fluxo::Chamar(nf)) => { let old = core::mem::replace(cur, nf); self.frames.push(old); }
                Ok(Fluxo::Retornar(v)) => match self.frames.pop() {
                    Some(f) => { *cur = f; if let Some(v) = v { cur.pil.push(v) } }
                    None => return Ok(Est::Fim),
                },
                Ok(Fluxo::Lancar(e)) => self.desviar(cur, e, 0)?,
                Err(Th::Throw(c)) => { if self.tracar { let m = &self.classes[cur.cls].metodos[cur.met]; *self.contagem.entry(format!("!{} em {}.{}{}@{}", c, self.classes[cur.cls].nome, m.nome, m.desc, cur.pc)).or_insert(0) += 1; } let e = self.nova_exc(c); self.desviar(cur, e, 0)? }
                Err(Th::Fatal(s)) => { self.frames.clear(); return Err(self.falha.take().unwrap_or(VmErro::Fatal(s))) }
            }
            if let Some(ms) = self.ceder.take() { return Ok(Est::Cedeu(ms)) }
        }
        Ok(Est::Passos)
    }

    fn desviar(&mut self, cur: &mut Frame, exc: u32, base: usize) -> Result<(), VmErro> {
        let ec = self.cls_de(exc);
        let mut tr: Vec<String> = Vec::new();
        loop {
            let pc = cur.pc.saturating_sub(1);
            let achou = self.classes[cur.cls].metodos[cur.met].exc.iter().find(|e| {
                (e.ini as usize) <= pc && pc < e.fim as usize && (e.tipo == 0 || match &self.classes[cur.cls].pool[e.tipo as usize] { Oc::Classe(n) => self.sub(ec, n), _ => false })
            }).map(|e| e.handler as usize);
            if let Some(h) = achou {
                if self.capturadas.len() < 40 { let m = &self.classes[cur.cls].metodos[cur.met]; let r = format!("{} em {}.{}{}@{}", self.classes[ec].nome, self.classes[cur.cls].nome, m.nome, m.desc, pc); self.capturadas.push(r); }
                cur.pil.clear(); cur.pil.push(Valor::R(exc)); cur.pc = h; return Ok(()) }
            { let m = &self.classes[cur.cls].metodos[cur.met]; if tr.len() < 16 { tr.push(format!("{}.{}{}@{}", self.classes[cur.cls].nome, m.nome, m.desc, pc)) } }
            if self.frames.len() == base { self.rastro = tr; self.frames.truncate(base); return Err(VmErro::Excecao(self.classes[ec].nome.clone())) }
            if let Some(f) = self.frames.pop() { *cur = f }
        }
    }

    /// Indice da classe de uma referencia do pool (cache por ponteiro do nome: o `Rc<str>` do pool e estavel).
    fn cls_rc(&mut self, n: &Rc<str>) -> Result<usize, Th> {
        let k = n.as_ptr() as usize;
        if let Some(&c) = self.cache_cls.get(&k) { return Ok(c) }
        let c = self.cls(n)?; self.cache_cls.insert(k, c); Ok(c)
    }
    fn invocar(&mut self, cur: &mut Frame, ref_: &Oc, virt: bool, estat: bool) -> Result<Fluxo, Th> {
        let Oc::Ref { cls, nome, desc } = ref_ else { return Err(Th::Fatal("ref invalida")) };
        let c = if virt {
            // receptor: o numero de argumentos vem do cache; sem cache, calcula pelo descritor
            let n = nparams(desc) + 1;
            if cur.pil.len() < n { return Err(Th::Fatal("pilha")) }
            let r = cur.pil[cur.pil.len() - n].r(); self.obj(r)?; self.cls_de(r)
        } else { self.cls_rc(cls)? };
        let chave = (c, nome.as_ptr() as usize, desc.as_ptr() as usize);
        let (alvo, n) = match self.cache_inv.get(&chave) {
            Some(&(a, n)) => (Some(a), n),
            None => { let n = nparams(desc) + if estat { 0 } else { 1 }; let a = self.resolver(c, nome, desc); if let Some(a) = a { self.cache_inv.insert(chave, (a, n)); } (a, n) }
        };
        if cur.pil.len() < n { return Err(Th::Fatal("pilha")) }
        let ini = cur.pil.len() - n;
        match alvo {
            Some(Alvo::Bytecode(k, m)) => { let f = self.quadro(k, m, &cur.pil[ini..]); cur.pil.truncate(ini); Ok(Fluxo::Chamar(f)) }
            Some(Alvo::Nativo(f)) => { if self.tracar { *self.contagem.entry(format!("{}.{}{}", cls, nome, desc)).or_insert(0) += 1; } let r = f(self, &cur.pil[ini..]); cur.pil.truncate(ini); if let Some(v) = r? { cur.pil.push(v) } Ok(Fluxo::Normal) }
            None => {
                cur.pil.truncate(ini);
                let m = &self.classes[cur.cls].metodos[cur.met];
                self.ausente = format!("{}.{}{} (receptor {}) em {}.{}{}@{}", cls, nome, desc, self.classes[c].nome, self.classes[cur.cls].nome, m.nome, m.desc, cur.pc);
                // metodo de API da plataforma que esta VM nao implementa (java/javax/com.nokia/siemens/...): nao derruba o jogo, devolve o valor padrao
                let plat = ["java/", "javax/", "com/nokia/", "com/siemens/", "com/motorola/", "com/samsung/", "com/sonyericsson/", "com/mascotcapsule/", "com/vodafone/", "org/microedition/"].iter().any(|p| cls.starts_with(p));
                if plat {
                    if self.ignorados.len() < 64 && !self.ignorados.contains(&self.ausente) { let a = self.ausente.clone(); self.ignorados.push(a) }
                    match desc.rsplit(')').next().unwrap_or("V").as_bytes()[0] {
                        b'V' => {}
                        b'J' => cur.pil.push(Valor::L(0)), b'F' => cur.pil.push(Valor::F(0.0)), b'D' => cur.pil.push(Valor::D(0.0)),
                        _ => cur.pil.push(Valor::I(0)), // I/Z/B/C/S e referencias (0 = null)
                    }
                    return Ok(Fluxo::Normal)
                }
                self.falha = Some(VmErro::SemMetodo); Err(Th::Fatal("metodo"))
            }
        }
    }

    fn passo(&mut self, cur: &mut Frame, orc: &mut usize) -> Result<Fluxo, Th> {
      loop {
        let ipc = cur.pc;
        if ipc >= cur.cod.len() { return Err(Th::Fatal("pc fora do codigo")) }
        let op = cur.cod[ipc]; cur.pc += 1;
        macro_rules! pop { () => { cur.pil.pop().unwrap_or(Valor::I(0)) } }
        macro_rules! push { ($v:expr) => { cur.pil.push($v) } }
        macro_rules! u1 { () => {{ let b = cur.cod[cur.pc]; cur.pc += 1; b }} }
        macro_rules! u2 { () => {{ let v = ((cur.cod[cur.pc] as u16) << 8) | cur.cod[cur.pc + 1] as u16; cur.pc += 2; v }} }
        macro_rules! bin { ($v:ident, $f:ident, $a:ident, $b:ident, $e:expr) => {{ let $b = pop!().$f(); let $a = pop!().$f(); push!(Valor::$v($e)); }} }
        macro_rules! un { ($v:ident, $f:ident, $a:ident, $e:expr) => {{ let $a = pop!().$f(); push!(Valor::$v($e)); }} }
        macro_rules! salto { ($c:expr) => {{ let off = u2!() as i16 as i32; if $c { cur.pc = (ipc as i32 + off) as usize } }} }
        macro_rules! init { ($c:expr) => { if let Some(nf) = self.init_passo($c) { cur.pc = ipc; return Ok(Fluxo::Chamar(nf)) } } }
        match op {
            0 => {}
            1 => push!(Valor::R(0)),
            2..=8 => push!(Valor::I(op as i32 - 3)),
            9 | 10 => push!(Valor::L((op - 9) as i64)),
            11..=13 => push!(Valor::F((op - 11) as f32)),
            14 | 15 => push!(Valor::D((op - 14) as f64)),
            16 => { let b = u1!() as i8; push!(Valor::I(b as i32)) }
            17 => { let s = u2!() as i16; push!(Valor::I(s as i32)) }
            18 | 19 | 20 => {
                let i = if op == 18 { u1!() as usize } else { u2!() as usize };
                match self.classes[cur.cls].pool[i].clone() {
                    Oc::Int(v) => push!(Valor::I(v)), Oc::Float(v) => push!(Valor::F(v)), Oc::Long(v) => push!(Valor::L(v)), Oc::Double(v) => push!(Valor::D(v)),
                    Oc::Str(s) => { let k = s.as_ptr() as usize; let r = match self.cache_str.get(&k) { Some(&r) => r, None => { let r = self.interna(&s); self.cache_str.insert(k, r); r } }; push!(Valor::R(r)) }
                    _ => return Err(Th::Fatal("ldc nao suportado")),
                }
            }
            21..=25 => { let i = u1!() as usize; push!(cur.loc[i]) }
            26..=45 => { let i = ((op - 26) % 4) as usize; push!(cur.loc[i]) }
            46..=53 => { let i = pop!().i(); let r = pop!().r(); let v = self.aload(r, i)?; push!(v) }
            54..=58 => { let i = u1!() as usize; cur.loc[i] = pop!() }
            59..=78 => { let i = ((op - 59) % 4) as usize; cur.loc[i] = pop!() }
            79..=86 => { let v = pop!(); let i = pop!().i(); let r = pop!().r(); self.astore(r, i, v)? }
            87 => { pop!(); }
            88 => { let v = pop!(); if !matches!(v, Valor::L(_) | Valor::D(_)) { pop!(); } }
            89 => { let v = pop!(); push!(v); push!(v) }
            90 => { let a = pop!(); let b = pop!(); push!(a); push!(b); push!(a) }
            91 => { let a = pop!(); let b = pop!(); if matches!(b, Valor::L(_) | Valor::D(_)) { push!(a); push!(b); push!(a) } else { let c = pop!(); push!(a); push!(c); push!(b); push!(a) } }
            92 => { let a = pop!(); if matches!(a, Valor::L(_) | Valor::D(_)) { push!(a); push!(a) } else { let b = pop!(); push!(b); push!(a); push!(b); push!(a) } }
            93 => { let a = pop!(); if matches!(a, Valor::L(_) | Valor::D(_)) { let b = pop!(); push!(a); push!(b); push!(a) } else { let b = pop!(); let c = pop!(); push!(b); push!(a); push!(c); push!(b); push!(a) } }
            95 => { let a = pop!(); let b = pop!(); push!(a); push!(b) }
            96 => bin!(I, i, a, b, a.wrapping_add(b)), 97 => bin!(L, l, a, b, a.wrapping_add(b)), 98 => bin!(F, f, a, b, a + b), 99 => bin!(D, d, a, b, a + b),
            100 => bin!(I, i, a, b, a.wrapping_sub(b)), 101 => bin!(L, l, a, b, a.wrapping_sub(b)), 102 => bin!(F, f, a, b, a - b), 103 => bin!(D, d, a, b, a - b),
            104 => bin!(I, i, a, b, a.wrapping_mul(b)), 105 => bin!(L, l, a, b, a.wrapping_mul(b)), 106 => bin!(F, f, a, b, a * b), 107 => bin!(D, d, a, b, a * b),
            108 => { let b = pop!().i(); let a = pop!().i(); if b == 0 { return Err(Th::Throw("java/lang/ArithmeticException")) } push!(Valor::I(a.wrapping_div(b))) }
            109 => { let b = pop!().l(); let a = pop!().l(); if b == 0 { return Err(Th::Throw("java/lang/ArithmeticException")) } push!(Valor::L(a.wrapping_div(b))) }
            110 => bin!(F, f, a, b, a / b), 111 => bin!(D, d, a, b, a / b),
            112 => { let b = pop!().i(); let a = pop!().i(); if b == 0 { return Err(Th::Throw("java/lang/ArithmeticException")) } push!(Valor::I(a.wrapping_rem(b))) }
            113 => { let b = pop!().l(); let a = pop!().l(); if b == 0 { return Err(Th::Throw("java/lang/ArithmeticException")) } push!(Valor::L(a.wrapping_rem(b))) }
            114 => bin!(F, f, a, b, a - ((a / b) as i64 as f32) * b), 115 => bin!(D, d, a, b, a - ((a / b) as i64 as f64) * b),
            116 => un!(I, i, a, a.wrapping_neg()), 117 => un!(L, l, a, a.wrapping_neg()), 118 => un!(F, f, a, -a), 119 => un!(D, d, a, -a),
            120 => bin!(I, i, a, b, a.wrapping_shl(b as u32)), 121 => { let b = pop!().i(); let a = pop!().l(); push!(Valor::L(a.wrapping_shl(b as u32))) }
            122 => bin!(I, i, a, b, a.wrapping_shr(b as u32)), 123 => { let b = pop!().i(); let a = pop!().l(); push!(Valor::L(a.wrapping_shr(b as u32))) }
            124 => bin!(I, i, a, b, ((a as u32).wrapping_shr(b as u32)) as i32), 125 => { let b = pop!().i(); let a = pop!().l(); push!(Valor::L(((a as u64).wrapping_shr(b as u32)) as i64)) }
            126 => bin!(I, i, a, b, a & b), 127 => bin!(L, l, a, b, a & b), 128 => bin!(I, i, a, b, a | b), 129 => bin!(L, l, a, b, a | b), 130 => bin!(I, i, a, b, a ^ b), 131 => bin!(L, l, a, b, a ^ b),
            132 => { let i = u1!() as usize; let c = u1!() as i8; cur.loc[i] = Valor::I(cur.loc[i].i().wrapping_add(c as i32)) }
            133 => un!(L, i, a, a as i64), 134 => un!(F, i, a, a as f32), 135 => un!(D, i, a, a as f64),
            136 => un!(I, l, a, a as i32), 137 => un!(F, l, a, a as f32), 138 => un!(D, l, a, a as f64),
            139 => un!(I, f, a, a as i32), 140 => un!(L, f, a, a as i64), 141 => un!(D, f, a, a as f64),
            142 => un!(I, d, a, a as i32), 143 => un!(L, d, a, a as i64), 144 => un!(F, d, a, a as f32),
            145 => un!(I, i, a, a as i8 as i32), 146 => un!(I, i, a, a as u16 as i32), 147 => un!(I, i, a, a as i16 as i32),
            148 => bin!(I, l, a, b, if a < b { -1 } else if a > b { 1 } else { 0 }),
            149 | 150 => { let b = pop!().f(); let a = pop!().f(); push!(Valor::I(if a < b { -1 } else if a > b { 1 } else if a == b { 0 } else if op == 149 { -1 } else { 1 })) }
            151 | 152 => { let b = pop!().d(); let a = pop!().d(); push!(Valor::I(if a < b { -1 } else if a > b { 1 } else if a == b { 0 } else if op == 151 { -1 } else { 1 })) }
            153..=158 => { let a = pop!().i(); salto!(match op { 153 => a == 0, 154 => a != 0, 155 => a < 0, 156 => a >= 0, 157 => a > 0, _ => a <= 0 }) }
            159..=164 => { let b = pop!().i(); let a = pop!().i(); salto!(match op { 159 => a == b, 160 => a != b, 161 => a < b, 162 => a >= b, 163 => a > b, _ => a <= b }) }
            165 | 166 => { let b = pop!().r(); let a = pop!().r(); salto!((a == b) == (op == 165)) }
            167 => salto!(true),
            168 => { push!(Valor::I((cur.pc + 2) as i32)); salto!(true) }
            169 => { let i = u1!() as usize; cur.pc = cur.loc[i].i() as usize }
            170 => {
                let v = pop!().i(); let p = (ipc + 4) & !3; let rd = |o: usize| -> i32 { i32::from_be_bytes([cur.cod[o], cur.cod[o + 1], cur.cod[o + 2], cur.cod[o + 3]]) };
                let (def, lo, hi) = (rd(p), rd(p + 4), rd(p + 8));
                let off = if v < lo || v > hi { def } else { rd(p + 12 + 4 * (v - lo) as usize) };
                cur.pc = (ipc as i32 + off) as usize;
            }
            171 => {
                let v = pop!().i(); let p = (ipc + 4) & !3; let rd = |o: usize| -> i32 { i32::from_be_bytes([cur.cod[o], cur.cod[o + 1], cur.cod[o + 2], cur.cod[o + 3]]) };
                let n = rd(p + 4) as usize; let mut off = rd(p);
                for k in 0..n { if rd(p + 8 + 8 * k) == v { off = rd(p + 12 + 8 * k); break } }
                cur.pc = (ipc as i32 + off) as usize;
            }
            172..=176 => return Ok(Fluxo::Retornar(Some(pop!()))),
            177 => return Ok(Fluxo::Retornar(None)),
            178 | 179 => {
                let i = u2!() as usize;
                let ke = { let Oc::Ref { nome, desc, .. } = &self.classes[cur.cls].pool[i] else { return Err(Th::Fatal("ref")) }; (nome.as_ptr() as usize, desc.as_ptr() as usize) };
                let (k, p) = match self.cache_est.get(&ke) { Some(&kp) => kp, None => {
                    let Oc::Ref { cls, nome, desc } = self.classes[cur.cls].pool[i].clone() else { return Err(Th::Fatal("ref")) };
                    if op == 178 && &*cls == "java/lang/System" && (&*nome == "out" || &*nome == "err") { push!(Valor::R(self.out_obj)); return Ok(Fluxo::Normal) }
                    let c = self.cls_rc(&cls)?; init!(c);
                    let kp = self.estatico(c, &nome, &desc).ok_or(Th::Fatal("campo estatico"))?; self.cache_est.insert(ke, kp); kp } };
                if op == 178 { push!(self.classes[k].estaticos[p].2) } else { let v = pop!(); self.classes[k].estaticos[p].2 = v }
            }
            180 | 181 => {
                let i = u2!() as usize;
                let v = if op == 181 { Some(pop!()) } else { None }; let r = pop!().r(); self.obj(r)?;
                // JVMS 5.4.3.2: o campo e resolvido a partir da classe da referencia (uma subclasse pode sombrear `a:S` da super com outro `a:S`).
                let rc = self.cls_de(r);
                let ks = { let Oc::Ref { nome, desc, .. } = &self.classes[cur.cls].pool[i] else { return Err(Th::Fatal("ref")) }; (rc, nome.as_ptr() as usize, desc.as_ptr() as usize) };
                let s = match self.cache_slot.get(&ks) { Some(&s) => s, None => {
                    let Oc::Ref { cls: cref, nome, desc } = self.classes[cur.cls].pool[i].clone() else { return Err(Th::Fatal("ref")) };
                    let cr = self.cls_rc(&cref)?; let s = self.slot(cr, &nome, &desc).or_else(|| self.slot(rc, &nome, &desc)).ok_or(Th::Fatal("campo"))?; self.cache_slot.insert(ks, s); s } };
                match self.objs.get_mut((r - 1) as usize) { Some(Some(Obj::Inst { f, .. })) => match v { Some(v) => f[s] = v, None => { let x = f[s]; push!(x) } }, _ => return Err(Th::Fatal("getfield")) }
            }
            182 | 185 => { let i = u2!() as usize; if op == 185 { cur.pc += 2 } let pool = self.classes[cur.cls].pool.clone(); return self.invocar(cur, &pool[i], true, false) }
            183 => { let i = u2!() as usize; let pool = self.classes[cur.cls].pool.clone(); return self.invocar(cur, &pool[i], false, false) }
            184 => { let i = u2!() as usize; let pool = self.classes[cur.cls].pool.clone(); return self.invocar_estatico(cur, &pool[i], ipc) }
            187 => {
                let i = u2!() as usize; let Oc::Classe(n) = self.classes[cur.cls].pool[i].clone() else { return Err(Th::Fatal("new")) };
                self.reservar(cur, 64)?;
                let r = match &*n { "java/lang/String" => self.alloc(Obj::Str(Vec::new())), "java/lang/StringBuffer" => self.alloc(Obj::Sb(Vec::new())),
                    _ => { let c = self.cls_rc(&n)?; init!(c); let f = self.classes[c].padrao.clone(); self.alloc(Obj::Inst { cls: c, f }) } };
                push!(Valor::R(r))
            }
            188 => { let t = u1!(); let n = pop!().i(); self.reservar(cur, n.max(0) as usize * 8)?; let r = self.novo_array(match t { 4 => b'Z', 5 => b'C', 6 => b'F', 7 => b'D', 8 => b'B', 9 => b'S', 10 => b'I', _ => b'J' }, n)?; push!(Valor::R(r)) }
            189 => { u2!(); let n = pop!().i(); self.reservar(cur, n.max(0) as usize * 4)?; let r = self.novo_array(b'L', n)?; push!(Valor::R(r)) }
            190 => { let r = pop!().r(); let n = self.alen(r)?; push!(Valor::I(n as i32)) }
            191 => { let r = pop!().r(); if r == 0 { return Err(Th::Throw("java/lang/NullPointerException")) } return Ok(Fluxo::Lancar(r)) }
            192 | 193 => {
                let i = u2!() as usize; let Oc::Classe(n) = self.classes[cur.cls].pool[i].clone() else { return Err(Th::Fatal("cast")) };
                let r = pop!().r();
                let ok = if r == 0 { op == 192 } else if n.starts_with('[') { !matches!(self.obj(r)?, Obj::Inst { .. } | Obj::Str(_) | Obj::Sb(_) | Obj::Col { .. }) } else { let rc = self.cls_de(r); let k = (rc, n.as_ptr() as usize); match self.cache_sub.get(&k) { Some(&b) => b, None => { let b = self.sub(rc, &n); self.cache_sub.insert(k, b); b } } };
                if op == 193 { push!(Valor::I(ok as i32)) } else if ok { push!(Valor::R(r)) } else { return Err(Th::Throw("java/lang/ClassCastException")) }
            }
            194 | 195 => { pop!(); }
            196 => {
                let o = u1!(); let i = u2!() as usize;
                match o { 21..=25 => push!(cur.loc[i]), 54..=58 => cur.loc[i] = pop!(), 132 => { let c = u2!() as i16; cur.loc[i] = Valor::I(cur.loc[i].i().wrapping_add(c as i32)) } 169 => cur.pc = cur.loc[i].i() as usize, _ => return Err(Th::Fatal("wide")) }
            }
            197 => {
                let i = u2!() as usize; let d = u1!() as usize; let Oc::Classe(n) = self.classes[cur.cls].pool[i].clone() else { return Err(Th::Fatal("multi")) };
                let mut dims = vec![0i32; d]; for k in (0..d).rev() { dims[k] = pop!().i() }
                if dims.iter().any(|&x| x < 0) { return Err(Th::Throw("java/lang/NegativeArraySizeException")) }
                self.reservar(cur, dims.iter().map(|&x| x as usize).product::<usize>().saturating_mul(4))?;
                let r = self.matriz(n.as_bytes(), &dims)?; push!(Valor::R(r))
            }
            198 | 199 => { let a = pop!().r(); salto!((a == 0) == (op == 198)) }
            200 => { let off = i32::from_be_bytes([cur.cod[cur.pc], cur.cod[cur.pc + 1], cur.cod[cur.pc + 2], cur.cod[cur.pc + 3]]); cur.pc = (ipc as i32 + off) as usize }
            94 => { let a = pop!(); if matches!(a, Valor::L(_) | Valor::D(_)) { let b = pop!(); if matches!(b, Valor::L(_) | Valor::D(_)) { push!(a); push!(b); push!(a) } else { let c = pop!(); push!(a); push!(c); push!(b); push!(a) } } else { let b = pop!(); let c = pop!(); if matches!(c, Valor::L(_) | Valor::D(_)) { push!(b); push!(a); push!(c); push!(b); push!(a) } else { let e = pop!(); push!(b); push!(a); push!(e); push!(c); push!(b); push!(a) } } }
            201 => { push!(Valor::I((cur.pc + 4) as i32)); let off = i32::from_be_bytes([cur.cod[cur.pc], cur.cod[cur.pc + 1], cur.cod[cur.pc + 2], cur.cod[cur.pc + 3]]); cur.pc = (ipc as i32 + off) as usize }
            _ => return Err(Th::Fatal("opcode nao suportado")),
        }
        *orc -= 1; if *orc == 0 { return Ok(Fluxo::Normal) }
      }
    }

    fn invocar_estatico(&mut self, cur: &mut Frame, r: &Oc, ipc: usize) -> Result<Fluxo, Th> {
        let Oc::Ref { cls, .. } = r else { return Err(Th::Fatal("ref")) };
        let c = self.cls_rc(cls)?;   // cache por ponteiro: antes comparava o nome da classe em TODA chamada
        if let Some(nf) = self.init_passo(c) { cur.pc = ipc; return Ok(Fluxo::Chamar(nf)) }
        self.invocar(cur, r, false, true)
    }
}
