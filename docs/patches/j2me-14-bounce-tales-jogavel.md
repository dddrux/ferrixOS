# j2me-14 — Bounce Tales jogavel
- Causa: `vm.rs` getfield/putfield resolvia o campo pela classe em tempo de execucao. A classe `k` (extends `f`) redeclara `short a`, que sombreava `f.a:S`; o carregador do nivel (`f.a([Lf;)V`) lia o campo errado -> AIOOBE, lista do mundo nula, NPE em `b.b()` todo quadro.
- Correcao: o campo e resolvido a partir da classe da referencia do constant pool (JVMS 5.4.3.2), com fallback na classe do objeto.
- `vm.rs`: com `tracar`, excecoes lancadas tambem entram em `contagem` (`!Exc em Classe.metodo@pc`). `rodar.rs`: env `WIN=n` (janela da contagem com `CLR`).
- Verificado no PC (headless): fase 1 desenha terreno, bola, ovos; esquerda coleta ovo (1/30), camera rola, cronometro anda. Dialogo inicial fecha com FIRE/softkey esquerda (-6) repetidos; direita (-7) abre menu de pausa.
- Falta: acentos aparecem como `?` (fonte so ASCII); testar no `./teste.sh` (VIS).
