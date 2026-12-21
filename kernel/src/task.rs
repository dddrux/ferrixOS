//! Processos e threads (modelo Linux: tid/tgid), agendador round-robin com preempcao por timer (so quando a CPU estava em ring 3).
//! Bloqueio: `wait_until(cond)` marca a tarefa Waiting; todo tick do PIT e todo evento chamam `wake_all`, e a tarefa reavalia a condicao.
use crate::{arch, gdt, idt::TrapFrame, kprintln, paging::AddrSpace, sync::Kcell};
use crate::fd::FileRef;
use alloc::{boxed::Box, string::String, sync::Arc, vec, vec::Vec};
use core::{mem::size_of, ptr::addr_of_mut};

pub const KSTACK: usize = 16384;
const NOBODY: u32 = u32::MAX;                                   // ppid de orfaos e threads: coletados sozinhos
#[derive(Clone, Copy, PartialEq, Eq)] pub enum State { Ready, Running, Waiting, Zombie }
pub type Aspace = Arc<Kcell<AddrSpace>>;
/// TrapFrame + o que a CPU empilha a mais quando a interrupcao veio de ring 3.
#[repr(C)] #[derive(Clone, Copy)] pub struct UFrame { pub tf: TrapFrame, pub esp: u32, pub ss: u32 }

/// Snapshot seguro para ferramentas de diagnostico: nao expoe ponteiros nem referencias a Task.
#[derive(Clone)]
pub struct TaskInfo {
    pub tid: u32, pub tgid: u32, pub ppid: u32, pub uid: u32, pub gid: u32,
    pub state: State, pub name: String, pub cwd: String,
}

pub struct Task {
    pub tid: u32, pub tgid: u32, pub ppid: u32, pub state: State, esp: u32, ktop: u32, _kstack: Vec<u8>,
    pub aspace: Option<Aspace>, pub status: i32, pub cwd: String, pub uid: u32, pub gid: u32, pub tls: u64, pub clear_tid: u32, pub name: String, pub fds: Vec<Option<FileRef>>, pub frozen: bool,
}
struct Sched { tasks: Vec<Box<Task>>, cur: *mut Task, next: u32 }
static mut SCHED: Sched = Sched { tasks: Vec::new(), cur: core::ptr::null_mut(), next: 1 };
fn s() -> &'static mut Sched { unsafe { &mut *addr_of_mut!(SCHED) } }
pub fn exists(tid: u32) -> bool { s().tasks.iter().any(|t| t.tid == tid) }
pub fn cur() -> &'static mut Task { unsafe { &mut *s().cur } }
fn irqs_off<R>(f: impl FnOnce() -> R) -> R { let w = arch::irq_save(); let r = f(); arch::irq_restore(w); r }

extern "C" { fn switch_to(old: *mut u32, new: u32); fn ret_from_fork(); }

/// Tarefa 0 = o proprio contexto de boot (shell/tty), que usa a pilha do kernel original.
pub fn init() {
    let t = Box::new(Task { tid: 0, tgid: 0, ppid: NOBODY, state: State::Running, esp: 0, ktop: 0, _kstack: Vec::new(), aspace: None, status: 0, cwd: "/".into(), uid: 0, gid: 0, tls: 0, clear_tid: 0, name: "kernel".into(), fds: Vec::new(), frozen: false });
    let sc = s(); sc.tasks.push(t); let p: *mut Task = &mut **sc.tasks.last_mut().unwrap(); sc.cur = p;
}

fn new_task(tid: u32, tgid: u32, ppid: u32, aspace: Option<Aspace>, uf: &UFrame, name: String, cwd: String) -> Box<Task> {
    let ks = vec![0u8; KSTACK];
    let top = (ks.as_ptr() as usize + KSTACK) & !15;
    let fr = top - size_of::<UFrame>();
    unsafe {
        (fr as *mut UFrame).write(*uf);
        let mut sp = fr as *mut u32;
        sp = sp.sub(1); sp.write(0);                                  // "argumento" de isr_dispatch, descartado por ret_from_fork
        sp = sp.sub(1); sp.write(ret_from_fork as *const () as u32);
        sp = sp.sub(4); for i in 0..4 { sp.add(i).write(0) }          // edi esi ebx ebp
        Box::new(Task { tid, tgid, ppid, state: State::Ready, esp: sp as u32, ktop: top as u32, _kstack: ks, aspace, status: 0, cwd, uid: 0, gid: 0, tls: 0, clear_tid: 0, name, fds: Vec::new(), frozen: false })
    }
}
fn alloc_tid() -> Option<u32> {
    let sc = s();
    let next = sc.next.checked_add(1)?;
    let tid = sc.next;
    if tid == 0 || tid == NOBODY { return None }
    sc.next = next;
    Some(tid)
}
fn add(t: Box<Task>) { irqs_off(|| s().tasks.push(t)) }

