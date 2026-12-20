# j2me-07 — ByteArray*Stream e Data*Stream (java.io)
**Data:** 2026-12-19 · **Zip:** patch-j2me7.zip · **Plano:** porte J2ME (serie em `j2me-03-java-util.md`)

## Problema
Jogos serializam o RMS e leem dados de recursos com `DataInputStream`/`DataOutputStream` sobre `ByteArray*Stream`. Nao existiam.
## Solução — como funciona
- `dados.rs`: `ByteArrayInputStream([B)`/`([BII)`, `DataInputStream(InputStream)` (`readBoolean readByte readUnsignedByte readShort readUnsignedShort readChar readInt readLong readUTF readFully(2) skipBytes`), `OutputStream` (`write(I)`, `write([B)`, `write([BII)`, `flush`, `close`), `ByteArrayOutputStream` (`toByteArray size reset`), `DataOutputStream(OutputStream)` (`writeBoolean writeByte writeShort writeChar writeInt writeLong writeUTF`).
- Big-endian como no Java; UTF = "modified UTF-8" (NUL vira C0 80, BMP em 1-3 bytes; > 65535 bytes -> `UTFDataFormatException`). Fim de dados -> `EOFException`.
- Estado em Rust (`vm.ext.fluxos` p/ leitura, `vm.ext.saidas` p/ escrita); o campo 0 do objeto e o indice. `DataInputStream`/`DataOutputStream` **compartilham** o estado do fluxo interno (ler pelo wrapper avanca o fluxo original). `read()/available()/skip()/close()` do patch 6 valem tambem para `ByteArrayInputStream`/`DataInputStream`.
- Novas excecoes: `EOFException`, `UTFDataFormatException`.
## Arquivos
`pkg/j2me/src/{dados.rs,testes_dados.rs,recursos.rs,lib.rs,vm.rs}`, `pkg/j2me/tests/{gerar.py,D.class,recursos.jar}`.
## Como testar
`make j2me-test` (43 testes). `D` (MIDlet-2 de `recursos.jar`) faz `new` de BAOS/DOS/BAIS/DIS pelo bytecode.
## Testado de fato
No PC: 43/43 (3 novos: ida e volta de todos os tipos + EOF, readFully/skip/reset/write parcial, MIDlet por bytecode). `cargo build -p j2me` ok. **Nao** testado: jogo real, desempenho no 2133.
## Riscos e limites
- Sem `mark/reset`, `readLine`, `writeChars/writeBytes`, `DataInput/DataOutput` como interfaces, `InputStreamReader`, `ByteArrayOutputStream.toString`. `DataInputStream` so envolve streams da VM (nao classes Java de usuario que estendem `InputStream`).
- Cada `new` aloca uma entrada em `vm.ext`; so `close()` de entrada libera os bytes (saidas ficam ate o fim do MIDlet; limite 8 MiB cada).
## Como reverter
Remover `dados.rs`, `testes_dados.rs`, `D.class`, as linhas `mod` em `lib.rs`, as entradas novas de `BUILTIN` e `"java/io/OutputStream"` do `padrao` em `vm.rs`, o campo `saidas` e voltar o fallback de `recursos::procurar` a `return None`.
