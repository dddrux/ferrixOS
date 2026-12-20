# j2me-19 — compatibilidade ampla + laco de execucao mais rapido
- Causa de "so roda Bounce Tales": a VM so tinha uma fracao da API Java. Classe ausente = erro fatal; metodo ausente (ex.: `Math.floor/ceil/round/pow/atan2/exp/log`) devolvia 0 em silencio.
- `vm.rs`: classe de API ausente (java/javax/com.nokia/siemens/...) agora vem de `src/rt.jar` (Java embutido) ou vira classe vazia (stub); metodos ausentes seguem como no-op. Novos opcodes `dup2_x2`, `jsr_w`. `Float`/`Double` guardam valor.
- `api.rs` (novo, consultado antes de `nativos`): Math (floor ceil round rint pow exp log atan atan2 asin acos, min/max/F/D), String (toCharArray toUpper/LowerCase replace lastIndexOf indexOf(II) equalsIgnoreCase concat getBytes valueOf*), StringBuffer (insert reverse setLength setCharAt deleteCharAt append(char[]) substring), Integer.toHexString/parseInt(radix), clone de arrays/objetos, Thread.currentThread/join, Float/Double parse/toString. `String.length/charAt` sem copiar a string (antes clonava a cada chamada).
- `rt/` (fonte Java) + `rt/build.sh` -> `src/rt.jar`: Boolean Character Long Short Byte, Timer/TimerTask, Date, Calendar, TimeZone, Connector (sem rede: lanca ConnectionNotFoundException), excecoes comuns.
- FPS: `passo` agora executa ate 4096 instrucoes num laco unico (antes: 1 chamada + `Result` por instrucao). Hash dos quadros identico. PC: lbc VM 2,18 -> 1,90 ms/q.
- Testes: 55 ok (novo `api_nova_rt_e_stub`, fixture `tests/api.jar` de `tests/ApiT.java`).
## Limites
- NAO recompilei o binario i686 (`rootfs/usr/bin/j2me`): rode o build do projeto (rustc nightly + build-std). Nao testado no 2133.
- Form/List/Alert/TextBox sao stubs (nao desenham): jogos que dependem desses menus ainda travam nesse ponto. Proximo passo.
- "Qualquer jogo" nao e garantido; so testei Bounce Tales, lbc.jar e a classe de teste.