/// Encerra outro processo (todas as threads do grupo `tgid`) como `kill -9`. Recusa o proprio grupo e o init.
/// Dono (uid) do processo vivo `tgid`.
pub fn uid_of(tgid: u32) -> Option<u32> { irqs_off(|| s().tasks.iter().find(|t| t.tgid == tgid && t.state != State::Zombie).map(|t| t.uid)) }
pub fn kill_group(tgid: u32, status: i32) -> bool {
    if tgid <= 1 || tgid == cur().tgid { return false }
    let found = irqs_off(|| { let mut f = false;
        for t in s().tasks.iter_mut() { if t.tgid == tgid && t.state != State::Zombie { t.state = State::Zombie; t.status = status; t.fds.clear(); t.aspace.take(); f = true } }
        f });
    if found { wake_all() } found
}
pub fn wake_all() { for t in s().tasks.iter_mut() { if t.state == State::Waiting { t.state = State::Ready } } }

/// Retorna uma fotografia dos processos sem expor referencias ao escalonador.
/// A copia e feita com IRQs desabilitadas para impedir que o PIT altere a lista
/// enquanto ela e percorrida; o chamador formata os dados depois da copia.
pub fn snapshot() -> Vec<TaskInfo> {
    irqs_off(|| s().tasks.iter().map(|t| TaskInfo {
        tid: t.tid, tgid: t.tgid, ppid: t.ppid, uid: t.uid, gid: t.gid,
        state: t.state, name: t.name.clone(), cwd: t.cwd.clone(),
    }).collect())
}

fn state_char(state: State) -> char {
    match state { State::Ready => 'R', State::Running => 'r', State::Waiting => 'S', State::Zombie => 'Z' }
}

/// Conteudo de /proc/tasks em formato texto simples e estavel para scripts.
pub fn proc_tasks() -> String {
    let rows = snapshot();
    let mut out = String::from("TID TGID PPID UID GID STATE NAME CWD\n");
    for t in rows {
        use core::fmt::Write;
        let _ = writeln!(&mut out, "{} {} {} {} {} {} {} {}", t.tid, t.tgid, t.ppid, t.uid, t.gid, state_char(t.state), t.name, t.cwd);
    }
    out
}

