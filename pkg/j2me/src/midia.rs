//! javax.microedition.media (MMAPI) sem áudio: `Player`s "mudos" que aceitam todo o ciclo de vida (realize/prefetch/start/stop/close),
//! volume e estado: suficiente para jogos que tocam música/efeitos sem checar o resultado. Quando o host tiver saída de som é aqui que
//! `start()` passa a enfileirar o PCM/MIDI. Campo 0 do Player = estado; campo 0 do VolumeControl = nível.
use crate::{lcdui::{campo, set_campo}, vm::{Nat, Obj, Th, Valor, Vm}};

type Rs = Result<Option<Valor>, Th>;
const MGR: &str = "javax/microedition/media/Manager";
const PL: &str = "javax/microedition/media/Player";
const VC: &str = "javax/microedition/media/control/VolumeControl";
const CLOSED: i32 = 0;
const UNREALIZED: i32 = 100;
const REALIZED: i32 = 200;
const PREFETCHED: i32 = 300;
const STARTED: i32 = 400;

pub fn procurar(cls: &str, nome: &str, desc: &str) -> Option<Nat> {
    let f: Nat = match (cls, nome, desc) {
        (MGR, "createPlayer", "(Ljava/io/InputStream;Ljava/lang/String;)Ljavax/microedition/media/Player;")
        | (MGR, "createPlayer", "(Ljava/lang/String;)Ljavax/microedition/media/Player;") => criar,
        (MGR, "playTone", "(III)V") => |vm, a| { vm.ext.som.tom(a[0].i(), a[1].i(), a[2].i()); Ok(None) },
        (PL, "realize", "()V") => |vm, a| estado_para(vm, a[0], REALIZED, true),
        (PL, "prefetch", "()V") => |vm, a| estado_para(vm, a[0], PREFETCHED, true),
        (PL, "start", "()V") => |vm, a| { let r = estado_para(vm, a[0], STARTED, true); let id = campo(vm, a[0], 1)?.i(); vm.ext.som.tocar(id); r },
        (PL, "stop", "()V") => |vm, a| { let id = campo(vm, a[0], 1)?.i(); vm.ext.som.parar(id); estado_para(vm, a[0], PREFETCHED, false) },
        (PL, "deallocate", "()V") => |vm, a| estado_para(vm, a[0], REALIZED, false),
        (PL, "close", "()V") => |vm, a| { let id = campo(vm, a[0], 1)?.i(); vm.ext.som.fechar(id); set_campo(vm, a[0], 0, Valor::I(CLOSED))?; Ok(None) },
        (PL, "getState", "()I") => |vm, a| Ok(Some(campo(vm, a[0], 0)?)),
        (PL, "setLoopCount", "(I)V") => |vm, a| { let id = campo(vm, a[0], 1)?.i(); vm.ext.som.loops(id, if a[1].i() == 0 { 1 } else { a[1].i() }); Ok(None) },
        (PL, "addPlayerListener", "(Ljavax/microedition/media/PlayerListener;)V")
        | (PL, "removePlayerListener", "(Ljavax/microedition/media/PlayerListener;)V") => nada,
        (PL, "getDuration", "()J") => |_, _| Ok(Some(Valor::L(-1))), // TIME_UNKNOWN
        (PL, "getMediaTime", "()J") => |_, _| Ok(Some(Valor::L(0))),
        (PL, "setMediaTime", "(J)J") => |_, a| Ok(Some(Valor::L(a[1].l()))),
        (PL, "getControl", "(Ljava/lang/String;)Ljavax/microedition/media/Control;") => controle,
        (VC, "setLevel", "(I)I") => |vm, a| { let n = a[1].i().clamp(0, 100); set_campo(vm, a[0], 0, Valor::I(n))?; let id = campo(vm, a[0], 1)?.i(); vm.ext.som.volume(id, n); Ok(Some(Valor::I(n))) },
        (VC, "getLevel", "()I") => |vm, a| Ok(Some(campo(vm, a[0], 0)?)),
        (VC, "setMute", "(Z)V") => nada,
        (VC, "isMuted", "()Z") => |_, _| Ok(Some(Valor::I(0))),
        _ => return crate::nokia::procurar(cls, nome, desc),
    };
    Some(f)
}

fn nada(_: &mut Vm, _: &[Valor]) -> Rs { Ok(None) }
fn novo(vm: &mut Vm, cls: &str, f: alloc::vec::Vec<Valor>) -> Valor {
    let c = vm.classe(cls).unwrap_or(0);
    Valor::R(vm.alloc(Obj::Inst { cls: c, f }))
}
/// createPlayer(InputStream, tipo): le os bytes restantes do fluxo e tenta MIDI/WAV; outros formatos (ou locator String) viram player mudo.
fn criar(vm: &mut Vm, a: &[Valor]) -> Rs {
    let mut id = -1;
    if a.len() == 2 && a[0].r() != 0 {
        if let Ok(i) = campo(vm, a[0], 0).map(|v| v.i() as usize) {
            if let Some((d, p)) = vm.ext.fluxos.get(i) { let d = d[(*p).min(d.len())..].to_vec(); id = vm.ext.som.criar(&d).unwrap_or(-1) }
        }
    }
    Ok(Some(novo(vm, PL, alloc::vec![Valor::I(UNREALIZED), Valor::I(id)])))
}
/// `sobe` = só avança o estado (realize/prefetch/start não recuam); senão (stop/deallocate) só recua. Player fechado não muda.
fn estado_para(vm: &mut Vm, p: Valor, alvo: i32, sobe: bool) -> Rs {
    let atual = campo(vm, p, 0)?.i();
    if atual == CLOSED { return Err(Th::Throw("java/lang/IllegalStateException")) }
    if (sobe && alvo > atual) || (!sobe && alvo < atual) { set_campo(vm, p, 0, Valor::I(alvo))? }
    Ok(None)
}
fn controle(vm: &mut Vm, a: &[Valor]) -> Rs {
    if a[1].r() == 0 { return Err(Th::Throw("java/lang/IllegalArgumentException")) }
    let n = crate::nativos::texto(vm, a[1])?;
    if n.ends_with("VolumeControl") { let id = campo(vm, a[0], 1)?.i(); Ok(Some(novo(vm, VC, alloc::vec![Valor::I(100), Valor::I(id)]))) } else { Ok(Some(Valor::R(0))) }
}
