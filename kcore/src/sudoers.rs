//! `/etc/sudoers` do Ferrix: um usuario por linha; `#` comenta. `root` sempre pode.
pub fn allowed(txt: &[u8], user: &str) -> bool {
    user == "root" || txt.split(|&b| b == b'\n').any(|l| {
        let l = l.split(|&b| b == b'#').next().unwrap_or(&[]);
        let l = core::str::from_utf8(l).unwrap_or("").trim().as_bytes();
        !l.is_empty() && l == user.as_bytes()
    })
}

#[cfg(test)]
mod t {
    use super::allowed;
    #[test]
    fn linhas_e_comentarios() {
        let f = b"# x\nlive # pode\n  ana\r\n#bob\n";
        assert!(allowed(f, "root") && allowed(f, "live") && allowed(f, "ana"));
        assert!(!allowed(f, "bob") && !allowed(f, "") && !allowed(f, "liv"));
    }
}
