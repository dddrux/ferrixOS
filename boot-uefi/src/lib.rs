#![no_std]
//! Ferramentas de resgate do EFI. Todos os buffers continuam válidos sem Boot Services.
use core::fmt::{self, Write};
use heapless::{String, Vec};
type Name = String<24>;
type Text = String<512>;
const FULL: &str = "limite excedido";
const BAD: &str = "argumento invalido";
const MISSING: &str = "arquivo ausente";
type Result<T = ()> = core::result::Result<T, &'static str>;

struct File {
    dir: Name,
    name: Name,
    text: Text,
}
#[derive(Default)]
pub struct Ram {
    dirs: Vec<Name, 8>,
    cwd: Name,
    files: Vec<File, 12>,
    vars: Vec<(Name, String<80>), 8>,
    history: Vec<String<96>, 8>,
}
fn name(s: &str) -> Result<Name> {
    if s.is_empty()
        || matches!(s, "." | "..")
        || s.contains('/')
        || !s.bytes().all(|b| b.is_ascii_graphic())
    {
        return Err(BAD);
    }
    s.try_into().map_err(|_| FULL)
}
fn arg(s: &str) -> (&str, &str) {
    let s = s.trim_start();
    let (a, b) = s.split_at(s.find(' ').unwrap_or(s.len()));
    (a, b.trim_start())
}
fn number(s: &str) -> Result<usize> {
    s.parse().ok().filter(|v| (1..=512).contains(v)).ok_or(BAD)
}
fn path(d: &str, n: &str, w: &mut impl Write) -> fmt::Result {
    if !d.is_empty() {
        write!(w, "/{d}")?
    }
    writeln!(w, "/{n}")
}
impl Ram {
    fn index(&self, n: &str) -> Result<usize> {
        self.files
            .iter()
            .position(|f| f.dir == self.cwd && f.name == n)
            .ok_or(MISSING)
    }
    fn read(&self, n: &str) -> Result<&str> {
        Ok(&self.files[self.index(n)?].text)
    }
    fn put(&mut self, n: &str, t: &str) -> Result {
        let text = Text::try_from(t).map_err(|_| FULL)?;
        if let Ok(i) = self.index(n) {
            self.files[i].text = text;
            return Ok(());
        }
        if self.cwd.is_empty() && self.dirs.iter().any(|d| d == n) {
            return Err("diretorio existente");
        }
        self.files
            .push(File {
                dir: self.cwd.clone(),
                name: name(n)?,
                text,
            })
            .map_err(|_| FULL)
    }
    pub fn run(&mut self, line: &str, w: &mut impl Write) -> Result {
        if !line.is_ascii() || line.len() > 96 {
            return Err(BAD);
        }
        let (cmd, args) = arg(line);
        if cmd.is_empty() {
            return Ok(());
        }
        if self.history.is_full() {
            self.history.remove(0);
        }
        self.history
            .push(line.try_into().map_err(|_| FULL)?)
            .map_err(|_| FULL)?;
        let (a, b) = arg(args);
        let (x, y) = arg(b);
        macro_rules! say {($($t:tt)*)=>{writeln!(w,$($t)*).map_err(|_|FULL)?}}
        match cmd {
            "pwd" => say!("/{}", self.cwd),
            "cd" => {
                if matches!(a, "/" | ".." | "") {
                    self.cwd.clear()
                } else {
                    self.cwd = self
                        .dirs
                        .iter()
                        .find(|d| d.as_str() == a.trim_start_matches('/'))
                        .ok_or("diretorio ausente")?
                        .clone()
                }
            }
            "mkdir" => {
                let n = name(a)?;
                if !self.cwd.is_empty() || self.dirs.contains(&n) || self.index(a).is_ok() {
                    return Err(BAD);
                }
                self.dirs.push(n).map_err(|_| FULL)?
            }
            "rmdir" => {
                let i = self.dirs.iter().position(|d| d == a).ok_or(BAD)?;
                if self.files.iter().any(|f| f.dir == a) || self.cwd == a {
                    return Err("diretorio ocupado");
                }
                self.dirs.remove(i);
            }
            "ls" => {
                if self.cwd.is_empty() {
                    for d in &self.dirs {
                        say!("{d}/")
                    }
                }
                for f in self.files.iter().filter(|f| f.dir == self.cwd) {
                    say!("{} {}", f.name, f.text.len())
                }
            }
            "find" => {
                for f in self.files.iter().filter(|f| f.name.contains(a)) {
                    path(&f.dir, &f.name, w).map_err(|_| FULL)?
                }
            }
            "df" => say!(
                "RAM: {} de 12 arquivos, {} de 8 pastas",
                self.files.len(),
                self.dirs.len()
            ),
            "du" => say!(
                "{} bytes",
                self.files
                    .iter()
                    .filter(|f| self.cwd.is_empty() || f.dir == self.cwd)
                    .map(|f| f.text.len())
                    .sum::<usize>()
            ),
            "touch" => {
                if self.index(a).is_err() {
                    self.put(a, "")?
                }
            }
            "write" | "append" => {
                let mut t = Text::new();
                if cmd == "append" {
                    if let Ok(s) = self.read(a) {
                        t.push_str(s).map_err(|_| FULL)?
                    }
                }
                writeln!(t, "{b}").map_err(|_| FULL)?;
                self.put(a, &t)?
            }
            "cp" | "mv" => {
                let i = self.index(a)?;
                if self.index(b).is_ok() || self.cwd.is_empty() && self.dirs.iter().any(|d| d == b)
                {
                    return Err("destino existente");
                }
                if cmd == "mv" {
                    self.files[i].name = name(b)?
                } else {
                    let t = self.files[i].text.clone();
                    self.put(b, &t)?
                }
            }
            "rm" => {
                self.files.remove(self.index(a)?);
            }
            "stat" => {
                let t = self.read(a)?;
                say!("{a}: {} bytes, {} linhas", t.len(), t.lines().count())
            }
            "cat" => w.write_str(self.read(a)?).map_err(|_| FULL)?,
            "wc" => {
                let s = self.read(a)?;
                say!(
                    "{} {} {}",
                    s.lines().count(),
                    s.split_whitespace().count(),
                    s.len()
                )
            }
            "head" => {
                for s in self.read(b)?.lines().take(number(a)?) {
                    say!("{s}")
                }
            }
            "tail" => {
                let s = self.read(b)?;
                for line in s.lines().skip(s.lines().count().saturating_sub(number(a)?)) {
                    say!("{line}")
                }
            }
            "grep" => {
                for s in self.read(b)?.lines().filter(|s| s.contains(a)) {
                    say!("{s}")
                }
            }
            "cut" => {
                let i = number(a)? - 1;
                for s in self.read(b)?.lines() {
                    say!("{}", s.split_whitespace().nth(i).unwrap_or(""))
                }
            }
            "tr" => {
                if a.len() != 1 || x.len() != 1 {
                    return Err(BAD);
                }
                for c in self.read(y)?.bytes() {
                    w.write_char(if c == a.as_bytes()[0] {
                        x.as_bytes()[0]
                    } else {
                        c
                    } as char)
                        .map_err(|_| FULL)?
                }
            }
            "nl" => {
                for (i, s) in self.read(a)?.lines().enumerate() {
                    say!("{} {s}", i + 1)
                }
            }
            "tac" => {
                for s in self.read(a)?.lines().rev() {
                    say!("{s}")
                }
            }
            "rev" => {
                for s in self.read(a)?.lines() {
                    for c in s.chars().rev() {
                        w.write_char(c).map_err(|_| FULL)?
                    }
                    say!()
                }
            }
            "uniq" => {
                let mut last = None;
                for s in self.read(a)?.lines() {
                    if Some(s) != last {
                        say!("{s}")
                    }
                    last = Some(s)
                }
            }
            "sort" => {
                let mut v = Vec::<&str, 128>::new();
                for s in self.read(a)?.lines() {
                    v.push(s).map_err(|_| FULL)?
                }
                v.sort_unstable();
                for s in v {
                    say!("{s}")
                }
            }
            "fold" => {
                let width = number(a)?;
                for s in self.read(b)?.lines() {
                    for chunk in s.as_bytes().chunks(width) {
                        say!("{}", core::str::from_utf8(chunk).map_err(|_| BAD)?)
                    }
                }
            }
            "hexdump" => {
                for (i, row) in self.read(a)?.as_bytes().chunks(16).enumerate() {
                    write!(w, "{:04x}:", 16 * i).map_err(|_| FULL)?;
                    for v in row {
                        write!(w, " {v:02x}").map_err(|_| FULL)?
                    }
                    say!()
                }
            }
            "cmp" => {
                let (l, r) = (self.read(a)?, self.read(b)?);
                if l == r {
                    say!("iguais")
                } else {
                    say!(
                        "diferem no byte {}",
                        1 + l.bytes().zip(r.bytes()).take_while(|(a, b)| a == b).count()
                    )
                }
            }
            "paste" | "diff" => {
                let mut l = self.read(a)?.lines();
                let mut r = self.read(b)?.lines();
                for i in 1.. {
                    let pair = (l.next(), r.next());
                    if pair == (None, None) {
                        break;
                    }
                    let (left, right) = (pair.0.unwrap_or(""), pair.1.unwrap_or(""));
                    if cmd == "paste" {
                        say!("{left} | {right}")
                    } else if pair.0 != pair.1 {
                        say!("{i}: -{left} +{right}")
                    }
                }
            }
            "echo" => say!("{args}"),
            "basename" => say!(
                "{}",
                a.trim_end_matches('/').rsplit('/').next().unwrap_or("")
            ),
            "dirname" => say!(
                "{}",
                match a.trim_end_matches('/').rsplit_once('/') {
                    Some(("", _)) => "/",
                    Some((d, _)) => d,
                    None => ".",
                }
            ),
            "seq" => {
                for i in number(a)?..=number(b)? {
                    say!("{i}")
                }
            }
            "expr" => {
                let l = a.parse::<i64>().map_err(|_| BAD)?;
                let r = y.parse::<i64>().map_err(|_| BAD)?;
                let n = match x {
                    "+" => l.checked_add(r),
                    "-" => l.checked_sub(r),
                    "*" => l.checked_mul(r),
                    "/" => l.checked_div(r),
                    "%" => l.checked_rem(r),
                    _ => None,
                }
                .ok_or(BAD)?;
                say!("{n}")
            }
            "set" => {
                let k = name(a)?;
                let v = String::<80>::try_from(b).map_err(|_| FULL)?;
                if let Some(p) = self.vars.iter_mut().find(|p| p.0 == k) {
                    p.1 = v
                } else {
                    self.vars.push((k, v)).map_err(|_| FULL)?
                }
            }
            "unset" => {
                let i = self.vars.iter().position(|p| p.0 == a).ok_or(BAD)?;
                self.vars.remove(i);
            }
            "env" => {
                for (k, v) in &self.vars {
                    if a.is_empty() || k == a {
                        say!("{k}={v}")
                    }
                }
            }
            "history" => {
                for (i, s) in self.history.iter().enumerate() {
                    say!("{} {s}", i + 1)
                }
            }
            _ => return Err("comando desconhecido (help)"),
        }
        Ok(())
    }
}

