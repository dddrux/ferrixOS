//! ext2 somente leitura (blocos 1 KiB..64 KiB, inodes de 128+ bytes, sem extents). Generico sobre um leitor de bytes do disco.
//! Rejeita volumes com features incompativeis desconhecidas (journal ext3 e ok: so le o que esta em disco).
extern crate alloc;
use alloc::{string::String, vec, vec::Vec};
pub trait Dev { fn read(&self, off: u64, buf: &mut [u8]) -> bool; }
pub struct Fs<D: Dev> { pub dev: D, bsize: u32, ipg: u32, isize: u32, gdt_block: u32, pub label: String }
#[derive(Clone, Copy, Default, Debug)]
pub struct Inode { pub mode: u16, pub uid: u16, pub size: u64, pub mtime: u32, pub links: u16, pub blocks: [u32; 15] }
impl Inode {
    pub fn is_dir(&self) -> bool { self.mode & 0xF000 == 0x4000 }
    pub fn is_reg(&self) -> bool { self.mode & 0xF000 == 0x8000 }
    pub fn is_lnk(&self) -> bool { self.mode & 0xF000 == 0xA000 }
}
fn u32l(b: &[u8], o: usize) -> u32 { u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) }
fn u16l(b: &[u8], o: usize) -> u16 { u16::from_le_bytes(b[o..o + 2].try_into().unwrap()) }
const INCOMPAT_OK: u32 = 0x2;                                    // so FILETYPE nos dirents
impl<D: Dev> Fs<D> {
    pub fn mount(dev: D) -> Result<Self, &'static str> {
        let mut sb = [0u8; 1024];
        if !dev.read(1024, &mut sb) { return Err("read error") }
        if u16l(&sb, 56) != 0xEF53 { return Err("not ext2") }
        if u32l(&sb, 96) & !INCOMPAT_OK & !0x4 != 0 { return Err("unsupported ext2 features") }   // 0x4 = journal recovery needed: ignorado
        let log = u32l(&sb, 24); if log > 6 { return Err("bad block size") }
        let bsize = 1024u32 << log;
        let isize = if u32l(&sb, 76) >= 1 { u16l(&sb, 88) as u32 } else { 128 };
        let label = String::from_utf8_lossy(&sb[120..136]).trim_end_matches('\0').into();
        Ok(Fs { dev, bsize, ipg: u32l(&sb, 40), isize, gdt_block: if bsize == 1024 { 2 } else { 1 }, label })
    }
    fn blk(&self, n: u32, off: u32, buf: &mut [u8]) -> bool { self.dev.read(n as u64 * self.bsize as u64 + off as u64, buf) }
    pub fn inode(&self, ino: u32) -> Option<Inode> {
        if ino == 0 { return None }
        let (g, i) = ((ino - 1) / self.ipg, (ino - 1) % self.ipg);
        let mut gd = [0u8; 4];
        if !self.blk(self.gdt_block, g * 32 + 8, &mut gd) { return None }
        let mut r = vec![0u8; 128];
        if !self.dev.read(u32::from_le_bytes(gd) as u64 * self.bsize as u64 + i as u64 * self.isize as u64, &mut r) { return None }
        let mut blocks = [0u32; 15]; for (k, b) in blocks.iter_mut().enumerate() { *b = u32l(&r, 40 + k * 4) }
        Some(Inode { mode: u16l(&r, 0), uid: u16l(&r, 2), size: u32l(&r, 4) as u64 | if u16l(&r, 0) & 0xF000 == 0x8000 { (u32l(&r, 108) as u64) << 32 } else { 0 }, mtime: u32l(&r, 16), links: u16l(&r, 26), blocks })
    }
    fn ptr(&self, blk: u32, idx: u32) -> u32 { let mut b = [0u8; 4]; if blk == 0 || !self.blk(blk, idx * 4, &mut b) { 0 } else { u32::from_le_bytes(b) } }
    /// Bloco de disco do bloco logico `n` do arquivo (0 = buraco).
    pub fn bmap(&self, ino: &Inode, n: u32) -> u32 {
        let p = self.bsize / 4;
        if n < 12 { return ino.blocks[n as usize] }
        let n = n - 12;
        if n < p { return self.ptr(ino.blocks[12], n) }
        let n = n - p;
        if n < p * p { return self.ptr(self.ptr(ino.blocks[13], n / p), n % p) }
        let n = n - p * p;
        self.ptr(self.ptr(self.ptr(ino.blocks[14], n / (p * p)), n / p % p), n % p)
    }
    pub fn read_at(&self, ino: &Inode, off: u64, buf: &mut [u8]) -> usize {
        if off >= ino.size { return 0 }
        let len = buf.len().min((ino.size - off) as usize);
        let (mut done, bs) = (0usize, self.bsize as u64);
        while done < len {
            let pos = off + done as u64;
            let (n, bo) = ((pos / bs) as u32, (pos % bs) as usize);
            let take = (bs as usize - bo).min(len - done);
            let d = self.bmap(ino, n);
            let out = &mut buf[done..done + take];
            if d == 0 { out.fill(0) } else if !self.blk(d, bo as u32, out) { break }
            done += take;
        }
        done
    }
    pub fn read_all(&self, ino: &Inode) -> Vec<u8> { let mut v = vec![0u8; ino.size as usize]; let n = self.read_at(ino, 0, &mut v); v.truncate(n); v }
    /// (numero do inode, nome, tipo do dirent) de cada entrada de um diretorio.
    pub fn readdir(&self, dir: &Inode) -> Vec<(u32, String, u8)> {
        let data = self.read_all(dir);
        let (mut o, mut out) = (0usize, Vec::new());
        while o + 8 <= data.len() {
            let (ino, rl, nl) = (u32l(&data, o), u16l(&data, o + 4) as usize, data[o + 6] as usize);
            if rl < 8 || o + rl > data.len() { break }
            if ino != 0 && o + 8 + nl <= data.len() { out.push((ino, String::from_utf8_lossy(&data[o + 8..o + 8 + nl]).into_owned(), data[o + 7])) }
            o += rl;
        }
        out
    }
    pub fn lookup(&self, dir: &Inode, name: &str) -> Option<u32> { self.readdir(dir).into_iter().find(|e| e.1 == name).map(|e| e.0) }
    pub fn readlink(&self, ino: &Inode) -> String {
        if ino.size < 60 { let mut b = [0u8; 60]; for (i, w) in ino.blocks.iter().enumerate() { b[i * 4..i * 4 + 4].copy_from_slice(&w.to_le_bytes()) } String::from_utf8_lossy(&b[..ino.size as usize]).into_owned() }
        else { String::from_utf8_lossy(&self.read_all(ino)).into_owned() }
    }
}
#[cfg(test)] mod t {
    use super::*;
    struct Mem(Vec<u8>);
    impl Dev for &Mem { fn read(&self, o: u64, b: &mut [u8]) -> bool { let o = o as usize; match self.0.get(o..o + b.len()) { Some(s) => { b.copy_from_slice(s); true } None => false } } }
    fn w32(m: &mut [u8], o: usize, v: u32) { m[o..o + 4].copy_from_slice(&v.to_le_bytes()) }
    fn w16(m: &mut [u8], o: usize, v: u16) { m[o..o + 2].copy_from_slice(&v.to_le_bytes()) }
    /// Imagem minima de 1 KiB/bloco: inode 2 = raiz com "hi" (inode 12, "ola\n"); bloco 3 = inodes, 4 = raiz, 5 = dados.
    fn img() -> Mem {
        let mut m = vec![0u8; 16 * 1024];
        w16(&mut m, 1024 + 56, 0xEF53); w32(&mut m, 1024 + 40, 32); w32(&mut m, 1024 + 76, 0); m[1024 + 120..1024 + 124].copy_from_slice(b"fxrt");
        w32(&mut m, 2048 + 8, 3);                                   // GDT: tabela de inodes no bloco 3
        let ino = |m: &mut Vec<u8>, n: usize, mode: u16, size: u32, blk: u32| { let o = 3 * 1024 + (n - 1) * 128; w16(m, o, mode); w32(m, o + 4, size); w32(m, o + 40, blk) };
        ino(&mut m, 2, 0x41ED, 1024, 4); ino(&mut m, 12, 0x81A4, 4, 5);
        let d = 4 * 1024; w32(&mut m, d, 2); w16(&mut m, d + 4, 12); m[d + 6] = 1; m[d + 8] = b'.';
        w32(&mut m, d + 12, 12); w16(&mut m, d + 16, 1012); m[d + 18] = 2; m[d + 19] = 1; m[d + 20..d + 22].copy_from_slice(b"hi");
        m[5 * 1024..5 * 1024 + 4].copy_from_slice(b"ola\n"); Mem(m)
    }
    #[test] fn reads_file() {
        let m = img(); let fs = Fs::mount(&m).unwrap();
        assert_eq!(fs.label, "fxrt");
        let root = fs.inode(2).unwrap(); assert!(root.is_dir());
        let i = fs.lookup(&root, "hi").unwrap(); assert_eq!(i, 12);
        let f = fs.inode(i).unwrap(); assert_eq!(fs.read_all(&f), b"ola\n");
        assert!(fs.lookup(&root, "nao").is_none());
    }
    #[test] fn rejects() { let mut m = img(); m.0[1024 + 56] = 0; assert!(Fs::mount(&m).is_err()) }
}
