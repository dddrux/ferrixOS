//! Resposta do INT 13h AH=48h (EDD 3.0): em que barramento esta o disco.

/// `true` so quando a BIOS informa uma interface que NAO e USB. Sem a informacao, `false` (nao arriscar).
pub fn fora_do_usb(b: &[u8]) -> bool {
    if b.len() < 48 || u16::from_le_bytes([b[0], b[1]]) < 48 || u16::from_le_bytes([b[30], b[31]]) != 0xBEDD { return false }
    matches!(&b[40..44], b"ATA " | b"ATAP" | b"SATA" | b"SCSI" | b"SAS ")
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn interfaces() {
        let mut b = [0u8; 0x42];
        b[0] = 0x42; b[30] = 0xDD; b[31] = 0xBE;
        for (i, ok) in [(b"ATA     ", true), (b"SATA    ", true), (b"USB     ", false), (b"        ", false)] {
            b[40..48].copy_from_slice(i);
            assert_eq!(fora_do_usb(&b), ok);
        }
        b[40..48].copy_from_slice(b"ATA     ");
        b[0] = 0x1A; assert!(!fora_do_usb(&b));
    }
}
