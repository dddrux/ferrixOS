# vol-01 — volume por teclado
`kernel/src/input.rs` `kbd_scancode`: F10 (0x44) = `down`, F11 (0x57) = `up` em `som::command` (passo de 10, 0..100). Engole press/release dessas teclas (nao chegam mais aos apps). Nao compilado aqui (sem alvo i686): `make`. Se o Fn+F10/F11 do HP 2133 mandar outro scancode (hotkey ACPI), diga qual aparece em /dev/input.
