# j2me-03 — java.util (Vector, Stack, Hashtable, Enumeration, Random) e Integer
**Data:** 2026-12-19 · **Zip:** patch-j2me3.zip · **Plano:** porte J2ME (CLDC 1.1 / MIDP 2.0) em Rust, crate `pkg/j2me`

## Estado da serie j2me
| Patch | Conteudo | Arquivos |
|---|---|---|
| 1 | inflate, leitor de .jar (zip), parser de .class | `inflate.rs`, `zip.rs`, `class.rs` |
| 2 | VM (carregador, heap mark-sweep, interpretador), java.lang basico, PrintStream | `vm.rs`, `nativos.rs` |
| 3 | java.util + Integer (este) | `vm.rs`, `nativos.rs`, `testes_col.rs` |
| 4 (proximo) | manifesto/JAD + ciclo de vida do MIDlet (`startApp/pauseApp/destroyApp`), `Thread`/`Runnable` | — |
| 5 | lcdui: `Display`, `Canvas`, `Graphics` (rasterizador software em buffer RGB, testavel no PC) | — |
| 6 | teclas/ponteiro -> `keyPressed/keyReleased/pointerPressed`, `RecordStore` (em /home), `Image` (PNG) | — |
| 7 | host no Ferrix (app do rdesk, janela 176x208/240x320 escalada) | — |

## Problema
Quase todo MIDlet usa `Vector`, `Hashtable`, `Random` e `Integer`; sem eles a VM falha em `SemMetodo` logo no `loadLevel()`/menu.
## Causa
O patch 2 so tinha java.lang e PrintStream. Colecoes precisam de armazenamento nativo (nao ha como escreve-las so com os .class embutidos, pois o JAR do jogo nao traz a CLDC).
## Solução — como funciona
- Nova variante de heap `Obj::Col { cls, v, k, p }`: `v` = elementos (Vector/Stack) ou valores (Hashtable); `k` = chaves (so Hashtable); `p` = posicao (Enumeration); Random guarda a semente em `v[0]` (`Valor::L`).
- O opcode `new` continua criando um `Obj::Inst`; o `<init>` nativo (`col_init`/`rnd_*`) **troca** o objeto por `Obj::Col` mantendo a classe (mesmo truque de `String`/`StringBuffer`). `cls_de` devolve a classe de `Col`, entao `invokevirtual/invokeinterface` resolvem os nativos pela cadeia de heranca (`Stack` herda os metodos de `Vector`).
- GC: `Col` e raiz-transitiva (marca `v` e `k`); `tamanho()` conta 16 bytes por entrada. `instanceof [..]` nao confunde mais `Col` com array.
- Classes novas em `BUILTIN`: `Enumeration` (usada como classe concreta do iterador-snapshot), `Vector`, `Stack`, `Hashtable`, `Random`, `NoSuchElementException`, `EmptyStackException`.
- `Integer` virou objeto de verdade (campo 0 = valor): `new Integer(I)`, `intValue`, `equals`, `hashCode`, `toString()`, `valueOf(String)`.
- Igualdade de chaves/elementos (`igual`): mesma referencia, `String` com mesmo texto, `Integer` com mesmo valor. Hashtable e busca linear (O(n)): suficiente para as dezenas/centenas de entradas de um MIDlet.
- `Random` e o LCG de 48 bits do JDK: mesma semente => mesma sequencia (`new Random(42).nextInt() == -1170105035`). Sem semente, usa `vm.tempo`.
- Metodos: Vector `addElement elementAt size isEmpty removeElementAt insertElementAt setElementAt removeAllElements removeElement indexOf contains firstElement lastElement elements`; Stack `push pop peek empty`; Hashtable `put get remove containsKey size isEmpty clear keys elements`; Enumeration `hasMoreElements nextElement`; Random `nextInt() nextLong nextFloat setSeed`.
## Arquivos
| Arquivo | O que mudou |
|---|---|
| `pkg/j2me/src/vm.rs` | `Obj::Col`, gc/tamanho/cls_de/instanceof, BUILTIN, padrao de `Integer`, `Vm::classe()` |
| `pkg/j2me/src/nativos.rs` | Integer, Vector/Stack/Enumeration, Hashtable, Random |
| `pkg/j2me/src/testes_col.rs` | 4 testes novos (novo) |
| `pkg/j2me/src/lib.rs` | registra o modulo de testes |
| `Cargo.toml`, `Cargo.lock`, `Makefile` | `pkg/j2me` no workspace + `make j2me-test` (o que `aplicar.sh` do patch 1 faz) |
## Como testar
`make j2me-test` (ou `cargo test -q -p j2me`): 19 testes.
## Testado de fato
No PC: 19/19 testes passam (15 antigos + 4 novos), incluindo valores de referencia do `java.util.Random` do JDK. Build `no_std` do crate (`cargo build -p j2me`) sem warnings. **Nao** testado: execucao de bytecode real usando essas classes (nao ha `javac` no ambiente; os testes chamam os nativos pela mesma rota `Vm::chamar`), nem no kernel/hardware.
## Riscos e limites
- Classe de usuario que **estende** `Vector`/`Hashtable` perde o armazenamento (o `<init>` herdado troca o objeto por `Col` e os campos da subclasse somem). Raro em MIDlets; resolver quando aparecer um caso real.
- `equals/hashCode` sobrescritos pelo usuario NAO sao chamados nas chaves do Hashtable (so referencia/String/Integer).
- `Enumeration` e snapshot (nao reflete mudancas feitas durante a iteracao).
- Sem `Long`, `Boolean`, `Character` como objetos, sem `Calendar/Date/Timer` ainda.
## Como reverter
Remover `testes_col.rs`, a linha `mod testes_col` e as arms de `procurar` acima de `// ---------- java.lang.Integer`; reverter as edicoes de `vm.rs`.