fn reap_orphans() {
    let sc = s(); let cur = sc.cur as *const Task;
    sc.tasks.retain(|t| !(t.state == State::Zombie && t.ppid == NOBODY && &**t as *const Task != cur));
}
pub fn schedule() {
    let was = arch::irq_save();
    let sc = s();
    if cur().state == State::Running { cur().state = State::Ready }
    loop {
        reap_orphans();
        let me = sc.cur; let n = sc.tasks.len();
        let start = sc.tasks.iter().position(|t| &**t as *const Task == me as *const Task).unwrap_or(0);
        let boost = boost_idx(sc).filter(|&i| &*sc.tasks[i] as *const Task != me as *const Task);
        if let Some(i) = boost.or_else(|| (1..=n).map(|k| (start + k) % n).find(|&i| sc.tasks[i].state == State::Ready && !sc.tasks[i].frozen)) {
            if boost == Some(i) { BOOST_TID.store(u32::MAX, core::sync::atomic::Ordering::Relaxed) } // uma vez por despertar
            let next: *mut Task = &mut *sc.tasks[i];
            unsafe {
                (*next).state = State::Running;
                if next != me {
                    sc.cur = next;
                    if (*next).ktop != 0 { gdt::set_kernel_stack((*next).ktop) }
                    gdt::set_tls((*next).tls);
                    crate::paging::switch((*next).aspace.as_ref().map(|a| a.get().pd));
                    crate::fpu::switching_to((*next).tid);
                    switch_to(&mut (*me).esp, (*next).esp);
                }
            }
            break;
        }
        arch::sti(); hlt_idle(); arch::cli();                         // ninguem pronto: espera uma IRQ
    }
    arch::irq_restore(was);
}
// Uso de CPU: a IRQ0 soma 1 em IDLE_TICKS se interrompeu um `hlt` de espera (amostragem por tick; /proc/stat).
static IN_IDLE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
static IDLE_TICKS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
fn hlt_idle() { IN_IDLE.store(true, core::sync::atomic::Ordering::Relaxed); arch::hlt(); IN_IDLE.store(false, core::sync::atomic::Ordering::Relaxed) }
/// Chamado a cada tick do timer (IRQ0).
pub fn idle_tick() { if IN_IDLE.load(core::sync::atomic::Ordering::Relaxed) { IDLE_TICKS.fetch_add(1, core::sync::atomic::Ordering::Relaxed); } }
pub fn idle_ticks() -> u32 { IDLE_TICKS.load(core::sync::atomic::Ordering::Relaxed) }
pub fn yield_now() { cur().state = State::Ready; schedule() }
/// Chamado pelo shell/teclado em vez de `hlt`: dorme ate a proxima IRQ e cede a CPU se houver outro processo pronto.
pub fn idle() { if !ready() { crate::klog::poll_idle(); crate::vfs::prefetch_step(); crate::discos::hotplug_idle() } hlt_idle(); if ready() { yield_now() } }
/// Ha outra tarefa pronta para rodar (o sistema esta ocupado): quem grava pela BIOS deve adiar.
pub fn busy() -> bool { ready() }
fn ready() -> bool { s().tasks.iter().any(|t| t.state == State::Ready && !t.frozen) }
/// Como `idle`, mas so dorme se ninguem estiver pronto (para quem vigia uma sessao grafica sem atrasa-la).
pub fn relax() { if !ready() { crate::klog::poll_idle(); crate::vfs::prefetch_step(); crate::discos::hotplug_idle(); hlt_idle() } if ready() { yield_now() } }
/// Congela ou solta o processo `root`, suas threads e todos os descendentes (troca de terminal).
pub fn freeze(root: u32, on: bool) {
    irqs_off(|| {
        let mut ids = vec![root];
        let mut i = 0;
        while i < ids.len() { let p = ids[i]; i += 1; for t in s().tasks.iter() { if t.ppid == p && t.tid == t.tgid && !ids.contains(&t.tgid) { ids.push(t.tgid) } } }
        for t in s().tasks.iter_mut() { if ids.contains(&t.tgid) { t.frozen = on } }
    })
}
/// Chamado a cada tick vindo de ring 3 (preempcao a cada 20 ms).
pub fn tick() { if (crate::pit::ticks() % 2 == 0 || boost_pendente()) && s().tasks.len() > 1 { yield_now() } }
pub fn wait_until(mut cond: impl FnMut() -> bool) { loop { if cond() { return } cur().state = State::Waiting; schedule() } }
/// Dorme `us` microssegundos (sem arredondar para 10 ms): ate ~12 ms do prazo arma o timer fino (RTC 1024 Hz, erro < ~1 ms); antes disso acorda a cada tick.
// Prioridade de quem dorme com prazo (ex.: j2me/gba esperando o proximo quadro): ao vencer o prazo passa na frente do rodizio e,
// via IRQ8 (RTC 1024 Hz) ou tick, preempta quem estiver rodando — antes esperava ate 20 ms (mais que um quadro de 16 ms).
static BOOST_TID: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(u32::MAX);
static BOOST_DL: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);
fn boost_idx(sc: &Sched) -> Option<usize> {
    use core::sync::atomic::Ordering::Relaxed;
    let tid = BOOST_TID.load(Relaxed); if tid == u32::MAX { return None }
    let i = sc.tasks.iter().position(|t| t.tid == tid)?;
    let t = &sc.tasks[i];
    if t.state == State::Ready && !t.frozen && (crate::pit::micros() as u32).wrapping_sub(BOOST_DL.load(Relaxed)) as i32 >= 0 { Some(i) } else { None }
}
/// Ha um dormente com prazo vencido esperando CPU (e nao e a tarefa atual)?
pub fn boost_pendente() -> bool { let sc = s(); boost_idx(sc).map_or(false, |i| &*sc.tasks[i] as *const Task != sc.cur as *const Task) }
/// Chamado pela IRQ8 (timer fino): cede a CPU se o dormente venceu.
pub fn wake_boost() { if boost_pendente() { yield_now() } }
pub fn sleep_us(us: u64) {
    let end = crate::pit::micros() + us;
    BOOST_TID.store(cur().tid, core::sync::atomic::Ordering::Relaxed); BOOST_DL.store(end as u32, core::sync::atomic::Ordering::Relaxed);
    loop {
        let now = crate::pit::micros();
        if now >= end { return }
        if end - now < 12_000 { crate::pit::fine_arm(end) }
        cur().state = State::Waiting; schedule();
    }
}
/// `sched_yield` barato: so troca de contexto se existir outro processo pronto.
pub fn yield_cheap() { let me = cur() as *const Task; if s().tasks.iter().any(|t| &**t as *const Task != me && t.state == State::Ready && !t.frozen) { yield_now() } }

