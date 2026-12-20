# j2me-04 — manifesto/JAD, ciclo de vida do MIDlet e Thread cooperativo
**Data:** 2026-12-19 · **Zip:** patch-j2me4.zip · **Plano:** porte J2ME (ver tabela em `j2me-03-java-util.md`)

## Problema
A VM so executava metodos soltos. Faltava abrir um `.jar`, achar o MIDlet, chamar `startApp/pauseApp/destroyApp` e suportar `Thread` (todo jogo tem um loop em `Thread` com `sleep`).
## Solução — como funciona
- `manifest.rs`: `Atributos::parse` (secao principal, continuacao com espaco, chaves sem diferenciar caixa), `mesclar` (o .jad vence o manifesto), `midlets()` (`MIDlet-N: nome, icone, classe`).
- `midlet.rs`: `listar(jar, jad)`; `Midlet::abrir(jar, jad, indice)` cria a VM, copia os atributos para `vm.props` (`getAppProperty`), instancia a classe (`Vm::novo_obj`, que roda `<clinit>` mas nao o construtor), mantem o objeto vivo em `vm.raizes` e roda `<init>()V`. Depois `iniciar()/pausar()/destruir()` chamam `startApp()V`, `pauseApp()V`, `destroyApp(Z)V`. `vm.destruido`/`vm.pausado` refletem `notifyDestroyed/notifyPaused/resumeRequest`.
- Thread **cooperativa**: `Thread.start()` cria um `Fio` com pilha de frames propria (usa `run()` da subclasse ou o do `Runnable` do construtor). O host chama `Midlet::passo(ms, passos)` (= `vm.avancar(ms)` + `vm.rodar_fios(passos)`): cada fio pronto roda ate `passos` instrucoes, em round-robin. `Thread.sleep(ms)` dentro de um fio cede e o fio so volta quando `vm.tempo >= acorda`; fora de fio apenas avanca o relogio virtual. O relogio (`vm.tempo`, ms) e do host: ele deve somar o tempo real a cada quadro. Fio com excecao nao tratada morre e escreve em `vm.saida`.
- GC: pilhas de todos os fios, o objeto Thread, `vm.raizes` sao raizes.
- Classes embutidas novas: `Thread`, `MIDlet`, `MIDletStateChangeException`. Nativos: `Thread.<init>(Runnable) start run sleep yield isAlive setPriority`; `MIDlet.notifyDestroyed notifyPaused resumeRequest getAppProperty platformRequest`.
## Arquivos
`pkg/j2me/src/{manifest.rs,midlet.rs,vm.rs,nativos.rs,lib.rs,testes_midlet.rs}`, `pkg/j2me/tests/{gerar.py,M.class,W.class,R.class,midlet.jar}`.
## Como testar
`make j2me-test` (25 testes). As classes de teste sao montadas por `python3 pkg/j2me/tests/gerar.py` (assembler minimo, sem javac): MIDlet `M` (estado em campo estatico), `W extends Thread` (3 iteracoes com `sleep(10)`), `R implements Runnable`.
## Testado de fato
No PC: 25/25 (6 novos: manifesto, listar jar+jad, ciclo de vida, getAppProperty, Thread com sleep, Thread(Runnable)). Bytecode real executado, mas montado a mao; **nao** testado com `.jar` de jogo de verdade, no kernel nem no 2133.
## Riscos e limites
- `Thread.join`, `currentThread`, `interrupt`, `synchronized`/`wait/notify` nao existem (monitorenter/exit sao ignorados pela VM sequencial; ok porque so um fio roda por vez, mas `wait()` falta).
- `rodar_fios` so pode ser chamado com a VM parada (fora de `chamar`).
- `fonte_jar` reabre o zip a cada classe carregada (lento para jars grandes): otimizar quando houver medicao.
- Sem `Timer/TimerTask`, `Display`, `Canvas` ainda (patch 5).
## Como reverter
Apagar `manifest.rs`, `midlet.rs`, `testes_midlet.rs`, `tests/{gerar.py,*.class,midlet.jar}` e reverter `vm.rs`/`nativos.rs`/`lib.rs`.
