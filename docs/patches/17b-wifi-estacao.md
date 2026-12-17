# 17b — Wi-Fi: estação WPA2 e senha no painel (parcial)
**Data:** 2026-12-16 · **Zip:** patch-17b.zip · **Plano:** P17b (rádio pendente)

## Problema
Sem Wi-Fi; no menu, rede protegida era conectada com senha vazia.
## Causa
Não há `Phy` real nem código entre `kwifi` e os quadros 802.11; `wifi_act` não pedia senha.
## Solução — como funciona
- `kwifi::sta::Sta`: auth aberta → associação (RSN CCMP/PSK) → 4-way (`eapol::Supp`) → `Up`. `rx(quadro)` devolve Ethernet; `send(ethernet)` cifra com CCMP (PN crescente, repetição descartada, GTK para broadcast). 3 s por etapa (`tick`). Deauth ou senha errada → `Failed`. Depois de `Up` ignora msg 1 (não troca chave nem zera PN).
- `pkg/openbox/src/senha.h`: rede protegida abre caixa de senha (8–63, mascarada; Enter/Esc) e escreve `connect\t<ssid>\t<senha>` em `/proc/wifi`.
## Arquivos
`kwifi/src/{sta,lib}.rs`, `kwifi/tests/sta.rs`, `pkg/openbox/src/{senha.h,entrada.c,wallpaper.c}`, `userland/rx.c`, `tests/senha_test.c`, `PLANO.md`, docs.
## Como testar
`cargo test -q -p kwifi` · `gcc -o /tmp/st tests/senha_test.c && /tmp/st` · `make -s`.
## Testado de fato
PC: AP simulado (conectar, dados, repetição, senha errada, tempo esgotado), lógica da senha, `rx.c` compila. Caixa não vista em QEMU/2133; `Sta` ainda não é usada pelo kernel.
## Riscos e limites
Só CCMP (AP misto com TKIP falha), sem QoS, fragmentos ou renovação de chave. PBKDF2 é lento: chamar fora do IRQ0. O `snonce` do driver precisa ser imprevisível. Sem adaptador a caixa não aparece.
## Como reverter
Restaurar os arquivos e apagar `sta.rs`, `senha.h` e os dois testes.
