use core::arch::global_asm;
// ebx/esi são reservados pelo compilador: a chamada é feita em assembly puro.
global_asm!(".globl ferrix_syscall3", "ferrix_syscall3:", "push ebx", "mov eax,[esp+8]", "mov ebx,[esp+12]", "mov ecx,[esp+16]", "mov edx,[esp+20]", "int 0x80", "pop ebx", "ret");
extern "C" { fn ferrix_syscall3(n: u32, a: u32, b: u32, c: u32) -> i32; }
pub fn exit(code: u32) -> ! { loop { unsafe { ferrix_syscall3(1, code, 0, 0); } } }
pub fn write(fd: u32, b: &[u8]) { unsafe { ferrix_syscall3(4, fd, b.as_ptr() as u32, b.len() as u32); } }
/// `path` precisa terminar em 0.
pub fn open(path: &[u8], flags: u32) -> i32 { unsafe { ferrix_syscall3(5, path.as_ptr() as u32, flags, 0) } }
fn ioctl(fd: u32, req: u32, arg: u32) -> i32 { unsafe { ferrix_syscall3(54, fd, req, arg) } }
pub struct Fb(u32);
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
