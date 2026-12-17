# 22 — LOG.TXT completo e sistema instalado persistente
**Data:** 2026-12-16 · **Zip:** patch-22.zip (aplicar depois do 21) · **Plano:** fora do PLANO.md

## Problema
Log de 8 KiB por boot (FERRIX.LOG); home só salva em sync/comando/desligar; o instalado só guardava /home e /root e o Instalador criava HOME vazia.
## Solução — como funciona
- `LOG.TXT` (8 MiB, circular): console do kernel + eventos com tempo (boot, login, shell, exec, exit, criar/apagar/renomear/mkdir, energia). Buffer de 32 KiB; `klog::poll` (syscall, espera de tecla, loop do tty) grava a cada ~2 s. Comandos com `wifi`/`passwd` registram só o nome.
- `poll` também salva o HOME alterado a cada ~10 s. Redirecionamento do shell agora é salvo após a escrita.
- Instalado (marca `FXIN`): `vfs::persisted` cobre a árvore toda, menos /proc /dev /tmp /mnt /roms /boot, /etc/os-release, /etc/issue. O Instalador copia a árvore atual (`home::clone_to`).
## Arquivos
kernel/src/{klog,vfs,home,installer,shell,syscall,task,tty,keyboard,diag}.rs, kcore/src/fat.rs, tools/{mkimage,ler-log.sh}, install.sh
## Testado de fato
`make test` OK. QEMU: liveboot → instalar em 2º disco (chamada direta da função do instalador, não pela janela) → reiniciar pelo disco instalado; /etc e /var persistiram e o LOG.TXT registrou. Não testado no HP 2133 nem em sessão gráfica.
## Riscos e limites
Pendrive antigo precisa ser regravado (o arquivo mudou de nome). Arquivo padrão apagado no instalado volta no boot. Padrões salvos não são atualizados por versões novas. ROMS não é copiada pelo Instalador. Gravações pela BIOS podem causar pequenas pausas. Puxar o pendrive perde até ~10 s.
## Como reverter
Reaplicar os arquivos do zip 21 / originais.
