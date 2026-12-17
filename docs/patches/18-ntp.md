# 18 — Internet 2: hora pela rede (parcial)
**Data:** 2026-12-16 · **Zip:** patch-18.zip (depois de 17b, 17c, 17d) · **Plano:** P18 (TLS e pkg online pendentes)

## Problema
O relógio dependia só do CMOS.
## Causa
Não havia cliente NTP nem gravação do RTC.
## Solução — como funciona
`knet::Stack::ntp_query` envia SNTP (porta local 40123) e só aceita resposta do servidor consultado, modo 4, stratum 1–15, com o mesmo identificador. `kcore::clock::civil` converte para data e `rtc::set` grava o CMOS (UTC). Comando `sudo ntp [servidor]` (padrão pool.ntp.org), no console de texto.
## Arquivos
`knet/src/stack.rs`, `knet/tests/net.rs`, `kcore/src/clock.rs`, `kernel/src/{rtc,net,shell}.rs`, docs.
## Como testar
`cargo test -q -p knet -p kcore`; com rede, Ctrl+Alt+F1: `sudo ntp` e `date`.
## Testado de fato
PC: resposta simulada e conversão de datas; kernel compila. **Não testado** em QEMU/2133 nem a gravação do CMOS.
## Riscos e limites
NTP sem autenticação. O CMOS passa a UTC (outro sistema que use hora local verá diferença). Sem sincronização automática.
## Como reverter
Restaurar os arquivos acima.
