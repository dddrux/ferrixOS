//! Paginacao i386 (sem PAE). Kernel: 0..128 MiB mapeado 1:1 (so supervisor) em todo espaco de enderecos; 0xC0000000..0xFF800000 e MMIO mapeado 1:1 sob demanda
//! (page fault do kernel). Usuario: 128 MiB..3 GiB, com VMAs, zero-fill sob demanda, copy-on-write no fork e memoria compartilhada (`Shm`).
//! Quadros acima de 128 MiB sao acessados por janelas temporarias (`fp`): slots 0-1 e 2-3 = percurso de tabelas, 4-5 = dados, 6-7 = page fault do kernel.
use crate::{arch, mem, sync::IrqLock};
use alloc::{sync::Arc, vec, vec::Vec};
use core::ptr::{addr_of_mut, copy_nonoverlapping, write_bytes};

pub const KDIRECT: u32 = 0x0800_0000;
pub const USER_LO: u32 = KDIRECT;
pub const USER_HI: u32 = 0xC000_0000;
pub const PROT_R: u32 = 1; pub const PROT_W: u32 = 2; pub const PROT_X: u32 = 4;
const P: u32 = 1; const W: u32 = 2; const U: u32 = 4; const COW: u32 = 0x200; const PCD_PWT: u32 = 0x18;
const KMAP_BASE: u32 = 0xFF80_0000;

#[repr(C, align(4096))] struct Table([u32; 1024]);
static mut MASTER: Table = Table([0; 1024]);
static mut KMAP: Table = Table([0; 1024]);
static REFS: IrqLock<Vec<u16>> = IrqLock::new(Vec::new());

fn master() -> *mut u32 { addr_of_mut!(MASTER) as *mut u32 }
pub fn master_phys() -> u32 { master() as u32 }

/// Ponteiro utilizavel para o quadro fisico `phys` (direto abaixo de 128 MiB, senao pela janela `slot`).
pub fn fp(phys: u32, slot: usize) -> *mut u8 {
    if phys < KDIRECT { return phys as *mut u8 }
    let va = KMAP_BASE + slot as u32 * 4096;
    unsafe { (addr_of_mut!(KMAP) as *mut u32).add(slot).write((phys & !0xFFF) | P | W) }
    arch::invlpg(va);
    (va + (phys & 0xFFF)) as *mut u8
}

// ---- quadros com contagem de referencias (fork/COW/shm) ----
pub fn frame_get() -> Option<u32> {
    let f = mem::frame_alloc()?;
    REFS.lock(|r| if let Some(c) = r.get_mut((f >> 12) as usize) { *c = 1 });
    Some(f)
}
fn table_get() -> Option<u32> { let f = frame_get()?; unsafe { write_bytes(fp(f, 4), 0, 4096) }; Some(f) }
pub fn frame_ref(f: u32) { REFS.lock(|r| if let Some(c) = r.get_mut((f >> 12) as usize) { *c = c.saturating_add(1) }) }
pub fn frame_refs(f: u32) -> u16 { REFS.lock(|r| r.get((f >> 12) as usize).copied().unwrap_or(1)) }
pub fn frame_put(f: u32) {
    let free = REFS.lock(|r| match r.get_mut((f >> 12) as usize) { Some(c) => { *c = c.saturating_sub(1); *c == 0 } None => false });
    if free { mem::frame_free(f); }
}

pub fn init(heap_end: u32, ram_top: u32) {
    assert!(heap_end <= KDIRECT, "heap do kernel acima de 128 MiB");
    REFS.lock(|r| *r = vec![0u16; (ram_top >> 12) as usize + 1]);
    unsafe {
        let m = master();
        for i in 0..32u32 {
            let t = mem::frame_alloc().expect("sem memoria para tabelas de paginas");
            let pt = t as *mut u32;                                      // ainda sem paginacao: acesso fisico direto
            for j in 0..1024u32 { pt.add(j as usize).write((i << 22 | j << 12) | P | W) }
            m.add(i as usize).write(t | P | W);
        }
        m.add(1022).write(addr_of_mut!(KMAP) as u32 | P | W);
        arch::set_cr3(m as u32);
        arch::set_cr0((arch::cr0() | 0x8001_0002) & !0xC);                // PG | WP | MP, sem EM/TS: x87 liberado para o userland
        unsafe { core::arch::asm!("fninit", options(nomem, nostack)) }
    }
}

