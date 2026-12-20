# j2me-15 — J2ME roda DENTRO da janela do rdesk
- `j2me -w JAR` (frontend): sem /dev/fb0; grava o quadro em `/tmp/j2me.fb` (`[u32 contador][240*320 px]`, contador por ultimo) e le `/tmp/j2me.keys` (256 bytes, 1 = tecla pressionada por scancode; byte 0 != 0 = sair). Sem `-w` continua tela cheia.
- `libferrix::sys`: `spawn` (fork+execve), `terminou` (wait4 WNOHANG), `matar` (SIGKILL+wait). `Aplicativo::tecla_solta` (padrao vazio).
- `app-j2me`: a janela cria os arquivos, inicia o processo, `tick` le o quadro novo (so quando o contador muda) e `Mudou` repinta; `ativo()` = tick rapido. `Drop` mata o processo (cobre X, Alt+F4 e fechar por qualquer caminho).
- `rdesk`: duplo clique numa `.jar` e "Abrir com > J2ME" abrem/reaproveitam a janela J2ME; soltar tecla vai para a janela em foco (`tecla_solta`).
- Verificado: type-check do frontend, app-j2me e rdesk (cfg x86 trocado em copia). **NAO testado no Ferrix** (fork/execve no rdesk, /tmp, desempenho do quadro). (VIS)
- Se travar: sem `/usr/bin/j2me` novo (rode `make pkg-j2me`), ou kernel sem /tmp gravavel.
## Diagnostico (patch 16)
- `j2me -w` manda stdout/stderr para `/tmp/j2me.log`. Se o processo sair, a janela mostra "Terminou (codigo N)" + o log; sem log = binario antigo (rode `make pkg-j2me`). Falha de fork/execve tambem aparece na janela.
- `sys::terminou` agora devolve `Option<codigo>`.
## Patch 17
- Codigo 127 = execve falhou: o caminho fixo `/usr/bin/j2me` nao existe (o binario fica em /bin). `sys::spawn` agora, com nome sem `/`, tenta /bin, /usr/bin e /home/live (igual ao shell do kernel).
