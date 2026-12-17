# 35 — Ajustes: resolução persiste e largura mínima
**Problema:** a resolução confirmada ("Manter") não era gravada até outra mudança; com a janela na largura mínima (520) rótulos longos sobrepunham os botões.
**Solução:** `modo_fim(1)` chama `cfg_save()`; largura mínima do Ajustes = 600 (igual à padrão).
**Arquivos:** pkg/openbox/src/wallpaper.c · pkg/openbox/src/entrada.c
**Testar:** `make userland && make run`; Ajustes > Tela > Aplicar > Manter; reiniciar e conferir `res=` em `/home/live/.config/ferrix.conf`.