/// Page fault em modo kernel: MMIO / enderecos altos sao mapeados 1:1 (sem cache) no mestre e na PD corrente.
pub fn kernel_fault(va: u32) -> bool {
    if va < 0xC000_0000 || va >= KMAP_BASE { return false }
    unsafe {
        let m = master(); let di = (va >> 22) as usize;
        if m.add(di).read() == 0 { let Some(t) = table_get() else { return false }; m.add(di).write(t | P | W) }
        let pt = fp(m.add(di).read() & !0xFFF, 6) as *mut u32; let ti = ((va >> 12) & 0x3FF) as usize;
        // o framebuffer vai em write-combining (PWT = entrada 1 do PAT); o resto do MMIO, sem cache
        if pt.add(ti).read() == 0 { let cache = if crate::fb::wc_for(va) { 0x08 } else { PCD_PWT }; pt.add(ti).write((va & !0xFFF) | P | W | cache) }
        (fp(arch::cr3() & !0xFFF, 7) as *mut u32).add(di).write(m.add(di).read());
    }
    arch::invlpg(va); true
}
pub fn user_fault(va: u32, write: bool) -> bool {
    match crate::task::cur().aspace.clone() { Some(a) => a.get().fault(va, write, false), None => false }
}
pub fn switch(pd: Option<u32>) { arch::set_cr3(pd.unwrap_or_else(master_phys)) }

// ---- memoria compartilhada ----
pub struct Shm { pub frames: Vec<u32> }
impl Shm {
    pub fn new(pages: usize) -> Option<Arc<Shm>> {
        let mut s = Shm { frames: Vec::new() };                          // Drop devolve o que ja foi alocado se faltar memoria
        for _ in 0..pages { let f = table_get()?; s.frames.push(f) }
        Some(Arc::new(s))
    }
}
impl Drop for Shm { fn drop(&mut self) { for &f in &self.frames { frame_put(f) } } }

#[allow(dead_code)]
#[derive(Clone)] pub enum Kind { Anon, Shared(Arc<Shm>, u32), Phys(u32), File(Arc<(Vec<kcore::homefs::Ext>, usize)>, u32) }
#[derive(Clone)] pub struct Vma { pub start: u32, pub end: u32, pub prot: u32, pub kind: Kind }

pub struct AddrSpace { pub pd: u32, pub vmas: Vec<Vma>, pub brk_start: u32, pub brk: u32, pub mmap_base: u32 }

fn walk(pd: u32, va: u32, create: bool, s: usize) -> Option<*mut u32> {
    unsafe {
        let e = (fp(pd, s) as *mut u32).add((va >> 22) as usize);
        if e.read() & P == 0 {
            if !create { return None }
            e.write(table_get()? | P | W | U);
        }
        Some((fp(e.read() & !0xFFF, s + 1) as *mut u32).add(((va >> 12) & 0x3FF) as usize))
    }
}
fn flags_for(prot: u32) -> u32 { P | if prot != 0 { U } else { 0 } | if prot & PROT_W != 0 { W } else { 0 } }
const fn up(x: u32) -> u32 { (x.wrapping_add(0xFFF)) & !0xFFF }

/// Converte um intervalo fornecido pelo userland em paginas, rejeitando
/// overflow, comprimento zero e qualquer acesso fora do espaco de usuario.
fn user_page_range(start: u32, len: u32) -> Option<(u32, u32)> {
    if len == 0 || start < USER_LO || start >= USER_HI { return None }
    let end = start.checked_add(len)?;
    if end > USER_HI { return None }
    let s = start & !0xFFF;
    let e = end.checked_add(0xFFF)? & !0xFFF;
    if s < USER_LO || e > USER_HI || e <= s { return None }
    Some((s, e))
}

