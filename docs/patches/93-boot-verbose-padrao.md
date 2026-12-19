# 93 — Boot padrao mostra as unidades na tela
**Data:** 2026-12-19

A entrada "Ferrix Live" (e "US keyboard layout") do menu usava `quiet`, entao "Welcome to Ferrix ..." e as linhas "Starting/Started ..." so saiam na serial. Agora usam `verbose`: depois de "Loading initial modules ..." a tela mostra o banner e as unidades descendo (PCI, log, home, ROM, discos, FXDT, selftest, modulos) e o resumo final do `boot_report`, antes do login. `quiet` continua valendo na edicao do cmdline (tecla `e`) e na entrada de diagnostico.

NAO compilado aqui: `./teste.sh`.
