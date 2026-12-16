//! Sockets AF_UNIX (SOCK_STREAM) em memoria: bind/listen/accept/connect/socketpair, leitura e escrita com bloqueio.
//! Cada ponta tem a sua fila de recepcao; a ponta guarda um `Weak` da outra, entao "par morreu" = `upgrade()` falhou.
use crate::{sync::{IrqLock, Kcell}, task};
use alloc::{collections::{BTreeMap, VecDeque}, string::String, sync::{Arc, Weak}};

pub const CAP: usize = 256 * 1024;
/// Limite de conexoes pendentes por socket servidor. Evita crescimento sem limite
/// da fila de accept quando clientes conectam sem que o servidor aceite.
const BACKLOG_CAP: usize = 128;
const MAX_PATH: usize = 108;
const EAGAIN: i32 = -11; const EPIPE: i32 = -32; const EADDRINUSE: i32 = -98; const ECONNREFUSED: i32 = -111; const EINVAL: i32 = -22;
pub struct Sock { rx: VecDeque<u8>, peer: Option<Weak<Kcell<Sock>>>, backlog: VecDeque<SockRef>, listening: bool, path: Option<String> }
pub type SockRef = Arc<Kcell<Sock>>;
static NAMES: IrqLock<BTreeMap<String, Weak<Kcell<Sock>>>> = IrqLock::new(BTreeMap::new());

pub fn new() -> SockRef { Arc::new(Kcell::new(Sock { rx: VecDeque::new(), peer: None, backlog: VecDeque::new(), listening: false, path: None })) }
pub fn pair() -> (SockRef, SockRef) { let (a, b) = (new(), new()); a.get().peer = Some(Arc::downgrade(&b)); b.get().peer = Some(Arc::downgrade(&a)); (a, b) }
pub fn bind(s: &SockRef, path: &str) -> i32 {
    if path.is_empty() || path.len() > MAX_PATH || path.as_bytes().contains(&0) { return EINVAL }
    if s.get().path.is_some() { return EINVAL }
    let busy = NAMES.lock(|n| { if n.get(path).map_or(false, |w| w.upgrade().is_some()) { return true } n.insert(path.into(), Arc::downgrade(s)); false });
    if busy { return EADDRINUSE } s.get().path = Some(path.into()); 0
}
pub fn listen(s: &SockRef) -> i32 { if s.get().path.is_none() { return EINVAL } s.get().listening = true; 0 }
/// Liga `c` (socket recem criado) ao servidor que fez `bind` em `path`: cria a ponta do servidor e a poe na fila do `accept`.
pub fn connect(c: &SockRef, path: &str) -> i32 {
    if c.get().peer.is_some() { return -106 }                                    // EISCONN
    let Some(l) = NAMES.lock(|n| n.get(path).and_then(|w| w.upgrade())).filter(|l| l.get().listening) else { return ECONNREFUSED };
    // A fila e limitada: sem isso, clientes podem consumir memoria do kernel
    // indefinidamente sem que o servidor execute accept().
    if l.get().backlog.len() >= BACKLOG_CAP { return EAGAIN }
    let b = new(); b.get().peer = Some(Arc::downgrade(c)); c.get().peer = Some(Arc::downgrade(&b));
    l.get().backlog.push_back(b); task::wake_all(); 0
}
pub fn accept(l: &SockRef, nonblock: bool) -> Result<SockRef, i32> {
    if !l.get().listening { return Err(EINVAL) }
    if nonblock && l.get().backlog.is_empty() { return Err(EAGAIN) }
    task::wait_until(|| !l.get().backlog.is_empty()); Ok(l.get().backlog.pop_front().unwrap())
}
fn dead(s: &Sock) -> bool { s.peer.as_ref().map_or(true, |w| w.upgrade().is_none()) }
pub fn readable(s: &SockRef) -> bool { let x = s.get(); !x.rx.is_empty() || (x.listening && !x.backlog.is_empty()) || (!x.listening && dead(x)) }
pub fn writable(s: &SockRef) -> bool { let x = s.get(); x.peer.as_ref().and_then(|w| w.upgrade()).map_or(true, |p| p.get().rx.len() < CAP) }
pub fn hup(s: &SockRef) -> bool { let x = s.get(); !x.listening && dead(x) }
/// Le ate `out.len()` bytes; 0 = fim (par fechou e a fila esvaziou).
pub fn read(s: &SockRef, out: &mut [u8], nonblock: bool) -> i32 {
    if out.is_empty() { return 0 }
    if s.get().rx.is_empty() && !dead(s.get()) && nonblock { return EAGAIN }
    task::wait_until(|| { let x = s.get(); !x.rx.is_empty() || dead(x) });
    let x = s.get(); let n = out.len().min(x.rx.len());
    for b in out[..n].iter_mut() { *b = x.rx.pop_front().unwrap() }
    if n > 0 { task::wake_all() }
    n as i32
}
pub fn write(s: &SockRef, data: &[u8], nonblock: bool) -> i32 {
    if data.is_empty() { return 0 }
    let mut done = 0;
    while done < data.len() {
        let Some(p) = s.get().peer.as_ref().and_then(|w| w.upgrade()) else { return if done > 0 { done as i32 } else { EPIPE } };
        let room = CAP.saturating_sub(p.get().rx.len());
        if room == 0 { if nonblock { return if done > 0 { done as i32 } else { EAGAIN } } drop(p); task::wait_until(|| { let x = s.get(); dead(x) || x.peer.as_ref().and_then(|w| w.upgrade()).map_or(true, |p| p.get().rx.len() < CAP) }); continue }
        let n = room.min(data.len() - done); p.get().rx.extend(&data[done..done + n]); done += n; task::wake_all();
    }
    done as i32
}
impl Drop for Sock {
    fn drop(&mut self) { if let Some(p) = self.path.take() { NAMES.lock(|n| { if n.get(&p).map_or(false, |w| w.upgrade().is_none()) { n.remove(&p); } }) } task::wake_all() }
}
