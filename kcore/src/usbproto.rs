//! Protocolo USB puro (P19): pacotes SETUP, descritores, Bulk-Only Transport (CBW/CSW) e comandos SCSI de pendrive. Testavel no PC;
//! o kernel (`usb.rs`, EHCI) so move os bytes.
use alloc::vec::Vec;

/// Zero é o endereço padrão antes de SET_ADDRESS.
pub fn root_address(port: usize) -> Option<u8> {
    if port < 127 { Some(port as u8 + 1) } else { None }
}

#[test]
fn addresses_do_not_depend_on_disk_slots() {
    let mut used = [false; 128];
    for port in 0..127 {
        let addr = root_address(port).unwrap() as usize;
        assert!(addr != 0 && !used[addr]);
        used[addr] = true;
    }
    assert_eq!(root_address(127), None);
}

pub const GET_DESCRIPTOR: u8 = 6; pub const SET_ADDRESS: u8 = 5; pub const SET_CONFIG: u8 = 9;
pub const DT_DEVICE: u16 = 1; pub const DT_CONFIG: u16 = 2;
/// Pacote SETUP de 8 bytes (little endian).
pub fn setup(req_type: u8, req: u8, value: u16, index: u16, len: u16) -> [u8; 8] {
    let (v, i, l) = (value.to_le_bytes(), index.to_le_bytes(), len.to_le_bytes());
    [req_type, req, v[0], v[1], i[0], i[1], l[0], l[1]]
}
pub fn get_descriptor(kind: u16, idx: u8, len: u16) -> [u8; 8] { setup(0x80, GET_DESCRIPTOR, kind << 8 | idx as u16, 0, len) }
pub fn set_address(a: u8) -> [u8; 8] { setup(0x00, SET_ADDRESS, a as u16, 0, 0) }
pub fn set_config(c: u8) -> [u8; 8] { setup(0x00, SET_CONFIG, c as u16, 0, 0) }
/// BOT: GET MAX LUN (classe, interface) e Reset.
pub fn get_max_lun(iface: u8) -> [u8; 8] { setup(0xA1, 0xFE, 0, iface as u16, 1) }
pub fn bot_reset(iface: u8) -> [u8; 8] { setup(0x21, 0xFF, 0, iface as u16, 0) }
/// CLEAR_FEATURE(ENDPOINT_HALT) do endpoint `ep` (com bit de direcao).
pub fn clear_halt(ep: u8) -> [u8; 8] { setup(0x02, 1, 0, ep as u16, 0) }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DevDesc { pub class: u8, pub max0: u8, pub vid: u16, pub pid: u16 }
pub fn parse_device(d: &[u8]) -> Option<DevDesc> {
    if d.len() < 18 || d[0] != 18 || d[1] != 1 { return None }
    let max0 = d[7]; if !matches!(max0, 8 | 16 | 32 | 64) { return None }
    Some(DevDesc { class: d[4], max0, vid: u16::from_le_bytes([d[8], d[9]]), pid: u16::from_le_bytes([d[10], d[11]]) })
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Msc { pub config: u8, pub iface: u8, pub bulk_in: u8, pub bulk_out: u8, pub in_max: u16, pub out_max: u16 }
/// Procura no descritor de configuracao a interface de armazenamento em massa SCSI/Bulk-Only (08/06/50) e seus 2 endpoints bulk.
pub fn find_msc(cfg: &[u8]) -> Option<Msc> {
    if cfg.len() < 9 || cfg[1] != 2 { return None }
    let total = (u16::from_le_bytes([cfg[2], cfg[3]]) as usize).min(cfg.len()); let config = cfg[5];
    let (mut i, mut cur): (usize, Option<u8>) = (0, None);
    let (mut bi, mut bo): (Option<(u8, u16)>, Option<(u8, u16)>) = (None, None);
    while i + 2 <= total {
        let l = cfg[i] as usize; if l < 2 || i + l > total { break }
        match cfg[i + 1] {
            4 if l >= 9 => { if let Some(n) = cur { if bi.is_some() && bo.is_some() { return mk(config, n, bi, bo) } } bi = None; bo = None;
                cur = if cfg[i + 5] == 8 && cfg[i + 6] == 6 && cfg[i + 7] == 0x50 && cfg[i + 3] == 0 { Some(cfg[i + 2]) } else { None } }
            5 if l >= 7 && cur.is_some() && cfg[i + 3] & 3 == 2 => {
                let (a, m) = (cfg[i + 2], u16::from_le_bytes([cfg[i + 4], cfg[i + 5]]) & 0x7FF);
                if a & 0x80 != 0 { bi.get_or_insert((a, m)); } else { bo.get_or_insert((a, m)); }
            }
            _ => {}
        }
        i += l;
    }
    if let Some(n) = cur { if bi.is_some() && bo.is_some() { return mk(config, n, bi, bo) } }
    None
}
fn mk(config: u8, iface: u8, bi: Option<(u8, u16)>, bo: Option<(u8, u16)>) -> Option<Msc> {
    let (bi, bo) = (bi?, bo?); Some(Msc { config, iface, bulk_in: bi.0, bulk_out: bo.0, in_max: bi.1, out_max: bo.1 })
}

// ---- Wi-Fi USB Realtek RTL8188EUS (so identificacao; sem radio ainda) ----
/// IDs comuns do RTL8188EUS (Realtek e revendas TP-Link, D-Link, Elecom, Rosewill).
pub fn is_rtl8188eu(vid: u16, pid: u16) -> bool { matches!((vid, pid), (0x0BDA, 0x8179) | (0x0BDA, 0x0179) | (0x2357, 0x010C) | (0x2001, 0x3311) | (0x2001, 0x330F) | (0x056E, 0x4008) | (0x07B8, 0x8179)) }
/// Leitura de registrador (vendor request 0x05) dos chips Realtek USB.
pub fn rtl_read(addr: u16, len: u16) -> [u8; 8] { setup(0xC0, 0x05, addr, 0, len) }
pub const RTL_SYS_CFG: u16 = 0x00F0;
/// Revisao do silicio (bits 12..15 de SYS_CFG): 0 = A, 1 = B...
pub fn rtl_cut(sys_cfg: u32) -> char { (b'A' + (sys_cfg >> 12 & 15) as u8) as char }

// ---- Bulk-Only Transport ----
pub const CBW_LEN: usize = 31; pub const CSW_LEN: usize = 13;
pub fn cbw(tag: u32, data_len: u32, dev_to_host: bool, lun: u8, cdb: &[u8]) -> [u8; CBW_LEN] {
    let mut b = [0u8; CBW_LEN]; b[..4].copy_from_slice(b"USBC"); b[4..8].copy_from_slice(&tag.to_le_bytes()); b[8..12].copy_from_slice(&data_len.to_le_bytes());
    b[12] = if dev_to_host { 0x80 } else { 0 }; b[13] = lun & 15; b[14] = cdb.len().min(16) as u8; b[15..15 + cdb.len().min(16)].copy_from_slice(&cdb[..cdb.len().min(16)]); b
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Csw { pub tag: u32, pub residue: u32, pub status: u8 }
pub fn parse_csw(b: &[u8], tag: u32) -> Result<Csw, &'static str> {
    if b.len() < CSW_LEN || &b[..4] != b"USBS" { return Err("CSW invalido") }
    let c = Csw { tag: u32::from_le_bytes([b[4], b[5], b[6], b[7]]), residue: u32::from_le_bytes([b[8], b[9], b[10], b[11]]), status: b[12] };
    if c.tag != tag { return Err("CSW com tag errada") } Ok(c)
}

// ---- SCSI ----
pub fn inquiry() -> [u8; 6] { [0x12, 0, 0, 0, 36, 0] }
pub fn test_unit_ready() -> [u8; 6] { [0; 6] }
pub fn request_sense() -> [u8; 6] { [0x03, 0, 0, 0, 18, 0] }
pub fn read_capacity10() -> [u8; 10] { [0x25, 0, 0, 0, 0, 0, 0, 0, 0, 0] }
pub fn read10(lba: u32, n: u16) -> [u8; 10] { rw(0x28, lba, n) }
pub fn write10(lba: u32, n: u16) -> [u8; 10] { rw(0x2A, lba, n) }
pub fn sync_cache10() -> [u8; 10] { [0x35, 0, 0, 0, 0, 0, 0, 0, 0, 0] }
/// START STOP UNIT com LoEj=1, Start=0: ejeta (ejecao segura depois do sync).
pub fn eject() -> [u8; 6] { [0x1B, 0, 0, 0, 0x02, 0] }
fn rw(op: u8, lba: u32, n: u16) -> [u8; 10] { let (l, c) = (lba.to_be_bytes(), n.to_be_bytes()); [op, 0, l[0], l[1], l[2], l[3], 0, c[0], c[1], 0] }
/// READ CAPACITY(10) -> (ultimo LBA, bytes por bloco).
pub fn parse_capacity(d: &[u8]) -> Option<(u32, u32)> { if d.len() < 8 { return None } Some((u32::from_be_bytes([d[0], d[1], d[2], d[3]]), u32::from_be_bytes([d[4], d[5], d[6], d[7]]))) }
/// INQUIRY: (tipo de dispositivo, removivel, "fabricante produto").
pub fn parse_inquiry(d: &[u8]) -> Option<(u8, bool, alloc::string::String)> {
    if d.len() < 36 { return None }
    let t = |s: &[u8]| -> alloc::string::String { s.iter().map(|&c| if (32..127).contains(&c) { c as char } else { ' ' }).collect::<alloc::string::String>().trim().into() };
    Some((d[0] & 0x1F, d[1] & 0x80 != 0, alloc::format!("{} {}", t(&d[8..16]), t(&d[16..32])).trim().into()))
}
/// (sense key, ASC, ASCQ) de uma resposta REQUEST SENSE.
pub fn parse_sense(d: &[u8]) -> Option<(u8, u8, u8)> { if d.len() < 14 || d[0] & 0x7E != 0x70 { return None } Some((d[2] & 15, d[12], d[13])) }
/// Divide uma transferencia de `n` setores em pedacos de ate `max` setores (limite de 16 bits do READ/WRITE(10) e do buffer DMA).
pub fn chunks(lba: u32, n: u32, max: u32) -> Vec<(u32, u16)> { let (mut v, mut l, mut r) = (Vec::new(), lba, n); while r > 0 { let k = r.min(max.min(65535)); v.push((l, k as u16)); l += k; r -= k } v }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn setup_pacotes() {
        assert_eq!(get_descriptor(DT_DEVICE, 0, 18), [0x80, 6, 0, 1, 0, 0, 18, 0]);
        assert_eq!(get_descriptor(DT_CONFIG, 0, 255), [0x80, 6, 0, 2, 0, 0, 255, 0]);
        assert_eq!(set_address(5), [0, 5, 5, 0, 0, 0, 0, 0]); assert_eq!(set_config(1), [0, 9, 1, 0, 0, 0, 0, 0]);
        assert_eq!(get_max_lun(2), [0xA1, 0xFE, 0, 0, 2, 0, 1, 0]); assert_eq!(clear_halt(0x81), [2, 1, 0, 0, 0x81, 0, 0, 0]);
    }
    #[test] fn dispositivo() {
        let mut d = [0u8; 18]; d[0] = 18; d[1] = 1; d[7] = 64; d[8..10].copy_from_slice(&0x0951u16.to_le_bytes()); d[10..12].copy_from_slice(&0x1666u16.to_le_bytes());
        assert_eq!(parse_device(&d), Some(DevDesc { class: 0, max0: 64, vid: 0x0951, pid: 0x1666 })); d[7] = 7; assert_eq!(parse_device(&d), None); assert_eq!(parse_device(&d[..10]), None);
    }
    fn cfg(extra: &[u8]) -> Vec<u8> { let mut c = vec![9, 2, 0, 0, 1, 1, 0, 0x80, 50]; c.extend_from_slice(extra); let n = c.len() as u16; c[2..4].copy_from_slice(&n.to_le_bytes()); c }
    #[test] fn acha_pendrive() {
        let e = cfg(&[9, 4, 0, 0, 2, 8, 6, 0x50, 0, 7, 5, 0x81, 2, 0, 2, 0, 7, 5, 0x02, 2, 0, 2, 0]);
        assert_eq!(find_msc(&e), Some(Msc { config: 1, iface: 0, bulk_in: 0x81, bulk_out: 2, in_max: 512, out_max: 512 }));
        // endpoints em ordem inversa e interface HID antes (ignorada)
        let e = cfg(&[9, 4, 0, 0, 1, 3, 1, 1, 0, 7, 5, 0x81, 3, 8, 0, 10, 9, 4, 1, 0, 2, 8, 6, 0x50, 0, 7, 5, 0x03, 2, 0x40, 0, 0, 7, 5, 0x82, 2, 0x40, 0, 0]);
        assert_eq!(find_msc(&e), Some(Msc { config: 1, iface: 1, bulk_in: 0x82, bulk_out: 3, in_max: 64, out_max: 64 }));
        // UAS (proto 0x62) ou classe errada: nao serve
        assert_eq!(find_msc(&cfg(&[9, 4, 0, 0, 2, 8, 6, 0x62, 0, 7, 5, 0x81, 2, 0, 2, 0, 7, 5, 0x02, 2, 0, 2, 0])), None);
        assert_eq!(find_msc(&cfg(&[9, 4, 0, 0, 1, 8, 6, 0x50, 0, 7, 5, 0x81, 2, 0, 2, 0])), None);
        assert_eq!(find_msc(&cfg(&[9, 4, 0, 0, 2, 8, 6, 0x50, 0, 7, 5, 0x81])), None); // truncado: sem laco infinito
    }
    #[test] fn bot() {
        let c = cbw(0x11223344, 512, true, 0, &read10(0x01020304, 1));
        assert_eq!(&c[..4], b"USBC"); assert_eq!(&c[4..8], &[0x44, 0x33, 0x22, 0x11]); assert_eq!(&c[8..12], &512u32.to_le_bytes());
        assert_eq!((c[12], c[13], c[14]), (0x80, 0, 10)); assert_eq!(&c[15..25], &[0x28, 0, 1, 2, 3, 4, 0, 0, 1, 0]);
        let mut s = *b"USBS\x44\x33\x22\x11\0\0\0\0\0"; assert_eq!(parse_csw(&s, 0x11223344), Ok(Csw { tag: 0x11223344, residue: 0, status: 0 }));
        assert!(parse_csw(&s, 1).is_err()); s[0] = b'X'; assert!(parse_csw(&s, 0x11223344).is_err()); assert!(parse_csw(&s[..12], 0).is_err());
    }
    #[test] fn scsi() {
        assert_eq!(write10(0xFFFF_FFFE, 0x0100), [0x2A, 0, 0xFF, 0xFF, 0xFF, 0xFE, 0, 1, 0, 0]);
        assert_eq!(parse_capacity(&[0, 0x0F, 0xFF, 0xFF, 0, 0, 2, 0]), Some((0x000F_FFFF, 512)));
        let mut i = [b' '; 36]; i[0] = 0; i[1] = 0x80; i[8..14].copy_from_slice(b"Kingst"); i[16..24].copy_from_slice(b"DataTrav");
        assert_eq!(parse_inquiry(&i), Some((0, true, "Kingst DataTrav".into())));
        let mut s = [0u8; 18]; s[0] = 0x70; s[2] = 6; s[12] = 0x28; s[13] = 0; assert_eq!(parse_sense(&s), Some((6, 0x28, 0)));
        assert_eq!(chunks(10, 70000, 128).len(), 547); assert_eq!(chunks(10, 3, 128), vec![(10, 3)]);
        assert_eq!(chunks(0, 300, 128), vec![(0, 128), (128, 128), (256, 44)]);
    }
}

