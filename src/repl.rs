//! `aryan repl`: an interactive prompt.
//!
//! Aryan is compiled, so the REPL keeps the session as a growing program. Each new
//! entry is compiled together with everything that came before it, the program is
//! run, and only the output that is new gets printed. An entry that is a plain
//! expression is shown automatically, like a notebook.

use std::io::{BufRead, Write};
use std::process::Command;

fn depth(s: &str) -> i64 {
    // rough bracket balance so multi-line spells and blocks can be typed in
    let mut d = 0;
    let mut in_str = false;
    let mut prev = ' ';
    for c in s.chars() {
        if in_str {
            if c == '"' && prev != '\\' {
                in_str = false;
            }
        } else if c == '#' {
            break;
        } else {
            match c {
                '"' => in_str = true,
                '{' | '(' | '[' => d += 1,
                '}' | ')' | ']' => d -= 1,
                _ => {}
            }
        }
        prev = c;
    }
    d
}

fn run_program(src: &str, safe: bool) -> Result<(String, String, bool), String> {
    let c = crate::compile_source(src).map_err(|e| e.render("<repl>", src))?;
    let out = crate::temp_path("repl");
    crate::cc(&c, &out, safe)?;
    let o = crate::sanitizer_env(&mut Command::new(&out), safe).output().map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&out);
    let o = o?;
    Ok((String::from_utf8_lossy(&o.stdout).into(), String::from_utf8_lossy(&o.stderr).into(), o.status.success()))
}

pub fn run(safe: bool) {
    println!("aryan {} repl. type code, `:reset` to start over, `:quit` to leave.", env!("CARGO_PKG_VERSION"));
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    let mut history = String::new();
    let mut shown = 0usize; // bytes of output already printed
    loop {
        print!("aryan> ");
        let _ = std::io::stdout().flush();
        let Some(Ok(mut entry)) = lines.next() else { break };
        while depth(&entry) > 0 {
            print!("   ... ");
            let _ = std::io::stdout().flush();
            match lines.next() {
                Some(Ok(more)) => {
                    entry.push('\n');
                    entry += &more;
                }
                _ => break,
            }
        }
        match entry.trim() {
            "" => continue,
            ":quit" | ":q" | ":exit" => break,
            ":reset" => {
                history.clear();
                shown = 0;
                println!("(fresh start)");
                continue;
            }
            _ => {}
        }
        // a bare expression gets shown; anything else becomes part of the program
        let single_line = !entry.contains('\n');
        let as_shout = format!("{history}shout({})\n", entry.trim());
        let as_stmt = format!("{history}{entry}\n");
        let (src, keep) = if single_line && crate::compile_source(&as_shout).is_ok() {
            (as_shout, false)
        } else {
            (as_stmt, true)
        };
        match run_program(&src, safe) {
            Err(msg) => eprint!("{msg}"),
            Ok((out, err, ok)) => {
                if out.len() > shown {
                    print!("{}", &out[shown..]);
                }
                if !err.is_empty() {
                    eprint!("{err}");
                }
                if ok && keep {
                    history = src;
                    shown = out.len();
                } else if !ok {
                    eprintln!("(that entry crashed, so it was not kept)");
                }
            }
        }
    }
    println!();
}