impl AddrSpace {
    pub fn new() -> Option<AddrSpace> {
        let pd = table_get()?;
        unsafe { let (m, d) = (master(), fp(pd, 0) as *mut u32); for i in (0..32).chain(768..1024) { d.add(i).write(m.add(i).read()) } }
        Some(AddrSpace { pd, vmas: Vec::new(), brk_start: 0, brk: 0, mmap_base: 0xB800_0000 })
    }
    fn pte(&self, va: u32, create: bool) -> Option<*mut u32> { walk(self.pd, va, create, 0) }
    pub fn find(&self, va: u32) -> Option<usize> { self.vmas.iter().position(|v| va >= v.start && va < v.end) }
    fn overlaps(&self, s: u32, e: u32) -> bool { self.vmas.iter().any(|v| v.start < e && s < v.end) }
    /// Adiciona uma VMA; se encostar numa existente (segmentos ELF que dividem pagina) funde as duas.
    pub fn add_merge(&mut self, s: u32, e: u32, prot: u32) {
        match self.vmas.iter_mut().find(|v| v.start < e && s < v.end) {
            Some(v) => { v.start = v.start.min(s); v.end = v.end.max(e); v.prot |= prot }
            None => self.vmas.push(Vma { start: s, end: e, prot, kind: Kind::Anon }),
        }
    }

    /// Resolve uma falta em `va`: popula pagina ausente (zero/shm/fisica) ou quebra COW. `force` ignora as protecoes da VMA (carregador ELF).
    pub fn fault(&mut self, va: u32, write: bool, force: bool) -> bool {
        let va = va & !0xFFF;
        let Some(i) = self.find(va) else { return false };
        let v = self.vmas[i].clone();
        if !force && v.prot & if write { PROT_W } else { PROT_R | PROT_X } == 0 { return false }
        let Some(p) = self.pte(va, true) else { return false };
        let e = unsafe { p.read() };
        if e & P != 0 {
            if !(write && e & W == 0 && e & COW != 0) { return false }
            let f = e & !0xFFF;
            if frame_refs(f) <= 1 { unsafe { p.write((e & !COW) | W) } } else {
                let Some(n) = frame_get() else { return false };
                unsafe { copy_nonoverlapping(fp(f, 4), fp(n, 5), 4096); p.write(n | (e & 0xFFF & !COW) | W) }
                frame_put(f);
            }
            arch::invlpg(va); return true;
        }
        let fl = flags_for(v.prot);
        if let Kind::File(src, off) = &v.kind { return self.fault_file(&v, va, fl, src, *off) }
        let ent = match &v.kind {
            Kind::Anon => { let Some(f) = table_get() else { return false }; f | fl }
            Kind::Shared(s, off) => { let Some(&f) = s.frames.get(((va - v.start + off) >> 12) as usize) else { return false }; frame_ref(f); f | fl }
            Kind::File(..) => return false,
            Kind::Phys(b) => (b + (va - v.start)) | fl | if crate::fb::wc_for(*b) { 0x08 } else { PCD_PWT },   // 0x08 = so PWT = entrada 1 do PAT (WC)
        };
        unsafe { p.write(ent) } true
    }

    /// Arquivo do pendrive mapeado: le sob demanda, em blocos de 32 KiB (menos idas a BIOS), so as paginas ainda ausentes.
    fn fault_file(&mut self, v: &Vma, va: u32, fl: u32, src: &(Vec<kcore::homefs::Ext>, usize), off: u32) -> bool {
        let lo = (va & !0x7FFF).max(v.start); let hi = ((va & !0x7FFF) + 0x8000).min(v.end);
        let pos = (off + (lo - v.start)) as usize;
        let n = src.1.saturating_sub(pos).min((hi - lo) as usize);
        let Ok(data) = crate::home::read_ext(&src.0, pos, n) else { return false };
        let mut a = lo;
        while a < hi {
            let Some(p) = self.pte(a, true) else { return false };
            if unsafe { p.read() } & P == 0 {
                let Some(f) = table_get() else { return false };
                let o = (a - lo) as usize;
                if o < data.len() { let k = (data.len() - o).min(4096); unsafe { copy_nonoverlapping(data[o..].as_ptr(), fp(f, 4), k) } }
                unsafe { p.write(f | fl) }
            }
            a += 4096;
        }
        true
    }