#[cfg(test)]
mod testes_rtl {
    use super::*;
    #[test]
    fn rtl8188eus() {
        assert!(is_rtl8188eu(0x0BDA, 0x8179) && !is_rtl8188eu(0x0BDA, 0x8176));
        assert_eq!(rtl_read(RTL_SYS_CFG, 4), [0xC0, 5, 0xF0, 0, 0, 0, 4, 0]);
        assert_eq!(rtl_cut(0x0000_1000), 'B');
    }
}

/// RTL8821CU em alta velocidade. Não misture endpoints de interfaces distintas.
#[derive(Debug, PartialEq, Eq)]
pub struct CuPipes {
    pub rx: u8,
    pub tx: [u8; 4],
    pub count: usize,
}

pub fn rtl8821cu(vid: u16, pid: u16, cfg: &[u8]) -> Option<CuPipes> {
    if (vid, pid) != (0x0bda, 0xc811) || cfg.len() < 9 || cfg[..2] != [9, 2]
        || cfg[5] == 0 || usize::from(u16::from_le_bytes([cfg[2], cfg[3]])) != cfg.len()
    { return None }
    let mut pipes = CuPipes { rx: 0, tx: [0; 4], count: 0 };
    let mut rest = &cfg[9..];
    let mut active = false;
    while !rest.is_empty() {
        let len = rest[0] as usize;
        if len < 2 || len > rest.len() { return None }
        let (d, tail) = rest.split_at(len);
        rest = tail;
        match d[1] {
            4 => {
                if active { break }
                active = len >= 9 && d[3] == 0 && d[5..8] == [255; 3];
            }
            5 if active => {
                if len < 7 { return None }
                if d[3] & 3 != 2 { continue }
                let ep = d[2];
                if ep & 15 == 0 || ep & 0x70 != 0 || d[4..6] != [0, 2] { return None }
                if ep & 128 != 0 {
                    if pipes.rx != 0 { return None }
                    pipes.rx = ep;
                } else {
                    if pipes.tx.contains(&ep) { return None }
                    *pipes.tx.get_mut(pipes.count)? = ep;
                    pipes.count += 1;
                }
            }
            _ => {}
        }
    }
    (pipes.rx != 0 && pipes.count > 0).then_some(pipes)
}

#[test]
fn cu_usb_high_speed() {
    let mut cfg = [9,2,53,0,1,1,0,128,1, 9,4,0,0,5,255,255,255,0,
        7,5,132,2,0,2,0, 7,5,5,2,0,2,0, 7,5,6,2,0,2,0,
        7,5,8,2,0,2,0, 7,5,135,3,64,0,1];
    let parse = |b: &[u8]| rtl8821cu(0xbda, 0xc811, b);
    assert_eq!(parse(&cfg), Some(CuPipes { rx: 132, tx: [5,6,8,0], count: 3 }));
    assert!(rtl8821cu(0xbda, 0x8179, &cfg).is_none());
    for n in 0..cfg.len() { assert!(parse(&cfg[..n]).is_none()); }
    for i in [14, 18, 20, 23, 25] {
        let mut bad = cfg;
        bad[i] = 0;
        assert!(parse(&bad).is_none());
    }
    cfg[34] = 5;
    assert!(parse(&cfg).is_none());
}