// ---- criacao ----
pub const CLONE_VM: u32 = 0x100; pub const CLONE_SETTLS: u32 = 0x80000; pub const CLONE_THREAD: u32 = 0x10000;
pub const CLONE_PARENT_SETTID: u32 = 0x100000; pub const CLONE_CHILD_CLEARTID: u32 = 0x200000; pub const CLONE_CHILD_SETTID: u32 = 0x1000000;

/// Le um `struct user_desc` (set_thread_area/CLONE_SETTLS) e devolve o descritor GDT; so o slot 6 (selector 0x33) existe.
pub fn tls_from_user(a: &mut AddrSpace, p: u32) -> Result<u64, i32> {
    let mut b = [0u8; 16];
    if !a.read(p, &mut b) { return Err(-14) }
    let w = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let (entry, base, limit, fl) = (w(0), w(4), w(8), w(12));
    if entry != 6 && entry != u32::MAX { return Err(-22) }
    if entry == u32::MAX && !a.write(p, &6u32.to_le_bytes()) { return Err(-14) }
    // Rejeita bits reservados para evitar aceitar descritores com semantica
    // que o GDT simplificado do Ferrix nao implementa.
    if fl & !0x7F != 0 { return Err(-22) }
    Ok(gdt::make_tls(base, limit, fl & 0x10 != 0))
}

pub fn do_fork(f: &UFrame, flags: u32, newsp: u32, ptid: u32, tls: u32, ctid: u32) -> Result<u32, i32> {
    let p = cur();
    // CLONE_THREAD sem CLONE_VM produziria threads com grupos compartilhados,
    // mas espacos de endereco independentes; este kernel ainda nao suporta isso.
    if flags & CLONE_THREAD != 0 && flags & CLONE_VM == 0 { return Err(-22) }
    let aspace = if flags & CLONE_VM != 0 { p.aspace.clone() } else {
        match &p.aspace { Some(a) => Some(Arc::new(Kcell::new(a.get().fork().ok_or(-12)?))), None => None } };
    let tid = alloc_tid().ok_or(-11)?; let thread = flags & CLONE_THREAD != 0;
    let mut uf = *f; uf.tf.eax = 0; if newsp != 0 { uf.esp = newsp }
    let mut t = new_task(tid, if thread { p.tgid } else { tid }, if thread { NOBODY } else { p.tgid }, aspace, &uf, p.name.clone(), p.cwd.clone());
    t.uid = p.uid; t.gid = p.gid; t.tls = p.tls; t.fds = p.fds.clone();
    if flags & CLONE_SETTLS != 0 { t.tls = tls_from_user(p.aspace.as_ref().ok_or(-14)?.get(), tls)? }
    if flags & CLONE_CHILD_CLEARTID != 0 { t.clear_tid = ctid }
    if flags & CLONE_PARENT_SETTID != 0 {
        let Some(a) = p.aspace.as_ref() else { return Err(-14) };
        if !a.get().write(ptid, &tid.to_le_bytes()) { return Err(-14) }
    }
    if flags & CLONE_CHILD_SETTID != 0 {
        let Some(a) = t.aspace.as_ref() else { return Err(-14) };
        if !a.get().write(ctid, &tid.to_le_bytes()) { return Err(-14) }
    }
    add(t); Ok(tid)
}

/// Cria um processo filho de usuario (filho da tarefa atual) rodando `path`.
#[allow(dead_code)]
pub fn spawn(path: &str, args: &[String]) -> Result<u32, i32> { let c = cur().cwd.clone(); spawn_as(path, args, 0, c) }
/// Como `spawn`, mas com uid/gid e diretorio atual da sessao que chamou (o shell passa o usuario logado).
pub fn spawn_as(path: &str, args: &[String], uid: u32, cwd: String) -> Result<u32, i32> {
    let home = if uid == 0 { "/root" } else { "/home/live" };
    let user = if uid == 0 { "root" } else { "live" };
    let env = alloc::vec![
        String::from("PATH=/bin:/usr/bin:/sbin:/usr/sbin"),
        alloc::format!("HOME={}", home),
        alloc::format!("USER={}", user),
        alloc::format!("LOGNAME={}", user),
        alloc::format!("PWD={}", cwd),
        String::from("SHELL=/bin/sh"),
        String::from("TERM=linux"),
        String::from("TMPDIR=/tmp"),
    ];
    let img = crate::exec::load(path, args, &env)?;
    let mut uf: UFrame = unsafe { core::mem::zeroed() };
    uf.tf.eip = img.entry; uf.tf.cs = 0x1B; uf.tf.eflags = 0x202; uf.esp = img.sp; uf.ss = 0x23;
    uf.tf.ds = 0x23; uf.tf.es = 0x23; uf.tf.fs = 0x23; uf.tf.gs = 0x23;
    let tid = alloc_tid().ok_or(-11)?; let p = cur();
    let mut t = new_task(tid, tid, p.tgid, Some(Arc::new(Kcell::new(img.aspace))), &uf, path.into(), cwd);
    t.uid = uid; t.gid = uid; t.fds = crate::fd::std_fds(); add(t);
    Ok(tid)
}

