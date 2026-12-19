//! mkimage BOOT.bin KERNEL.bin SAIDA.img [MOD.ko ...] : monta a imagem (setor de boot + kernel flat + pacote de modulos externos).
//! Pacote: "FXMP", n, e n x [nome 24 bytes][tam u32][dados alinhados em 4]. O kernel o le em `__modpack` (logo apos o kernel, alinhado em 16).
use std::{env, fs, process::exit};
use kcore::fat::{format_header, Header, LABEL, NAME83};
/// Limite em setores a partir de 0x10000 (modo real so alcanca ate ~0x9F000). Padrao 0x99800 = 1100 setores; `FERRIX_KLIMIT` (hex, vem do Makefile) ajusta, no maximo 0x9F000.
fn max_kernel_sectors() -> usize {
    // modo alto (FERRIX_ALTO=1): o kernel fica acima de 1 MiB e so e limitado pelo inicio do pacote de dados
    if env::var("FERRIX_ALTO").map_or(false, |v| v == "1") { return kcore::datapack::LBA as usize - 1 }
    let l = env::var("FERRIX_KLIMIT").ok().and_then(|v| usize::from_str_radix(v.trim().trim_start_matches("0x").trim_start_matches("0X"), 16).ok()).unwrap_or(0x99800).clamp(0x11000, 0x9F000);
    (l - 0x10000) / 512
}
const MAX_PACK: usize = 0x8000;         // reserva do kernel.ld
// Particao 1 (FAT16, rotulo FERRIXLOG) com LOG.TXT pre-alocado e contiguo: o kernel grava nele por INT 13h (kernel/src/klog.rs).
const PART_LBA: u32 = kcore::datapack::PART_LBA; // 4 MiB: kernel + pacote de dados (rdesk, wall.jpg, firmware, .ko) cabem antes
const PART_SECTORS: u32 = 32768;        // 16 MiB: 8167 clusters => FAT16 valido
const SPC: u32 = 4;
const RESERVED: u32 = 4;
const NFATS: u32 = 2;
const FAT_SECTORS: u32 = 32;
const ROOT_ENTRIES: u32 = 512;
const LOG_BYTES: u32 = 8 << 20;

fn put16(b: &mut [u8], o: usize, v: u32) { b[o..o + 2].copy_from_slice(&(v as u16).to_le_bytes()) }
fn put32(b: &mut [u8], o: usize, v: u32) { b[o..o + 4].copy_from_slice(&v.to_le_bytes()) }

fn partition() -> Vec<u8> {
    let mut p = vec![0u8; PART_SECTORS as usize * 512];
    let bs = &mut p[..512];
    bs[..3].copy_from_slice(&[0xEB, 0x3C, 0x90]); bs[3..11].copy_from_slice(b"FERRIXFS");
    put16(bs, 11, 512); bs[13] = SPC as u8; put16(bs, 14, RESERVED); bs[16] = NFATS as u8; put16(bs, 17, ROOT_ENTRIES);
    put16(bs, 19, PART_SECTORS); bs[21] = 0xF8; put16(bs, 22, FAT_SECTORS); put16(bs, 24, 63); put16(bs, 26, 255); put32(bs, 28, PART_LBA);
    bs[36] = 0x80; bs[38] = 0x29; put32(bs, 39, 0x4658_4C47); bs[43..54].copy_from_slice(LABEL); bs[54..62].copy_from_slice(b"FAT16   ");
    bs[510] = 0x55; bs[511] = 0xAA;
    let clusters = LOG_BYTES / (SPC * 512);
    let mut fat = vec![0u8; FAT_SECTORS as usize * 512];
    fat[..4].copy_from_slice(&[0xF8, 0xFF, 0xFF, 0xFF]);
    for c in 2..2 + clusters { let v: u32 = if c == 1 + clusters { 0xFFFF } else { c + 1 }; put16(&mut fat, c as usize * 2, v) }
    for i in 0..NFATS { let o = ((RESERVED + i * FAT_SECTORS) * 512) as usize; p[o..o + fat.len()].copy_from_slice(&fat); }
    let root = ((RESERVED + NFATS * FAT_SECTORS) * 512) as usize;
    let e = &mut p[root..root + 32];
    e[..11].copy_from_slice(NAME83); e[11] = 0x20; put16(e, 26, 2); put32(e, 28, LOG_BYTES);
    let data = root + (ROOT_ENTRIES * 32) as usize;
    let h = format_header(Header { next: 1, wraps: 0, boots: 0 });
    p[data..data + 512].copy_from_slice(&h);                    // cluster 2 = inicio do arquivo = cabecalho
    p
}

