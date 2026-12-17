//! tplink_wifi: base do driver Wi-Fi 802.11 para placas TP-Link (PCI/PCIe). `no_std`, sem hardware aqui dentro.
//! - `ids`: tabela PCI (as placas TP-Link usam chips Atheros/Ralink/Realtek; o ID PCI e o do chip, nao "TP-Link").
//! - `dot11`: monta Probe Request e le Beacon/Probe Response (SSID, canal, seguranca). Testado no PC.
//! - `phy`: trait que cada chip implementa (canal, TX, RX) + leitura segura do registrador de revisao.
//! - `scan`: varredura de canais sobre qualquer `Phy`.
//! ESTADO: identificacao + varredura logica prontas; o `Phy` real do chip (init do radio, DMA, firmware) ainda NAO existe.
#![cfg_attr(not(test), no_std)]
pub mod ids;
pub mod dot11;
pub mod phy;
pub mod scan;
pub mod ssb;
pub mod b43;
pub mod sprom;
pub mod phy_g;
pub mod ginit;
pub mod wa;
pub mod rx;
