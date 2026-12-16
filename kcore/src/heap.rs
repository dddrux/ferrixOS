//! Heap do kernel: lista de buracos ordenada por endereco, primeiro-que-couber, com fusao ao liberar.
//! Todo bloco e multiplo de MIN e alinhado a MIN, entao sobras (frente/fundo) sao sempre 0 ou >= MIN.
use core::alloc::Layout;
use core::mem::size_of;
use core::ptr;

#[repr(C)]
struct Hole { size: usize, next: *mut Hole }
const MIN: usize = size_of::<Hole>();
const _: () = assert!(MIN.is_power_of_two());
fn up(x: usize, a: usize) -> usize { (x + a - 1) & !(a - 1) }
fn norm(l: Layout) -> (usize, usize) { (up(l.size().max(1), MIN), l.align().max(MIN)) }

pub struct Heap { head: *mut Hole, free: usize, total: usize }
unsafe impl Send for Heap {}

impl Heap {
    pub const fn empty() -> Self { Heap { head: ptr::null_mut(), free: 0, total: 0 } }
    pub fn free_bytes(&self) -> usize { self.free }
    pub fn total_bytes(&self) -> usize { self.total }
    pub fn hole_count(&self) -> usize { let (mut n, mut c) = (0, self.head); while !c.is_null() { n += 1; c = unsafe { (*c).next } } n }

    /// # Safety
    /// [start, start+size) deve ser memoria exclusiva do heap, valida e nao usada por mais nada.
    pub unsafe fn init(&mut self, start: usize, size: usize) {
        let (s, e) = (up(start, MIN), (start + size) & !(MIN - 1));
        if e < s + MIN { return; }
        let h = s as *mut Hole;
        h.write(Hole { size: e - s, next: ptr::null_mut() });
        self.head = h; self.free = e - s; self.total = e - s;
    }

    /// # Safety
    /// Heap inicializado. Devolve nulo se nao couber.
    pub unsafe fn alloc(&mut self, l: Layout) -> *mut u8 {
        let (size, align) = norm(l);
        let mut link: *mut *mut Hole = &mut self.head;
        let mut cur = self.head;
        while !cur.is_null() {
            let (cs, ce) = (cur as usize, cur as usize + (*cur).size);
            let st = up(cs, align);
            if let Some(end) = st.checked_add(size) {
                if end <= ce {
                    let back = ce - end;
                    let mut next = (*cur).next;
                    if back > 0 { let b = end as *mut Hole; b.write(Hole { size: back, next }); next = b; }
                    if st > cs { (*cur).size = st - cs; (*cur).next = next; } else { *link = next; }
                    self.free -= size;
                    return st as *mut u8;
                }
            }
            link = &mut (*cur).next;
            cur = (*cur).next;
        }
        ptr::null_mut()
    }

    /// # Safety
    /// `p` deve vir de `alloc` com o mesmo `Layout` e nao ter sido liberado.
    pub unsafe fn dealloc(&mut self, p: *mut u8, l: Layout) {
        let (size, _) = norm(l);
        let a = p as usize;
        let mut prev: *mut Hole = ptr::null_mut();
        let mut cur = self.head;
        while !cur.is_null() && (cur as usize) < a { prev = cur; cur = (*cur).next; }
        let h = a as *mut Hole;
        h.write(Hole { size, next: cur });
        if prev.is_null() { self.head = h } else { (*prev).next = h }
        self.free += size;
        if !cur.is_null() && a + size == cur as usize { (*h).size += (*cur).size; (*h).next = (*cur).next; }
        if !prev.is_null() && prev as usize + (*prev).size == a { (*prev).size += (*h).size; (*prev).next = (*h).next; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;
    fn arena(bytes: usize) -> Vec<u128> { std::vec![0u128; bytes / 16] }
    fn heap_on(a: &mut Vec<u128>) -> Heap { let mut h = Heap::empty(); unsafe { h.init(a.as_mut_ptr() as usize, a.len() * 16) }; h }

    #[test] fn alloc_respects_alignment_and_size() {
        let mut a = arena(64 * 1024); let mut h = heap_on(&mut a);
        for &(s, al) in &[(1usize, 1usize), (7, 8), (100, 16), (4096, 4096), (3, 64), (0, 1)] {
            let l = Layout::from_size_align(s, al).unwrap();
            let p = unsafe { h.alloc(l) };
            assert!(!p.is_null()); assert_eq!(p as usize % al, 0);
        }
    }
    #[test] fn free_everything_coalesces_to_one_hole() {
        let mut a = arena(64 * 1024); let mut h = heap_on(&mut a); let total = h.free_bytes();
        let ls: Vec<_> = [24usize, 100, 8, 4000, 64, 1].iter().map(|&s| Layout::from_size_align(s, 8).unwrap()).collect();
        let ps: Vec<_> = ls.iter().map(|&l| unsafe { h.alloc(l) }).collect();
        for &i in &[2usize, 0, 4, 1, 5, 3] { unsafe { h.dealloc(ps[i], ls[i]) } }
        assert_eq!(h.free_bytes(), total); assert_eq!(h.hole_count(), 1);
    }
    #[test] fn exhaustion_returns_null_and_recovers() {
        let mut a = arena(4096); let mut h = heap_on(&mut a);
        let big = Layout::from_size_align(4000, 8).unwrap();
        let p = unsafe { h.alloc(big) }; assert!(!p.is_null());
        assert!(unsafe { h.alloc(big) }.is_null());
        unsafe { h.dealloc(p, big) };
        assert!(!unsafe { h.alloc(big) }.is_null());
    }
    #[test] fn random_workload_never_overlaps_or_corrupts() {
        let mut a = arena(256 * 1024); let mut h = heap_on(&mut a); let total = h.free_bytes();
        let mut live: Vec<(*mut u8, Layout, u8)> = Vec::new();
        let mut x = 0x1234_5678u32;
        let mut rnd = || { x ^= x << 13; x ^= x >> 17; x ^= x << 5; x };
        for step in 0..20_000u32 {
            if live.len() > 40 || (rnd() % 3 == 0 && !live.is_empty()) {
                let i = rnd() as usize % live.len(); let (p, l, f) = live.swap_remove(i);
                for k in 0..l.size() { assert_eq!(unsafe { *p.add(k) }, f, "corrupcao no passo {step}") }
                unsafe { h.dealloc(p, l) };
            } else {
                let l = Layout::from_size_align(1 + rnd() as usize % 3000, 1 << (rnd() % 7)).unwrap();
                let p = unsafe { h.alloc(l) };
                if p.is_null() { continue; }
                assert_eq!(p as usize % l.align(), 0);
                let f = (step & 0xFF) as u8; unsafe { ptr::write_bytes(p, f, l.size()) }
                for &(q, ql, _) in &live { let (a0, a1, b0, b1) = (p as usize, p as usize + l.size(), q as usize, q as usize + ql.size()); assert!(a1 <= b0 || b1 <= a0, "sobreposicao") }
                live.push((p, l, f));
            }
        }
        for (p, l, _) in live { unsafe { h.dealloc(p, l) } }
        assert_eq!(h.free_bytes(), total); assert_eq!(h.hole_count(), 1);
    }
}
