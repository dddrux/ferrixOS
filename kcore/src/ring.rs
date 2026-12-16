//! Fila circular de tamanho fixo (teclado, logs). Cheia = descarta o novo item.
pub struct Ring<T: Copy, const N: usize> { buf: [Option<T>; N], head: usize, len: usize }
impl<T: Copy, const N: usize> Ring<T, N> {
    pub const fn new() -> Self { Ring { buf: [None; N], head: 0, len: 0 } }
    pub fn len(&self) -> usize { self.len }
    pub fn is_empty(&self) -> bool { self.len == 0 }
    pub fn push(&mut self, v: T) -> bool { if self.len == N { return false } self.buf[(self.head + self.len) % N] = Some(v); self.len += 1; true }
    pub fn pop(&mut self) -> Option<T> { if self.len == 0 { return None } let v = self.buf[self.head].take(); self.head = (self.head + 1) % N; self.len -= 1; v }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn fifo_wrap_and_full() {
        let mut r: Ring<u8, 3> = Ring::new();
        assert!(r.push(1) && r.push(2) && r.push(3)); assert!(!r.push(4));
        assert_eq!(r.pop(), Some(1)); assert!(r.push(5));
        assert_eq!((r.pop(), r.pop(), r.pop(), r.pop()), (Some(2), Some(3), Some(5), None));
        assert!(r.is_empty());
    }
}