impl Ram {
    /// O firmware só fornece dados. Nunca interpretar o arquivo de entrada como comandos.
    pub fn import(&mut self, bytes: &[u8]) -> Result {
        if !bytes
            .iter()
            .all(|&c| c.is_ascii_graphic() || matches!(c, b' ' | b'\n' | b'\r'))
        {
            return Err(BAD);
        }
        self.put("guia", core::str::from_utf8(bytes).map_err(|_| BAD)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atomic_append_and_bounds() {
        let mut ram = Ram::default();
        let mut out = String::<64>::new();
        ram.import(&[b'a'; 512]).unwrap();
        assert_eq!(ram.run("append guia x", &mut out), Err(FULL));
        assert_eq!(ram.read("guia").unwrap().len(), 512);
        assert!(ram.import(b"\x1b[31m").is_err());
        assert!(ram.run("expr 1 / 0", &mut out).is_err());
        assert!(ram.run("fold 0 guia", &mut out).is_err());
        assert!(ram.run("mv guia a b", &mut out).is_err());
    }
    #[test]
    fn folders_and_collision() {
        let mut ram = Ram::default();
        let mut out = String::<64>::new();
        for cmd in ["mkdir docs", "cd docs", "write a first", "write b second"] {
            ram.run(cmd, &mut out).unwrap();
        }
        assert!(ram.run("cp a b", &mut out).is_err());
        assert_eq!(ram.read("b"), Ok("second\n"));
        ram.run("cd /", &mut out).unwrap();
        assert_eq!(ram.read("a"), Err(MISSING));
        assert!(ram.run("rmdir docs", &mut out).is_err());
    }
    #[test]
    fn filters() {
        let mut ram = Ram::default();
        ram.import(b"z\na\na\n").unwrap();
        for (cmd, expected) in [
            ("sort guia", "a\na\nz\n"),
            ("uniq guia", "z\na\n"),
            ("tail 2 guia", "a\na\n"),
            ("head 1 guia", "z\n"),
            ("tac guia", "a\na\nz\n"),
        ] {
            let mut out = String::<64>::new();
            ram.run(cmd, &mut out).unwrap();
            assert_eq!(out.as_str(), expected)
        }
    }
}