// ---- saida e espera ----
pub fn exit_task(status: i32, group: bool) -> ! {
    arch::cli();
    let c = cur();
    if c.clear_tid != 0 { if let Some(a) = &c.aspace { a.get().write(c.clear_tid, &0u32.to_le_bytes()); } wake_all() }
    let leader = c.tid == c.tgid;
    if leader || group { crate::klog::event("exit", format_args!("pid={} {} status={:#x}", c.tgid, c.name, status)) }
    // Encerramento do processo todo. O lider morto por OUTRA thread (crash numa thread) mantem o pai e recebe o status: antes virava orfao (ppid NOBODY) e era
    // apagado, entao o pai nunca via o fim (wait4 -> ECHILD / rx achava que o programa ainda rodava).
    if group || leader { for t in s().tasks.iter_mut() { if t.tgid == c.tgid && t.tid != c.tid && t.state != State::Zombie { t.state = State::Zombie; if t.tid == t.tgid { t.status = status } else { t.ppid = NOBODY } } } }
    if leader || group { for t in s().tasks.iter_mut() { if t.ppid == c.tgid && t.tid != c.tid { t.ppid = NOBODY } } }
    c.status = status; c.fds.clear();
    let a = c.aspace.take();
    crate::paging::switch(None); drop(a);
    c.state = State::Zombie;
    wake_all();
    schedule();
    loop { arch::hlt() }
}
/// Excecao fatal em ring 3: equivale a morrer por sinal.
pub fn fatal(sig: i32, f: &TrapFrame, what: &str) -> ! {
    kprintln!("[{}] {} ({}) killed by signal {}: {} at eip={:08x}", cur().tid, cur().name, cur().tgid, sig, what, f.eip);
    crate::klog::event("crash", format_args!("pid={} tid={} {} sinal={} {} eip={:08x}", cur().tgid, cur().tid, cur().name, sig, what, f.eip));
    crate::klog::urgent();
    exit_task(sig, true)
}

/// Procura um filho zumbi de `me` (pid -1 = qualquer) e o remove. `Err(-10)` = sem filhos (ECHILD).
fn reap(me: u32, pid: i32) -> Result<Option<(u32, i32)>, i32> {
    irqs_off(|| {
        let tasks = &mut s().tasks;
        let mine = |t: &Box<Task>| t.ppid == me && t.tid == t.tgid && (pid <= 0 || t.tgid == pid as u32);
        if !tasks.iter().any(mine) { return Err(-10) }
        match tasks.iter().position(|t| mine(t) && t.state == State::Zombie) {
            Some(i) => { let t = tasks.remove(i); Ok(Some((t.tgid, t.status))) }
            None => Ok(None),
        }
    })
}
/// wait4: `nohang` devolve Ok(None) em vez de bloquear.
pub fn wait(pid: i32, nohang: bool) -> Result<Option<(u32, i32)>, i32> {
    let me = cur().tgid;
    let mut res = Ok(None);
    wait_until(|| { res = reap(me, pid); !matches!(res, Ok(None)) || nohang });
    res
}
/// Roda `path` e espera (para o shell do kernel). Devolve o status de espera estilo Linux.
pub fn run_wait(path: &str, args: &[String]) -> Result<i32, i32> { let c = cur().cwd.clone(); run_wait_as(path, args, 0, c) }
pub fn run_wait_as(path: &str, args: &[String], uid: u32, cwd: String) -> Result<i32, i32> {
    let pid = spawn_as(path, args, uid, cwd)?;
    match wait(pid as i32, false)? { Some((_, st)) => Ok(st), None => Err(-10) }
}
