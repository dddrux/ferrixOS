# viachrome9

Driver Rust `no_std` (sem `alloc`, sem dependências) para a **VIA Chrome9 HC3**
(PCI `1106:3371`, a GPU do HP 2133). Feito para kernels bare-metal: o kernel só
implementa o trait `Hal`.

## Estado

| Parte | Estado |
|---|---|
| Detecção PCI (`probe`) | pronto, testado com Hal falso |
| `Gpu::init` / `init_limited` (COMMAND + BAR0/BAR1) | pronto, testado com PCI simulado, **não validado em hardware** |
| Acesso MMIO e `surface()` com checagem de limites | pronto, testado |
| Timing → CRTC VGA padrão (`timing`) | pronto, testes unitários |
| `Surface` (fill, blit, linha, alpha) e trait `Blitter` | pronto (backend software) |
| 3D por software: matrizes, perspectiva, clip near, culling, z-buffer | pronto, testado no PC |
| Iluminação difusa com normais (`draw_mesh_lit`) | pronto, testado no PC |
| Texturas UV perspectiva-correta (`tex`) | pronto, testado no PC |
| Backbuffer + `present` / `present_rect` (`fb`) | pronto, testado no PC |
| Texto: fonte 8x8, `draw_text`, `Console` com `write!` e rolagem | pronto, testado no PC |
| PLL / registradores estendidos VIA | **não feito** |
| Engine 2D e 3D por hardware | **não feito** |

`set_crtc` escreve só o VGA padrão (CR00–CR18 + MISC). Sem PLL, use o modo que a
BIOS/bootloader deixou ativo.

## Módulos

- `lib.rs`: `Hal`, `probe`, `Surface` (fill, blit, line, blend), `Vertex`, `Ctx3d`.
- `hw.rs`: `Gpu`, `Error`, `Blitter`, `Soft`.
- `timing.rs`: `Timing` (preset `M1280X768`), `encode` → `Crtc`.
- `math.rs`: `sin/cos/sqrt` sem libm, `Vec4`, `Mat4`.
- `mesh.rs`: `draw_mesh`, `draw_mesh_lit` (`LitVertex`, `Light`), cubo de teste.
- `tex.rs`: `Texture`, `draw_mesh_tex`, `shade`.
- `fb.rs`: `BackBuffer`.
- `text.rs` + `font_data.rs`: `draw_char`, `draw_text`, `Console` (`core::fmt::Write`). Fonte 8x8 de domínio público (Hepper/Sondaar), ASCII 0–127; o resto vira `?`.

## Integração no kernel (checklist)

1. Implemente `Hal`:
   - `pci_read32/pci_write32(bus, dev, func, off)`: config space (portas 0xCF8/0xCFC).
   - `map_phys(phys, len) -> *mut u8`: mapeie **sem cache ou write-combining**; devolva nulo se falhar.
   - `delay_us`, `outb`, `inb`.
2. Habilite SSE/FPU antes de usar o 3D (`f32`). Salve o estado da FPU se usar em interrupção.
3. Compile para o alvo do kernel (ex.: `i686-unknown-none` para o C7-M, 32 bits). O perfil release já usa `panic = "abort"`.
4. O crate não define `#[panic_handler]`; a biblioteca não tem `panic!`/`unwrap`/`assert!` fora de testes, mas o seu kernel precisa de um handler de qualquer forma.
5. Memória é sua: z-buffer (`f32`) e backbuffer (`u32`) são slices que você aloca (~3,9 MB cada em 1280x768).

## Uso

```rust
use viachrome9::{*, hw::*, fb::BackBuffer, mesh::*, math::*, text::Console};

let a = probe(&hal).expect("GPU não encontrada");
// Mapeia só 4 MB do framebuffer (a BAR0 pode ter centenas de MB):
let gpu = Gpu::init_limited(&mut hal, a, 4 << 20)?;
let mut tela = gpu.surface(1280, 768, 1280 * 4).expect("modo não cabe no framebuffer mapeado");
let mut back = BackBuffer::new(alocar_u32(1280 * 768), 1280, 768).unwrap();
let mut zb = alocar_f32(1280 * 768);
let mut ctx = Ctx3d { zbuf: &mut zb };
loop {
    back.clear(0);
    ctx.clear_depth();
    ctx.draw_mesh(&mut back.surface(), &CUBE_V, &CUBE_I, &mvp, Cull::Back);
    back.present(&mut tela); // uma cópia por quadro, sem flicker
}
```

Log de debug (sem alloc):

```rust
use core::fmt::Write;
let mut con = Console::new(&mut tela, 0xFFFFFF, 0x000000, 1);
write!(con, "GPU {:04x}:{:04x} ok\n", 0x1106, 0x3371).ok();
```

`alocar_u32`/`alocar_f32` são placeholders do seu alocador. Exemplo executável no PC:
`cargo run --example cubo` (gera `cubo.ppm`). Testes: `cargo test`.

## Garantias e robustez

- Sem `panic!`, `unwrap`, `expect` ou `assert!` no código da biblioteca. Índices de malha
  inválidos, NaN/infinito, texturas degeneradas e coordenadas extremas são ignorados, sem panic.
- `Gpu::init`: desliga a decodificação PCI antes de dimensionar as BARs, restaura as BARs, e
  restaura o COMMAND original em caso de erro (`Error::BarInvalida`, `Bar64Bits`, `MapeamentoFalhou`).
- `mmio_read32/write32` e `surface()` validam alinhamento e limites. `set_crtc` valida o timing
  antes de qualquer escrita.

## Limitações conhecidas

- Nada foi testado em hardware real (só no PC, com PCI simulado). Comece só lendo registradores.
- Também não foi compilado para `i686-unknown-none`; apenas como `no_std` no host.
- BARs de 64 bits não são suportadas. Só funciona com função 0 do dispositivo.
- Iluminação: uma luz direcional, difusa; normais assumem escala uniforme. Sem sombras nem especular.
- 3D por software: desempenho de CPU. Sem MIP-map, filtragem bilinear ou alpha nas texturas.

## Convenções

- Pixels XRGB8888. `Mat4` é coluna-maior. Coordenadas de tela com y para baixo.
- Faces frontais são anti-horárias vistas de fora; `Cull::Back` descarta as outras.
- Profundidade em `[0,1]`; menor = mais perto.

## Segurança do hardware

Registradores de GPU são voláteis: uma escrita errada trava a tela, mas um reset
recupera. Nunca escreva em flash de BIOS/EC. No 2133 real, tenha saída serial para logs.

## Próximos passos

Extrair PLL e registradores estendidos do driver original (`VTGKModeDX32.sys`) ou do
openchrome, depois a engine 2D e, por último, o 3D por hardware.
