# startup-som — som de inicialização do rdesk + áudio no teste.sh

**Mudou**
- `pkg/rdesk/src/main.rs`: ao abrir o desktop, 1x por boot (marca `/tmp/startup.ok`), roda `rdesk -s` como filho. O filho lê `/home/live/abertura.raw` (o .ogg enviado, PCM s16le estéreo 48 kHz, semeado por `tools/semente`, ver patch 52) e escreve em `/dev/dsp`; sem arquivo ou sem `/dev/dsp` sai calado. O rdesk colhe o filho no loop (`SOM_PID`). Não toca no modo instalador.
- `pkg/libferrix/src/sys.rs`: `write_n` (devolve bytes aceitos) e `dormir_ms` (nanosleep).
- `teste.sh`: liga HDA emulado (`-device intel-hda -device hda-duplex` + `-audiodev`) com o 1º backend existente (pipewire, pa, alsa, sdl, oss); `--sem-som` desliga.

**Observações**
- O kernel faz rampa de 1 s no início de cada abertura de `/dev/dsp` (`som.rs` FADE): o início entra suave de propósito. Volume = `/proc/volume` (padrão 30).
- Não compilado aqui (sem cargo). Rodar: `cargo test -q`, `make`, `./teste.sh`.

**Conferir (VIS)**: ouvir o som ao entrar no desktop; ver no FERRIX.LOG se há `som:` de erro (codec do QEMU pode não casar com o driver HDA).

**Extra — Makefile**: `make run` também liga o som (`QSOM`, autodetecta backend; `make run QSOM=` desliga); teste.sh repassa `QSOM`.

**Extra — ícone da Lixeira**: `oxygen.dat` só tem Lixeira em 32/48 px; na barra lateral do app Arquivos (caixa de 16) ela saía em 32 e estourava. `Tela::icone` (`libferrix/src/tela.rs`) agora reduz por amostragem quando só existe tamanho maior que a caixa. (VIS) conferir lixeira na barra lateral e nenhum outro ícone alterado.

**Extra — HDA no QEMU**: o log mostrava `som: hardware incompativel`. `hda2133::probe` só aceitava controlador com vendor VIA (0x1106); o `intel-hda` do QEMU é Intel (8086:2668, classe 0x0403). Agora aceita qualquer HDA de classe 0x0403, com a VIA tendo prioridade. Próximo erro possível: codec do QEMU (`hda-duplex`) no `codec.rs` — mandar as linhas `som:`/`hda:` do log.

**Extra — Bounce Tales lento no HP 2133**: o .jar abria na janela do rdesk (`j2me -w`): cada quadro (568x320x4 = 727 KB) ia para `/tmp/j2me.fb`, o rdesk relia o arquivo inteiro, escalava e repintava a janela. No 2133 isso estourava o quadro. Agora `.jar` (duplo clique e "Abrir com" > J2ME) roda em tela cheia como o GBA: `j2me CAMINHO` escreve direto no `/dev/fb0` (só linhas que mudaram, `dormir` sem tick de 10 ms, pula vídeo se estourar). A janela J2ME segue existindo no menu, mas "Abrir JAR..." também abre em tela cheia. Medir: `cat /tmp/j2me.fps` (meta emu=60). (VIS) no 2133.
