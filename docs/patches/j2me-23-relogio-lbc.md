# j2me-23 — LBC: lag e pause sozinho (relogio virtual)
- Causa: `System.currentTimeMillis` somava +1 ms por chamada. A thread `s.run` do LBC faz espera ocupada lendo o relogio, entao o relogio andava ~22 000 ms por quadro (devia ser ~16) e ela gastava os 400 mil passos de cada quadro.
  - Lag: VM no PC 2,585 ms/q -> 0,005 ms/q.
  - Pause: o jogo via saltos de ~22 s entre quadros e abria o menu RESUME/EXIT sozinho (era o "NAO corrigido" do j2me-22).
- `nativos.rs` `agora`: dentro de fio o relogio so anda pelo host (dt real). Mais de 32 leituras na mesma fatia = espera ocupada, o fio cede (`dormir(1)`) ate o proximo quadro. Fora de fio (startApp) continua +1 por leitura.
- `vm.rs`: campos `leituras` (contador por fatia) e `em_fio` agora `pub`.
- `examples/diag.rs`: roda N quadros sem teclas, salva capturas em /home/claude/diag e mostra o que cada fio faz.
- Verificado no PC: tempo +16/quadro, titulo -> toque -> cidade/tutorial sem pause; `cargo test -p j2me --lib`: 56 ok. Nao testado no HP 2133.
- Reverter: restaurar `agora` em nativos.rs e tirar `leituras` de vm.rs.
