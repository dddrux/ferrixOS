# j2me-20 — telas de alto nivel (Form/List/Alert/TextBox) + mais FPS
- `rt/src/javax/microedition/lcdui/*.java` (compilados em `src/rt.jar` por `rt/build.sh`): `Screen` (base, estende Canvas, entao o host ja entrega teclas/softkeys), `Alert`/`AlertType` (timeout, OK/FIRE fecha e volta ao `next`), `List` (IMPLICIT/EXCLUSIVE/MULTIPLE, SELECT_COMMAND), `Form` + `Item`/`StringItem`/`TextField`/`ChoiceGroup`/`Gauge`/`ImageItem`/`Spacer` (foco, rolagem, ItemStateListener, ItemCommandListener), `TextBox` (digitos), `Ticker`, `Choice`.
- `api.rs`: `Display.setCurrent(Alert, Displayable)`, `Screen.ferrixListener()` (le o CommandListener do Displayable).
- FPS (`vm.rs`): pool de constantes em `Rc` (antes cada invoke clonava 3-4 `Rc<str>`), `getfield/putfield/getstatic/putstatic` consultam o cache sem clonar o pool. PC: lbc VM 2,18 -> 1,39 ms/q (-36% desde o patch 108); Bounce Tales sem mudanca (domina o desenho). Hash dos quadros identico.
- Testes: 56 ok (`telas_form_list_alert`, fixture `tests/ui.jar` de `tests/UiT.java`). `rt/stubs/` so serve ao javac.
## Limites
- Telas desenhadas com fonte/cores simples; TextField/TextBox so aceitam digitos (sem multitoque de letras). `CustomItem`, `DateField` continuam stubs. Nao visto em tela (so logica); binario i686 nao recompilado.
