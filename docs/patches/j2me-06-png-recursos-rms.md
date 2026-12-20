# j2me-06 — PNG, recursos do jar (InputStream) e RMS (RecordStore)
**Data:** 2026-12-19 · **Zip:** patch-j2me6.zip · **Plano:** porte J2ME (serie em `j2me-03-java-util.md`)

## Problema
Jogos J2ME carregam sprites em PNG de dentro do .jar e gravam recorde/progresso em `RecordStore`. Nada disso existia.
## Solução — como funciona
- `png.rs`: decodificador PNG sobre `inflate.rs` (zlib = pula 2 bytes). Tipos 0/2/3/4/6, profundidade 1/2/4/8/16, filtros 0-4, `tRNS`. Saida ARGB. Limites: 4096x4096 e 4 Mpixels. Entrelacado (Adam7) -> erro.
- `recursos.rs`: `Object.getClass()` (devolve um `Class` vazio), `Class.getResourceAsStream(nome)` (le do jar; "/a.png" e "a.png" sao a mesma raiz; inexistente -> `null`), `InputStream` (`read()`, `read(byte[])`, `read(byte[],int,int)`, `available`, `skip`, `close`; dados em `vm.ext.fluxos`, `close` libera). `Image.createImage(String)` (PNG do jar; erro -> `IOException`) e `Image.createImage(byte[],int,int)` (erro -> `IllegalArgumentException`).
- RMS: `RecordStore` (`openRecordStore closeRecordStore deleteRecordStore listRecordStores addRecord getRecord(2 formas) setRecord deleteRecord getNumRecords getNextRecordID getSize getSizeAvailable getName`) + excecoes `RecordStore{,NotFound,NotOpen,Full}Exception` e `InvalidRecordIDException`. Dados em `vm.ext.lojas` (Rust, nao no heap Java). Limite 1 MiB no total.
- Host (`midlet.rs`): `exportar_rms() -> Vec<u8>` (formato "J2RS" little-endian), `importar_rms(&[u8])` (chamar antes de `iniciar`; em erro nada muda), `rms_alterado() -> bool` (true se mudou desde a ultima chamada; use para saber quando gravar em disco). Jar fica em `Rc` (`vm.ext.jar`) e e compartilhado com o carregador de classes.
- `lcdui::procurar` agora repassa para `recursos::procurar` tudo que nao for lcdui (antes era `return None`).
## Arquivos
`pkg/j2me/src/{png.rs,recursos.rs,testes_recursos.rs,lcdui.rs,lib.rs,vm.rs,midlet.rs}`, `pkg/j2me/tests/{gerar.py,P.class,recursos.jar,rgba4.png,pal4.png,gray1.png}`.
## Como testar
`make j2me-test` (40 testes). `P` (MIDlet que usa createImage, getResourceAsStream e RecordStore) e os PNGs sao gerados por `gerar.py` (sem javac; PNG via zlib do Python).
## Testado de fato
No PC: 40/40 (6 novos: PNG RGBA com filtros 1-4, paleta 4 bits + tRNS, cinza 1 bit, PNG invalido, MIDlet de ponta a ponta com imagem+stream+RMS, persistencia export/import, erros). `cargo build -p j2me` ok. **Nao** testado: jogo real, desempenho no C7 do 2133, integracao no rdesk.
## Riscos e limites
- Sem `DataInputStream/DataOutputStream/ByteArray*Stream` (a maioria dos jogos serializa o RMS com eles: **proximo patch**). Sem `RecordEnumeration`, `RecordFilter/Comparator`, `getVersion/getLastModified`, listeners.
- Nome de recurso relativo (sem "/") e tratado como raiz do jar, nao como pacote da classe. `Class.getName` nao existe.
- Lojas RMS sao globais ao `Midlet` (nao por suite); abrir a mesma loja 2x da dois objetos independentes sobre os mesmos dados.
- PNG entrelacado nao suportado; imagens continuam sem ser liberadas (limite 16 Mpixels).
## Como reverter
Remover `png.rs`, `recursos.rs`, `testes_recursos.rs`, os arquivos novos de `tests/`, as linhas `mod` em `lib.rs`, o campo `ext` e as entradas novas de `BUILTIN`/`padrao` em `vm.rs`, e voltar `lcdui::procurar` ao `return None`; em `midlet.rs` voltar a `fonte_jar(jar)`.
