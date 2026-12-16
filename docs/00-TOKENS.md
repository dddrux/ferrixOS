# Como não gastar tokens (conta gratuita)

## Onde os tokens vão embora neste projeto
| Vilão | Custo | Solução |
|---|---|---|
| `target/` (~99 MB, 500+ arquivos) e `out/` (imagens 17 MB) | `ls`/`find`/`grep` varrem tudo | bloqueados em `settings.json`; nunca listar a raiz sem filtro |
| `rx.c` 49 KB, `img.h` 28 KB, `codec.rs` 25 KB, `tinygl` | 1 leitura = milhares de tokens | `Grep -n` + `Read offset/limit` |
| Código denso (linhas longas) | 100 linhas podem valer 3 KB | ler 40–60 linhas por vez |
| Explorar "para entender" | dezenas de leituras | `01-MAPA.md` já diz onde está cada coisa |
| `make test` com saída inteira | log enorme | `\| tail -15` |
| Respostas longas / reescrever arquivo | tokens de saída (mais caros) | `Edit` mínimo, resposta de 3–5 linhas |
| Conversa longa | contexto reenviado a cada turno | 1 tarefa = 1 conversa; `/compact` |

## Hábitos
1. **Pedido pequeno e específico.** Bom: "em `kernel/src/fd.rs` faça `lseek` aceitar SEEK_END em /proc". Ruim: "melhore o sistema de arquivos".
2. **Diga o arquivo.** Se você já sabe onde mexer, escreva o caminho no pedido → zero exploração.
3. **Uma tarefa por conversa.** Terminou? Nova conversa. Para continuar depois, cole só o trecho relevante de `05-ESTADO.md`.
4. **Peça "só o diff"/"só diga o que mudou".** Evita eco do código.
5. **Sem pedir revisão geral** ("revise tudo", "explique o projeto"). Use os docs.
6. **Erro de compilação**: cole só as 10–20 primeiras linhas do erro, não o log todo.
7. **Teste barato primeiro**: lógica em `kcore` + `cargo test -p kcore` (segundos, sem QEMU). QEMU só no fim.
8. **Antes de a cota acabar**: peça "salve o estado em `docs/05-ESTADO.md`" (5 linhas) e retome depois.

## Modelo de pedido (copie)
```
Arquivo: kernel/src/<x>.rs (função <y>)
Objetivo: <1 frase>
Verificar com: cargo test -q -p kcore   (ou make -s | tail -20)
Não leia nada além disso. Responda só com o resumo da mudança.
```

## Ordem de leitura sugerida para a IA
`CLAUDE.md` → (se precisar) `docs/01-MAPA.md` → arquivo alvo por trecho. `02`, `03`, `05` só sob demanda.
