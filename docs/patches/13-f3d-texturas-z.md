# 13 — F3D-2: texturas, Z, iluminação, fog e f3dbench
**Data:** 2026-12-16 · **Zip:** patch-13.zip · **Plano:** P13 (removido de PLANO.md)

## Problema
O F3D do P12 só desenhava triângulos de cor chapada, sem profundidade, e não havia como medir desempenho.
## Causa
Escopo do P12; o restante estava planejado para cá.
## Solução — como funciona
Módulo novo `kcore::f3d::r2` (a API do P12 não mudou). Só inteiros. `render(target, &[Object], &Opts)`:
1. **Por objeto:** AABB x MVP; se os 8 cantos estão fora do mesmo plano, o objeto é descartado. Os demais são ordenados de perto para longe.
2. **Por triângulo:** clipping em espaço de recorte com 9 componentes (xyzw uv rgb), culling de face, e planos de gradiente (8 bits fracionários) para Z, 1/w, u/w, v/w, r, g, b, fog. Valores são presos ao [min,max] dos vértices (triângulos finos).
3. **Binning:** o triângulo entra na lista de cada bloco (64x64) que sua caixa toca. Cor (16 KiB) e Z de 16 bits (8 KiB) existem só para o bloco atual: cabem no L1D do C7-M e não há Z-buffer de tela inteira.
4. **Ocultação:** se o bloco já está todo coberto, ao trocar de objeto calcula-se o Z máximo; triângulos com Z mínimo >= esse valor são pulados naquele bloco.
5. **Spans:** divisão de perspectiva só nas fronteiras da grade global de 16 px, linear entre elas. Nível de mipmap escolhido por segmento (maior derivada de u,v em x e y). Textura modulada pela cor Gouraud; fog por vértice (linear em w), interpolado.
6. **Saída:** o bloco pronto vai ao destino por `Opts::copy` (`CopyFn`). O kcore traz a escalar; o kernel traz MMX (`movq`) e SSE (`movntq` + `sfence`), escolhidas por `cpuid`.

Iluminação: `light(rgb, normal, dir, ambiente)` calcula a cor do vértice (direcional + ambiente).
MMX/SSE no kernel usam os registradores do x87, que são do userland e não são salvos na troca de tarefa: cada cópia de bloco roda com IRQ desligada entre `fnsave` e `frstor`.

## Arquivos
| Arquivo | O que mudou |
|---|---|
| kcore/src/f3d/r2.rs | novo: rasterizador, benchmark comum, 8 testes |
| kcore/src/f3d.rs | `pub mod r2;` |
| kcore/examples/f3dbench.rs | benchmark no PC |
| kernel/src/f3dbench.rs | comando `f3dbench`, cpuid, cópias MMX/SSE |
| kernel/src/main.rs, shell.rs | registro do módulo e do comando |

## Como testar
- PC: `cargo test -q -p kcore` e `cargo run --release -p kcore --example f3dbench`
- Ferrix (console de texto, Ctrl+Alt+F2): `f3dbench` (800x480) ou `f3dbench rapido` (320x240). Mede em memória, não desenha na tela.

## Números e metas
| Teste | PC (container, 800x480) | QEMU TCG (320x240) | Meta no 2133 (800x480) |
|---|---|---|---|
| gouraud+z | 58,8 Mpx/s | 2,2 Mpx/s | >= 15 Mpx/s |
| textura+mip+z | 52,3 Mpx/s | 1,4 Mpx/s | >= 12 Mpx/s |
| textura+mip+z+fog | 51,6 Mpx/s | 1,3 Mpx/s | >= 11,5 Mpx/s (30 fps, aceite do P14) |
| triângulos pequenos | 416 mil tri/s | 27 mil tri/s | >= 100 mil tri/s |
| medido no 2133 | | | **pendente** |

As metas são estimativas até a primeira medição no hardware.
## Testado de fato
95 testes do kcore (perspectiva contra float; imagem idêntica bit a bit com blocos de 16/37/64/256 e com ocultação on/off). Kernel compilado com Rust 1.97 (181 KiB livres) e `f3dbench rapido` executado no QEMU (-cpu pentium3) nos 3 caminhos. HP 2133: não.
## Riscos e limites
- MMX/SSE aceleram só a cópia do bloco; o laço de pixel é escalar. No QEMU não houve ganho mensurável. O efeito no C7 é desconhecido.
- Filtro de textura: vizinho mais próximo, sem trilinear. Texturas: potência de 2 até 1024, |uv| <= 64.
- `render` aloca listas de triângulos por quadro.
## Como reverter
Apagar os 3 arquivos novos, a linha `pub mod r2;`, `mod f3dbench;` e as duas menções a `f3dbench` em shell.rs.
