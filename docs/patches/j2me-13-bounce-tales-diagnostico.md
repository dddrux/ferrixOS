# j2me-13 — Bounce Tales: diagnostico (NAO CORRIGIDO)
## Estado
Menu do Bounce Tales funciona. Dentro da fase so aparece o fundo (parallax + HUD); **chao/terreno, bola e objetos nao aparecem**. Bug ainda aberto. Este patch so traz ferramentas de diagnostico + este roteiro.
## O que mudou (so diagnostico, comportamento do jogo igual)
- `examples/rodar.rs`: imprime no fim `fios`, `capturadas`, `ausente`, `saida`; env novos `MS=ms` (ms por quadro, padrao 16), `CLR=n` (zera `saida`, liga contagem de nativos no quadro n e imprime a contagem 2 quadros depois).
- `examples/zipchk.rs`: confere zip/inflate de todas as entradas (`/tmp/names.txt` = nomes).
- `vm.rs`: `Vm::dbg_fios()` (metodo@pc de cada thread) e `Vm::tracar` + `Vm::contagem` (conta chamadas nativas por `cls.nome desc`; desligado por padrao).
## Como reproduzir (PC, sem tela)
`KEYS=30:-5,60:-5,90:-5 DUMP=110,300 cargo run -p j2me --example rodar -- "extras/Bounce Tales ... .jar" 300` (3x FIRE = Novo jogo > capitulo 1 > fase). `/tmp/q110.ppm` mostra o quadro. Teclas: FIRE=-5, esq=-3, dir=-4, cima=-1. Instalar `openjdk-21-jdk-headless` da `javap` para ler o bytecode (classes ofuscadas a..s).
## O que ja foi descartado
- Zip/inflate: as 183 entradas do jar batem com o Python (crc e tamanho).
- Recursos: `/a /b /be /bf /bu /bv`, `.mid`, `lang.pt-BR` abrem sem erro (`/b`=8759 bytes e aberto varias vezes).
- Excecoes: so `RecordStoreNotFoundException` em `o.a(String)` (RMS vazio, normal). Nenhum metodo ausente.
- Tempo: `MS=50` da quadros identicos. Thread unica `o.run` (laco principal, `Thread.sleep(1)`) esta viva.
- Opcodes de shift/conversao/rem/dup revisados em `vm.rs`: corretos (falta `dup2_x2`=94, raro).
- Mapeamento das 8 transformacoes de `draw_regiao` confere com MIDP.
## Pistas (onde continuar)
1. Por quadro de fase: ~38 `drawRegion` (todos o parallax, imagem 145x201), ~40 `fillRect` (gradiente do ceu), 4 `setClip`, HUD. **Zero** chamadas de desenho do mundo.
2. O jogo usa `DirectGraphics.fillPolygon([II[IIII)V` (Nokia) — provavelmente o terreno. Em 59 quadros `getDirectGraphics` foi chamado 59x e `fillPolygon` **0x**: descobrir por que o ramo de desenho do mundo nao roda (estado do nivel vazio? carga do nivel falhou sem excecao?).
3. Os `Vector` do jogo (`o.a`, `o.b`) so recebem `size()` (118x), nunca `elementAt`: listas de entidades vazias.
4. Nivel carregado por `b.g(int)` (maquina de estados de telas) e `o.a(int)` -> `DataInputStream` de `"/"+nome`. Ler `b.class` (31 KB) a partir dos usos de `DataInputStream.read*` para ver o que a carga espera (ex.: `skipBytes`, `mark/reset`, `readUTF`, `read([BII)` parcial).
5. Menor: acentos aparecem como `?` (fonte embutida sem Latin-1: "Cap?tulo", "Pontua??o").
## Limites
Compila e passa nos testes headless. Nada verificado no jogo em tela. (VIS)
## Falta
Corrigir o desenho da fase (terreno/bola); acentos na fonte; depois testar no `./teste.sh` (J2ME).