fn main() {
    let a: Vec<String> = env::args().collect();
    if a.len() < 4 { eprintln!("uso: mkimage BOOT.bin KERNEL.bin SAIDA.img [@nome=arquivo ...] [MOD.ko ...]"); exit(2); }
    let mut boot = fs::read(&a[1]).expect("boot.bin");
    let mut kernel = fs::read(&a[2]).expect("kernel.bin");
    if boot.len() > 512 { eprintln!("mkimage: setor de boot com {} bytes (maximo 512)", boot.len()); exit(1); }
    boot.resize(512, 0);
    kernel.resize((kernel.len() + 15) & !15, 0);
    // argumentos "@nome=arquivo" vao para o pacote de dados (kcore::datapack, LBA fixo, fora do kernel); os demais sao modulos .ko
    let (dados, mods): (Vec<&String>, Vec<&String>) = a[4..].iter().partition(|x| x.starts_with('@'));
    let mut pack = b"FXMP".to_vec(); pack.extend_from_slice(&(mods.len() as u32).to_le_bytes());
    for p in mods.iter().copied() {
        let name = std::path::Path::new(p).file_stem().unwrap().to_string_lossy().to_string();
        if name.len() > 23 { eprintln!("mkimage: nome de modulo longo demais: {name}"); exit(1); }
        let d = fs::read(p).expect("modulo");
        let mut n = name.into_bytes(); n.resize(24, 0);
        pack.extend_from_slice(&n); pack.extend_from_slice(&(d.len() as u32).to_le_bytes()); pack.extend_from_slice(&d);
        pack.resize((pack.len() + 3) & !3, 0);
    }
    if pack.len() > MAX_PACK { eprintln!("mkimage: pacote de modulos com {} bytes (maximo {MAX_PACK})", pack.len()); exit(1); }
    kernel.extend_from_slice(&pack);
    let sectors = (kernel.len() + 511) / 512;
    let max = max_kernel_sectors();
    if sectors > max { eprintln!("mkimage: kernel+modulos com {sectors} setores (maximo {max})"); exit(1); }
    kernel.resize(sectors * 512, 0);
    boot[508..510].copy_from_slice(&(sectors as u16).to_le_bytes());
    boot[510..512].copy_from_slice(&[0x55, 0xAA]);
    boot[440..444].copy_from_slice(&0x4658_4C47u32.to_le_bytes());               // assinatura do disco
    // o log (FAT16 em PART_LBA) fica fora da MBR: o disco tem uma unica particao
    // particao unica (/ e /home): so a entrada na MBR; a imagem termina antes dela, entao regravar o pendrive preserva os dados
    boot[462] = 0x80; boot[463..466].copy_from_slice(&[0xFE, 0xFF, 0xFF]); boot[466] = kcore::home::KIND; boot[467..470].copy_from_slice(&[0xFE, 0xFF, 0xFF]);
    boot[470..474].copy_from_slice(&(PART_LBA + PART_SECTORS).to_le_bytes()); boot[474..478].copy_from_slice(&(2 * kcore::home::SLOT_SECTORS).to_le_bytes());
    let mut img = boot; img.extend_from_slice(&kernel);
    let blobs: Vec<(String, Vec<u8>)> = dados.iter().map(|x| { let (n, f) = x[1..].split_once('=').expect("use @nome=arquivo"); (n.to_string(), fs::read(f).unwrap_or_else(|e| { eprintln!("mkimage: {f}: {e} (rode `make userland`)"); exit(1) })) }).collect();
    let refs: Vec<(&str, &[u8])> = blobs.iter().map(|(n, d)| (n.as_str(), d.as_slice())).collect();
    let dp = kcore::datapack::build(&refs).unwrap_or_else(|e| { eprintln!("mkimage: pacote de dados: {e}"); exit(1) });
    if !refs.is_empty() {
        if img.len() > kcore::datapack::LBA as usize * 512 { eprintln!("mkimage: kernel invade o pacote de dados"); exit(1) }
        img.resize(kcore::datapack::LBA as usize * 512, 0); img.extend_from_slice(&dp);
    }
    img.resize(PART_LBA as usize * 512, 0);
    img.extend_from_slice(&partition());
    fs::write(&a[3], &img).expect("escrever imagem");
    println!("mkimage: {} setores ({} modulo(s) externo(s), {} item(ns) de dados com {} KiB), imagem de {} KiB", sectors, mods.len(), refs.len(), dp.len() / 1024, img.len() / 1024);
}
