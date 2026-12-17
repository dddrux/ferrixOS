//! kwifi: criptografia e handshake WPA2-PSK do Ferrix (no_std, sem alloc, sem hardware).
//! Parte 2/3 do Wi-Fi: SHA-1, HMAC, PBKDF2 (PSK), PRF/PTK, AES-128, key wrap (RFC 3394), CCM (CCMP) e o supplicant do 4-way handshake (EAPOL-Key).
//! Teste no PC: `cargo test -p kwifi`.
#![cfg_attr(not(test), no_std)]
pub mod crypto;
pub mod eapol;
pub mod sta;
