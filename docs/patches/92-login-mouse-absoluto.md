# 92 — Login: mouse absoluto (vmmouse) no modo teste
**Data:** 2026-12-19

Com `teste.sh` (`-machine vmport=on`) o kernel entrega o ponteiro como `EV_ABS` (0..65535), nao relativo. `Mouse::poll` em `pkg/lightdm/src/dm.rs` so tratava `EV_REL`, entao o cursor nao saia do lugar no login. Agora trata `ABS_X/ABS_Y` como o rdesk (escala para a tela e limita ao cursor). Hardware real (PS/2 relativo) segue igual.

NAO testado no QEMU: `./teste.sh` e mexer o mouse no login.
