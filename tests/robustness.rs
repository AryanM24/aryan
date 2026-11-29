//! Robustness fuzzing: the compiler must never crash, whatever it is given.
//!
//! This test takes every real program in examples/ and tests/cases/, mutates it
//! thousands of times (deleting, duplicating, swapping and inserting tokens and
//! bytes), and feeds each mutant to `aryan check`. A compile error is fine and
//! expected. A Rust panic (exit code 101, "panicked at") is a compiler bug.

use std::path::Path;
use std::process::Command;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

const FRAGMENTS: &[&str] = &[
    "(", ")", "[", "]", "{", "}", "|", "|>", "_", "..", "..=", "?", "??", ":", ":=", "=", "+=", "++", "^", "-",
    "\"", "\"{", "}\"", "\\", "#", ",", ".", "=>", "->", "!", "try ", "yeet ", "nothing", "spell ", "critter ",
    "perhaps ", "otherwise ", "chant ", " in ", "peek ", "brew ", "summon ", "oops ", "x", "xs", "0", "-1",
    "9223372036854775807", "1.5", "[]", "{}", "|x| x", "spell(int) -> int", "?int", "!", "[int]", "{str: int}",
    "\n", " ", "é", "🖋️", "\t", "Tatted(", "mog(", "map(", "_ * 2",
    ":", ":\n    ", "\n  ", "if ", "else ", "else if ", "elif ", "while ", "for ", " to ", "repeat ", " times",
    "say ", "ask ", " is ", " is not ", " = ", "return ", "fn ", "true", "false", "x: int = ",
];

fn mutate(rng: &mut Rng, src: &str) -> String {
    let mut s: Vec<char> = src.chars().collect();
    for _ in 0..1 + rng.below(4) {
        if s.is_empty() {
            s.extend("x".chars());
        }
        let at = rng.below(s.len());
        match rng.below(5) {
            0 => {
                let len = 1 + rng.below(8);
                let end = (at + len).min(s.len());
                s.drain(at..end);
            }
            1 => {
                let f = FRAGMENTS[rng.below(FRAGMENTS.len())];
                for (i, c) in f.chars().enumerate() {
                    s.insert(at + i, c);
                }
            }
            2 => {
                let len = 1 + rng.below(20);
                let end = (at + len).min(s.len());
                let chunk: Vec<char> = s[at..end].to_vec();
                let to = rng.below(s.len());
                for (i, c) in chunk.into_iter().enumerate() {
                    s.insert(to + i, c);
                }
            }
            3 => {
                let b = rng.below(s.len());
                s.swap(at, b);
            }
            _ => s.truncate(at),
        }
    }
    s.into_iter().collect()
}

#[test]
fn compiler_never_crashes_on_mangled_programs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut seeds = vec![];
    for dir in ["examples", "tests/cases"] {
        for e in std::fs::read_dir(root.join(dir)).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "aryan" || x == "ary") {
                seeds.push(std::fs::read_to_string(p).unwrap());
            }
        }
    }
    let iters: usize = std::env::var("ARYAN_FUZZ_ITERS").ok().and_then(|v| v.parse().ok()).unwrap_or(1500);
    let mut rng = Rng(0x9e3779b97f4a7c15);
    let tmp = std::env::temp_dir().join(format!("aryan-robust-{}.aryan", std::process::id()));
    let mut crashes = vec![];
    for i in 0..iters {
        let src = mutate(&mut rng, &seeds[i % seeds.len()]);
        std::fs::write(&tmp, &src).unwrap();
        let out = Command::new(env!("CARGO_BIN_EXE_aryan")).arg("check").arg(&tmp).env("NO_COLOR", "1").output().unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        if out.status.code() == Some(101) || err.contains("panicked at") {
            crashes.push(format!("--- mutant #{i}:\n{src}\n--- stderr:\n{err}"));
            if crashes.len() >= 5 {
                break;
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    assert!(crashes.is_empty(), "the compiler crashed on {} mutant(s):\n{}", crashes.len(), crashes.join("\n"));
}
