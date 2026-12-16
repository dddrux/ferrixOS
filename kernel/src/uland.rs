//! Programas de usuario embutidos (userland/rx, um binario so que escolhe o papel por argv[0]). `make userland` recompila e copia para rx.elf.
static RX: &[u8] = include_bytes!("rx.elf");
pub static BINS: [(&str, &[u8]); 7] = [("gba", include_bytes!("gba.elf")), ("rx", RX), ("startx", RX), ("rxserver", RX), ("rbox", RX), ("rxterm", RX), ("rxclock", RX)];