    /// Endereco fisico da pagina de `va`, populando/quebrando COW antes se preciso.
    fn phys(&mut self, va: u32, write: bool, force: bool) -> Option<u32> {
        for _ in 0..2 {
            if let Some(p) = self.pte(va, false) {
                let e = unsafe { p.read() };
                if e & P != 0 && !(write && e & W == 0 && e & COW != 0) { return Some(e & !0xFFF) }
            }
            if !self.fault(va, write, force) { return None }
        }
        None
    }
    fn xfer(&mut self, mut va: u32, mut buf: *mut u8, mut len: usize, write: bool, force: bool) -> bool {
        let Some(end) = va.checked_add(len as u32) else { return false };
        if va < USER_LO || end > USER_HI { return false }
        while len > 0 {
            let off = (va & 0xFFF) as usize; let n = (4096 - off).min(len);
            let Some(ph) = self.phys(va, write, force) else { return false };
            unsafe { let m = fp(ph, 4).add(off); if write { copy_nonoverlapping(buf, m, n) } else { copy_nonoverlapping(m, buf, n) } buf = buf.add(n) }
            va += n as u32; len -= n;
        }
        true
    }
    pub fn read(&mut self, va: u32, b: &mut [u8]) -> bool { self.xfer(va, b.as_mut_ptr(), b.len(), false, false) }
    pub fn write(&mut self, va: u32, b: &[u8]) -> bool { self.xfer(va, b.as_ptr() as *mut u8, b.len(), true, false) }
    pub fn write_force(&mut self, va: u32, b: &[u8]) -> bool { self.xfer(va, b.as_ptr() as *mut u8, b.len(), true, true) }
    /// String C terminada em NUL (ate `max` bytes sem o NUL).
    pub fn read_cstr(&mut self, mut va: u32, max: usize) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        // `max` conta bytes antes do NUL; lemos no maximo max+1 para
        // aceitar uma string exatamente no limite sem copiar alem dele.
        let limit = max.saturating_add(1);
        while out.len() < limit {
            let n = (4096 - (va & 0xFFF) as usize).min(256).min(limit - out.len());
            let mut t = [0u8; 256];
            if !self.read(va, &mut t[..n]) { return None }
            if let Some(z) = t[..n].iter().position(|&c| c == 0) {
                out.extend_from_slice(&t[..z]);
                return Some(out);
            }
            out.extend_from_slice(&t[..n]);
            va = va.checked_add(n as u32)?;
        }
        None
    }

    // ---- mmap / munmap / mprotect / brk ----
    pub fn map(&mut self, addr: u32, len: u32, prot: u32, kind: Kind, fixed: bool) -> Option<u32> {
        let len = up(len); if len == 0 { return None }
        let a = if fixed {
            if addr & 0xFFF != 0 || addr < USER_LO || addr.checked_add(len)? > USER_HI { return None }
            if !self.unmap(addr, len) { return None }
            addr
        } else {
            let mut a = self.mmap_base.checked_sub(len)?;
            while let Some(v) = self.vmas.iter().find(|v| v.start < a + len && a < v.end) { a = v.start.checked_sub(len)? }
            if a < USER_LO { return None }
            self.mmap_base = a; a
        };
        self.vmas.push(Vma { start: a, end: a + len, prot, kind }); Some(a)
    }
    fn split(&mut self, at: u32) {
        if let Some(i) = self.vmas.iter().position(|v| v.start < at && at < v.end) {
            let mut b = self.vmas[i].clone();
            match &mut b.kind { Kind::Shared(_, o) => *o += at - b.start, Kind::Phys(p) => *p += at - b.start, Kind::File(_, o) => *o += at - b.start, Kind::Anon => {} }
            b.start = at; self.vmas[i].end = at; self.vmas.push(b);
        }
    }
    fn drop_pages(&mut self, s: u32, e: u32) {
        let mut va = s;
        while va < e {
            if let Some(p) = self.pte(va, false) {
                let x = unsafe { p.read() };
                if x & P != 0 {
                    unsafe { p.write(0) } arch::invlpg(va);
                    if self.find(va).map_or(true, |i| !matches!(self.vmas[i].kind, Kind::Phys(_))) { frame_put(x & !0xFFF) }
                }
            }
            va += 4096;
        }
    }
    pub fn unmap(&mut self, start: u32, len: u32) -> bool {
        let Some((s, e)) = user_page_range(start, len) else { return false };
        self.split(s); self.split(e);
        // Percorre somente VMAs realmente existentes. Alem de evitar custo
        // proporcional a um intervalo arbitrariamente grande, isso impede
        // que a limpeza alcance os mapeamentos compartilhados do kernel.
        for i in 0..self.vmas.len() {
            let (vs, ve) = (self.vmas[i].start, self.vmas[i].end);
            if vs >= s && ve <= e { self.drop_pages(vs, ve); }
        }
        self.vmas.retain(|v| !(v.start >= s && v.end <= e));
        true
    }
    pub fn protect(&mut self, start: u32, len: u32, prot: u32) -> bool {
        let Some((s, e)) = user_page_range(start, len) else { return false };
        if prot & !(PROT_R | PROT_W | PROT_X) != 0 { return false }
        // Linux mprotect exige que todo o intervalo esteja mapeado; nao basta
        // encontrar uma VMA parcialmente sobreposta.
        let mut covered = s;
        while covered < e {
            let next = self.vmas.iter()
                .filter(|v| v.start <= covered && v.end > covered)
                .map(|v| v.end)
                .max();
            let Some(next) = next else { return false };
            covered = next.min(e);
        }
        self.split(s); self.split(e);
        for i in 0..self.vmas.len() {
            if self.vmas[i].start < s || self.vmas[i].end > e { continue }
            self.vmas[i].prot = prot;
            let mut va = self.vmas[i].start;
            while va < self.vmas[i].end {
                if let Some(p) = self.pte(va, false) {
                    let x = unsafe { p.read() };
                    if x & P != 0 {
                        let mut n = (x & !(W | U)) | if prot != 0 { U } else { 0 };
                        if prot & PROT_W != 0 && x & COW == 0 { n |= W }
                        unsafe { p.write(n) } arch::invlpg(va);
                    }
                }
                va += 4096;
            }
        }
        true
    }
    pub fn set_brk(&mut self, new: u32) -> u32 {
        if new == 0 || self.brk_start == 0 || new < self.brk_start { return self.brk }
        let (na, oa) = (up(new), up(self.brk));
        if na > oa {
            if na >= self.mmap_base || self.overlaps(oa, na) { return self.brk }
            match self.vmas.iter().position(|v| v.start == self.brk_start) {
                Some(i) => self.vmas[i].end = na,
                None => self.vmas.push(Vma { start: self.brk_start, end: na, prot: PROT_R | PROT_W, kind: Kind::Anon }),
            }
        } else if na < oa { let _ = self.unmap(na, oa - na); }
        self.brk = new; new
    }

    /// fork: copia as VMAs e compartilha as paginas privadas como copy-on-write.
    pub fn fork(&mut self) -> Option<AddrSpace> {
        let mut c = AddrSpace::new()?;
        c.vmas = self.vmas.clone(); c.brk_start = self.brk_start; c.brk = self.brk; c.mmap_base = self.mmap_base;
        for di in (USER_LO >> 22) as usize..(USER_HI >> 22) as usize {
            let pde = unsafe { (fp(self.pd, 0) as *mut u32).add(di).read() };
            if pde & P == 0 { continue }
            let pt = fp(pde & !0xFFF, 1) as *mut u32;
            for ti in 0..1024usize {
                let e = unsafe { pt.add(ti).read() };
                if e & P == 0 { continue }
                let va = (di as u32) << 22 | (ti as u32) << 12;
                let kind_anon = self.find(va).map_or(false, |i| matches!(self.vmas[i].kind, Kind::Anon));
                let n = if kind_anon && e & (W | COW) != 0 { let r = (e & !W) | COW; unsafe { pt.add(ti).write(r) } r } else { e };
                // Primeiro garante que a PTE filha existe. Se a alocacao da
                // tabela falhar, nao incrementamos a referencia do frame pai;
                // o Drop do espaco filho limpa apenas as paginas ja instaladas.
                let q = match walk(c.pd, va, true, 2) { Some(q) => q, None => return None };
                unsafe { q.write(n) }
                if self.find(va).map_or(true, |i| !matches!(self.vmas[i].kind, Kind::Phys(_))) {
                    frame_ref(e & !0xFFF);
                }
            }
        }
        arch::set_cr3(arch::cr3());                                       // o pai mudou PTEs: descarta o TLB
        Some(c)
    }
}
impl Drop for AddrSpace {
    fn drop(&mut self) {
        if arch::cr3() == self.pd { switch(None) }
        for i in 0..self.vmas.len() { let (s, e) = (self.vmas[i].start, self.vmas[i].end); self.drop_pages(s, e) }
        for di in (USER_LO >> 22) as usize..(USER_HI >> 22) as usize {
            let pde = unsafe { (fp(self.pd, 0) as *mut u32).add(di).read() };
            if pde & P != 0 { frame_put(pde & !0xFFF) }
        }
        frame_put(self.pd);
    }
}
