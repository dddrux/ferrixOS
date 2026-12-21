# j2me-23 — LBC: lag e pause sozinho (relogio virtual)
- Causa: `System.currentTimeMillis` somava +1 ms por chamada. A thread `s.run` do LBC faz espera ocupada lendo o relogio, entao o relogio andava ~22 000 ms por quadro (devia ser ~16) e ela gastava os 400 mil passos de cada quadro.
  - Lag: VM no PC 2,585 ms/q -> 0,005 ms/q.
  - Pause: o jogo via saltos de ~22 s entre quadros e abria o menu RESUME/EXIT sozinho (era o "NAO corrigido" do j2me-22).
- `nativos.rs` `agora`: dentro de fio o relogio so anda pelo host (dt real). Mais de 32 leituras na mesma fatia = espera ocupada, o fio cede (`dormir(1)`) ate o proximo quadro. Fora de fio (startApp) continua +1 por leitura.
- `vm.rs`: campos `leituras` (contador por fatia) e `em_fio` agora `pub`.
- `examples/diag.rs`: roda N quadros sem teclas, salva capturas em /home/claude/diag e mostra o que cada fio faz.
- Verificado no PC: tempo +16/quadro, titulo -> toque -> cidade/tutorial sem pause; `cargo test -p j2me --lib`: 56 ok. Nao testado no HP 2133.
- Reverter: restaurar `agora` em nativos.rs e tirar `leituras` de vm.rs.
## Parte 2 — 20 fps no 2133 (simulado)
- Diagnostico dos "8 fps": o LBC se limita a ~17 fps (15,6 no titulo) e no 2133 cada quadro mostrado passava de LENTO_MS (50 ms) por escrever 1280x720 (3,7 MB) na VRAM; a regra "nunca dois seguidos" mostrava 1 de 2 -> ~8.
- `frontend`: padrao agora e escala INTEIRA com no maximo `BUDGET_INT` = 400 000 px (LBC 320x240 -> 640x480, 1,2 MB/quadro). `-f` restaura tela cheia esticada. Sem type-check aqui (so i686 nightly).
- `host.rs`: `RITMOS` (LBC 84%) + `vm.ritmo`: escala `Thread.sleep` e `currentTimeMillis` (jogo ~1,19x mais rapido => ~20 fps; 100 = original). `MIN_ESPERA_MS` 10 -> 2 (o laco acordava com ate 10 ms de atraso).
- `examples/sim2133.rs`: modelo do laco do host com CPU = tempo do PC x K e VRAM = bytes/BW. Simulado (calibrado para dar ~7-8 fps antes): C7 10x/15x mais lento -> 640x480 mostra ~20 / ~16-19 fps; pior caso (todo quadro reescreve tudo) ~10 fps; C7 20x -> ~15. NAO medido no 2133 real; K e BW sao hipoteses.
- Se ainda ficar abaixo: mudar o ritmo em `RITMOS`, ou `BUDGET_INT` menor (ex. 307 200 ja e o 2x), ou ver `/tmp/j2me.fps` (emu x render).
