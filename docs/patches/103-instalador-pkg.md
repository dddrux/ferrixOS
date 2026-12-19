# 103 - patch 6: instalador como pkg separado
**Mudou:** o crate `rdesk` ganhou o binario `instalador` (mesmo codigo; argv[0] terminando em "instalador" liga o modo instalador, como `rdesk -i`). `make pkg-instalador` gera `out/instalador` e `out/pkg/instalador.fpk` (`pkg/instalador`).
**Limite:** o app do instalador ainda esta linkado no `rdesk` (o boot "Instalar Ferrix" do lightdm continua usando `rdesk -i`). Tirar de vez do rdesk exige mexer em `est.inst`/`App::Inst`.
**Nao testado:** build i686 e boot no instalador.
