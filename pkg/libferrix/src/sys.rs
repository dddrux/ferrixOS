use core::arch::global_asm;
// ebx/esi são reservados pelo compilador: a chamada é feita em assembly puro.
global_asm!(".globl ferrix_syscall3", "ferrix_syscall3:", "push ebx", "mov eax,[esp+8]", "mov ebx,[esp+12]", "mov ecx,[esp+16]", "mov edx,[esp+20]", "int 0x80", "pop ebx", "ret");
global_asm!(".globl ferrix_syscall6", "ferrix_syscall6:", "push ebx", "push esi", "push edi", "push ebp", "mov eax,[esp+20]", "mov ebx,[esp+24]", "mov ecx,[esp+28]", "mov edx,[esp+32]", "mov esi,[esp+36]", "mov edi,[esp+40]", "mov ebp,[esp+44]", "int 0x80", "pop ebp", "pop edi", "pop esi", "pop ebx", "ret");
extern "C" { fn ferrix_syscall3(n: u32, a: u32, b: u32, c: u32) -> i32; fn ferrix_syscall6(n: u32, a: u32, b: u32, c: u32, d: u32, e: u32, f: u32) -> i32; }
pub fn close(fd: u32) { unsafe { ferrix_syscall3(6, fd, 0, 0); } }
pub fn read(fd: u32, b: &mut [u8]) -> i32 { unsafe { ferrix_syscall3(3, fd, b.as_mut_ptr() as u32, b.len() as u32) } }
/// `fds`: pares (fd, eventos) no formato pollfd do Linux; devolve quantos ficaram prontos.
pub fn poll(fds: &mut [PollFd], ms: i32) -> i32 { unsafe { ferrix_syscall3(168, fds.as_mut_ptr() as u32, fds.len() as u32, ms as u32) } }
#[repr(C)] #[derive(Clone, Copy)] pub struct PollFd { pub fd: i32, pub ev: i16, pub rev: i16 }
pub fn ioctl_pub(fd: u32, req: u32, arg: u32) -> i32 { ioctl(fd, req, arg) }
/// Memoria anonima (back buffer), zerada. None se falhar.
pub fn mmap_anon(len: usize) -> Option<*mut u32> { let r = unsafe { ferrix_syscall6(192, 0, len as u32, 3, 0x22, u32::MAX, 0) }; if (-4095..0).contains(&r) { None } else { Some(r as u32 as *mut u32) } }
/// mmap2 de um dispositivo (ex.: /dev/fb0), leitura+escrita, compartilhado. None se falhar.
pub fn mmap_dev(fd: u32, len: usize) -> Option<*mut u32> { let r = unsafe { ferrix_syscall6(192, 0, len as u32, 3, 1, fd, 0) }; if (-4095..0).contains(&r) { None } else { Some(r as u32 as *mut u32) } }
/// execve(path, [path], []): o processo se recarrega (mesmo pid). `path` termina em 0.
pub fn reexec(path: &[u8]) -> ! { let argv = [path.as_ptr() as u32, 0]; let envp = [0u32]; unsafe { ferrix_syscall3(11, path.as_ptr() as u32, argv.as_ptr() as u32, envp.as_ptr() as u32); } exit(1) }
pub fn exit(code: u32) -> ! { loop { unsafe { ferrix_syscall3(1, code, 0, 0); } } }
/// fork + execve(argv[0], argv): inicia um processo em segundo plano e devolve o pid (<0 = erro). Cada texto termina em 0 (ate 5 argumentos).
pub fn spawn(argv: &[&[u8]]) -> i32 {
    let mut v = [0u32; 6]; for (k, a) in argv.iter().take(5).enumerate() { v[k] = a.as_ptr() as u32 }
    let r = unsafe { ferrix_syscall3(2, 0, 0, 0) };
    if r != 0 { return r }
    let envp = [0u32];
    // argv[0] sem '/': procura em /bin, /usr/bin e /home/live (mesma ordem do shell do kernel); com '/': usa como esta
    let nome = argv[0]; let n = nome.len().saturating_sub(1);
    if nome[..n].contains(&b'/') { unsafe { ferrix_syscall3(11, v[0], v.as_ptr() as u32, envp.as_ptr() as u32); } exit(127) }
    for dir in [&b"/bin/"[..], b"/usr/bin/", b"/home/live/"] {
        let mut p = [0u8; 96]; if dir.len() + nome.len() > 96 { continue }
        p[..dir.len()].copy_from_slice(dir); p[dir.len()..dir.len() + nome.len()].copy_from_slice(nome);
        unsafe { ferrix_syscall3(11, p.as_ptr() as u32, v.as_ptr() as u32, envp.as_ptr() as u32); }
    }
    exit(127)
}
/// `Some(codigo de saida)` quando o processo `pid` ja saiu (wait4 com WNOHANG; erro = `Some(-1)`), `None` se ainda roda.
pub fn terminou(pid: i32) -> Option<i32> { let mut st = 0u32; let r = unsafe { ferrix_syscall3(114, pid as u32, &mut st as *mut u32 as u32, 1) }; if r == 0 { None } else if r < 0 { Some(-1) } else { Some(((st >> 8) & 0xff) as i32) } }
/// SIGKILL no processo e espera ele sair.
pub fn matar(pid: i32) { let mut st = 0u32; unsafe { ferrix_syscall3(37, pid as u32, 9, 0); ferrix_syscall3(114, pid as u32, &mut st as *mut u32 as u32, 0); } }
pub fn write(fd: u32, b: &[u8]) { unsafe { ferrix_syscall3(4, fd, b.as_ptr() as u32, b.len() as u32); } }
/// `path` precisa terminar em 0.
/// Como `write`, mas devolve quantos bytes foram aceitos (ou errno negativo). /dev/dsp nao bloqueia: pode aceitar menos que `b.len()`.
pub fn write_n(fd: u32, b: &[u8]) -> i32 { unsafe { ferrix_syscall3(4, fd, b.as_ptr() as u32, b.len() as u32) } }
/// Dorme `ms` milissegundos (nanosleep).
pub fn dormir_ms(ms: u32) { let t = [ms / 1000, (ms % 1000) * 1_000_000]; unsafe { ferrix_syscall3(162, t.as_ptr() as u32, 0, 0); } }
pub fn open(path: &[u8], flags: u32) -> i32 { unsafe { ferrix_syscall3(5, path.as_ptr() as u32, flags, 0) } }
fn ioctl(fd: u32, req: u32, arg: u32) -> i32 { unsafe { ferrix_syscall3(54, fd, req, arg) } }
/// Segundos desde 1970 (hora do RTC, a mesma do comando `date`).
pub fn time() -> u32 { unsafe { ferrix_syscall3(13, 0, 0, 0) as u32 } }
/// reboot: 0x01234567 reinicia, 0x4321FEDC desliga.
pub fn reboot(cmd: u32) { unsafe { ferrix_syscall3(88, 0xfee1_dead, 672_274_793, cmd); } }
fn nul(p: &str, o: &mut [u8; 128]) -> bool { let b = p.as_bytes(); if b.len() > 126 { return false } o[..b.len()].copy_from_slice(b); o[b.len()] = 0; true }
/// Troca a pasta atual do processo.
pub fn chdir(p: &str) -> i32 { let mut o = [0u8; 128]; if !nul(p, &mut o) { return -1 } unsafe { ferrix_syscall3(12, o.as_ptr() as u32, 0, 0) } }
/// Pasta atual do processo (syscall 183); devolve o tamanho do caminho (sem o 0 final), 0 se falhar.
pub fn getcwd(o: &mut [u8]) -> usize { let r = unsafe { ferrix_syscall3(183, o.as_mut_ptr() as u32, o.len() as u32, 0) }; if r > 1 { r as usize - 1 } else { 0 } }
/// uid do processo (syscall 24).
pub fn getuid() -> u32 { unsafe { ferrix_syscall3(24, 0, 0, 0) as u32 } }
/// Roda uma linha no shell do kernel (syscall 503) e copia a saida de texto para `out`; devolve quantos bytes.
pub fn shell(linha: &[u8], out: &mut [u8]) -> usize {
    let mut l = [0u8; 128]; let n = linha.len().min(127); l[..n].copy_from_slice(&linha[..n]);
    let r = unsafe { ferrix_syscall3(503, l.as_ptr() as u32, out.as_mut_ptr() as u32, out.len() as u32) };
    if r > 0 { (r as usize).min(out.len()) } else { 0 }
}
/// Le um arquivo inteiro (ate `buf.len()` bytes); `path` termina em 0. Devolve quantos bytes leu (0 se falhar).
pub fn ler(path: &[u8], buf: &mut [u8]) -> usize {
    let f = open(path, 0); if f < 0 { return 0 }
    let mut n = 0;
    while n < buf.len() { let r = read(f as u32, &mut buf[n..]); if r <= 0 { break } n += r as usize }
    close(f as u32); n
}
/// Grava `dados` em `path` (termina em 0). `flags`: 0x241 = criar/truncar; 1 = so escrever (arquivos de /proc).
pub fn gravar(path: &[u8], dados: &[u8], flags: u32) -> bool {
    let f = open(path, flags); if f < 0 { return false }
    write(f as u32, dados); close(f as u32); true
}
/// Chama `f(nome, e_pasta)` para cada entrada de uma pasta (`path` termina em 0; "." e ".." incluidos).
pub fn listar(path: &[u8], mut f: impl FnMut(&[u8], bool)) {
    let d = open(path, 0); if d < 0 { return }
    let mut b = [0u8; 2048];
    loop {
        let n = unsafe { ferrix_syscall3(220, d as u32, b.as_mut_ptr() as u32, b.len() as u32) };
        if n <= 0 { break }
        let (n, mut o) = (n as usize, 0);
        while o + 19 < n {
            let rl = u16::from_le_bytes([b[o + 16], b[o + 17]]) as usize; if rl < 20 || o + rl > n { break }
            let nome = &b[o + 19..o + rl]; let fim = nome.iter().position(|&c| c == 0).unwrap_or(nome.len());
            f(&nome[..fim], b[o + 18] == 4); o += rl;
        }
    }
    close(d as u32);
}
pub struct Fb(pub u32);
impl Fb {
    pub fn abrir() -> Option<Fb> { let f = open(b"/dev/fb0\0", 2); if f < 0 { None } else { Some(Fb(f as u32)) } }
    pub fn atual(&self) -> Option<(u32, u32)> {
        let mut v = [0u32; 40];
        if ioctl(self.0, 0x4600, v.as_mut_ptr() as u32) < 0 { None } else { Some((v[0], v[1])) }
    }
    pub fn modos(&self) -> [(u32, u32); 8] {
        let mut b = [(0u32, 0u32); 8]; ioctl(self.0, 0x46F2, b.as_mut_ptr() as u32); b
    }
    pub fn edid(&self) -> Option<[u8; 128]> {
        let mut e = [0u8; 128];
        if ioctl(self.0, 0x46F3, e.as_mut_ptr() as u32) < 0 { None } else { Some(e) }
    }
    pub fn trocar(&self, w: u32, h: u32) -> bool { ioctl(self.0, 0x46F1, w | (h << 16)) >= 0 }
}
// Rotinas de memória que o compilador chama (sem libc). `weak`: cede às do compiler-builtins, se houver.
global_asm!(
    ".weak memset", "memset:", "push edi", "mov edi,[esp+8]", "mov eax,[esp+12]", "mov ecx,[esp+16]", "rep stosb", "mov eax,[esp+8]", "pop edi", "ret",
    ".weak memcpy", "memcpy:", "push esi", "push edi", "mov edi,[esp+12]", "mov esi,[esp+16]", "mov ecx,[esp+20]", "rep movsb", "mov eax,[esp+12]", "pop edi", "pop esi", "ret",
    ".weak memcmp", ".weak bcmp", "memcmp:", "bcmp:", "push esi", "push edi", "mov esi,[esp+12]", "mov edi,[esp+16]", "mov ecx,[esp+20]", "xor eax,eax", "xor edx,edx", "test ecx,ecx", "je 2f", "repe cmpsb", "je 2f", "movzx eax,byte ptr [esi-1]", "movzx edx,byte ptr [edi-1]", "sub eax,edx", "2:", "pop edi", "pop esi", "ret",
    ".weak strlen", "strlen:", "mov edx,[esp+4]", "mov eax,edx", "3:", "cmp byte ptr [eax],0", "je 4f", "inc eax", "jmp 3b", "4:", "sub eax,edx", "ret",
);
/// mkdir / rename / unlink (caminhos terminados em 0). Devolvem 0 ou -errno.
pub fn mkdir(p: &[u8]) -> i32 { unsafe { ferrix_syscall3(39, p.as_ptr() as u32, 0o755, 0) } }
pub fn renomear(de: &[u8], para: &[u8]) -> i32 { unsafe { ferrix_syscall3(38, de.as_ptr() as u32, para.as_ptr() as u32, 0) } }
pub fn apagar(p: &[u8]) -> i32 { unsafe { ferrix_syscall3(10, p.as_ptr() as u32, 0, 0) } }
pub fn munmap(p: *mut u32, len: usize) { unsafe { ferrix_syscall3(91, p as u32, len as u32, 0); } }
/// Le o arquivo inteiro (ate `max` bytes) numa memoria anonima nova: (ptr, bytes lidos, bytes mapeados). Libere com `munmap(ptr, mapeados)`.
pub fn ler_tudo(path: &[u8], max: usize) -> Option<(*mut u32, usize, usize)> {
    let f = open(path, 0); if f < 0 { return None }
    let sz = unsafe { ferrix_syscall3(19, f as u32, 0, 2) }; unsafe { ferrix_syscall3(19, f as u32, 0, 0); }
    if sz <= 0 || sz as usize > max { close(f as u32); return None }
    let (sz, mapa) = (sz as usize, (sz as usize + 4095) & !4095);
    let Some(m) = mmap_anon(mapa) else { close(f as u32); return None };
    let b = unsafe { core::slice::from_raw_parts_mut(m as *mut u8, sz) }; let mut n = 0;
    while n < sz { let r = read(f as u32, &mut b[n..]); if r <= 0 { break } n += r as usize }
    close(f as u32); Some((m, n, mapa))
}
/// Carga aos poucos (para o desktop nao travar): abre `path`, aloca o mapa e devolve (fd, mapa, tamanho do arquivo, tamanho do mapa).
pub fn ler_ini(path: &[u8], max: usize) -> Option<(i32, *mut u32, usize, usize)> {
    let f = open(path, 0); if f < 0 { return None }
    let sz = unsafe { ferrix_syscall3(19, f as u32, 0, 2) }; unsafe { ferrix_syscall3(19, f as u32, 0, 0); }
    if sz <= 0 || sz as usize > max { close(f as u32); return None }
    let (sz, mapa) = (sz as usize, (sz as usize + 4095) & !4095);
    let Some(m) = mmap_anon(mapa) else { close(f as u32); return None };
    Some((f, m, sz, mapa))
}
/// Le ate `max` bytes a partir de `n` (arquivo de `sz` bytes em `m`); devolve o total lido, ou `None` em erro/fim antes da hora.
pub fn ler_pedaco(f: i32, m: *mut u32, n: usize, sz: usize, max: usize) -> Option<usize> {
    let b = unsafe { core::slice::from_raw_parts_mut(m as *mut u8, sz) }; let fim = (n + max).min(sz);
    let r = read(f as u32, &mut b[n..fim]); if r <= 0 { None } else { Some(n + r as usize) }
}
/// Instalador do kernel (syscall 500): op 0 = MiB do disco `disco`, op 1 = copia um bloco (0..100, <0 erro), op 2 = 1 se sessao live.
pub fn instalador(op: u32, disco: u32, arg: u32) -> i32 { unsafe { ferrix_syscall3(500, op, disco, arg) } }

