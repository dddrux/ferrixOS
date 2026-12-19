# 81 — Terminal grafico (rdesk): editor de linha do tty, rolagem, cd/prompt reais
## Problema
O terminal so tinha digitar/apagar no fim da linha. Faltava o que o tty tem: setas/Home/End/Del, historico, Tab, Ctrl+A/E/U/K/W/L/C. Alem disso: largura fixa de 96 colunas (ignorava a janela), sem rolagem, saida cortada em 4 KiB, acento virava `??`, prompt fixo `live@ferrix:~$`, `cd` sem argumento / `cd ~` / `cd -` nao funcionavam.
## Mudou
- `pkg/app-terminal/src/lib.rs` (reescrito; logica pura em `Term`, testada no PC):
  - **Edicao**: esq/dir, Home/End, Del, Backspace no cursor, Ctrl+A/E (inicio/fim), Ctrl+U/K/W (apagar), Ctrl+L (limpar), Ctrl+C (`^C`, abandona a linha). Linha ate 127 chars.
  - **Historico**: cima/baixo (16 ultimas, sem repetir seguidas, guarda o que se digitava).
  - **Tab**: 1a palavra = comandos do shell (`COMANDOS`, copia de `shell::COMMANDS`); resto/`caminho/` = arquivos e pastas (prefixo comum ou lista, como o tty; pastas terminam em `/`).
  - **Rolagem**: PgUp/PgDn e roda do mouse (96 linhas logicas). Volta ao fim ao digitar/Enter.
  - **Quebra pela largura da janela** ao desenhar (maximizar/redimensionar reflui o texto); cursor em barra, entrada longa quebra em varias linhas.
  - **Prompt real** (`usuario@ferrix:~/pasta$`, `#` para root; verde/azul como no tty) a partir de `getcwd`/`getuid`.
  - **cd**: `cd`, `cd ~`, `cd ~/x`, `cd -`, aspas; erro mostra a pasta pedida. Vale para o processo (proximos comandos herdam).
  - **Saida** de comandos ate 32 KiB (antes 4 KiB). UTF-8: `ç ã é` viram `c a e` (antes `??`), outros simbolos = 1 `?`.
- `pkg/libferrix/src/sys.rs`: `getcwd` (syscall 183) e `getuid` (24).
## Testar
`cargo test -q -p app-terminal` (6 testes: edicao, historico, quebra/rolagem, UTF-8/prompt, Tab) e `make`. No terminal (VIS): setas/Home/End/Del no meio da linha, cima/baixo, Tab em `ca`/`ls /e`, PgUp/PgDn/roda, Ctrl+C/L/U, `cd`, `cd -`, `dmesg` (saida longa), maximizar a janela.
## Nao coberto / riscos
- Cores ANSI (`ESC[..m`) continuam descartadas; saida so aparece ao fim do comando (nao em tempo real); comando longo trava a GUI ate terminar (~8 s); programas interativos (editores, `top`) nao rodam; sem copiar/colar nem selecao com mouse; `history` do tty nao e compartilhado.
- `Term` ficou ~13 KB (antes ~5 KB) e ha um buffer estatico de 32 KiB (BSS): 8 slots de app => ~100 KB a mais na memoria do rdesk. Nao compilado em i686 nem testado no QEMU/2133 (so `rustc --test` da logica e typecheck da UI com stubs da libferrix).
