# hda2133 (ESQUELETO)

Driver de áudio Rust `no_std` (sem `alloc`, sem dependências) para o **HP 2133**, no mesmo
molde do `viachrome9`: o kernel só implementa o trait `Hal`.

Alvo (a confirmar com `probe` no hardware real): controlador HD Audio da VIA (PCI `1106:3288`)
+ codec Analog Devices `11D4:194A`, que é o que o INF do `sp38873.exe` (`ADIHdAud.inf`) lista
para as placas HP (subsystem `103C:30xx`).

## Estado

| Parte | Estado |
|---|---|
| `Hal` (PCI, `map_phys`, `dma_alloc`, `delay_us`) e `probe` | pronto, testado com Hal falso |
| `Controller::init` (BAR0, MMIO, MEM+BUSMASTER) e `reset` | escrito, **não validado em hardware** |
| `pcm::Format::encode` (registrador FMT) | pronto, testado |
| `regs`, `corb::verb`, constantes de verbs | pronto |
| CORB/RIRB (`corb::Rings`) + comando imediato (`Rings::imediato`, sem DMA) | pronto, testado com controlador simulado, **não validado em hardware** |
| Descoberta do codec e roteamento até o DAC (`codec::Codec::discover`, `enable_output`) | pronto, testado com codec simulado, **não validado em hardware** |
| Stream de saída: DMA cíclico com BDL (`stream::OutputStream`) | pronto, testado com controlador simulado, **não validado em hardware** |
| Gerador de seno em ponto fixo, sem FPU (`pcm::fill_sine`) | pronto, testado |
| GPIO do codec (`Codec::set_gpio`) | pronto (verbs testados; qual GPIO liga o amp do 2133 é desconhecido) |
| `Audio::start` / `tone` / `stop` (tudo de uma vez) | pronto, testado de ponta a ponta no simulador |
| Volume/mudo (`Codec::set_volume`, `Audio::set_volume`) | pronto, testado no simulador |
| Detecção de fone + chaveamento alto-falante/fone (`poll_jack`) | pronto, testado no simulador (só fone no mesmo DAC do alto-falante) |
| Entrada: microfone → ADC → stream de captura (`start_input`, `input_buffer`) | pronto, testado no simulador |
| Interrupções: `irq_enable` / `irq_handle` (o kernel precisa registrar o handler) | pronto, testado no simulador |
| Mixer com várias fontes, S/PDIF, vários streams ao mesmo tempo, energia (D3) | **não feito** |

## Integração (checklist)

1. Implemente `Hal`: `pci_read32/pci_write32` (0xCF8/0xCFC), `map_phys` sem cache,
   `dma_alloc` (física contígua, zerada, alinhada) e `delay_us`.
2. Atalho: `Audio::start(&mut hal, Format::CD)?.tone(&hal, 440, 8000)`. Passo a passo: `probe` → `Controller::init` → `reset` (bitmask de codecs em `STATESTS`) → `Rings::imediato()` (ou `Rings::init`) → `Bus { r, c, h, cad }` → `Codec::discover` → `enable_output(tag, fmt)`.
3. Sem `#[panic_handler]` no crate; o kernel fornece o seu. Sem `panic!`/`unwrap` na biblioteca.

## Segurança do hardware

Comece só lendo registradores (`GCAP`, `VMAJ`, `STATESTS`) e logando na serial.
