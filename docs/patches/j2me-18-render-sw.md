# j2me-18 — render por software (Bounce Tales no HP 2133)
- Perfil (callgrind, PC, Bounce Tales 568x320): `draw_regiao` 58% do tempo, `fill_triangle` 6%.
- `grafico.rs`: `draw_regiao` sem `match` por pixel (indice na origem por passo/stride para as 8 transformacoes), sem bounds-check, alfa 255 = copia direta. `fill_triangle` por scanline (extensao x calculada por aresta, `fill` de fatia) em vez de testar todo o bbox com i64 por pixel. `mistura` sem divisao (x/255 = (x+1+(x>>8))>>8; exato).
- `frontend`: `dormir` como no GBA (sleep so se faltar >=12 ms; resto com sched_yield ate o instante) — o sleep do kernel tem tick de 10 ms e estourava o quadro.
- `examples/perf.rs`: `cargo run --release -p j2me --example perf -- JOGO.jar [quadros]` (env SIZE) mede VM x paint e imprime hash dos quadros.
- PC: paint 0,363 -> 0,139 ms/quadro (568x320), 0,175 -> 0,070 (240x320). Hash dos quadros identico ao anterior. `cargo test -p j2me`: 54 ok. Frontend: so type-check. **Nao testado no 2133.**
- Reverter: restaurar grafico.rs e frontend/src/main.rs.
## Parte 2 — pular quadro de video e medir (como no GBA)
- `host.rs`: se um quadro estourou os 16 ms, o seguinte nao e mostrado (a VM continua rodando; nunca dois seguidos = no minimo ~30 imagens/s). Nova `Sis::fps(emu, tela)` chamada 1x/s.
- `frontend`: grava `/tmp/j2me.fps` (`emu=N render=M`). Medir no 2133: `cat /tmp/j2me.fps` com o jogo aberto. Meta: emu=60. `emu` < 60 = VM/render lentos; `render` < `emu` = pulando video.
- Testes: 54 ok. Frontend: so type-check. Nao testado no 2133.
## Parte 3 — escrita na VRAM (frontend)
- `j2me -1 JOGO.jar`: quadro 568x320 1:1 centralizado (com bordas, ~2,3x menos VRAM). Padrao: preenche a tela toda, sem limite (o fb ja e write-combining).
- Em 1:1 so o trecho da linha que mudou (primeiro..ultimo pixel diferente) e escrito.
- Se ainda < 60: `cat /tmp/j2me.fps` (emu<60 = VM/render lentos; render<emu = video). Para esticar de novo, suba `BUDGET_PX`.
- So type-check. Nao testado no 2133. Reverter: frontend/src/main.rs.
- Tela cheia agora ocupa a tela inteira (sem tarjas; estica um pouco se a tela nao for 16:9). `-1` mantem proporcao/1:1.
- Janela do rdesk (`app-j2me`): o quadro agora preenche toda a area da janela (canvas largo) ou escala mantendo a proporcao (240x320), em vez de ficar com tarjas. Nao compilado aqui (impl com cfg x86); revisado a mao.
## Parte 4 — draw_regiao: linha opaca = copia direta
- `grafico.rs`: para trans 0/1, se a linha de origem e toda opaca (testa pontas e depois AND dos pixels), usa `copy_nonoverlapping` (rep movs) em vez do laco por pixel. PC: paint 0,371 -> 0,286 ms/q (inclui ~0,23 de hash do teste). Hash dos quadros identico; 54 testes ok. Nao medido no 2133.
## Parte 5 — caches da VM em tabela hash
- `tab.rs` (novo): hash de enderecamento aberto; os 6 caches de `vm.rs` (inv/cls/str/sub/slot/est) deixam de ser `BTreeMap` (~190 instr por busca, 185 mil buscas em 150 quadros). PC: VM 0,391 -> 0,307 ms/q (-21%); hash dos quadros identico; 54 testes ok. Nao medido no 2133.
- `/tmp/j2me.fps` agora tambem mostra `fb=LxA jogo=LxA` (tamanho do framebuffer e da area do jogo): em tela cheia os dois devem ser iguais.
- Binario i686 recompilado e incluido (pkg/j2me/rootfs/usr/bin/j2me e out/j2me; rustc 1.75 + build-std). Teste da logica de tela cheia com fb falso: 1280x720/1280x768/1024x600 = 0 pixels pretos; rodando o binario real (-w, PC): emu=62 render=62.
- rdesk: `AbrirRom`/`AbrirCom` montavam `j2me CAMINHO` sem aspas; o shell separa por espacos, entao jars com espaco no nome (ex.: Bounce Tales [...]) nao abriam em tela cheia. Agora o caminho vai entre aspas (rdesk compila para i686).
## Parte 6 — modo de video menor (60 fps no 2133)
- A VRAM do 2133 aceita ~65 MB/s: 1280x720x4 = 3,7 MB/quadro = ~17 fps (bate com os 15-20 fps medidos). `j2me` em tela cheia agora troca (ioctl 0x46F1, como o xrandr) para o MENOR modo da lista com largura/altura >= canvas (568x320) quando a tela atual tem > 320k pixels; o painel estica e o jogo preenche a tela. Restaura o modo ao sair. `-n` desliga a troca. `/tmp/j2me.fps` mostra `fb=` (modo usado).
- Binario i686 recompilado e incluido. Nao testado no 2133 (depende de o painel/driver esticar modos menores).
## Parte 7 — comparacao de linhas
- `mostrar`: `src != old` virava memcmp do compiler_builtins (byte a byte, ~700 KB/quadro). Agora um passe em u32 que ja acha o 1o/ultimo pixel diferente. Teste no PC (fb falso, 3 modos, 60 quadros aleatorios): atualizacao incremental == render completo. Binario recompilado.
