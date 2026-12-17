# 34 — Ajustes travando
**Causa provável:** `cfg_load()` lia `/proc/power` (rdmsr/EC) a cada abertura, clique na barra lateral e troca de resolução; se o sensor/EC não responde, o rx congela. Também: falha ao gravar `ferrix.conf` repetia mkdir+open a cada clique; "Sobre" abria "Atualizações" (id 5 em vez de 6).
**Solução:** `/proc/power` só é lido nas páginas Sistema/Energia; falha de gravação não repete; menu Sobre abre a página 6 e redesenha.
**Arquivos:** pkg/configuracoes/src/config.c · pkg/openbox/src/entrada.c
**Testar:** `make userland && make run`; abrir Ajustes e clicar em todas as páginas. **Não testado no 2133.**