/// rmdir (pasta vazia; caminho terminado em 0). 0 ou -errno.
pub fn rmdir(p: &[u8]) -> i32 { unsafe { ferrix_syscall3(40, p.as_ptr() as u32, 0, 0) } }
/// Tamanho do arquivo em bytes (0 se nao abrir; ate 4 GiB). `p` termina em 0.
pub fn tamanho(p: &[u8]) -> u32 { let f = open(p, 0); if f < 0 { return 0 } let r = unsafe { ferrix_syscall3(19, f as u32, 0, 2) }; close(f as u32); if r < 0 { 0 } else { r as u32 } }
/// Milissegundos desde o boot (clock_gettime64 -> relogio monotonico), com volta de 32 bits; so serve para medir intervalos curtos (duplo clique).
pub fn ms() -> u32 { let mut o = [0u8; 16]; unsafe { ferrix_syscall3(403, 1, o.as_mut_ptr() as u32, 0); } u32::from_le_bytes([o[0], o[1], o[2], o[3]]).wrapping_mul(1000).wrapping_add(u32::from_le_bytes([o[8], o[9], o[10], o[11]]) / 1_000_000) }
/// Copia `de` para `para` (terminados em 0) em blocos de 8 KiB, sem carregar o arquivo inteiro. Se falhar no meio, apaga a copia parcial.
pub fn copiar(de: &[u8], para: &[u8]) -> bool {
    let a = open(de, 0); if a < 0 { return false }
    let b = open(para, 0x241); if b < 0 { close(a as u32); return false }
    let (mut buf, mut ok) = ([0u8; 8192], true);
    'l: loop {
        let r = read(a as u32, &mut buf); if r < 0 { ok = false; break } if r == 0 { break }
        let (r, mut o) = (r as usize, 0usize);
        while o < r { let w = unsafe { ferrix_syscall3(4, b as u32, buf[o..].as_ptr() as u32, (r - o) as u32) }; if w <= 0 { ok = false; break 'l } o += w as usize }
    }
    close(a as u32); close(b as u32); if !ok { apagar(para); } ok
}

/// Busca HTTP sem passar URLs pelo interpretador de comandos.
pub fn web(url: &[u8], out: &mut [u8]) -> usize {
    if url.last() != Some(&0) { return 0 }
    let r = unsafe { ferrix_syscall3(504, url.as_ptr() as u32, out.as_mut_ptr() as u32, out.len() as u32) };
    if r > 0 { (r as usize).min(out.len()) } else { 0 }
}

/// 505 opcional. A primeira chamada envia a acao, as seguintes consultam o quadro.
pub fn web_frame(ticket:u32, buffer:&mut [u8])->i32 {
    unsafe { ferrix_syscall3(505,ticket,buffer.as_mut_ptr() as u32,buffer.len() as u32) }
}
