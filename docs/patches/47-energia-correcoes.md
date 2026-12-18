# 47 — Correções de Reiniciar / Desligar / "Suspender" (g07)
**Achado (revisão de código; não reproduzido):** (a) o item "Suspender" só apagava a tela (tela preta até tecla/mouse); S3 real não existe (power.rs). O nome enganava. (b) `power()` do rx mandava parar o GBA mas não esperava o filho morrer, nem a cópia para o pendrive terminar; (c) se o kernel recusasse o reboot/poweroff, o rx ficava preso em "Desligando...".
**Mudou:** pkg/openbox/src/janelas.c: menu "Suspender" → "Apagar a tela" (comportamento igual). pkg/openbox/src/entrada.c `power()`: desenha a tela de aviso primeiro, para o GBA e espera (gba_wait), espera a cópia em andamento (WNOHANG, ~5 s), faz sync (36) e, se a syscall 88 devolver erro, volta à tela normal.
**Arquivos:** pkg/openbox/src/{janelas,entrada}.c
**Testar:** rx compila aqui. (VIS) Desligar/Reiniciar com GBA aberto e com cópia para o pendrive em andamento; "Apagar a tela" acorda com tecla/mouse.
**Não coberto:** suspensão S3 de verdade (precisa retomada em modo real, não feito); reboot/poweroff seguem liberados a qualquer usuário (o rx roda como live).
