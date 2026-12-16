#![no_std]
#![no_main]
use core::{arch::global_asm, ffi::{c_char, CStr}, fmt::Write};
use libferrix::{modos::{self, Pedido}, sys};

global_asm!(".globl _start", "_start:", "xor ebp,ebp", "mov eax,esp", "and esp,-16", "sub esp,12", "push eax", "call inicio");

struct Saida(u32);
impl Write for Saida { fn write_str(&mut self, s: &str) -> core::fmt::Result { sys::write(self.0, s.as_bytes()); Ok(()) } }

#[no_mangle]
unsafe extern "C" fn inicio(sp: *const usize) -> ! {
    let argc = *sp;
    let args = (1..argc).map(|i| CStr::from_ptr(*sp.add(1 + i) as *const c_char).to_str().unwrap_or("?"));
    sys::exit(rodar(args))
}

fn rodar<'a>(args: impl Iterator<Item = &'a str>) -> u32 {
    let mut o = Saida(1); // erros também vão no stdout: o terminal do rx só captura ele
    let pedido = match modos::argumentos(args) { Ok(p) => p, Err(e) => { let _ = writeln!(o, "xrandr: {e}"); return 1 } };
    let Some(fb) = sys::Fb::abrir() else { let _ = writeln!(o, "xrandr: sem /dev/fb0"); return 1 };
    let (lista, nativo) = (fb.modos(), fb.edid().and_then(|e| modos::preferido(&e)));
    let alvo = match pedido {
        Pedido::Consulta => {
            let atual = fb.atual();
            let _ = writeln!(o, "{} conectado", modos::SAIDA);
            for m in lista.iter().filter(|m| m.0 > 0) {
                let _ = writeln!(o, "  {}x{}  60.0{}{}", m.0, m.1, if atual == Some(*m) { "*" } else { "" }, if nativo == Some(*m) { "+" } else { "" });
            }
            return 0;
        }
        Pedido::Modo(w, h) => Some((w, h)),
        Pedido::Auto => modos::automatico(&lista, nativo),
    };
    match alvo {
        Some((w, h)) if lista.contains(&(w, h)) && fb.trocar(w, h) => 0,
        _ => { let _ = writeln!(o, "xrandr: modo indisponivel"); 1 }
    }
}

#[panic_handler]
fn panico(_: &core::panic::PanicInfo) -> ! { sys::exit(101) }
